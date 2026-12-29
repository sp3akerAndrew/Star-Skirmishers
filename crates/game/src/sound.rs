//! All sounds are made from tones and filtered noise while the game runs, so there are no sound files.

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
}
impl Sound {
    pub fn new() -> Sound {
        Sound {
            on: true,
            volume: 0.7,
            player: None,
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
    fn playing(&self) -> Option<(&Player, f64)> {
        self.player.as_ref().filter(|_| self.on && self.volume > 0.0).map(|p| (p, self.volume))
    }
}

/// The desktop program mixes the sounds itself and hands them to the system.
#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use super::Wave;
    use crate::mixer::Mixer;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    type Shared = Arc<Mutex<Mixer>>;

    pub struct Player(Shared);
    impl Player {
        /// Opening the speakers can take a moment, so a thread does it and the game does not wait. The thread opens them
        /// again when they stop working, for example because the headphones were unplugged.
        pub fn new() -> Option<Player> {
            let mixer = Shared::default();
            let shared = mixer.clone();
            let work = move || loop {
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
    use super::Wave;
    use crate::platform::random;
    use wasm_bindgen::JsValue;
    use web_sys::{AudioBuffer, AudioContext, AudioContextState, BiquadFilterType, OscillatorType};

    pub struct Player {
        audio: AudioContext,
        noise: AudioBuffer,
    }
    impl Player {
        pub fn new() -> Option<Player> {
            let audio = AudioContext::new().ok()?;
            let rate = audio.sample_rate();
            let mut samples: Vec<f32> = (0..rate as usize * 3).map(|_| (random() * 2.0 - 1.0) as f32).collect();
            let noise = audio.create_buffer(1, samples.len() as u32, rate).ok()?;
            noise.copy_to_channel(&mut samples, 0).ok()?;
            Some(Player { audio, noise })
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
    }
}
