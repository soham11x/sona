# Sona: Headless Audio DSL & Engine Specification for AI Agents

For the current native/WASM agent interfaces, transactional batch output and FL Studio handoff, see [improved_spec.md](improved_spec.md). This document also contains the longer-term engine design.

**Version:** 0.1.0-draft  
**Architecture Paradigm:** Pure-Rust, zero-GUI, offline-first DAW engine with declarative pipe DSL (`Sona-Pipe`), semantic selectors, transactional state (`tx`), GBNF constrained decoding, and a four-tool MCP server.  
**Target Footprint:** < 4 MB native static binary (core DSP + synth + sampler), < 1.5 MB WebAssembly build, zero audio-driver or display dependencies.

---

## Implementation plan and acceptance criteria

1. **Score to sound:** parse project, channel, pattern, mixer and playlist declarations; resolve names before playback; render a seeded drum and polyphonic oscillator arrangement to stereo PCM WAV. Verify event placement, odd meter and repeatability.
2. **Agent workflow:** use the same evaluator for CLI and stdio MCP. Validate edits before committing them. Verify range inspection, failed-edit isolation and named rollback with actual requests.
3. **Production engine:** expand generator, sampler, automation, effects and routing coverage until both examples below run unmodified. Validate DSP against reference signals and loudness fixtures.
4. **Delivery:** complete interchange, visualizations, constrained grammar and WASM packaging; benchmark release artifacts on named hosts before claiming the footprint and speed targets.

**Timing contract:** BPM counts quarter notes. A `bar.beat` position is one-based and its beat uses the meter denominator. Fractions in notes and step grids are fractions of a whole note. Playlist bar ranges are inclusive; patterns repeat from the section start and truncate at the section boundary. DSP works in normalized floating point; PCM quantization happens only at export. Same-build determinism is testable now; cross-platform bit identity requires golden renders across targets.

The feature lists below are the target design. `sona spec` describes the executable language subset.

### Run the native implementation

For the workplace WAV + MP3 workflow and MCP client setup, see [SKILL.md](SKILL.md). The native `produce` command and MCP tool use FFmpeg for MP3 encoding.

```sh
cargo build --release
cargo run --release -- eval --strict --out mix.wav examples/groove.sona
cargo run --release -- inspect --range section:groove examples/groove.sona
cargo run --release -- render --png spectrogram.png examples/groove.sona
cargo run --release -- export --stems --midi --svg-arrangement --out-dir exports examples/groove.sona
cargo test
```

For MCP clients, set `command` to the absolute path of the built `target/release/sona-mcp` (`sona-mcp.exe` on Windows), without arguments. Each process owns one in-memory session. `eval(mode: "patch")` replaces entire named declarations and preserves omitted ones; a failed validation or render leaves both state and history intact. `inspect` can return spectrogram and piano-roll PNG content alongside text.

The native executable supports static meter and tempo, oscillator and drum voices, mono/stereo WAV one-shots, step rolls/probability, chords, named sections, channel-to-bus routing and four mixer effects. WAV assets resolve relative to the process working directory and are retained in the project snapshot. Stems are post-channel, before bus and master effects. The meter reports integrated/short-term LUFS, true and sample peak, RMS, crest factor and stereo correlation. Undefined readings (such as silent RMS in dB) are JSON `null`.

The dependency-free JavaScript wrapper in `wasm/` runs the synthesis engine in browsers or Node. Install the Rust target with `rustup target add wasm32-unknown-unknown`, then run `npm --prefix wasm run build`. Use `import { createSona } from "./wasm/index.js"; const engine = await createSona(); const { metrics, pcm } = engine.render(source);`. `pcm` is an interleaved stereo `Float32Array`; `metrics.sample_rate` gives its rate in Hz. Filesystem-backed sampling and the MCP process require the native build. The package is local; the `npx` configuration in §8 is a distribution target.

Advanced synthesis, time warping, automation, SFZ/SF2, complex routing, the full effects suite, and compressed audio/DAWproject export are subsequent milestones. The two design examples in §4.3 depend on those milestones; `examples/groove.sona` runs today. Render buffers currently scale with duration; the footprint and performance table gives targets rather than measured guarantees.

## 1. Design Philosophy & Agent-First Principles

Traditional DAWs (FL Studio, Ableton Live, Logic Pro) are built around real-time audio callbacks, complex GUIs, proprietary binary project files, and stateful mouse workflows. When AI agents attempt to drive them headlessly, they fail on heavy startup overhead, modal dialogs, brittle integer track/pattern indices, and massive token costs.

Sona applies the **Forma** architectural pattern to music production:

1. **Offline-First Determinism:** No ASIO/CoreAudio/JACK drivers, no GUI thread, and no real-time buffer underruns. Every render runs purely on the CPU in 64-bit floating-point internal summing with deterministic seeded PRNGs—yielding bit-identical audio across macOS, Linux, Windows, and WASM sandboxes.
2. **Declarative Pipe Syntax (`Sona-Pipe`):** Signal chains, pattern transforms, and mixing graphs are written as concise left-to-right pipelines (`synth | eq | comp | reverb`) rather than verbose imperative scripts or raw MIDI byte streams.
3. **Semantic Selectors Over Raw Indices:** Agents address musical entities by meaning (`drums.kick`, `section:chorus`, `pattern:hook_melody`, `bus:vocals`, `bar(9..16)`) instead of fragile integer mixer slots or channel IDs that break when tracks are inserted or reordered.
4. **Strict Validation & Transactional Rollback (`tx`):** Copy-on-write project snapshots let agents audition arrangement or mixing changes and roll back cleanly. Strict mode automatically rejects NaN/Inf samples, routing feedback cycles, phase-inverted mono collapses, or > 0.0 dBFS clipping on the master bus.
5. **Compact Multi-Modal Feedback (`inspect`):** Instead of forcing an LLM to decode raw PCM waveforms, every evaluation returns a ~120-token structured audio diff (integrated LUFS, true peak, crest factor, stereo correlation, 6-band spectral energy, and clipping/silence diagnostics) plus optional fast CPU-rendered spectrogram and piano-roll PNGs.
6. **Genre-Agnostic Completeness:** Capable of producing electronic, hip-hop/trap, pop, rock, metal, jazz, orchestral, ambient, and microtonal/world music through a unified engine combining synthesis, multi-sampling (SFZ/SF2), audio-clip warping, full polyphonic piano-roll expression, and arbitrary time signatures/tunings.

---

## 2. FL Studio Core Feature Mapping

Sona preserves the speed and modularity of FL Studio's workflow while stripping out desktop GUI coupling.

| FL Studio Concept | Sona Equivalent | Agent Advantage |
| :--- | :--- | :--- |
| **Channel Rack** | `channel <name> = <generator>` | Named instruments, samplers, and slicers routed cleanly to mixer inserts. |
| **Step Sequencer** | `step(...)` grid notation | Ultra-compact drum/percussion programming with per-step velocity, rolls, and probability. |
| **Piano Roll** | `notes { ... }` + slide/expression modifiers | Polyphonic chords, FL-style per-note **slide** glides, strum, arpeggio, flam, and MPE. |
| **Patterns** | `pattern <name> (len: 4bar)` | Reusable musical blocks combining step and piano-roll lanes across any channels. |
| **Playlist** | `playlist { section ... }` | Non-linear arrangement of pattern clips, audio clips, and automation clips on named lanes. |
| **Mixer & Routing** | `mixer.<name>` + `send` / `sidechain` | Named inserts, submix buses, pre/post-fader sends, and explicit sidechain keys. |
| **Patcher** | `split { ... } \| merge(...)` | Parallel wet/dry chains, multiband splitting, and mid/side processing in one expression. |
| **Automation Clips** | `auto <target> { ... }` | Tension-curved envelopes, LFOs, and envelope followers targeting any parameter path. |
| **Gross Beat / Slicex** | `time_gate(...)` & `slicer(...)` | Beat-synced volume/time gating and transient-sliced sample chopping. |
| **Master Limiter / Clipper** | `limiter(...)` & `soft_clip(...)` | Built-in mastering chain with true-peak ceiling enforcement. |

---

## 3. Core Engine Subsystems

### 3.1 Project, Transport & Tuning
- **Sample Rate & Bit Depth:** Configurable `44100`, `48000`, `88200`, or `96000` Hz; 64-bit internal DSP summing.
- **Tempo & Time Signatures:** Static or automated BPM (`30..300+`), arbitrary time signatures (`4/4`, `3/4`, `6/8`, `7/8`, `5/4`, `11/16`), mid-song meter changes, and per-pattern polymeters.
- **Groove & Swing:** Global FL-style swing percentage (`0%..100%`) plus per-channel swing override and groove-template quantization.
- **Pitch & Microtuning:** Standard 12-TET (`A4 = 440Hz` configurable), Just Intonation, Scala `.scl`/`.kbm` tuning files, and inline cent-offset scales (enabling Carnatic/Hindustani ragas, Arabic maqamat, gamelan, and xenharmonic music).

### 3.2 Generators (Channel Rack)
All generators expose typed, automatable parameters and polyphonic voice management (with `cut_group` / choke groups and monophonic legato/portamento modes):

1. **Virtual Analog / Subtractive (`va_synth`):** Up to 4 oscillators (sine, tri, saw, pulse/PWM, noise, supersaw unison up to 16 voices with detune/spread), dual multimode filters (LP/HP/BP/Notch, 12/24 dB/oct, drive), 3 ADSR envelopes, 3 tempo-synced LFOs, and modulation matrix.
2. **FM / PM Synthesizer (`fm_synth`):** 6-operator Sytrus-style matrix with arbitrary feedback, ratio/fixed frequencies, per-operator envelopes, and waveshaping.
3. **Wavetable Synthesizer (`wavetable`):** Built-in basic/harmonic tables plus external single-cycle WAV import, morph position, warp modes (bend, sync, FM), and unison.
4. **Physical Modeling (`phys_model`):** Karplus-Strong plucked strings, modal resonator (marimba, bells, acoustic percussion), and waveguide winds/bowed strings for expressive acoustic textures without large sample packs.
5. **Drum Synthesizer (`drum_synth`):** Dedicated parametric 808/909/acoustic kick, snare, clap, hat, tom, and cymbal synthesis with pitch-drop envelopes and noise shaping (enables zero-sample beat creation out of the box).
6. **Sampler & Multi-Sampler (`sampler`, `sfz`):**
   - One-shot `sampler` with trim, loop points, reverse, pitch/formant shift, amplitude/filter envelopes, and `cut_self` (crucial for 808s).
   - Full **SFZ** and **SoundFont (`.sf2`)** loader supporting velocity layers, round-robins, keyswitches, and release triggers—allowing photorealistic orchestral, piano, guitar, bass, and acoustic drum kits when sample libraries are mounted.
7. **Transient Slicer (`slicer`):** Slicex-style automatic transient detection or beat-grid slicing (`slice_by: transient | 1/8 | 1/16`), exposing individual slices as playable notes (`C3`, `C#3`, ...) with per-slice pitch, reverse, and decay.
8. **Granular & Audio Clips (`granular`, `audio_clip`):** Direct WAV/FLAC/MP3 stem playback with pitch-preserving timestretching (WSOLA / phase vocoder), warp markers, formant shift, and granular cloud synthesis.

### 3.3 Built-In DSP & Effects Suite
Every effect is pure-Rust, zero-latency (or latency-compensated automatically across parallel buses), and pipeable:

- **EQ & Filtering:** `eq` (up to 8-band parametric with bell, low/high shelf, low/high cut, notch, dynamic bands, and M/S mode), `filter` (resonant SVF/ladder).
- **Dynamics:** `comp` (with optional `sidechain: mixer.<bus>` input, lookahead, RMS/peak), `multiband_comp` (3-band Maximus-style), `limiter` (brickwall true-peak), `gate`, `transient` (attack/sustain shaper).
- **Saturation & Distortion:** `soft_clip`, `saturate` (tape, tube, diode), `waveshaper` (custom curve), `bitcrush`, `overdrive`.
- **Time & Space:** `reverb` (algorithmic hall/plate/room + convolution `ir` loader), `delay` (stereo, ping-pong, tape with feedback filter and ducking), `time_gate` (Gross Beat-style tempo-synced volume/time gating envelopes).
- **Modulation & Stereo:** `chorus`, `flanger`, `phaser`, `tremolo`, `autopan`, `stereo` (width, Haas delay, mid/side balance, mono-below-Hz).
- **Pitch & Utility:** `pitch_correct` (scale-locked autotune/formant shift), `gain`, `pan`, `invert_phase`, `dc_block`.

### 3.4 Mixer & Patcher-Style Routing
- **Implicit Default Routing:** Every `channel` routes to a matching `mixer.<channel>` insert unless redirected, and every insert routes to `mixer.master` unless sent to a `bus`.
- **Sends & Sidechains:** `send(bus:reverb_hall, -6dB, post)` for parallel return tracks; `sidechain(drums.kick)` on any dynamics or envelope-follower module.
- **Parallel Splitting (`split` / `merge`):** Inline Patcher-style routing for parallel compression, wet/dry FX racks, or multiband FX without creating extra mixer tracks.
- **Automatic Delay Compensation (PDC):** The graph solver calculates exact sample latency per branch and aligns all parallel paths and sends automatically.

---

## 4. Sona-Pipe DSL Specification (`.sona`)

### 4.1 Lexical Rules & Units
- **Comments:** `// single-line` and `/* multi-line */`
- **Identifiers:** `[a-zA-Z_][a-zA-Z0-9_]*`
- **Units:**
  - Time: `bar`, `beat`, `1/1`..`1/64`, `1/8t` (triplets), `1/16d` (dotted), `ms`, `s`
  - Level & Dynamics: `dB`, `dBFS`, `LUFS`, `%`
  - Frequency & Pitch: `Hz`, `kHz`, `st` (semitones), `ct` (cents), scientific pitch (`C4`, `F#2`, `Bb3`)
  - Pan: `-1.0` (hard L) to `1.0` (hard R), or `50L` / `50R`

### 4.2 Compact Pattern Syntax

#### Step Sequencer (Channel Rack Grid)
Tokens are separated by whitespace; `|` marks beat boundaries for readability:
- `x` = standard hit (vel 0.8), `X` = accent (vel 1.0), `o` = soft/ghost hit (vel 0.4), `.` = rest
- Modifiers attach inline: `x*3` (triplet ratchet/roll), `x@0.7` (velocity), `x?0.6` (60% probability), `x+2st` (pitch offset), `x>15ms` (micro-timing delay)

```sona
step(1/16) {
  kick:  | X . . . | . . . . | x . . . | . . o . |
  snare: | . . . . | X . . . | . . . . | X . . . |
  hat:   | x x x x | x x x*3 x | x x x?0.7 x | x x x*4 x |
}
```

#### Piano Roll (Polyphonic Notes, Chords & FL Slides)
Format: `<pitch_or_chord> @ <start> : <duration> [modifiers]`
- **Chords:** `[C4, E4, G4, B4]` or named `chord(Cmaj7, oct: 4, inv: 1)`
- **FL Studio Slide Notes:** `slide(C2 -> G2, dur: 1/8)` glides all active voices on that channel smoothly to the target pitch over the slide duration.
- **Transforms (Pipeable):** `| humanize(time: 8ms, vel: 10%) | strum(18ms, up) | arp(up_down, 1/16) | transpose(+2st) | quantize(1/16, 80%)`

```sona
notes(channel: sub_808) {
  C2 @ 1.1 : 1/2 (vel: 0.95)
  slide(C3) @ 1.3 : 1/8
  G1 @ 2.1 : 3/8 (vel: 0.90)
  Ab1 @ 3.1 : 1/2 (vel: 0.92)
} | humanize(vel: 5%)
```

### 4.3 Complete Multi-Genre Examples

#### Example A: Modern Trap Beat (808 Slides, Ratchet Hats, Sidechain & Gross Beat)
```sona
project "midnight_808" {
  bpm: 142
  meter: 4/4
  swing: 12%
  scale: C minor
  strict: true
}

// 1. Channel Rack (Generators)
channel kick   = drum_synth(type: kick, punch: 0.85, decay: 180ms, tune: 52Hz)
channel snare  = drum_synth(type: snare, tone: 195Hz, snappy: 0.75, decay: 210ms)
channel hat    = drum_synth(type: closed_hat, decay: 45ms, color: 0.7)
channel sub808 = drum_synth(type: 808, tune: C2, decay: 1.4s, drive: 0.45, cut_self: true)
channel bell   = fm_synth(preset: dark_bell, attack: 4ms, release: 650ms)

// 2. Patterns
pattern drums_main (len: 2bar) {
  step(1/16) {
    kick:  | X . . . | . . . x | . . X . | . . . . |  | X . . . | . . . . | . . x . | . . o . |
    snare: | . . . . | . . . . | X . . . | . . . . |  | . . . . | . . . . | X . . . | . . . o |
    hat:   | x . x . | x . x*3 x | x . x . | x x x*4 x | | x . x . | x . x?0.8 x | x . x . | x x*2 x*3 x |
  }
}

pattern bass_main (len: 2bar) {
  notes(sub808) {
    C2  @ 1.1 : 3/4 (vel: 0.95)
    slide(C3) @ 1.4 : 1/8
    Ab1 @ 2.1 : 1/2 (vel: 0.90)
    G1  @ 2.3 : 1/2 (vel: 0.92)
  }
}

pattern melody_main (len: 2bar) {
  notes(bell) {
    [C4, Eb4, G4] @ 1.1 : 1/2 (vel: 0.75)
    [Ab3, C4, Eb4] @ 2.1 : 1/2 (vel: 0.70)
    [G3, B3, D4]   @ 2.3 : 1/2 (vel: 0.72)
  } | strum(15ms, up) | humanize(time: 6ms, vel: 8%)
}

// 3. Mixer & Signal Chains
bus drums = [kick, snare, hat]
mixer.drums  | eq(low_cut: 30Hz) | soft_clip(drive: 2.5dB) | gain(-1.5dB)
mixer.sub808 | eq(low_cut: 28Hz, high_cut: 900Hz) | comp(sidechain: mixer.kick, ratio: 4, attack: 2ms, release: 70ms)
mixer.bell   | eq(low_cut: 220Hz) | time_gate(mode: half_speed, mix: 35%) | reverb(hall, decay: 2.4s, mix: 28%)
mixer.master | eq(low_cut: 25Hz, mode: mid_side) | multiband_comp(preset: glue) | limiter(ceiling: -0.3dBFS, target: -9LUFS)

// 4. Playlist & Automation
playlist {
  section intro (bars: 1..4)  { melody_main }
  section drop  (bars: 5..12) { drums_main, bass_main, melody_main }
  section outro (bars: 13..16){ melody_main, bass_main }
}

auto mixer.bell.eq.low_cut {
  1.1: 1200Hz -> 5.1: 220Hz (curve: exp)
  13.1: 220Hz -> 16.4: 1800Hz (curve: smooth)
}
```

#### Example B: Acoustic / Orchestral / Odd-Meter Snippet (Demonstrating Genre Breadth)
```sona
project "chamber_7_8" {
  bpm: 112
  meter: 7/8
  tuning: just_intonation(root: D)
}

channel cello  = sfz("libs/strings/cello_legato.sfz")
channel tabla  = sfz("libs/percussion/tabla.sfz")
channel guitar = phys_model(type: nylon_guitar, body_res: 0.65, brightness: 0.5)

// Mid-song ritardando automation
auto project.bpm { 15.1: 112 -> 16.7: 84 (curve: smooth) }

// Parallel Patcher-style wet/dry split on cello
mixer.cello | split {
  dry: gain(0dB)
  wet: eq(low_cut: 250Hz) | reverb(ir: "irs/concert_hall.wav", mix: 100%) | gain(-9dB)
} | merge()
```

### 4.4 Core GBNF Grammar Skeleton (`grammar/sona_pipe.gbnf`)
Local LLMs can enforce 100% syntactically valid `.sona` generation via GBNF constrained decoding:

```gbnf
root        ::= stmt+
stmt        ::= (project-blk | channel-def | pattern-def | bus-def | mixer-pipe | playlist-blk | auto-blk) ws
project-blk ::= "project" ws string ws "{" ws prop* "}"
channel-def ::= "channel" ws ident ws "=" ws call-expr
pattern-def ::= "pattern" ws ident ws "(" ws "len:" ws dur ws ")" ws "{" ws (step-blk | notes-blk)+ "}"
bus-def     ::= "bus" ws ident ws "=" ws "[" ws ident (ws "," ws ident)* ws "]"
mixer-pipe  ::= "mixer." ident (ws "|" ws pipe-stage)+
pipe-stage  ::= call-expr | split-blk
split-blk   ::= "split" ws "{" ws (ident ws ":" ws pipe-chain ws)+ "}" ws "|" ws "merge(" args? ")"
playlist-blk::= "playlist" ws "{" ws section-blk+ "}"
section-blk ::= "section" ws ident ws "(" ws "bars:" ws int ".." int ws ")" ws "{" ws ident (ws "," ws ident)* ws "}"
auto-blk    ::= "auto" ws param-path ws "{" ws auto-pt+ "}"
```

---

## 5. Four-Tool Transactional MCP Server (`sona-mcp`)

Following Forma's context-window discipline, `sona-mcp` exposes **exactly four tools** over stdio JSON-RPC 2.0 (total tool schema budget: ~850 tokens).

| Tool | Purpose | Key Parameters |
| :--- | :--- | :--- |
| **`eval`** | Parse, validate, and apply a full `.sona` script or incremental patch to the active session. | `code: string`, `mode: "replace" \| "patch"`, `strict?: bool` (default `true`), `preview_range?: string` |
| **`inspect`** | Return compact audio metrics, routing/structure checks, and optional visual renders without full export. | `target?: string` (default `"mixer.master"`), `range?: string` (e.g. `"section:drop"`), `render_png?: "none" \| "spectrogram" \| "pianoroll" \| "both"` |
| **`tx`** | Copy-on-write transactional state management for safe trial-and-error mixing/composing. | `op: "checkpoint" \| "rollback" \| "undo" \| "redo" \| "reset" \| "list"`, `label?: string` |
| **`export`** | Render final audio files, stems, MIDI, DAW interchange formats, or visual blueprints. | `formats: ("wav" \| "flac" \| "mp3" \| "stems" \| "midi" \| "dawproject" \| "svg_arrangement")[]`, `out_dir: string`, `bit_depth?: 16 \| 24 \| 32` |

### Compact `inspect` Feedback Payload (~120 Tokens)
Every `eval` or `inspect` call returns deterministic diagnostic telemetry so the agent can mix and debug musically without guessing:

```json
{
  "ok": true,
  "duration_sec": 27.04,
  "render_ms": 42,
  "target": "mixer.master",
  "loudness": { "integrated_lufs": -9.2, "short_term_max_lufs": -7.8, "true_peak_dbfs": -0.31, "crest_factor_db": 8.4 },
  "stereo": { "correlation": 0.74, "mono_compatibility": "good", "low_end_mono_hz": 110 },
  "spectrum_db": { "sub_20_60": -11.4, "bass_60_250": -9.8, "low_mid_250_500": -14.2, "mid_500_2k": -12.6, "high_mid_2k_6k": -15.1, "air_6k_20k": -20.3 },
  "warnings": [
    "mixer.sub808 peaks at -0.4dBFS in bar 5..8 before master limiter (suggest -2dB trim)"
  ]
}
```

---

## 6. Strict-Mode Invariants & Guardrails

When `strict: true` (default), `eval` runs a fast pre-flight graph check and post-render DSP audit. If any hard invariant fails, the engine rolls back to the previous snapshot automatically and returns an actionable error:

- **Graph Safety:** Rejects cyclic mixer routing (`bus A -> bus B -> bus A`), dangling channel references, or unknown parameter paths.
- **Numerical Stability:** Rejects any `NaN`, `Inf`, or DC offset exceeding `0.02` on any bus.
- **Headroom & Clipping:** Rejects true peak > `0.0 dBFS` on `mixer.master` (unless `strict_clip: false`).
- **Silence / Dead-Track Detection:** Flags channels or playlist sections that produce `< -80 dBFS` RMS (catching unrouted generators, muted sends, or out-of-range SFZ notes).
- **Phase Cancellation Alert:** Warns if stereo correlation drops below `0.0` (indicating out-of-phase bass or widened mono instruments).

---

## 7. Pure-Rust Implementation Architecture

### Crate Layout
- **`sona-lang`:** Zero-copy lexer, recursive-descent parser, AST, semantic selector resolver, and GBNF grammar generator.
- **`sona-core`:** Immutable copy-on-write project graph (`Arc`-backed patterns, channels, and mixer nodes for O(1) `tx` snapshots), timeline compiler, and MIDI/microtuning scheduler.
- **`sona-dsp`:** Pure-Rust 64-bit DSP primitives (filters, oscillators, FM matrix, Karplus-Strong, reverb, dynamics, oversampled soft clipper, FFT spectral analyzer, EBU R128 LUFS meter).
- **`sona-sample`:** WAV/FLAC/MP3 decoder, SFZ/SF2 parser, transient detector, and WSOLA/phase-vocoder timestretcher.
- **`sona-viz`:** Zero-GPU CPU renderer for Mel-spectrogram PNGs, piano-roll PNGs, and SVG arrangement maps.
- **`sona-cli` / `sona-mcp` / `sona-wasm`:** Thin entrypoints exposing the shell CLI (`sona eval`, `sona inspect`, `sona export`), stdio MCP server, and zero-dependency npm WebAssembly package (`sona-audio`).

### Performance & Token Targets

| Metric | Target | Rationale |
| :--- | :--- | :--- |
| Native binary size | 2.0 – 4.0 MB | Fits inside ephemeral agent sandboxes with zero runtime installs. |
| Cold start + 16-bar render | < 120 ms (CPU) | Enables 20+ compose/mix iterations per minute in an agent loop. |
| Peak RAM (synthesis only) | < 32 MB | Safe for multi-agent parallel containers. |
| Language spec (`sona spec`) | < 500 tokens | Fits trivially in system prompts or `SKILL.md`. |
| MCP schema (4 tools) | < 900 tokens | Minimal context overhead across long conversations. |

---

## 8. CLI & Agent Integration

### Shell CLI
```bash
sona spec                                         # Print compact ~450-token DSL spec
sona eval --strict --out mix.wav track.sona       # Validate and render audio
sona inspect --range section:drop track.sona      # Print JSON LUFS/spectrum diagnostics
sona render --png spectrogram.png track.sona      # Render zero-GPU spectrogram preview
sona export --stems --midi --dawproject track.sona
```

### MCP Client Configuration
```json
{
  "mcpServers": {
    "sona": {
      "command": "npx",
      "args": ["-y", "-p", "sona-audio", "sona-mcp"]
    }
  }
}
```
