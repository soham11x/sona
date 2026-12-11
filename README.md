# Sona

**Write a score in plain text. Render it to audio. Take the notes into FL Studio.**

Sona is a headless music engine written in Rust. A `.sona` file describes the instruments, notes, drum patterns, arrangement, and mix. You can keep the score in Git, render it without opening a DAW, and give a musician either the finished sound or the individual parts. The same engine also lets an AI agent write a score, inspect the mix, and revise a named section.

## Hear it in one command

With [Rust and Cargo](https://rustup.rs/) installed, run this from the repository root:

```sh
cargo run --release -- eval --out pocket.wav examples/groove.sona
```

Open **`pocket.wav`**. You’ll hear two bars of triangle-wave chords, then a kick and a swung hi-hat enter for the next two. The whole piece is [23 lines of score](examples/groove.sona). It uses built-in instruments, so the first render needs no sample pack, audio driver, or FFmpeg.

## Read the score

Here’s the rhythm pattern from that piece:

```text
pattern rhythm (len: 1bar) {
  step(1/8) {
    kick: | X . . . | x . o . |
    hat:  | . x . x | . x . x*3 |
  }
}
```

Each position is an eighth note: `X` accents a hit, `x` plays it normally, `o` plays it softly, and `.` leaves a rest. The final `x*3` divides one hi-hat step into three hits. Try changing it to `x` and rerendering to hear the difference.

Pitched parts use note names: `[C4, Eb4, G4] @ 1.1 : 3/4` plays a C minor chord at bar 1, beat 1 for three quarter notes. A `playlist` places patterns in named sections; mixer chains such as `mixer.keys | gain(-4dB) | pan(0.2)` set how they sound. Run `cargo run -- spec` for the implemented language reference.

## Take a piece into a DAW

```sh
cargo run --release -- eval --emit wav,stems,midi,fl_piano_roll examples/groove.sona
```

The command prints mix measurements and the paths to a fresh take under `workplace/output/`. Choose the formats for what you want to do next:

| Goal | Format | What you get |
|---|---|---|
| Hear or share the finished mix | `wav`, `mp3` | Stereo master with bus and master processing. Only MP3 requires FFmpeg. |
| Remix the audio | `stems` | One WAV per channel, aligned at bar 1. Channel effects are included; bus and master effects are not. |
| Choose your own instruments | `midi` | A multitrack MIDI file with tempo, meter, and scheduled notes. |
| Edit a part in FL Studio | `fl_piano_roll` | A Piano Roll script that imports a chosen channel’s notes, timing, and velocities. |
| Inspect the sound visually | `spectrogram` | A PNG of the master’s frequency content over time. |

**In FL Studio:** copy `Sona Performance.pyscript` into `Settings/Piano roll scripts` in your FL Studio user data folder. Open an instrument’s empty piano roll, choose the script from the **Scripts** menu, and select a Sona channel. Set the project tempo and meter shown in the dialog. The script appends notes; the FL instrument supplies the sound. See [Image-Line’s scripting reference](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll_scripting_api.htm) for the script folder locations.

For a regular WAV + MP3 workflow, put a score in `workplace/input/` and run `cargo run --release -- produce groove.sona` with its filename. Put FFmpeg with `libmp3lame` on `PATH`, or set `SONA_FFMPEG` to the executable path.

## Work with an agent

Sona provides a [Model Context Protocol server configuration](.mcp.json) and an [agent skill](SKILL.md). Start the MCP client from the repository root, or configure it to launch `cargo run --quiet --release --bin sona-mcp` there over stdio.

A useful first request is: *“Load `examples/groove.sona`, checkpoint the mix, lower the keys by 3 dB, and compare the true peak of the groove section before and after.”* The agent can use `eval` to edit the score, `inspect` to measure `section:groove`, and `tx` to undo or restore the checkpoint. It can request the final files in the same `eval` call. Failed edits leave the previous score intact.

## Embed or develop

| Entry point | Where to start |
|---|---|
| Native CLI | `cargo run -- --help` |
| Browser or Node | Install the Rust target with `rustup target add wasm32-unknown-unknown`, then run `npm --prefix wasm run build`. The [JS wrapper](wasm/index.js) exposes `createSona()`; `engine.render(source)` returns interleaved stereo PCM and metrics. |
| WASM agent session | After building, run `node wasm/mcp.js` for evaluation, inspection, and history. Use native MCP for filesystem exports. |
| Constrained score generation | `cargo run -- spec --gbnf` prints the [grammar](grammar/sona_pipe.gbnf). |
| Tests and integration details | Run `cargo test --workspace`. See the [integration specification](improved_spec.md) for supported handoffs and their limits. |
