//! Phaser, chorus and tempo-synced stereo delay after VOLUME. DW-303 extensions: the
//! TB-303 has none, so nothing here is a circuit value. The phaser, the chorus and the
//! delay storage are RAVET's. An effect whose MIX is zero is skipped, so with all
//! three off the output is the voice's own samples on both channels.
use crate::params;
use ravet_signal::{ChorusControls, DelayLine, Phaser, PhaserConfig, PhaserControls, StereoChorus};

/// Longest echo; longer note values are halved until they fit, staying in time.
const LONGEST_SECONDS: f64 = 4.0;
/// Full travel of a knob takes at least this long, which removes zipper noise.
const GLIDE_SECONDS: f64 = 0.03;
/// Crossfade between the old and the new echo time.
const FADE_SECONDS: f64 = 0.05;
/// Samples between updates of the slower controls.
const CONTROL: u32 = 32;

/// Knob rotations, 0..1.
#[derive(Clone, Copy, Debug, Default)]
pub struct FxKnobs {
    pub phaser_rate: f64,
    pub phaser_feedback: f64,
    pub phaser_mix: f64,
    pub chorus_rate: f64,
    pub chorus_mix: f64,
    pub delay_time: f64,
    pub delay_feedback: f64,
    pub delay_tone: f64,
    pub delay_width: f64,
    pub delay_mix: f64,
}

/// A value moving to its target at a limited speed, and reaching it exactly.
#[derive(Clone, Copy, Debug, Default)]
struct Glide {
    value: f64,
    target: f64,
}
impl Glide {
    fn advance(&mut self, step: f64) -> f64 {
        self.value += (self.target - self.value).clamp(-step, step);
        self.value
    }
}

/// Stereo echo with cross-feedback, darkened a little more by every repeat.
#[derive(Debug)]
struct Delay {
    lines: [DelayLine; 2],
    /// Samples written since the last reset; older storage counts as silence, so
    /// clearing costs nothing on the audio thread.
    filled: usize,
    longest: usize,
    length: usize,
    previous: usize,
    fade: f64,
    fade_step: f64,
    low: [f64; 2],
    rumble: [f64; 2],
    low_coefficient: f64,
    rumble_coefficient: f64,
}
impl Delay {
    fn new(rate: f64) -> Option<Self> {
        let longest = (LONGEST_SECONDS * rate) as usize;
        Some(Self {
            lines: [
                DelayLine::new(longest + 1).ok()?,
                DelayLine::new(longest + 1).ok()?,
            ],
            filled: 0,
            longest,
            length: 1,
            previous: 1,
            fade: 0.0,
            fade_step: 1.0 / (FADE_SECONDS * rate),
            low: [0.0; 2],
            rumble: [0.0; 2],
            low_coefficient: 1.0,
            rumble_coefficient: one_pole(60.0, rate),
        })
    }
    fn clear(&mut self) {
        self.filled = 0;
        self.fade = 0.0;
        self.low = [0.0; 2];
        self.rumble = [0.0; 2];
    }
    fn read(&self, channel: usize, length: usize) -> f64 {
        if length > self.filled {
            0.0
        } else {
            self.lines[channel].read_integer(length)
        }
    }
    /// The echoes alone. `target` is the echo time in samples.
    fn tick(&mut self, input: [f64; 2], target: usize, feedback: f64, width: f64) -> [f64; 2] {
        if self.filled == 0 {
            self.length = target;
        } else if self.fade <= 0.0 && target != self.length {
            self.previous = self.length;
            self.length = target;
            self.fade = 1.0;
        }
        let mut wet = [0.0; 2];
        for (channel, wet) in wet.iter_mut().enumerate() {
            let mut tap = self.read(channel, self.length);
            if self.fade > 0.0 {
                tap += self.fade * (self.read(channel, self.previous) - tap);
            }
            self.low[channel] += self.low_coefficient * (tap - self.low[channel]);
            self.rumble[channel] +=
                self.rumble_coefficient * (self.low[channel] - self.rumble[channel]);
            *wet = self.low[channel] - self.rumble[channel];
        }
        self.fade -= self.fade_step;
        // Full width: the sound enters on the left and every repeat changes sides.
        let middle = 0.5 * (input[0] + input[1]);
        let left = input[0] + width * (middle - input[0]);
        let right = input[1] * (1.0 - width);
        let crossed = |own: f64, other: f64| feedback * (own + width * (other - own));
        self.lines[0].write(soft_limit(left + crossed(wet[0], wet[1])));
        self.lines[1].write(soft_limit(right + crossed(wet[1], wet[0])));
        for line in &mut self.lines {
            line.advance();
        }
        self.filled = (self.filled + 1).min(self.longest);
        wet
    }
}

/// Up to equal parts of both. The mostly unrelated phases would lose about 3 dB there;
/// this returns 2.3 dB, a compromise with the frequencies that do add up.
fn blend(dry: f64, wet: f64, mix: f64) -> f64 {
    (1.0 + 0.3 * mix) * (dry + 0.5 * mix * (wet - dry))
}
/// Transparent up to full scale, then never beyond twice that.
fn soft_limit(x: f64) -> f64 {
    let over = x.abs() - 1.0;
    if over <= 0.0 {
        x
    } else {
        (1.0 + over.tanh()).copysign(x)
    }
}
fn one_pole(hertz: f64, rate: f64) -> f64 {
    1.0 - (-core::f64::consts::TAU * hertz / rate).exp()
}

/// The three effects in series. Preparation allocates; nothing else does.
#[derive(Debug, Default)]
pub struct Fx {
    rate: f64,
    step: f64,
    phaser: Option<Phaser>,
    chorus: Option<StereoChorus>,
    delay: Option<Delay>,
    phaser_rate: Glide,
    phaser_feedback: Glide,
    phaser_mix: Glide,
    chorus_rate: Glide,
    chorus_mix: Glide,
    delay_feedback: Glide,
    delay_tone: Glide,
    delay_width: Glide,
    delay_mix: Glide,
    delay_time: f64,
    tempo: f64,
    target: usize,
    /// Control values the phaser, the chorus and the tone filter now use.
    applied: [f64; 4],
    countdown: u32,
}

impl Fx {
    /// Allocate for a sample rate. RAVET's chorus stops at 192 kHz; above that it is off.
    pub fn prepare(&mut self, rate: f64) {
        self.rate = rate;
        self.step = 1.0 / (GLIDE_SECONDS * rate);
        let config = PhaserConfig {
            sample_rate: rate,
            channels: 2,
            maximum_frames: 1,
        };
        self.phaser = Phaser::new(config, phaser_controls(0.0, 0.0)).ok();
        self.chorus = StereoChorus::new(rate, chorus_controls(0.0)).ok();
        self.delay = Delay::new(rate);
        self.update_length();
        self.reset();
    }
    pub fn set(&mut self, knobs: FxKnobs) {
        self.phaser_rate.target = knobs.phaser_rate;
        self.phaser_feedback.target = knobs.phaser_feedback;
        self.phaser_mix.target = knobs.phaser_mix;
        self.chorus_rate.target = knobs.chorus_rate;
        self.chorus_mix.target = knobs.chorus_mix;
        self.delay_feedback.target = knobs.delay_feedback;
        self.delay_tone.target = knobs.delay_tone;
        self.delay_width.target = knobs.delay_width;
        self.delay_mix.target = knobs.delay_mix;
        if self.delay_time != knobs.delay_time {
            self.delay_time = knobs.delay_time;
            self.update_length();
        }
    }
    pub fn set_tempo(&mut self, bpm: f64) {
        if self.tempo != bpm {
            self.tempo = bpm;
            self.update_length();
        }
    }
    fn update_length(&mut self) {
        if self.tempo <= 0.0 || self.rate <= 0.0 {
            return;
        }
        let mut seconds = params::delay_beats(self.delay_time) * 60.0 / self.tempo;
        // Bounded: any accepted tempo fits long before this many halvings.
        for _ in 0..64 {
            if seconds <= LONGEST_SECONDS {
                break;
            }
            seconds *= 0.5;
        }
        self.target = ((seconds.min(LONGEST_SECONDS) * self.rate).round() as usize)
            .clamp(1, (LONGEST_SECONDS * self.rate) as usize);
    }
    /// Silence every tail, with the controls settled.
    pub fn reset(&mut self) {
        for glide in [
            &mut self.phaser_rate,
            &mut self.phaser_feedback,
            &mut self.phaser_mix,
            &mut self.chorus_rate,
            &mut self.chorus_mix,
            &mut self.delay_feedback,
            &mut self.delay_tone,
            &mut self.delay_width,
            &mut self.delay_mix,
        ] {
            glide.value = glide.target;
        }
        if let Some(phaser) = &mut self.phaser {
            phaser.reset();
        }
        if let Some(chorus) = &mut self.chorus {
            chorus.reset();
        }
        if let Some(delay) = &mut self.delay {
            delay.clear();
        }
        self.applied = [f64::NAN; 4];
        self.countdown = 0;
    }
    fn update_controls(&mut self) {
        let step = self.step * f64::from(CONTROL);
        let next = [
            self.phaser_rate.advance(step),
            self.phaser_feedback.advance(step),
            self.chorus_rate.advance(step),
            self.delay_tone.advance(step),
        ];
        if next[..2] != self.applied[..2]
            && let Some(phaser) = &mut self.phaser
        {
            let _ = phaser.set_controls(phaser_controls(next[0], next[1]));
        }
        if next[2] != self.applied[2]
            && let Some(chorus) = &mut self.chorus
        {
            let _ = chorus.set_controls(chorus_controls(next[2]));
        }
        if next[3] != self.applied[3]
            && let Some(delay) = &mut self.delay
        {
            // 800 Hz to 16 kHz.
            delay.low_coefficient = one_pole(800.0 * 20f64.powf(next[3]), self.rate);
        }
        self.applied = next;
    }
    pub fn tick(&mut self, sample: f64) -> [f64; 2] {
        let mut frame = [sample; 2];
        let was_on = [self.phaser_mix, self.chorus_mix, self.delay_mix].map(|g| g.value != 0.0);
        let phaser_mix = self.phaser_mix.advance(self.step);
        let chorus_mix = self.chorus_mix.advance(self.step);
        let delay_mix = self.delay_mix.advance(self.step);
        if !was_on.contains(&true) && phaser_mix + chorus_mix + delay_mix == 0.0 {
            return frame;
        }
        if self.countdown == 0 {
            self.countdown = CONTROL;
            self.update_controls();
        }
        self.countdown -= 1;
        if let Some(phaser) = &mut self.phaser {
            if phaser_mix != 0.0 {
                let mut wet = [0.0; 2];
                let _ = phaser.process_frame(&frame, &mut wet);
                // Equal parts cancel most deeply, so that is the end of the knob. The
                // makeup keeps the resonances of FEEDBACK from raising the level.
                let feedback = phaser.controls().feedback;
                let makeup = (1.0 - feedback * feedback).sqrt();
                for (x, wet) in frame.iter_mut().zip(wet) {
                    *x = blend(*x, makeup * wet, phaser_mix);
                }
            } else if was_on[0] {
                phaser.reset();
            }
        }
        if let Some(chorus) = &mut self.chorus {
            if chorus_mix != 0.0 {
                let wet = chorus.process_sample(frame[0], frame[1]);
                for (x, wet) in frame.iter_mut().zip(wet) {
                    *x = blend(*x, wet, chorus_mix);
                }
            } else if was_on[1] {
                chorus.reset();
            }
        }
        if let Some(delay) = &mut self.delay {
            if delay_mix != 0.0 {
                let feedback = 0.95 * self.delay_feedback.advance(self.step);
                let width = self.delay_width.advance(self.step);
                let wet = delay.tick(frame, self.target, feedback, width);
                // The dry sound stays whole up to the middle of the knob.
                let (dry_gain, wet_gain) =
                    ((2.0 - 2.0 * delay_mix).min(1.0), (2.0 * delay_mix).min(1.0));
                for (x, wet) in frame.iter_mut().zip(wet) {
                    *x = dry_gain * *x + wet_gain * wet;
                }
            } else if was_on[2] {
                delay.clear();
            }
        }
        frame
    }
}

fn phaser_controls(rate: f64, feedback: f64) -> PhaserControls {
    PhaserControls {
        rate_hz: params::fx_hertz(rate),
        // About 260 Hz to 3.1 kHz.
        depth: 0.45,
        center_frequency_hz: 900.0,
        feedback: 0.8 * feedback,
        wet_mix: 1.0,
        phase_offset_cycles: 0.25,
    }
}
fn chorus_controls(rate: f64) -> ChorusControls {
    let hertz = params::fx_hertz(rate);
    ChorusControls {
        rate_hz: hertz,
        // Less depth at higher rates keeps the detuning constant.
        depth: 0.35 * (0.6 / hertz).min(1.0),
        center_delay_ms: 12.0,
        feedback: 0.0,
        mix: 1.0,
        stereo_phase_cycles: 0.25,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RATE: f64 = 48_000.0;
    fn fx(knobs: FxKnobs) -> Fx {
        let mut fx = Fx::default();
        fx.set(knobs);
        fx.set_tempo(120.0);
        fx.prepare(RATE);
        fx
    }
    /// A plucked, saw-like test sound.
    fn tone(n: usize) -> f64 {
        let t = n as f64 / RATE;
        0.4 * (2.0 * (t * 110.0).fract() - 1.0) * (-(t % 0.25) * 12.0).exp()
    }
    fn echo() -> FxKnobs {
        FxKnobs {
            delay_time: 0.7,
            delay_feedback: 0.5,
            delay_tone: 1.0,
            delay_mix: 0.5,
            ..FxKnobs::default()
        }
    }
    #[test]
    fn off_is_exact_also_after_use() {
        let mut fx = fx(FxKnobs::default());
        assert!((0..4800).all(|n| fx.tick(tone(n)) == [tone(n); 2]));
        let on = FxKnobs {
            phaser_mix: 1.0,
            chorus_mix: 1.0,
            ..echo()
        };
        fx.set(on);
        assert!((0..9600).any(|n| fx.tick(tone(n)) != [tone(n); 2]));
        fx.set(FxKnobs::default());
        (0..4800).for_each(|n| {
            fx.tick(tone(n));
        });
        assert!((0..4800).all(|n| fx.tick(tone(n)) == [tone(n); 2]));
        // Switched on again, nothing old comes back.
        fx.set(on);
        assert!((0..96_000).all(|_| fx.tick(0.0) == [0.0; 2]));
    }
    #[test]
    fn echoes_follow_the_note_value_and_tempo() {
        // A dotted eighth at 120 BPM is 0.375 s, at 90 BPM 0.5 s.
        for (tempo, first) in [(120.0, 18_000), (90.0, 24_000)] {
            let mut fx = fx(echo());
            fx.set_tempo(tempo);
            let out: Vec<_> = (0..first * 2 + 10)
                .map(|n| fx.tick(if n == 0 { 0.5 } else { 0.0 })[0])
                .collect();
            assert_eq!(out[0], 0.5);
            assert!(out[1..first].iter().all(|x| *x == 0.0));
            assert!(out[first] > 0.2 && out[first * 2] > 0.05);
        }
        // Too long for the memory: halved, not cut to an unrelated time.
        let mut slow = fx(FxKnobs {
            delay_time: 1.0,
            ..echo()
        });
        slow.set_tempo(20.0);
        assert_eq!(slow.target, 144_000);
    }
    #[test]
    fn width_goes_from_centre_to_ping_pong() {
        let mut centre = fx(echo());
        assert!((0..60_000).all(|n| {
            let [l, r] = centre.tick(tone(n));
            l == r
        }));
        let mut wide = fx(FxKnobs {
            delay_width: 1.0,
            ..echo()
        });
        let out: Vec<_> = (0..54_100)
            .map(|n| wide.tick(if n < 100 { 0.5 } else { 0.0 }))
            .collect();
        let energy = |at: usize, side: usize| -> f64 {
            out[at..at + 100].iter().map(|f| f[side] * f[side]).sum()
        };
        assert!(energy(18_000, 0) > 1.0 && energy(18_000, 1) == 0.0);
        assert!(energy(36_000, 1) > 0.2 && energy(36_000, 0) < 1e-3);
    }
    #[test]
    fn phaser_and_chorus_keep_the_level() {
        let level = |knobs| {
            let mut fx = fx(knobs);
            let sum: f64 = (0..192_000)
                .map(|n| fx.tick(tone(n)).iter().map(|x| x * x).sum::<f64>())
                .sum();
            10.0 * sum.log10()
        };
        let dry = level(FxKnobs::default());
        for mix in [0.5, 1.0] {
            for feedback in [0.0, 0.5, 1.0] {
                let change = level(FxKnobs {
                    phaser_rate: 0.6,
                    phaser_feedback: feedback,
                    phaser_mix: mix,
                    ..FxKnobs::default()
                }) - dry;
                assert!(change.abs() < 2.0, "phaser {mix} {feedback}: {change}");
            }
            let change = level(FxKnobs {
                chorus_rate: 0.6,
                chorus_mix: mix,
                ..FxKnobs::default()
            }) - dry;
            assert!(change.abs() < 2.0, "chorus {mix}: {change}");
        }
    }
    #[test]
    fn everything_stays_bounded_at_full_settings() {
        for rate in [8_000.0, 44_100.0, 192_000.0, 384_000.0] {
            for rotation in [0.0, 0.5, 1.0] {
                let mut fx = Fx::default();
                fx.set(FxKnobs {
                    phaser_rate: rotation,
                    phaser_feedback: 1.0,
                    phaser_mix: 1.0,
                    chorus_rate: rotation,
                    chorus_mix: 1.0,
                    delay_time: 0.0,
                    delay_feedback: 1.0,
                    delay_tone: rotation,
                    delay_width: rotation,
                    delay_mix: 1.0,
                });
                fx.set_tempo(300.0);
                fx.prepare(rate);
                let mut peak = 0f64;
                for n in 0..(2.0 * rate) as usize {
                    let [l, r] = fx.tick(if n / 50 % 2 == 0 { 0.8 } else { -0.8 });
                    assert!(l.is_finite() && r.is_finite());
                    peak = peak.max(l.abs()).max(r.abs());
                }
                // The lines hold at most 2, and removing the rumble at most doubles that.
                assert!(peak < 4.0, "{rate} {rotation} {peak}");
                fx.reset();
                assert_eq!(fx.tick(0.0), [0.0; 2]);
            }
        }
    }
    #[test]
    fn turning_knobs_and_changing_tempo_does_not_click() {
        // A slow sine has small steps between samples; a click would be a large one.
        let sine = |n: usize| 0.5 * (n as f64 * core::f64::consts::TAU * 80.0 / RATE).sin();
        let settings = |high: bool| {
            let v = if high { 1.0 } else { 0.1 };
            FxKnobs {
                phaser_rate: 0.3,
                phaser_feedback: 0.5 * v,
                phaser_mix: v,
                chorus_rate: 0.4,
                chorus_mix: v,
                delay_time: v,
                delay_feedback: 0.5 * v,
                delay_tone: v,
                delay_width: v,
                delay_mix: 0.5 * v,
            }
        };
        let mut fx = fx(settings(false));
        let (mut last, mut largest) = ([0.0; 2], 0f64);
        for n in 0..240_000 {
            if n % 12_000 == 0 {
                fx.set(settings(n / 12_000 % 2 == 1));
                fx.set_tempo(if n / 24_000 % 2 == 0 { 120.0 } else { 97.0 });
            }
            let next = fx.tick(sine(n));
            for side in 0..2 {
                largest = largest.max((next[side] - last[side]).abs());
            }
            last = next;
        }
        assert!(largest < 0.03, "{largest}");
    }
}
