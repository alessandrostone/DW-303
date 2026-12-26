//! Free-running triangle LFO on the cutoff knob. A DW-303 extension: the TB-303
//! has no LFO, so nothing here is a circuit value.

/// Time constant that removes zipper noise from AMOUNT steps.
const SMOOTHING_SECONDS: f64 = 0.005;

#[derive(Clone, Debug, Default)]
pub struct Lfo {
    period: f64,
    smoothing: f64,
    /// Cycle position, 0..1. The triangle starts at zero, rising.
    phase: f64,
    step: f64,
    depth: f64,
    target: f64,
}

impl Lfo {
    pub fn prepare(&mut self, sample_rate: f64) {
        self.period = 1.0 / sample_rate;
        self.smoothing = 1.0 - (-self.period / SMOOTHING_SECONDS).exp();
    }
    pub fn set(&mut self, hertz: f64, amount: f64) {
        self.step = hertz * self.period;
        self.target = amount;
    }
    /// Restart the cycle with AMOUNT already settled.
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.depth = self.target;
    }
    /// Cycle position while the LFO is audible.
    pub fn phase(&self) -> Option<f64> {
        (self.depth != 0.0).then_some(self.phase)
    }
    /// Offset to add to the cutoff knob's rotation for this sample; exactly zero
    /// when AMOUNT is zero. Full AMOUNT sweeps half the rotation each way.
    pub fn tick(&mut self) -> f64 {
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let delta = self.target - self.depth;
        if delta.abs() < 1.0e-6 {
            self.depth = self.target;
        } else {
            self.depth += delta * self.smoothing;
        }
        if self.depth == 0.0 {
            return 0.0;
        }
        let shifted = (self.phase + 0.25) % 1.0;
        self.depth * (0.5 - 2.0 * (shifted - 0.5).abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn triangle_has_the_set_rate_and_depth_and_is_silent_at_zero() {
        let mut lfo = Lfo::default();
        lfo.prepare(48000.0);
        lfo.set(2.0, 0.6);
        lfo.reset();
        let wave: Vec<f64> = (0..48000).map(|_| lfo.tick()).collect();
        let (low, high) = wave
            .iter()
            .fold((0f64, 0f64), |(l, h), x| (l.min(*x), h.max(*x)));
        assert!((high - 0.3).abs() < 1e-4 && (low + 0.3).abs() < 1e-4);
        assert!(
            wave[..5999].windows(2).all(|w| w[1] > w[0]),
            "starts rising"
        );
        let rising = wave
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        assert!((1..=2).contains(&rising), "two cycles a second: {rising}");
        assert!(wave.iter().sum::<f64>().abs() / 48000.0 < 1e-4, "centred");
        // Turning AMOUNT down fades out and then is exactly zero.
        lfo.set(2.0, 0.0);
        let fade: Vec<f64> = (0..9600).map(|_| lfo.tick()).collect();
        assert!(fade.windows(2).all(|w| (w[1] - w[0]).abs() < 0.002));
        assert_eq!(fade[9599], 0.0);
        assert_eq!(lfo.phase(), None);
    }
}
