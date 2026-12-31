//! Weapons and hits have recorded sounds. The others are made from tones and filtered noise while the game runs.
use crate::platform::{now, random};
use std::collections::HashMap;

/// Samples of the recorded sounds in a second.
pub const RECORDED_RATE: f64 = 32000.0;

/// The recorded sounds, in the form that `scripts/pack-sounds.mjs` writes.
pub struct Pack {
    names: HashMap<String, (usize, usize)>,
    samples: Vec<i16>,
}
impl Pack {
    pub fn read(bytes: &[u8]) -> Option<Pack> {
        let mut rest = bytes;
        let mut take = |n: usize| {
            let (part, after) = rest.split_at_checked(n)?;
            rest = after;
            Some(part)
        };
        let number = |b: &[u8]| Some(u32::from_le_bytes(b.try_into().ok()?) as usize);
        let count = number(take(4)?)?;
        let mut names = HashMap::new();
        for _ in 0..count {
            let length = number(take(4)?)?;
            let name = String::from_utf8(take(length)?.to_vec()).ok()?;
            names.insert(name, (number(take(4)?)?, number(take(4)?)?));
        }
        let samples: Vec<i16> = rest.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        names.values().all(|(from, to)| from <= to && *to <= samples.len()).then_some(Pack { names, samples })
    }
    pub fn sound(&self, name: &str) -> Option<&[i16]> {
        let (from, to) = *self.names.get(name)?;
        Some(&self.samples[from..to])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
}

pub struct Sound {
    pub on: bool,
    /// From 0 to 1.
    pub volume: f64,
    player: Option<Player>,
    /// When each recorded sound last began.
    recent: HashMap<String, f64>,
}
impl Sound {
    pub fn new() -> Sound {
        Sound {
            on: true,
            volume: 0.7,
            player: None,
            recent: HashMap::new(),
        }
    }
    /// Browsers only allow sound after the player has done something.
    pub fn unlock(&mut self) {
        self.player = self.player.take().or_else(Player::new);
        #[cfg(target_arch = "wasm32")]
        if let Some(p) = &self.player {
            p.resume();
        }
    }
    /// A tone that slides from one pitch to another.
    pub fn tone(&self, from: f64, to: f64, seconds: f64, level: f64, wave: Wave) {
        if let Some((p, volume)) = self.playing() {
            let _ = p.tone(from, to, seconds, level * volume, wave);
        }
    }
    pub fn beep(&self, from: f64, to: f64, seconds: f64, level: f64) {
        self.tone(from, to, seconds, level, Wave::Triangle);
    }
    /// Noise whose upper limit falls from one pitch to another.
    pub fn noise(&self, from: f64, seconds: f64, level: f64, delay: f64, to: f64) {
        if let Some((p, volume)) = self.playing() {
            let _ = p.noise(from, seconds, level * volume, delay, to);
        }
    }
    /// A recorded sound. Many hits at the same moment make one sound, because more would only be louder.
    pub fn sample(&mut self, name: &str, level: f64, pitch: f64) {
        if self.playing().is_none() {
            return;
        }
        let time = now();
        let wait = if matches!(name, "sector" | "barrier" | "break") { 0.095 } else { 0.019 };
        match self.recent.get_mut(name) {
            Some(last) if time - *last < wait => return,
            Some(last) => *last = time,
            None => {
                self.recent.insert(name.into(), time);
            }
        }
        if let Some((p, volume)) = self.playing() {
            let _ = p.sample(name, level * volume * 0.8, pitch * (0.977 + random() * 0.046));
        }
    }
    fn playing(&self) -> Option<(&Player, f64)> {
        self.player.as_ref().filter(|_| self.on && self.volume > 0.0).map(|p| (p, self.volume))
    }
}

/// The desktop program mixes the sounds itself and hands them to the system.
#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use super::{Pack, Wave};
    use crate::mixer::Mixer;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Arc, LazyLock, Mutex};
    use std::time::Duration;

    type Shared = Arc<Mutex<Mixer>>;
    static PACK: LazyLock<Option<Pack>> = LazyLock::new(|| Pack::read(include_bytes!("../../../sound/sounds.bin")));

    pub struct Player(Shared);
    impl Player {
        /// Opening the speakers can take a moment, so a thread does it and the game does not wait. The thread opens them
        /// again when they stop working, for example because the headphones were unplugged.
        pub fn new() -> Option<Player> {
            let mixer = Shared::default();
            let shared = mixer.clone();
            let work = move || loop {
                LazyLock::force(&PACK);
                let (failed, failure) = channel();
                if let Some(_stream) = open(&shared, failed) {
                    let _ = failure.recv();
                }
                std::thread::sleep(Duration::from_secs(1));
                shared.lock().unwrap().clear();
            };
            std::thread::Builder::new().name("sound".into()).spawn(work).ok()?;
            Some(Player(mixer))
        }
        pub fn tone(&self, from: f64, to: f64, seconds: f64, level: f64, wave: Wave) {
            self.0.lock().unwrap().tone(from, to, seconds, level, wave);
        }
        pub fn noise(&self, from: f64, seconds: f64, level: f64, delay: f64, to: f64) {
            self.0.lock().unwrap().noise(from, seconds, level, delay, to);
        }
        pub fn sample(&self, name: &str, level: f64, pitch: f64) {
            if let Some(samples) = PACK.as_ref().and_then(|p| p.sound(name)) {
                self.0.lock().unwrap().sample(samples, level, pitch);
            }
        }
    }

    fn open(mixer: &Shared, failed: Sender<()>) -> Option<Stream> {
        let device = cpal::default_host().default_output_device()?;
        let format = device.default_output_config().ok()?;
        match format.sample_format() {
            SampleFormat::F32 => start::<f32>(&device, format.into(), mixer.clone(), failed),
            SampleFormat::I16 => start::<i16>(&device, format.into(), mixer.clone(), failed),
            SampleFormat::I32 => start::<i32>(&device, format.into(), mixer.clone(), failed),
            _ => None,
        }
    }
    fn start<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, mixer: Shared, failed: Sender<()>) -> Option<Stream> {
        let (channels, rate) = (usize::from(config.channels), f64::from(config.sample_rate));
        let fill = move |out: &mut [T], _: &_| {
            let mut mixer = mixer.lock().unwrap();
            for frame in out.chunks_mut(channels) {
                frame.fill(T::from_sample(mixer.next(rate)));
            }
        };
        let error = move |e: cpal::Error| {
            if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                let _ = failed.send(());
            }
        };
        let stream = device.build_output_stream(config, fill, error, None).ok()?;
        stream.play().ok()?;
        Some(stream)
    }
}
#[cfg(not(target_arch = "wasm32"))]
use desktop::Player;
#[cfg(target_arch = "wasm32")]
use web::Player;

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{Pack, Wave, RECORDED_RATE};
    use crate::platform::random;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::{spawn_local, JsFuture};
    use web_sys::{AudioBuffer, AudioContext, AudioContextState, BiquadFilterType, DynamicsCompressorNode, OscillatorType, Response};

    type Buffers = Rc<RefCell<HashMap<String, AudioBuffer>>>;

    pub struct Player {
        audio: AudioContext,
        noise: AudioBuffer,
        /// Recorded sounds, once the browser has them.
        recorded: Buffers,
        /// They have a compressor of their own, so that shots stay sharp when many sound at once.
        bus: DynamicsCompressorNode,
    }
    /// The recorded sounds come in a file of their own, so that the game does not wait for them.
    async fn load(audio: AudioContext, into: Buffers) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("no window")?;
        let answer: Response = JsFuture::from(window.fetch_with_str("sounds.bin")).await?.dyn_into()?;
        if !answer.ok() {
            return Err("sounds.bin is missing".into());
        }
        let bytes = js_sys::Uint8Array::new(&JsFuture::from(answer.array_buffer()?).await?).to_vec();
        let pack = Pack::read(&bytes).ok_or("sounds.bin is damaged")?;
        for name in pack.names.keys() {
            let samples: Vec<f32> = pack.sound(name).unwrap_or_default().iter().map(|s| f32::from(*s) / 32768.0).collect();
            let buffer = audio.create_buffer(1, samples.len() as u32, RECORDED_RATE as f32)?;
            buffer.copy_to_channel(&samples, 0)?;
            into.borrow_mut().insert(name.clone(), buffer);
        }
        Ok(())
    }
    impl Player {
        pub fn new() -> Option<Player> {
            let audio = AudioContext::new().ok()?;
            let rate = audio.sample_rate();
            let mut samples: Vec<f32> = (0..rate as usize * 3).map(|_| (random() * 2.0 - 1.0) as f32).collect();
            let noise = audio.create_buffer(1, samples.len() as u32, rate).ok()?;
            noise.copy_to_channel(&mut samples, 0).ok()?;
            let bus = audio.create_dynamics_compressor().ok()?;
            for (what, value) in [(bus.threshold(), -12.0), (bus.ratio(), 5.0), (bus.attack(), 0.002), (bus.release(), 0.145)] {
                what.set_value(value);
            }
            bus.connect_with_audio_node(&audio.destination()).ok()?;
            let recorded = Buffers::default();
            let (context, into) = (audio.clone(), recorded.clone());
            spawn_local(async move {
                if let Err(e) = load(context, into).await {
                    log::warn!("SOUND {e:?}");
                }
            });
            Some(Player { audio, noise, recorded, bus })
        }
        pub fn resume(&self) {
            if self.audio.state() == AudioContextState::Suspended {
                let _ = self.audio.resume();
            }
        }
        pub fn tone(&self, from: f64, to: f64, seconds: f64, level: f64, wave: Wave) -> Result<(), JsValue> {
            let (a, t) = (&self.audio, self.audio.current_time());
            let (o, g) = (a.create_oscillator()?, a.create_gain()?);
            o.set_type(match wave {
                Wave::Sine => OscillatorType::Sine,
                Wave::Triangle => OscillatorType::Triangle,
                Wave::Saw => OscillatorType::Sawtooth,
            });
            o.frequency().set_value_at_time(from as f32, t)?;
            o.frequency().exponential_ramp_to_value_at_time(to as f32, t + seconds)?;
            g.gain().set_value_at_time(level.max(0.0001) as f32, t)?;
            g.gain().exponential_ramp_to_value_at_time(0.0001, t + seconds)?;
            o.connect_with_audio_node(&g)?;
            g.connect_with_audio_node(&a.destination())?;
            o.start()?;
            o.stop_with_when(t + seconds)
        }
        pub fn noise(&self, from: f64, seconds: f64, level: f64, delay: f64, to: f64) -> Result<(), JsValue> {
            let (a, t) = (&self.audio, self.audio.current_time() + delay);
            let (source, filter, amp) = (a.create_buffer_source()?, a.create_biquad_filter()?, a.create_gain()?);
            source.set_buffer(Some(&self.noise));
            filter.set_type(BiquadFilterType::Lowpass);
            filter.q().set_value(0.8);
            filter.frequency().set_value_at_time(from as f32, t)?;
            filter.frequency().exponential_ramp_to_value_at_time(to as f32, t + seconds)?;
            amp.gain().set_value_at_time(0.0001, t)?;
            amp.gain().linear_ramp_to_value_at_time(level as f32, t + 0.006)?;
            amp.gain().exponential_ramp_to_value_at_time(0.0001, t + seconds)?;
            source.connect_with_audio_node(&filter)?;
            filter.connect_with_audio_node(&amp)?;
            amp.connect_with_audio_node(&a.destination())?;
            source.start_with_when_and_grain_offset(t, random() * 0.5)?;
            web_sys::AudioScheduledSourceNode::stop_with_when(&source, t + seconds)
        }
        pub fn sample(&self, name: &str, level: f64, pitch: f64) -> Result<(), JsValue> {
            let recorded = self.recorded.borrow();
            let Some(buffer) = recorded.get(name) else { return Ok(()) };
            let (source, amp) = (self.audio.create_buffer_source()?, self.audio.create_gain()?);
            source.set_buffer(Some(buffer));
            source.playback_rate().set_value(pitch as f32);
            amp.gain().set_value(level as f32);
            source.connect_with_audio_node(&amp)?;
            amp.connect_with_audio_node(&self.bus)?;
            source.start()
        }
    }
}
