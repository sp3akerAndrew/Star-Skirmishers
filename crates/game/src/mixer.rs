//! Makes the samples of each sound for the desktop program. The formulas are those of the Web Audio standard, so the
//! desktop program sounds like the browser.
use crate::sound::Wave;
use std::f64::consts::TAU;

/// More sounds than this at once are only noise, and each one costs time.
const MOST: usize = 64;
/// Sounds fade to this level and then stop.
const SILENT: f64 = 0.0001;

enum Source {
    /// The position within the wave, from 0 to 1.
    Tone(Wave, f64),
    /// A low-pass filter over random samples: its factors, and the last two samples that went in and came out.
    Noise([f64; 5], [f64; 4]),
}
struct Voice {
    source: Source,
    pitch: f64,
    to: f64,
    seconds: f64,
    level: f64,
    /// How much pitch and level shrink with each sample. Both change by a fixed share, as the ear expects.
    shrink: [f64; 2],
    /// Seconds since the start, below zero while the sound waits.
    time: f64,
    samples: u32,
}

pub struct Mixer {
    voices: Vec<Voice>,
    random: u32,
}
impl Default for Mixer {
    fn default() -> Mixer {
        Mixer { voices: Vec::with_capacity(MOST), random: 0x9E37_79B9 }
    }
}
impl Mixer {
    pub fn tone(&mut self, from: f64, to: f64, seconds: f64, level: f64, wave: Wave) {
        self.add(Source::Tone(wave, 0.0), from, to, seconds, level.max(SILENT), 0.0);
    }
    pub fn noise(&mut self, from: f64, seconds: f64, level: f64, delay: f64, to: f64) {
        self.add(Source::Noise([0.0; 5], [0.0; 4]), from, to, seconds, level.max(SILENT), delay);
    }
    fn add(&mut self, source: Source, from: f64, to: f64, seconds: f64, level: f64, delay: f64) {
        if self.voices.len() < MOST {
            self.voices.push(Voice { source, pitch: from, to, seconds, level, shrink: [1.0; 2], time: -delay, samples: 0 });
        }
    }
    pub fn clear(&mut self) {
        self.voices.clear();
    }
    /// The next sample of all sounds together, from -1 to 1.
    pub fn next(&mut self, rate: f64) -> f32 {
        let mut sum = 0.0;
        let random = &mut self.random;
        self.voices.retain_mut(|v| {
            if v.time >= 0.0 {
                sum += v.sample(rate, random);
            }
            v.time += 1.0 / rate;
            v.time < v.seconds
        });
        sum.clamp(-1.0, 1.0) as f32
    }
}
impl Voice {
    fn sample(&mut self, rate: f64, random: &mut u32) -> f64 {
        // Noise starts within 6 ms instead of at once, which would click.
        let rise = if matches!(self.source, Source::Noise(..)) { 0.006 } else { 0.0 };
        if self.samples == 0 {
            let share = |ratio: f64, seconds: f64| ratio.powf(1.0 / (seconds * rate));
            self.shrink = [share(self.to / self.pitch, self.seconds), share(SILENT / self.level, self.seconds - rise)];
        }
        let (pitch, mut level) = (self.pitch, self.level);
        self.pitch *= self.shrink[0];
        if self.time < rise {
            level *= self.time / rise;
        } else {
            self.level *= self.shrink[1];
        }
        self.samples += 1;
        match &mut self.source {
            Source::Tone(wave, at) => {
                let x = *at;
                *at = (x + pitch / rate).fract();
                let y = match wave {
                    Wave::Sine => (x * TAU).sin(),
                    Wave::Triangle => 1.0 - 4.0 * ((x + 0.25).fract() - 0.5).abs(),
                    // Browsers make this one a little quieter.
                    Wave::Saw => 0.86 * (2.0 * (x + 0.5).fract() - 1.0 - step((x + 0.5).fract(), pitch / rate)),
                };
                y * level
            }
            Source::Noise(k, last) => {
                // The filter moves slowly, so its factors stay for a few samples.
                if self.samples % 16 == 1 {
                    *k = low_pass(pitch / rate);
                }
                *random ^= *random << 13;
                *random ^= *random >> 17;
                *random ^= *random << 5;
                let x = f64::from(*random) / f64::from(u32::MAX) * 2.0 - 1.0;
                let y = k[0] * x + k[1] * last[0] + k[2] * last[1] - k[3] * last[2] - k[4] * last[3];
                *last = [x, last[0], y, last[2]];
                y * level
            }
        }
    }
}

/// Rounds the jump of a saw wave. A sharp jump holds pitches that the speakers cannot play, which come out wrong.
fn step(x: f64, each: f64) -> f64 {
    if x < each {
        let t = x / each;
        t + t - t * t - 1.0
    } else if x > 1.0 - each {
        let t = (x - 1.0) / each;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// The factors of the filter that lets through what lies below a pitch, given in turns per sample.
fn low_pass(pitch: f64) -> [f64; 5] {
    let (sin, cos) = (pitch.min(0.499) * TAU).sin_cos();
    let width = sin / 2.0 / 10f64.powf(0.8 / 20.0);
    let all = 1.0 + width;
    let b = (1.0 - cos) / 2.0 / all;
    [b, b * 2.0, b, -2.0 * cos / all, (1.0 - width) / all]
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48000.0;

    fn loudest(m: &mut Mixer, seconds: f64) -> f32 {
        (0..(seconds * RATE) as usize).fold(0.0, |most, _| m.next(RATE).abs().max(most))
    }

    #[test]
    fn sounds_fade_and_end() {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Saw] {
            let mut m = Mixer::default();
            m.tone(440.0, 220.0, 0.2, 0.5, wave);
            assert!((0.35..=0.5).contains(&loudest(&mut m, 0.02)));
            assert!(loudest(&mut m, 0.17) > 0.01);
            assert!(loudest(&mut m, 0.02) < 0.001);
            assert!(m.voices.is_empty());
        }
    }
    #[test]
    fn noise_waits_for_its_delay() {
        let mut m = Mixer::default();
        m.noise(1200.0, 0.3, 0.5, 0.1, 75.0);
        assert_eq!(loudest(&mut m, 0.0999), 0.0);
        assert!(loudest(&mut m, 0.05) > 0.03);
        loudest(&mut m, 0.26);
        assert!(m.voices.is_empty());
    }
    #[test]
    fn many_sounds_stay_within_the_limits() {
        let mut m = Mixer::default();
        (0..200).for_each(|_| m.tone(300.0, 300.0, 1.0, 1.0, Wave::Saw));
        assert_eq!(m.voices.len(), MOST);
        assert!(loudest(&mut m, 0.5) <= 1.0);
    }
}
