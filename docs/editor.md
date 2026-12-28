# DW-303 embedded CLAP editor

The default `native-editor` feature embeds a Cocoa WebKit view using
`ravet-webview` and `ravet-surface`. Other platforms retain the DSP adapter;
`--no-default-features` also builds without native editor dependencies.
Only Cocoa embedded views are advertised. Creation, attachment, resizing and
teardown follow RAVET's gain-clap owner/callback implementation.

The page is the STONAE 303 panel, drawn from scratch: it contains none of the
DW-303 artwork in `media/`. The assembled page, including RAVET controls and
styles, remains below the 1 MiB inline limit. No remote resources load.
Default size is 1227×589 logical points; width ranges from 818 to 2045 and height
is rounded from the 1636:785 aspect ratio (393–981 points). The design canvas
scales uniformly. CLAP resize hints advertise that ratio; size adjustment is
bounded and idempotent, including rounded endpoint sizes.

## Parameters and gestures

| ID | Control | Physical values |
|---|---|---|
| 1–6 | Tuning, Cut Off Freq, Resonance, Env Mod, Decay, Accent | 0–1 panel rotation |
| 7 | Volume | 0–1 panel rotation |
| 8 | Tempo | 40–300 BPM, default 120 |
| 9 | Waveform | 0 saw, 1 square |
| 10 | Sync | 0 Internal, 1 Host, 2 MIDI clock |
| 11 | Quality | 0 Economy, 1 Full |
| 12 | Run / Stop | 0 stopped, 1 running |
| 13–29 | LFO, drive and modification knobs, below | 0–1 rotation |
| 30 | Panel Theme | 0 Acid (light), 1 Night; not automatable |
| 31–40 | Phaser, chorus and delay knobs, below | 0–1 rotation |
| 41, 42 | Mutate Synth Amount, Mutate FX Amount | 0–1, shown in %, default 20 %; not automatable |
| 43 | Randomize Amount | 0–1, shown in %, default 100 %; not automatable |

Parameter metadata and defaults come from the engine schema. Circuit taper
remains in the circuit crates. Knobs use `RavetControls.Knob`, and the page
draws 300° of travel. Vertical drag, Shift fine
drag, double-click default and keyboard navigation are framework interactions.
A capture listener maps Alt to Shift for fine drag; wheel commits use the same
knob transport, with Shift/Alt ten times finer. All knobs have ARIA labels and
framework slider roles; switches/selects and sequencer buttons use native
accessible HTML controls. Assistive-technology behavior has not been audited.

`ParameterAttachment` validates each edit and owns continuous gestures. A
32-entry SPSC atomic queue carries complete edits or continuous begin/value/end
commands. One gesture owns the producer at a time, and one slot is reserved for
its end. Consumers perform at most 96 iterations, retain rejected output events
and request another params flush (or process if HostParams is unavailable).
Values apply to the engine/shared state only after the host accepts the CLAP
value event. Audio process/active flush drains editor edits before host input;
inactive flush invalidates queued edits when incoming host values change.
Audio reflection requests a main-thread VALUES rescan. Restore generations drop
stale edits while closing any already accepted begin. Per-parameter generation
words and one-shot compare/exchange stop stale audio reflection overwriting a
restore. No heap activity, locks or unbounded retry loops occur in this queue or
its audio consumer. UI JSON, HTML assembly and snapshots allocate on the main
thread. End delivery after destruction still depends on host scheduling.

The Rust `Dw303Main` API exposes `edit_parameter`, `begin_parameter_gesture`,
`update_parameter_gesture`, and `end_parameter_gesture` for future native control
surfaces. Host/editor values refresh through the WebView snapshot callback;
refresh does not submit edits. Individual parameter reads are atomic; a set of
values is not a simultaneous audio-block snapshot.

## Front-panel wire protocol

Parameter messages retain the existing exact three-field `edit`, `begin`,
`value`, `end` protocol, schema IDs and finite physical values. Panel messages
now reach the audio-thread sequencer editor:

```json
{"type":"panel","action":"button","key":"key-c","edge":"press"}
{"type":"panel","action":"button","key":"key-c","edge":"release"}
{"type":"panel","action":"mode","value":3}
{"type":"panel","action":"pattern-group","value":6}
{"type":"panel","action":"section","value":1}
{"type":"panel","action":"randomize","value":303}
{"type":"panel","action":"undo-randomize"}
{"type":"panel","action":"random-setting","key":"density","value":60}
{"type":"panel","action":"random-reset"}
{"type":"panel","action":"shorten"}
{"type":"panel","action":"lengthen"}
{"type":"panel","action":"shift-earlier"}
{"type":"panel","action":"shift-later"}
```

Button objects require exactly four fields; selector and `randomize` objects
exactly three; `random-setting` four; `undo-randomize`, `random-reset`,
`shorten`, `lengthen`, `shift-earlier` and `shift-later` two. The
`randomize` value is a seed, 0..65535. Its Randomize (R) and Undo (Shift+R)
buttons sit in the bottom bar and are disabled in the track modes; the knob beside them is parameter 43. Settings…
opens the generator settings, which snapshots report under `random`; a slider
posts once, when released, and at each whole step of the wheel. Wheel, Shift and Alt
act as on the knobs. Length − and + change the selected pattern by one
step per click, and Shift − (O) and + (P) rotate it; snapshots report the result as `selection.length`. See [sequencer.md](sequencer.md) for their ranges.
`{"type":"link","key":"source"}` opens one of the fixed addresses in
`crates/dw303-engine/src/links.rs` in the browser, for the INFO window.
Unknown keys/edges/actions, missing or extra fields, fractional/negative/out of
range values, and messages over 4096 bytes reject before queueing. MODE accepts
0..3, PATT.GROUP 0..6, section 0..1. MODE labels are Track Write, Track Play,
Pattern Play, Pattern Write; section 0/1 is A/B. PATT.GROUP emits a track detent
whose paired group also selects pattern memory. Native adapters may use
`Dw303Main::panel_action`; queue fullness is reported without waiting.

Pointer down/up, cancel/lost capture, keyboard Enter/Space down/up, blur and
assistive-technology click activation submit distinct physical edges. RUN/STOP
submits a panel edge, and RUN parameter 12 reflects the clock through CLAP's
existing parameter refresh. MODE and PATT.GROUP remain local rotary controls,
never CLAP parameter IDs 100/101. Snapshot selection drives their values and
mode/group/section/pattern/step status text. The numbers and
words around both rotary controls can also be clicked.

Snapshots include all 21 physical lamps with values 0=off, 1=on, 2=blink.
The page uses a shared 2.5 Hz blink phase. `selection` includes zero-based mode,
editMode, group, track, one-based pattern and step, and section `A`/`B`.
JSON construction and display work remain on the main thread.

See [panel-link.md](panel-link.md) for thread contracts, precise physical lamp
and button mappings, state v2/v1 behavior, test evidence, all VERIFY items and
remaining limitations. The JS wiring probe is
`node crates/dw303-clap/tests/panel.js`. `python3 editor/verify.py` still assembles
the exact RAVET page; native WebKit rendering currently fails under the sandbox
with launchservices/file sandbox-extension errors and a timeout. Run it outside
the sandbox to verify actual WebKit layout, controls and screenshot output.

Manual host checks remain: panel alignment at 50%, 75% and 125%, drag/Shift/Alt,
wheel, keyboard/defaults, automation gestures, restore while editing, and
close/reopen while playing or holding a panel key. Hardware/manual comparison
is still needed for PATT.GROUP detents and original LED multiplexing; the
existing engine TEMPO range remains VERIFY. No new circuit values are claimed.


## LFOs (DW-303 extension)

The TB-303 has no LFO. Four free-running triangles are added to the Cut Off Freq,
Resonance, Env Mod and Decay knobs' rotations, before their pot tapers. Each has a
Rate and an Amount: parameters 13/14, 15/16, 17/18 and 19/20. Rate is exponential:
0.05 Hz, 1 Hz at centre, 20 Hz. Full Amount moves the knob by half its rotation
each way, stopping at the ends of the travel. At the default Amount of zero the
output is identical to a build without the LFOs. They start together and are not
synchronised to tempo or RUN.

Snapshots carry the phases as `lfo`, an array of 0..1 or null while that Amount is
zero. The lamps advance them on animation frames between snapshots: brightness is
the triangle, scaled by the square root of Amount. They go dark when snapshots stop
changing, for example when audio stops.

## Saturator and distortion (DW-303 extensions)

The TB-303 has neither. Both sit between the VCA and VOLUME, so VOLUME changes only
loudness, and run at the circuit rate, before decimation. They are designed by
measurement and do not model a circuit (`crates/dw303-voice/src/drive.rs`).

- **Saturator**, Drive and Mix (parameters 21, 22): asymmetric tanh, which adds
  even harmonics. Most of the bass below 150 Hz bypasses the curve.
- **Distortion**, Drive and Tone (23, 24): a low cut, hard symmetric clipping and
  a low-pass from 700 Hz to 12 kHz.

Makeup gain follows Drive, so it changes the sound much more than the level. At
the default Drive of zero the output is identical to a build without the effects.

## Phaser, chorus and delay (DW-303 extensions)

They run in this order after VOLUME, at the host's sample rate
(`crates/dw303-engine/src/fx.rs`), and make the output stereo; a mono host gets the
average of both channels. The phaser, the chorus and the delay storage come from
`ravet-signal`. MIX at zero, the default, skips an effect: with all three off the
output is identical to a build without them.

| Effect | Knobs (parameters) | |
|---|---|---|
| Phaser | Rate, Feedback, Mix (31–33) | six stages, 0.05 to 5 Hz, channels a quarter cycle apart |
| Chorus | Rate, Mix (34, 35) | 12 ms, same rates; off above 192 kHz |
| Delay | Time, Feedback, Tone, Width, Mix (36–40) | below |

Time snaps to eleven note values from 1/32 to 1/2 (`params::DIVISIONS`, repeated in
the page) at the tempo of the SYNC source; a MIDI clock's tempo is measured from its
pulses. Echoes longer than four seconds are halved until they fit. Changing the time
crossfades. Width goes from echoes in place to ping-pong. Tone is a low-pass on every
repeat, 800 Hz to 16 kHz. Phaser and chorus Mix end at equal parts, where the effect
is strongest; delay Mix keeps the dry sound whole up to its centre. There is no
limiter: echoes add to the level.

## Mutate (DW-303 extension)

MUTATE SYNTH moves Cut Off, Resonance, Env Mod, Decay, Accent, the LFO and the CIRCUIT
knobs; MUTATE FX moves the saturator, distortion, phaser, chorus and delay knobs. Each
knob moves at random by up to the amount beside the button, as a part of its travel, and
turns back at its ends. SYNTH also switches the waveform with half that chance, and starts
an LFO that is off with a chance equal to the amount. Tuning, Volume and Tempo never move.
Drives, mixes, feedbacks and LFO depths stay below limits listed in the page. The keys
are M and N. Shift-click, Shift+M or Shift+N undoes, up to 50 times while the panel is open.

The page does this with ordinary parameter edits, so the engine is not involved, and
hosts see, record and save the new values.

## Modification knobs (DW-303 extensions)

Five values the TB-303 fixes, in the CIRCUIT section (parameters 25 to 29). The
centre, where a double-click returns, is the original circuit bit for bit.

| Knob | Scales | Range (centre) |
|---|---|---|
| Slide | slide resistance into C35 | 2 to 280 ms (23 ms) |
| Acc Decay | R138 on accented notes, where Decay has no effect | 7 to 680 ms (68 ms) |
| Amp Decay | R123, recharging C42 | 0.05 to 6.3 s (1.6 s) |
| Gate | part of a step an unslid pattern note sounds for | 5 to 95 % (50 %) |
| Acc Sweep | accent swing reaching the cutoff | 0 to 200 % (100 %) |

The times are the model's fitted component values. Gate affects patterns, not
MIDI keys. The interfaces are in `docs/circuit/contracts.md`.

## Repaint cost

The page has no SVG filters: they make every repaint expensive, so glows are
gradients. Elements that change often while playing (`#status`,
`#random-settings`, the LFO lamps) have their own layer (`will-change`), and
snapshots must not rewrite unchanged text or attributes: in WebKit even equal text
repaints.

## Artwork and themes

- **Static artwork** is one SVG, `#art`: decks, sections, logo and legends.
  Controls and lamps are HTML elements above it, in the same 1636×785 units.
- **Themes:** the colours are CSS variables on `#panel`; `data-theme="night"`
  replaces some of them. The NIGHT switch is parameter 30, so each session keeps its
  theme. Gradients must stay inside `#panel`, or they cannot see the variables.
- **Knobs** share two symbols, `knob-large` and `knob-small`. Painting a knob sets
  `--turn` (pointer angle) and `--from` and `--length` (the lit arc, in percent of
  travel). Tuning and the CIRCUIT knobs light from the centre.
- **Lettering** is Roboto Condensed, with Barlow Condensed for the logo (SIL Open
  Font License, `editor/fonts/OFL.txt`), embedded as two WOFF2 subsets: printable
  ASCII and common punctuation with a 600 to 700 weight axis, and only the letters of
  the logo. Other characters fall back to a system font.
- **Button and lamp IDs** are the names in the wire protocol.
