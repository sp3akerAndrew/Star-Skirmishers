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
    #[cfg(target_arch = "wasm32")]
    player: Option<web::Player>,
}
impl Sound {
    pub fn new() -> Sound {
        Sound {
            on: true,
            volume: 0.7,
            #[cfg(target_arch = "wasm32")]
            player: None,
        }
    }
    /// Browsers only allow sound after the player has done something.
    pub fn unlock(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.player = self.player.take().or_else(web::Player::new);
            if let Some(p) = &self.player {
                p.resume();
            }
        }
    }
    /// A tone that slides from one pitch to another.
    pub fn tone(&self, from: f64, to: f64, seconds: f64, level: f64, wave: Wave) {
        self.play(|_p, _volume| {
            #[cfg(target_arch = "wasm32")]
            let _ = _p.tone(from, to, seconds, level * _volume, wave);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (from, to, seconds, level, wave);
        });
    }
    pub fn beep(&self, from: f64, to: f64, seconds: f64, level: f64) {
        self.tone(from, to, seconds, level, Wave::Triangle);
    }
    /// Noise whose upper limit falls from one pitch to another.
    pub fn noise(&self, from: f64, seconds: f64, level: f64, delay: f64, to: f64) {
        self.play(|_p, _volume| {
            #[cfg(target_arch = "wasm32")]
            let _ = _p.noise(from, seconds, level * _volume, delay, to);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (from, seconds, level, delay, to);
        });
    }
    #[cfg(target_arch = "wasm32")]
    fn play(&self, f: impl FnOnce(&web::Player, f64)) {
        if let Some(p) = self.player.as_ref().filter(|_| self.on && self.volume > 0.0) {
            f(p, self.volume);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn play(&self, f: impl FnOnce((), f64)) {
        if self.on && self.volume > 0.0 {
            f((), self.volume);
        }
    }
}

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
