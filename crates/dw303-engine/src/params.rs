//! Stable DW-303 parameter IDs and schema. IDs are permanent: never renumber
//! or reuse them, because hosts and saved sessions refer to them.
use ravet_foundation::{
    ParameterDescriptor, ParameterError, ParameterId, ParameterRange, ParameterScale,
    ParameterSchema,
};

pub const TUNING: ParameterId = ParameterId(1);
pub const CUTOFF: ParameterId = ParameterId(2);
pub const RESONANCE: ParameterId = ParameterId(3);
pub const ENV_MOD: ParameterId = ParameterId(4);
pub const DECAY: ParameterId = ParameterId(5);
pub const ACCENT: ParameterId = ParameterId(6);
pub const VOLUME: ParameterId = ParameterId(7);
pub const TEMPO: ParameterId = ParameterId(8);
pub const WAVEFORM: ParameterId = ParameterId(9);
pub const SYNC_MODE: ParameterId = ParameterId(10);
pub const QUALITY: ParameterId = ParameterId(11);
pub const RUN: ParameterId = ParameterId(12);

/// DW-303 extension: Rate and Amount of the triangle LFOs on the Cut Off Freq,
/// Resonance, Env Mod and Decay knobs, in that order.
pub const LFOS: [(ParameterId, ParameterId); 4] = [
    (ParameterId(13), ParameterId(14)),
    (ParameterId(15), ParameterId(16)),
    (ParameterId(17), ParameterId(18)),
    (ParameterId(19), ParameterId(20)),
];

/// DW-303 extensions: saturator and distortion before VOLUME, off at zero drive.
pub const SATURATOR_DRIVE: ParameterId = ParameterId(21);
pub const SATURATOR_MIX: ParameterId = ParameterId(22);
pub const DISTORTION_DRIVE: ParameterId = ParameterId(23);
pub const DISTORTION_TONE: ParameterId = ParameterId(24);

/// DW-303 extensions: values the TB-303 fixes. The centre is the original.
pub const SLIDE_TIME: ParameterId = ParameterId(25);
pub const ACCENT_DECAY: ParameterId = ParameterId(26);
pub const AMP_DECAY: ParameterId = ParameterId(27);
pub const GATE_LENGTH: ParameterId = ParameterId(28);
pub const ACCENT_SWEEP: ParameterId = ParameterId(29);

/// The panel's colours, 0 = Acid (light), 1 = Night. It never reaches the sound;
/// it is a parameter so that every format stores it with the session.
pub const PANEL_THEME: ParameterId = ParameterId(30);

pub const COUNT: usize = 30;

/// Knobs are panel rotation fractions (0 = fully counter-clockwise); the
/// circuit crates apply the pot tapers themselves.
const KNOB: ParameterRange = range(0.0, 1.0, None);

const fn range(min: f32, max: f32, intervals: Option<u16>) -> ParameterRange {
    match ParameterRange::new(min, max, ParameterScale::Linear, intervals) {
        Ok(r) => r,
        Err(_) => panic!("invalid parameter range"),
    }
}

const fn knob(id: ParameterId, name: &'static str, default: f32) -> ParameterDescriptor<'static> {
    ParameterDescriptor {
        id,
        name,
        unit: "",
        range: KNOB,
        default,
        automatable: true,
    }
}

pub static DESCRIPTORS: [ParameterDescriptor<'static>; COUNT] = [
    knob(TUNING, "Tuning", 0.5),
    knob(CUTOFF, "Cut Off Freq", 0.5),
    knob(RESONANCE, "Resonance", 0.5),
    knob(ENV_MOD, "Env Mod", 0.5),
    knob(DECAY, "Decay", 0.5),
    knob(ACCENT, "Accent", 0.5),
    knob(VOLUME, "Volume", 0.7),
    ParameterDescriptor {
        id: TEMPO,
        name: "Tempo",
        unit: "BPM",
        // VERIFY: the original TEMPO knob range; host/MIDI sync ignore it.
        range: range(40.0, 300.0, None),
        default: 120.0,
        automatable: true,
    },
    ParameterDescriptor {
        id: WAVEFORM,
        name: "Waveform",
        unit: "",
        range: range(0.0, 1.0, Some(1)), // 0 = saw, 1 = square
        default: 0.0,
        automatable: true,
    },
    ParameterDescriptor {
        id: SYNC_MODE,
        name: "Sync",
        unit: "",
        range: range(0.0, 2.0, Some(2)), // 0 = internal, 1 = host, 2 = MIDI clock
        default: 1.0,
        automatable: false,
    },
    ParameterDescriptor {
        id: QUALITY,
        name: "Quality",
        unit: "",
        range: range(0.0, 1.0, Some(1)), // 0 = economy, 1 = full circuit
        default: 1.0,
        automatable: false,
    },
    ParameterDescriptor {
        id: RUN,
        name: "Run",
        unit: "",
        // Starts/stops the internal clock; host and MIDI sync follow their transport.
        range: range(0.0, 1.0, Some(1)),
        default: 0.0,
        automatable: true,
    },
    knob(LFOS[0].0, "Cut Off LFO Rate", 0.5),
    knob(LFOS[0].1, "Cut Off LFO Amount", 0.0),
    knob(LFOS[1].0, "Resonance LFO Rate", 0.5),
    knob(LFOS[1].1, "Resonance LFO Amount", 0.0),
    knob(LFOS[2].0, "Env Mod LFO Rate", 0.5),
    knob(LFOS[2].1, "Env Mod LFO Amount", 0.0),
    knob(LFOS[3].0, "Decay LFO Rate", 0.5),
    knob(LFOS[3].1, "Decay LFO Amount", 0.0),
    knob(SATURATOR_DRIVE, "Saturator Drive", 0.0),
    knob(SATURATOR_MIX, "Saturator Mix", 1.0),
    knob(DISTORTION_DRIVE, "Distortion Drive", 0.0),
    knob(DISTORTION_TONE, "Distortion Tone", 0.5),
    knob(SLIDE_TIME, "Slide Time", 0.5),
    knob(ACCENT_DECAY, "Accent Decay", 0.5),
    knob(AMP_DECAY, "Amp Decay", 0.5),
    knob(GATE_LENGTH, "Gate Length", 0.5),
    knob(ACCENT_SWEEP, "Accent Sweep", 0.5),
    ParameterDescriptor {
        id: PANEL_THEME,
        name: "Panel Theme",
        unit: "",
        range: range(0.0, 1.0, Some(1)),
        default: 0.0,
        automatable: false,
    },
];

/// Part of a step a note sounds for: 5 % to 95 %, and exactly half at centre.
pub fn gate_fraction(rotation: f64) -> f64 {
    0.5 + 0.9 * (rotation - 0.5)
}

/// Whether a parameter is an LFO Rate, which displays in Hz.
pub fn is_lfo_rate(id: ParameterId) -> bool {
    LFOS.iter().any(|(rate, _)| *rate == id)
}

/// Slowest LFO rate; the Rate knobs are exponential from here to 400 times faster.
const LFO_SLOWEST: f64 = 0.05;
const LFO_SPAN: f64 = 400.0;

/// LFO frequency for a Rate rotation: 0.05 Hz, 1 Hz at centre, 20 Hz.
pub fn lfo_hertz(rotation: f64) -> f64 {
    LFO_SLOWEST * LFO_SPAN.powf(rotation)
}
/// Rate rotation for a frequency, limited to the knob's travel.
pub fn lfo_rotation(hertz: f64) -> Option<f64> {
    (hertz.is_finite() && hertz > 0.0)
        .then(|| ((hertz / LFO_SLOWEST).ln() / LFO_SPAN.ln()).clamp(0.0, 1.0))
}

pub fn schema() -> Result<ParameterSchema<'static, COUNT>, ParameterError> {
    ParameterSchema::new(&DESCRIPTORS)
}

#[cfg(test)]
mod tests {
    #[test]
    fn schema_is_valid() {
        super::schema().expect("valid DW-303 schema");
    }
}
