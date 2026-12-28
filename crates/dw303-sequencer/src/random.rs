//! Seeded acid-line generator. A DW-303 extension: the original has no such function.
use crate::{Octave, Pattern, Step, Time};

/// Semitones above the key, root first. Saved sessions hold the index: only append.
const SCALES: [&[u8]; 21] = [
    &[0, 3, 5, 7, 10],                       // minor pentatonic
    &[0, 3, 5, 6, 7, 10],                    // blues
    &[0, 2, 3, 5, 7, 8, 10],                 // natural minor
    &[0, 2, 3, 5, 7, 8, 11],                 // harmonic minor
    &[0, 1, 3, 5, 7, 8, 10],                 // phrygian
    &[0, 1, 4, 5, 7, 8, 10],                 // phrygian dominant
    &[0, 2, 4, 5, 7, 9, 11],                 // major
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], // chromatic
    &[0, 2, 3, 5, 7, 9, 10],                 // dorian
    &[0, 2, 4, 6, 7, 9, 11],                 // lydian
    &[0, 2, 4, 5, 7, 9, 10],                 // mixolydian
    &[0, 1, 3, 5, 6, 8, 10],                 // locrian
    &[0, 2, 3, 5, 7, 9, 11],                 // melodic minor
    &[0, 2, 4, 7, 9],                        // major pentatonic
    &[0, 2, 3, 6, 7, 8, 11],                 // hungarian minor
    &[0, 1, 3, 5, 7, 8, 11],                 // neapolitan minor
    &[0, 1, 4, 5, 7, 8, 11],                 // double harmonic
    &[0, 2, 3, 7, 8],                        // hirajoshi
    &[0, 1, 5, 7, 10],                       // in-sen
    &[0, 2, 4, 6, 8, 10],                    // whole tone
    &[0, 1, 3, 4, 6, 7, 9, 10],              // diminished
];

/// One generator setting. All but `Scale` and `Key` are percentages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomSetting {
    /// Index into the scale list.
    Scale,
    /// Root note, C=0 through B=11.
    Key,
    /// Chance that a step sounds; the rest are rests.
    Density,
    /// Chance that a sounding step holds the previous note.
    Ties,
    /// Chance that a note is accented.
    Accents,
    /// Chance that a note slides into the next.
    Slides,
    /// Chance that a note leaves the middle octave, up or down equally.
    Octaves,
    /// Chance that a note is the root; others are drawn evenly from the scale.
    Root,
}
impl RandomSetting {
    /// Every setting, in [`RandomSettings`] order.
    pub const ALL: [Self; 8] = [
        Self::Scale,
        Self::Key,
        Self::Density,
        Self::Ties,
        Self::Accents,
        Self::Slides,
        Self::Octaves,
        Self::Root,
    ];
    /// Name used by the panel protocol.
    pub fn name(self) -> &'static str {
        match self {
            Self::Scale => "scale",
            Self::Key => "key",
            Self::Density => "density",
            Self::Ties => "ties",
            Self::Accents => "accents",
            Self::Slides => "slides",
            Self::Octaves => "octaves",
            Self::Root => "root",
        }
    }
    /// Inverse of [`Self::name`].
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
    /// Largest accepted value; the smallest is always zero.
    pub fn maximum(self) -> u8 {
        match self {
            Self::Scale => SCALES.len() as u8 - 1,
            Self::Key => 11,
            _ => 100,
        }
    }
}

/// Generator settings; always within range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RandomSettings([u8; 8]);
impl Default for RandomSettings {
    fn default() -> Self {
        Self([0, 0, 78, 15, 28, 22, 40, 45])
    }
}
impl RandomSettings {
    /// Current value of one setting.
    pub fn get(&self, setting: RandomSetting) -> u8 {
        self.0[setting as usize]
    }
    /// Change one setting; returns false and changes nothing when out of range.
    pub fn set(&mut self, setting: RandomSetting, value: u8) -> bool {
        let valid = value <= setting.maximum();
        if valid {
            self.0[setting as usize] = value;
        }
        valid
    }
    /// Values in [`RandomSetting::ALL`] order.
    pub fn to_bytes(self) -> [u8; 8] {
        self.0
    }
    /// Inverse of [`Self::to_bytes`]; out-of-range values become the default.
    pub fn from_bytes(bytes: [u8; 8]) -> Self {
        let mut settings = Self::default();
        for (setting, value) in RandomSetting::ALL.into_iter().zip(bytes) {
            settings.set(setting, value);
        }
        settings
    }
}

/// SplitMix32: small, allocation-free and well mixed even for adjacent seeds.
struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9);
        let mut z = self.0;
        z = (z ^ (z >> 16)).wrapping_mul(0x21F0_AAAD);
        z = (z ^ (z >> 15)).wrapping_mul(0x735A_2D97);
        z ^ (z >> 15)
    }
    /// Value in `0..n`.
    fn below(&mut self, n: u32) -> u32 {
        ((u64::from(self.next()) * u64::from(n)) >> 32) as u32
    }
    fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }
}

impl Pattern {
    /// Replace all sixteen pitch and time entries, keeping `length` and
    /// `triplet`. The same seed and settings always give the same entries. The
    /// first step is always a note and a tie never follows a rest.
    pub fn randomize(&mut self, seed: u16, settings: &RandomSettings) {
        let percent = |setting| u32::from(settings.get(setting));
        let scale = SCALES[usize::from(settings.get(RandomSetting::Scale))];
        let key = settings.get(RandomSetting::Key);
        let mut random = Random(u32::from(seed));
        for step in &mut self.steps {
            let degree = if random.chance(percent(RandomSetting::Root)) {
                0
            } else {
                1 + random.below(scale.len() as u32 - 1) as usize
            };
            *step = Step {
                pitch: (key + scale[degree]) % 12,
                octave: if !random.chance(percent(RandomSetting::Octaves)) {
                    Octave::Mid
                } else if random.chance(50) {
                    Octave::Down
                } else {
                    Octave::Up
                },
                accent: random.chance(percent(RandomSetting::Accents)),
                slide: random.chance(percent(RandomSetting::Slides)),
            };
        }
        let rest = 100 - percent(RandomSetting::Density);
        self.time[0] = Time::Note;
        for i in 1..self.time.len() {
            let after_rest = self.time[i - 1] == Time::Rest;
            // Repeated rests are rarer, so busy settings leave no long gaps.
            let rest = if after_rest { rest * rest / 100 } else { rest };
            self.time[i] = if random.chance(rest) {
                Time::Rest
            } else if !after_rest && random.chance(percent(RandomSetting::Ties)) {
                Time::Tie
            } else {
                Time::Note
            };
        }
    }
    /// Like [`Self::randomize`], for `percent` of the active steps, at least one
    /// unless it is zero. The other steps keep their rhythm and their own notes,
    /// though a note next to a new rest may stop being tied.
    pub fn randomize_part(&mut self, seed: u16, settings: &RandomSettings, percent: u8) {
        if percent >= 100 {
            return self.randomize(seed, settings);
        }
        let length = usize::from(self.length).clamp(1, self.time.len());
        let mut wanted = match percent {
            0 => return,
            _ => (length * usize::from(percent)).div_ceil(100),
        };
        let mut new = *self;
        new.randomize(seed, settings);
        let new_notes = new.step_notes();
        let mut notes = self.step_notes();
        // Separate from the sequence that made the new steps.
        let mut random = Random(!u32::from(seed));
        let mut before = false;
        for i in 0..length {
            let replaced = random.below((length - i) as u32) < wanted as u32;
            if replaced {
                wanted -= 1;
                self.time[i] = new.time[i];
                notes[i] = new_notes[i];
            }
            // New steps never leave a tie after a rest; one already there stays.
            if (replaced || before)
                && i > 0
                && self.time[i] == Time::Tie
                && self.time[i - 1] == Time::Rest
            {
                self.time[i] = Time::Note;
            }
            before = replaced;
        }
        // Only notes use up a pitch entry, so the entries are dealt out again.
        let sounding = self
            .time
            .iter()
            .zip(notes)
            .filter(|(t, _)| **t == Time::Note);
        for (step, (_, note)) in self.steps.iter_mut().zip(sounding) {
            *step = note;
        }
    }
    /// The pitch entry that belongs to each time entry: its own for a note,
    /// otherwise that of the note before it.
    fn step_notes(&self) -> [Step; 16] {
        let mut next = 0;
        self.time.map(|time| {
            if time == Time::Note {
                next += 1;
            }
            self.steps[usize::max(next, 1) - 1]
        })
    }
}
