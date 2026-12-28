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

/// DW-303 extensions: phaser, chorus and delay after VOLUME, each off at zero MIX.
pub const PHASER_RATE: ParameterId = ParameterId(31);
pub const PHASER_FEEDBACK: ParameterId = ParameterId(32);
pub const PHASER_MIX: ParameterId = ParameterId(33);
pub const CHORUS_RATE: ParameterId = ParameterId(34);
pub const CHORUS_MIX: ParameterId = ParameterId(35);
pub const DELAY_TIME: ParameterId = ParameterId(36);
pub const DELAY_FEEDBACK: ParameterId = ParameterId(37);
pub const DELAY_TONE: ParameterId = ParameterId(38);
pub const DELAY_WIDTH: ParameterId = ParameterId(39);
pub const DELAY_MIX: ParameterId = ParameterId(40);

/// How far the panel's MUTATE buttons move the synth and the effect knobs. They never
/// reach the sound; they are parameters so that every format stores them.
pub const MUTATE_SYNTH: ParameterId = ParameterId(41);
pub const MUTATE_FX: ParameterId = ParameterId(42);
/// Part of the pattern's steps that Randomize replaces.
pub const RANDOMIZE_AMOUNT: ParameterId = ParameterId(43);

pub const COUNT: usize = 43;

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

const fn amount(id: ParameterId, name: &'static str, default: f32) -> ParameterDescriptor<'static> {
    ParameterDescriptor {
        automatable: false,
        ..knob(id, name, default)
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
    knob(PHASER_RATE, "Phaser Rate", 0.5),
    knob(PHASER_FEEDBACK, "Phaser Feedback", 0.4),
    knob(PHASER_MIX, "Phaser Mix", 0.0),
    knob(CHORUS_RATE, "Chorus Rate", 0.5),
    knob(CHORUS_MIX, "Chorus Mix", 0.0),
    knob(DELAY_TIME, "Delay Time", 0.7),
    knob(DELAY_FEEDBACK, "Delay Feedback", 0.4),
    knob(DELAY_TONE, "Delay Tone", 0.5),
    knob(DELAY_WIDTH, "Delay Width", 0.5),
    knob(DELAY_MIX, "Delay Mix", 0.0),
    amount(MUTATE_SYNTH, "Mutate Synth Amount", 0.2),
    amount(MUTATE_FX, "Mutate FX Amount", 0.2),
    amount(RANDOMIZE_AMOUNT, "Randomize Amount", 1.0),
];

/// Part of a step a note sounds for: 5 % to 95 %, and exactly half at centre.
pub fn gate_fraction(rotation: f64) -> f64 {
    0.5 + 0.9 * (rotation - 0.5)
}

/// Slowest rate and span of the exponential Rate knobs.
const LFO_RATES: (f64, f64) = (0.05, 400.0);
const FX_RATES: (f64, f64) = (0.05, 100.0);

/// LFO frequency for a Rate rotation: 0.05 Hz, 1 Hz at centre, 20 Hz.
pub fn lfo_hertz(rotation: f64) -> f64 {
    LFO_RATES.0 * LFO_RATES.1.powf(rotation)
}
/// Phaser and chorus frequency for a Rate rotation: 0.05 Hz, 0.5 Hz at centre, 5 Hz.
pub fn fx_hertz(rotation: f64) -> f64 {
    FX_RATES.0 * FX_RATES.1.powf(rotation)
}
fn rates(id: ParameterId) -> Option<(f64, f64)> {
    if LFOS.iter().any(|(rate, _)| *rate == id) {
        Some(LFO_RATES)
    } else {
        (id == PHASER_RATE || id == CHORUS_RATE).then_some(FX_RATES)
    }
}
/// Frequency shown for a parameter that is a rate, which displays in Hz.
pub fn hertz(id: ParameterId, rotation: f64) -> Option<f64> {
    rates(id).map(|(slowest, span)| slowest * span.powf(rotation))
}
/// Inverse of [`hertz`], limited to the knob's travel.
pub fn hertz_rotation(id: ParameterId, hertz: f64) -> Option<f64> {
    let (slowest, span) = rates(id)?;
    (hertz.is_finite() && hertz > 0.0).then(|| ((hertz / slowest).ln() / span.ln()).clamp(0.0, 1.0))
}

/// Whether a parameter displays as a percentage.
pub fn is_percent(id: ParameterId) -> bool {
    [MUTATE_SYNTH, MUTATE_FX, RANDOMIZE_AMOUNT].contains(&id)
}

/// Echo times in quarter notes. DELAY TIME snaps to these, evenly spaced; T is a
/// triplet and D dotted. The panel shows the same list.
const DIVISIONS: [(&str, f64); 11] = [
    ("1/32", 0.125),
    ("1/16T", 1.0 / 6.0),
    ("1/16", 0.25),
    ("1/8T", 1.0 / 3.0),
    ("1/16D", 0.375),
    ("1/8", 0.5),
    ("1/4T", 2.0 / 3.0),
    ("1/8D", 0.75),
    ("1/4", 1.0),
    ("1/4D", 1.5),
    ("1/2", 2.0),
];
fn division(rotation: f64) -> (&'static str, f64) {
    let last = DIVISIONS.len() - 1;
    DIVISIONS[((rotation * last as f64).round() as usize).min(last)]
}
/// Echo time in quarter notes for a DELAY TIME rotation.
pub fn delay_beats(rotation: f64) -> f64 {
    division(rotation).1
}
/// Note value shown for a DELAY TIME rotation.
pub fn delay_name(rotation: f64) -> &'static str {
    division(rotation).0
}
/// Inverse of [`delay_name`].
pub fn delay_rotation(name: &str) -> Option<f64> {
    let index = DIVISIONS.iter().position(|(n, _)| *n == name)?;
    Some(index as f64 / (DIVISIONS.len() - 1) as f64)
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
    #[test]
    fn displayed_values_convert_back() {
        use super::*;
        for (name, _) in DIVISIONS {
            assert_eq!(delay_name(delay_rotation(name).unwrap()), name);
        }
        assert!(delay_rotation("1/7").is_none());
        for id in [LFOS[3].0, PHASER_RATE, CHORUS_RATE] {
            let shown = hertz(id, 0.3).unwrap();
            assert!((hertz_rotation(id, shown).unwrap() - 0.3).abs() < 1e-12);
        }
        assert!(hertz(CUTOFF, 0.5).is_none());
    }
}
