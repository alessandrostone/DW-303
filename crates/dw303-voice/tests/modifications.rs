//! The modification knobs: exact at centre, and at the ends each changes the one
//! quantity it names by its documented factor.
use dw303_env::{AccentSweep, Components, Meg, Veg};
use dw303_osc::PitchCv;
use dw303_voice::{
    Knobs, Voice, VoiceInput, accent_decay_scale, accent_sweep_depth, amp_decay_scale, slide_scale,
};

const RATE: f64 = 192_000.0;

#[test]
fn centre_is_exactly_the_original_and_travel_is_monotonic() {
    for law in [
        slide_scale,
        accent_decay_scale,
        amp_decay_scale,
        accent_sweep_depth,
    ] {
        assert_eq!(law(0.5), 1.0);
        assert_eq!(law(f64::NAN), 1.0);
        assert!((1..=100).all(|i| law(f64::from(i) / 100.0) > law(f64::from(i - 1) / 100.0)));
    }
}

/// Seconds until `value` has covered all but 1/e of the way from its start to `end`.
fn time_constant(end: f64, mut value: impl FnMut() -> f64) -> f64 {
    let start = value();
    let limit = (end - start).abs() / std::f64::consts::E;
    let mut samples = 0u32;
    while (end - value()).abs() > limit {
        samples += 1;
        assert!(f64::from(samples) < 20.0 * RATE);
    }
    f64::from(samples) / RATE
}

#[test]
fn slide_and_decay_times_scale() {
    let slide = |scale: f64| {
        let mut pitch = PitchCv::new(dw303_osc::Components::NOMINAL);
        pitch.set_slide_scale(scale);
        pitch.prepare(RATE).unwrap();
        pitch.tick(0, false);
        time_constant(PitchCv::cv_for_note(12), || pitch.tick(12, true))
    };
    let accent = |scale: f64, accent: bool| {
        let mut meg = Meg::new(Components::NOMINAL);
        meg.prepare(RATE).unwrap();
        meg.set_accent_decay_scale(scale);
        let floor = meg.capacitor_voltage();
        for _ in 0..500 {
            meg.tick(11.8, accent, 0.5);
        }
        time_constant(floor, || {
            meg.tick(0.0, accent, 0.5);
            meg.capacitor_voltage()
        })
    };
    let amp = |scale: f64| {
        let mut veg = Veg::new(Components::NOMINAL);
        veg.prepare(RATE).unwrap();
        veg.set_decay_scale(scale);
        for _ in 0..500 {
            veg.tick(11.8);
        }
        // Past the one-shot's tail; the gate is off, so R123 alone recharges C42.
        veg.set_gate(false);
        for _ in 0..(0.05 * RATE) as usize {
            veg.tick(0.0);
        }
        time_constant(Components::NOMINAL.supply, || {
            veg.tick(0.0);
            veg.capacitor_voltage()
        })
    };
    let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 0.03, "{a} {b}");
    near(slide(1.0), 0.0232);
    near(accent(1.0, true), 0.0678);
    near(amp(1.0), 1.575);
    for knob in [0.0, 0.25, 0.75, 1.0] {
        near(slide(slide_scale(knob)), 0.0232 * slide_scale(knob));
        let scale = accent_decay_scale(knob);
        near(accent(scale, true), 0.0678 * scale);
        assert_eq!(accent(scale, false), accent(1.0, false), "DECAY only");
        near(amp(amp_decay_scale(knob)), 1.575 * amp_decay_scale(knob));
    }
}

#[test]
fn sweep_depth_scales_the_accent_and_never_the_rest_point() {
    let run = |depth: f64| {
        let mut sweep = AccentSweep::new(Components::NOMINAL);
        sweep.prepare(RATE).unwrap();
        sweep.set_depth(depth);
        let rest = sweep.tick(0.0, 0.7);
        for _ in 0..2_000 {
            sweep.tick(8.0, 0.7);
        }
        (rest, sweep.tick(8.0, 0.7) - rest)
    };
    let (rest, swing) = run(1.0);
    assert!(swing > 0.1);
    for depth in [0.0, 0.5, 2.0] {
        let (r, s) = run(depth);
        assert!((r - rest).abs() < 1e-12 && (s - swing * depth).abs() < 1e-9);
    }
}

#[test]
fn every_corner_is_stable() {
    for corner in 0..16u32 {
        let at = |bit: u32| f64::from(corner >> bit & 1);
        let mut voice = Voice::new();
        voice.set_knobs(Knobs {
            slide_time: at(0),
            accent_decay: at(1),
            amp_decay: at(2),
            accent_sweep: at(3),
            cutoff: 1.0,
            resonance: 1.0,
            env_mod: 1.0,
            accent: 1.0,
            volume: 1.0,
            ..Knobs::default()
        });
        voice.prepare(48_000.0).unwrap();
        for n in 0..24_000 {
            let y = voice.tick(VoiceInput {
                note: if n / 6_000 % 2 == 0 { 0 } else { 36 },
                gate: true,
                trigger: n % 6_000 == 0 && n % 12_000 == 0,
                accent: true,
                slide: n / 6_000 % 2 == 1,
            });
            assert!(y.is_finite() && y.abs() < 1.0, "corner {corner}: {y}");
        }
        assert_eq!(voice.vcf_diagnostics().non_convergence, 0);
    }
}
