//! Saturator and distortion between the VCA and VOLUME: extensions that the
//! TB-303 does not have, so nothing here models one of its components. They run
//! at the circuit rate, where the voice's decimator removes most of what would
//! alias. A drive of zero passes the signal through bit for bit.

/// VCA output of a typical note's peak; both effects work relative to it.
const REFERENCE_VOLTS: f64 = 0.5;
/// Level, relative to the reference, that keeps its size at zero and at full
/// drive. It falls with drive because clipping lifts the quiet parts of a note.
/// Chosen by ear-weighted level measurements, not derived from a circuit.
const SATURATOR_MATCH: [f64; 2] = [1.6, 0.45];
const DISTORTION_MATCH: [f64; 2] = [0.75, 0.32];
/// Gains into the curves at full drive.
const SATURATOR_GAIN: f64 = 12.0;
const DISTORTION_GAIN: f64 = 60.0;
/// Operating-point shift at full drive: the source of the even harmonics.
const SATURATOR_BIAS: f64 = 0.5;
/// The effect fades in over this first part of the drive travel.
const FADE: f64 = 0.05;
const DC_BLOCK_HZ: f64 = 8.0;
/// Part of the lows below this bypasses the curves, so that the bass does not
/// flatten the resonance. The saturator adds it back; the distortion drops it.
const LOW_HZ: f64 = 150.0;
const LOW_SHARE: f64 = 0.7;
const TONE_HZ: [f64; 2] = [700.0, 12_000.0];

/// One-pole low-pass; subtract its output for a high-pass.
#[derive(Clone, Copy, Debug, Default)]
struct OnePole {
    coefficient: f64,
    state: f64,
}

impl OnePole {
    fn set(&mut self, hertz: f64, rate: f64) {
        self.coefficient = 1.0 - (-core::f64::consts::TAU * hertz / rate).exp();
    }
    fn tick(&mut self, x: f64) -> f64 {
        self.state += (x - self.state) * self.coefficient;
        if self.state.abs() < 1.0e-30 {
            self.state = 0.0;
        }
        self.state
    }
}

/// Unity slope and limits of ±1, with a much harder knee than tanh.
fn clip(x: f64) -> f64 {
    let x = x.clamp(-1.0e6, 1.0e6);
    let square = x * x;
    x / (1.0 + square * square).sqrt().sqrt()
}

/// Level matched at a drive, between its values at zero and full.
fn matched([zero, full]: [f64; 2], drive: f64) -> f64 {
    zero * (full / zero).powf(drive)
}

fn rotation(knob: f64) -> f64 {
    if knob.is_finite() {
        knob.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Soft asymmetric saturation.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Saturator {
    /// Drive and mix the values below were computed for.
    knobs: (f64, f64),
    wet: f64,
    gain: f64,
    bias: f64,
    rest: f64,
    makeup: f64,
    low: OnePole,
    dc: OnePole,
}

impl Saturator {
    pub fn prepare(&mut self, rate: f64) {
        self.low.set(LOW_HZ, rate);
        self.dc.set(DC_BLOCK_HZ, rate);
    }
    pub fn reset(&mut self) {
        self.low.state = 0.0;
        self.dc.state = 0.0;
    }
    pub fn tick(&mut self, volts: f64, drive: f64, mix: f64) -> f64 {
        if self.knobs != (drive, mix) {
            self.knobs = (drive, mix);
            let (drive, mix) = (rotation(drive), rotation(mix));
            self.wet = mix * (drive / FADE).min(1.0);
            // Never zero, so that the makeup gain stays defined.
            self.gain = SATURATOR_GAIN * drive.max(FADE / 2.0).powi(2);
            self.bias = SATURATOR_BIAS * drive;
            self.rest = self.bias.tanh();
            let level = matched(SATURATOR_MATCH, drive);
            let driven = self.gain * level;
            let swing = (driven + self.bias).tanh() + (driven - self.bias).tanh();
            self.makeup = 2.0 * level / swing;
        }
        if self.wet == 0.0 || !volts.is_finite() {
            self.reset();
            return volts;
        }
        let x = volts / REFERENCE_VOLTS;
        let low = LOW_SHARE * self.low.tick(x);
        let x = x - low;
        let shaped = ((self.gain * x + self.bias).tanh() - self.rest) * self.makeup;
        let shaped = low + shaped - self.dc.tick(shaped);
        volts + self.wet * (shaped * REFERENCE_VOLTS - volts)
    }
}

/// Hard clipping between a low cut and a TONE low-pass.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Distortion {
    rate: f64,
    /// Drive and tone the values below were computed for.
    knobs: (f64, f64),
    wet: f64,
    gain: f64,
    makeup: f64,
    low: OnePole,
    tone: OnePole,
}

impl Distortion {
    pub fn prepare(&mut self, rate: f64) {
        self.rate = rate;
        self.low.set(LOW_HZ, rate);
        // Out of range, so that the next tick recomputes TONE for this rate.
        self.knobs = (-1.0, -1.0);
    }
    pub fn reset(&mut self) {
        self.low.state = 0.0;
        self.tone.state = 0.0;
    }
    pub fn tick(&mut self, volts: f64, drive: f64, tone: f64) -> f64 {
        if self.knobs != (drive, tone) {
            self.knobs = (drive, tone);
            let (drive, tone) = (rotation(drive), rotation(tone));
            self.wet = (drive / FADE).min(1.0);
            self.gain = DISTORTION_GAIN * drive.max(FADE / 2.0).powi(2);
            let level = matched(DISTORTION_MATCH, drive);
            self.makeup = level / clip(self.gain * level);
            let [dark, bright] = TONE_HZ;
            self.tone.set(dark * (bright / dark).powf(tone), self.rate);
        }
        if self.wet == 0.0 || !volts.is_finite() {
            self.reset();
            return volts;
        }
        let x = volts / REFERENCE_VOLTS;
        let x = x - LOW_SHARE * self.low.tick(x);
        let shaped = self.tone.tick(clip(self.gain * x) * self.makeup);
        volts + self.wet * (shaped * REFERENCE_VOLTS - volts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 192_000.0;
    type Effect = Box<dyn FnMut(f64, f64, f64) -> f64>;

    fn effects() -> [Effect; 2] {
        let (mut saturator, mut distortion) = (Saturator::default(), Distortion::default());
        saturator.prepare(RATE);
        distortion.prepare(RATE);
        [
            Box::new(move |x, drive, mix| saturator.tick(x, drive, mix)),
            Box::new(move |x, drive, tone| distortion.tick(x, drive, tone)),
        ]
    }
    fn sine(n: usize) -> f64 {
        0.5 * (core::f64::consts::TAU * 220.0 * n as f64 / RATE).sin()
    }

    #[test]
    fn zero_drive_is_an_exact_bypass_even_after_use() {
        for mut effect in effects() {
            for n in 0..40_000 {
                let drive = if (10_000..20_000).contains(&n) {
                    1.0
                } else {
                    0.0
                };
                let y = effect(sine(n), drive, 0.6);
                if drive == 0.0 {
                    assert_eq!(y.to_bits(), sine(n).to_bits());
                }
            }
        }
    }

    #[test]
    fn sweeping_drive_from_zero_and_back_never_steps() {
        for (i, mut effect) in effects().into_iter().enumerate() {
            // Undriven neighbours differ by at most 0.0036 V.
            let mut previous = 0.0;
            for n in 0..200_000 {
                let drive = 0.08 * (1.0 - (n as f64 / 100_000.0 - 1.0).abs());
                let y = effect(sine(n), drive, 0.5);
                assert!((y - previous).abs() < 0.01, "effect {i} at {n}");
                previous = y;
            }
        }
    }

    #[test]
    fn output_stays_bounded_finite_and_recovers_from_bad_values() {
        for (i, mut effect) in effects().into_iter().enumerate() {
            for knob in [0.0, 0.01, 0.5, 1.0, -3.0, 9.0, f64::NAN] {
                for other in [0.0, 1.0, f64::INFINITY] {
                    for n in 0..2_000 {
                        let x = if n % 400 < 200 { 24.0 } else { -24.0 };
                        let y = effect(x, knob, other);
                        assert!(y.is_finite() && y.abs() < 60.0, "effect {i}: {y}");
                    }
                    effect(f64::NAN, knob, other);
                    effect(f64::INFINITY, knob, other);
                    assert!(effect(0.1, knob, other).is_finite());
                }
            }
        }
    }

    /// Magnitude of one harmonic of the driven 220 Hz sine.
    fn harmonic(effect: &mut Effect, drive: f64, other: f64, number: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for n in 0..384_000 {
            let y = effect(sine(n), drive, other);
            if n >= 192_000 {
                let phase = core::f64::consts::TAU * 220.0 * number * n as f64 / RATE;
                re += y * phase.cos();
                im += y * phase.sin();
            }
        }
        re.hypot(im) / 96_000.0
    }

    #[test]
    fn each_effect_has_its_own_harmonics_and_second_knob() {
        let [mut saturator, mut distortion] = effects();
        let second = harmonic(&mut saturator, 0.7, 1.0, 2.0);
        assert!(second > 0.01, "even harmonics: {second}");
        let half = harmonic(&mut saturator, 0.7, 0.5, 2.0);
        assert!((half / second - 0.5).abs() < 0.01, "mix scales the effect");
        assert_eq!(saturator(0.3, 0.7, 0.0), 0.3, "zero mix is dry");
        assert!(
            harmonic(&mut distortion, 0.7, 0.5, 2.0) < 1.0e-6,
            "odd only"
        );
        let dark = harmonic(&mut distortion, 0.7, 0.0, 9.0);
        let bright = harmonic(&mut distortion, 0.7, 1.0, 9.0);
        assert!(bright > 2.0 * dark, "tone: {dark} {bright}");
    }
}
