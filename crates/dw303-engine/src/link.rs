//! Bounded front-panel exchange. Producers serialize on the main thread; only
//! one audio consumer/publisher may use a link. Audio mutex access never waits.
pub use dw303_sequencer::edit::{Button, Editor, Led, Leds, Mode, PanelAction};
pub use dw303_sequencer::{Memory, RandomSetting, RandomSettings, Section};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};

/// Maximum queued physical edges.
pub const CAPACITY: usize = 256;
/// Submission could not be accepted; caller must retry the same edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;
/// Coherent display state; blinking is resolved by the UI clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Display {
    /// Logical lamps.
    pub leds: Leds,
    /// MODE detent, zero based.
    pub mode: u8,
    /// NORMAL/PITCH/TIME submode, zero based.
    pub edit_mode: u8,
    /// Selected group, zero based.
    pub group: u8,
    /// Section B when true.
    pub section_b: bool,
    /// Pattern number, zero based.
    pub pattern: u8,
    /// Track number, zero based.
    pub track: u8,
    /// Editor cursor, zero based.
    pub step: u8,
    /// Selected pattern's step count, 1..16.
    pub length: u8,
    /// Transport state.
    pub running: bool,
    /// Randomize settings.
    pub random: RandomSettings,
    /// Each LFO's cycle position in 1/65536ths, while it is audible.
    pub lfos: [Option<u16>; 4],
}
/// Shared panel, display and complete memory exchange.
pub struct PanelLink {
    ring: [AtomicU32; CAPACITY],
    head: AtomicU32,
    tail: AtomicU32,
    producer: AtomicBool,
    sequence: AtomicU32,
    leds: [AtomicU64; 2],
    status: AtomicU64,
    random: AtomicU64,
    /// Zero while an LFO is off, otherwise bit 16 and the phase.
    lfos: [AtomicU32; 4],
    memory: Mutex<Memory>,
    pending: Mutex<Option<(Memory, RandomSettings)>>,
    generation: AtomicU32,
}
impl Default for PanelLink {
    fn default() -> Self {
        Self::new()
    }
}
impl PanelLink {
    /// Construct with factory group I/A/1 content.
    pub fn new() -> Self {
        Self {
            ring: core::array::from_fn(|_| AtomicU32::new(0)),
            head: AtomicU32::new(0),
            tail: AtomicU32::new(0),
            producer: AtomicBool::new(false),
            sequence: AtomicU32::new(0),
            leds: encode_leds(Editor::new().leds(&crate::factory_memory())).map(AtomicU64::new),
            status: AtomicU64::new(
                2 | u64::from(crate::factory_memory().bank.patterns[0].length) << 49,
            ),
            random: AtomicU64::new(random_word(RandomSettings::default())),
            lfos: Default::default(),
            memory: Mutex::new(crate::factory_memory()),
            pending: Mutex::new(None),
            generation: AtomicU32::new(0),
        }
    }
    /// Submit one action without waiting. Concurrent producers receive `Full`.
    pub fn push(&self, action: PanelAction) -> Result<(), Full> {
        if self
            .producer
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return Err(Full);
        }
        let head = self.head.load(Ordering::Relaxed);
        let result = if head.wrapping_sub(self.tail.load(Ordering::Acquire)) >= CAPACITY as u32 {
            Err(Full)
        } else {
            self.ring[head as usize % CAPACITY].store(encode_action(action), Ordering::Relaxed);
            self.head.store(head.wrapping_add(1), Ordering::Release);
            Ok(())
        };
        self.producer.store(false, Ordering::Release);
        result
    }
    /// Audio consumer: remove at most one action.
    pub fn pop(&self) -> Option<PanelAction> {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail == self.head.load(Ordering::Acquire) {
            return None;
        }
        let word = self.ring[tail as usize % CAPACITY].load(Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        decode_action(word)
    }
    /// Audio publisher: one nonblocking attempt. Retry next block on false.
    pub fn publish_memory(&self, memory: &Memory) -> bool {
        if let Ok(mut slot) = self.memory.try_lock() {
            slot.clone_from(memory);
            true
        } else {
            false
        }
    }
    /// Main-thread save snapshot; includes a pending restore if not yet adopted.
    pub fn memory(&self) -> Memory {
        let pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((memory, _)) = pending.as_ref() {
            return memory.clone();
        }
        self.memory
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    /// Main-thread restore after complete codec validation.
    pub fn load_session(&self, memory: Memory, random: RandomSettings) {
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some((memory, random));
        self.generation.fetch_add(1, Ordering::Release);
    }
    /// Audio consumer: retry on contention, acknowledge only successful adoption.
    pub fn adopt_session(&self, seen: &mut u32) -> Option<(Memory, RandomSettings)> {
        if self.generation.load(Ordering::Acquire) == *seen {
            return None;
        }
        let mut slot = self.pending.try_lock().ok()?;
        let mut published = self.memory.try_lock().ok()?;
        if let Some((memory, random)) = slot.as_ref() {
            published.clone_from(memory);
            self.random.store(random_word(*random), Ordering::SeqCst);
        }
        *seen = self.generation.load(Ordering::Acquire);
        slot.take()
    }
    /// Audio publisher: publish LEDs and status as one sequence.
    pub fn publish_display(&self, editor: &Editor, memory: &Memory, running: bool) {
        let s = editor.selection();
        let lamps = editor.leds(memory);
        let step = if running {
            lamps.steps.iter().position(|l| *l == Led::On).unwrap_or(0) as u8
        } else {
            s.step
        };
        let length = memory.bank.patterns[s.pattern.index().unwrap_or(0)]
            .length
            .clamp(1, 16);
        let status = (match editor.edit_mode() {
            dw303_sequencer::edit::EditMode::Normal => 0u64,
            dw303_sequencer::edit::EditMode::Pitch => 1,
            dw303_sequencer::edit::EditMode::Time => 2,
        }) << 56
            | mode_index(editor.mode()) as u64
            | (s.pattern.group as u64) << 8
            | u64::from(s.pattern.section == Section::B) << 16
            | (s.pattern.pattern as u64) << 24
            | (s.track as u64) << 32
            | (step as u64) << 40
            | u64::from(running) << 48
            | u64::from(length) << 49;
        self.sequence.fetch_add(1, Ordering::SeqCst);
        for (slot, word) in self.leds.iter().zip(encode_leds(lamps)) {
            slot.store(word, Ordering::SeqCst);
        }
        self.status.store(status, Ordering::SeqCst);
        self.random
            .store(random_word(editor.random_settings()), Ordering::SeqCst);
        self.sequence.fetch_add(1, Ordering::SeqCst);
    }
    /// Audio publisher: LFO cycle positions 0..1, or `None` while one is off.
    /// Words of their own, since nothing else has to agree with them.
    pub fn publish_lfos(&self, phases: [Option<f64>; 4]) {
        for (slot, phase) in self.lfos.iter().zip(phases) {
            let word = phase.map_or(0, |p| 1 << 16 | u32::from((p * 65536.0) as u16));
            slot.store(word, Ordering::Relaxed);
        }
    }
    /// Main-thread Randomize settings, for the panel and for saving; includes a
    /// pending restore if not yet adopted. They outlive the engine.
    pub fn random_settings(&self) -> RandomSettings {
        let pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, random)) = pending.as_ref() {
            return *random;
        }
        RandomSettings::from_bytes(self.random.load(Ordering::SeqCst).to_le_bytes())
    }
    /// Main-thread reader: bounded attempts; retain last display if None.
    pub fn display(&self) -> Option<Display> {
        for _ in 0..3 {
            let before = self.sequence.load(Ordering::SeqCst);
            if before & 1 != 0 {
                continue;
            }
            let words = self.leds.each_ref().map(|s| s.load(Ordering::SeqCst));
            let s = self.status.load(Ordering::SeqCst);
            let random = self.random_settings();
            let lfos = self.lfos.each_ref().map(|slot| {
                let word = slot.load(Ordering::Relaxed);
                (word != 0).then_some(word as u16)
            });
            if before == self.sequence.load(Ordering::SeqCst) {
                return Some(Display {
                    leds: decode_leds(words),
                    mode: s as u8,
                    edit_mode: (s >> 56) as u8,
                    group: (s >> 8) as u8,
                    section_b: (s >> 16) & 1 != 0,
                    pattern: (s >> 24) as u8,
                    track: (s >> 32) as u8,
                    step: (s >> 40) as u8,
                    running: (s >> 48) & 1 != 0,
                    length: (s >> 49) as u8 & 31,
                    random,
                    lfos,
                });
            }
        }
        None
    }
}
fn random_word(settings: RandomSettings) -> u64 {
    u64::from_le_bytes(settings.to_bytes())
}
/// MODE legend detent order.
pub fn mode_index(mode: Mode) -> u8 {
    match mode {
        Mode::TrackWrite => 0,
        Mode::TrackPlay => 1,
        Mode::PatternPlay => 2,
        Mode::PatternWrite => 3,
    }
}
fn button_word(b: Button) -> u32 {
    match b {
        Button::Pitch(n) => n as u32,
        Button::Number(n) => 256 + n as u32,
        Button::Down => 512,
        Button::Up => 513,
        Button::Accent => 514,
        Button::Slide => 515,
        Button::Back => 516,
        Button::Tap => 517,
        Button::PitchMode => 518,
        Button::TimeMode => 519,
        Button::Function => 520,
        Button::Clear => 521,
        Button::RunStop => 522,
        Button::Delete => 523,
        Button::Insert => 524,
        Button::Step => 525,
        Button::Triplet => 526,
        Button::Time(dw303_sequencer::Time::Note) => 527,
        Button::Time(dw303_sequencer::Time::Tie) => 528,
        Button::Time(dw303_sequencer::Time::Rest) => 529,
    }
}
fn decode_button(n: u32) -> Option<Button> {
    Some(match n {
        0..=255 => Button::Pitch(n as u8),
        256..=511 => Button::Number((n - 256) as u8),
        512 => Button::Down,
        513 => Button::Up,
        514 => Button::Accent,
        515 => Button::Slide,
        516 => Button::Back,
        517 => Button::Tap,
        518 => Button::PitchMode,
        519 => Button::TimeMode,
        520 => Button::Function,
        521 => Button::Clear,
        522 => Button::RunStop,
        523 => Button::Delete,
        524 => Button::Insert,
        525 => Button::Step,
        526 => Button::Triplet,
        527 => Button::Time(dw303_sequencer::Time::Note),
        528 => Button::Time(dw303_sequencer::Time::Tie),
        529 => Button::Time(dw303_sequencer::Time::Rest),
        _ => return None,
    })
}
fn encode_action(a: PanelAction) -> u32 {
    match a {
        PanelAction::Press(b) => button_word(b),
        PanelAction::Release(b) => 1 << 16 | button_word(b),
        PanelAction::Mode(m) => 2 << 16 | mode_index(m) as u32,
        PanelAction::Group(n) => 3 << 16 | n as u32,
        PanelAction::Track(n) => 4 << 16 | n as u32,
        PanelAction::Section(s) => 5 << 16 | u32::from(s == Section::B),
        PanelAction::Randomize(seed) => 6 << 16 | u32::from(seed),
        PanelAction::UndoRandomize => 7 << 16,
        PanelAction::RandomSetting(setting, value) => {
            8 << 16 | (setting as u32) << 8 | u32::from(value)
        }
        PanelAction::ResetRandomSettings => 9 << 16,
        PanelAction::Lengthen => 10 << 16,
        PanelAction::Shorten => 11 << 16,
        PanelAction::ShiftEarlier => 12 << 16,
        PanelAction::ShiftLater => 13 << 16,
    }
}
fn decode_action(w: u32) -> Option<PanelAction> {
    let n = w & 65535;
    Some(match w >> 16 {
        0 => PanelAction::Press(decode_button(n)?),
        1 => PanelAction::Release(decode_button(n)?),
        2 => PanelAction::Mode(match n {
            0 => Mode::TrackWrite,
            1 => Mode::TrackPlay,
            2 => Mode::PatternPlay,
            3 => Mode::PatternWrite,
            _ => return None,
        }),
        3 => PanelAction::Group(n as u8),
        4 => PanelAction::Track(n as u8),
        5 => PanelAction::Section(if n == 0 { Section::A } else { Section::B }),
        6 => PanelAction::Randomize(n as u16),
        7 => PanelAction::UndoRandomize,
        8 => PanelAction::RandomSetting(*RandomSetting::ALL.get((n >> 8) as usize)?, n as u8),
        9 => PanelAction::ResetRandomSettings,
        10 => PanelAction::Lengthen,
        11 => PanelAction::Shorten,
        12 => PanelAction::ShiftEarlier,
        13 => PanelAction::ShiftLater,
        _ => return None,
    })
}
/// Pack all 50 logical lamps in two words.
pub fn encode_leds(l: Leds) -> [u64; 2] {
    let mut words = [0; 2];
    for (i, l) in l
        .pitch
        .into_iter()
        .chain(l.selectors)
        .chain(l.sections)
        .chain(l.modes)
        .chain([l.run, l.back])
        .chain(l.modifiers)
        .chain(l.step_mode)
        .chain(l.steps)
        .enumerate()
    {
        words[i / 32] |= (match l {
            Led::Off => 0,
            Led::On => 1,
            Led::Blink => 2,
        }) << (2 * (i % 32));
    }
    words
}
/// Unpack every logical lamp; reserved states decode dark.
pub fn decode_leds(w: [u64; 2]) -> Leds {
    let mut l = Leds::default();
    for (i, l) in l
        .pitch
        .iter_mut()
        .chain(&mut l.selectors)
        .chain(&mut l.sections)
        .chain(&mut l.modes)
        .chain([&mut l.run, &mut l.back])
        .chain(&mut l.modifiers)
        .chain(&mut l.step_mode)
        .chain(&mut l.steps)
        .enumerate()
    {
        *l = match (w[i / 32] >> (2 * (i % 32))) & 3 {
            1 => Led::On,
            2 => Led::Blink,
            _ => Led::Off,
        };
    }
    l
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ring_full_order_edges() {
        let l = PanelLink::new();
        for n in 0..CAPACITY {
            l.push(if n % 2 == 0 {
                PanelAction::Press(Button::Pitch((n % 13) as u8))
            } else {
                PanelAction::Release(Button::Pitch((n % 13) as u8))
            })
            .unwrap();
        }
        assert_eq!(l.push(PanelAction::Group(0)), Err(Full));
        for n in 0..CAPACITY {
            assert_eq!(
                l.pop(),
                Some(if n % 2 == 0 {
                    PanelAction::Press(Button::Pitch((n % 13) as u8))
                } else {
                    PanelAction::Release(Button::Pitch((n % 13) as u8))
                })
            );
        }
        assert_eq!(l.pop(), None);
    }
    #[test]
    fn randomize_actions_roundtrip() {
        for action in [
            PanelAction::Randomize(0),
            PanelAction::Randomize(u16::MAX),
            PanelAction::UndoRandomize,
            PanelAction::Lengthen,
            PanelAction::Shorten,
            PanelAction::ShiftEarlier,
            PanelAction::ShiftLater,
        ] {
            assert_eq!(decode_action(encode_action(action)), Some(action));
        }
        for setting in RandomSetting::ALL {
            let action = PanelAction::RandomSetting(setting, setting.maximum());
            assert_eq!(decode_action(encode_action(action)), Some(action));
        }
        let reset = PanelAction::ResetRandomSettings;
        assert_eq!(decode_action(encode_action(reset)), Some(reset));
        assert_eq!(decode_action(8 << 16 | 8 << 8), None);
    }
    #[test]
    fn concurrent_ring_preserves_actions() {
        let link = std::sync::Arc::new(PanelLink::new());
        let producer = link.clone();
        let thread = std::thread::spawn(move || {
            for n in 0..4096 {
                let a = if n % 2 == 0 {
                    PanelAction::Press(Button::Pitch((n % 13) as u8))
                } else {
                    PanelAction::Release(Button::Pitch((n % 13) as u8))
                };
                while producer.push(a).is_err() {
                    std::thread::yield_now();
                }
            }
        });
        for n in 0..4096 {
            let expected = if n % 2 == 0 {
                PanelAction::Press(Button::Pitch((n % 13) as u8))
            } else {
                PanelAction::Release(Button::Pitch((n % 13) as u8))
            };
            let actual = loop {
                if let Some(a) = link.pop() {
                    break a;
                }
                std::thread::yield_now();
            };
            assert_eq!(actual, expected);
        }
        thread.join().unwrap();
    }
    #[test]
    fn lamps_roundtrip() {
        let mut l = Leds::default();
        for (i, v) in l.pitch.iter_mut().enumerate() {
            *v = match i % 3 {
                0 => Led::Off,
                1 => Led::On,
                _ => Led::Blink,
            };
        }
        l.steps = [Led::Blink; 16];
        l.selectors = [Led::On; 8];
        l.sections = [Led::Blink; 2];
        l.modes = [Led::On; 3];
        l.run = Led::On;
        l.back = Led::Blink;
        l.modifiers = [Led::Blink; 4];
        l.step_mode = [Led::On; 2];
        assert_eq!(decode_leds(encode_leds(l)), l);
    }
    #[test]
    fn memory_contention_retries() {
        let l = PanelLink::new();
        let m = Memory::default();
        let guard = l.memory.lock().unwrap();
        assert!(!l.publish_memory(&m));
        drop(guard);
        assert!(l.publish_memory(&m));
        let mut random = RandomSettings::default();
        assert!(random.set(RandomSetting::Density, 35));
        l.load_session(m.clone(), random);
        let guard = l.pending.lock().unwrap();
        let mut seen = 0;
        assert!(l.adopt_session(&mut seen).is_none());
        assert_eq!(seen, 0);
        drop(guard);
        assert_eq!(l.adopt_session(&mut seen), Some((m, random)));
        assert!(l.adopt_session(&mut seen).is_none());
    }
}
