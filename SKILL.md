---
name: sona
description: Compose offline music in Sona, inspect a mix, and deliver audio or editable FL Studio piano-roll notes.
---

1. Connect to the native `sona-mcp` server over stdio. Read `sona://language` before writing a score, or use `sona spec` from a shell. For a runnable starting point use `examples/groove.sona` in the project.
2. Declare the tempo, instruments, patterns and playlist. Use named sections to separate musical ideas. Inspect the section that changed rather than requesting images of the entire song.
3. Call `eval` with `code`. Check `isError`; use the returned loudness, true peak and warnings to decide whether the mix needs adjustment. Use `tx` with `op:"checkpoint"` and a label before experimenting. `eval` with `mode:"patch"` replaces whole named declarations.
4. For final delivery, include `out:["wav","midi","fl_piano_roll"]` on the native `eval` call. Add `mp3` for listening, `stems` for remixing, or `spectrogram` for a visual check. Return the actual paths from `files`; a preview range does not shorten delivered files.
5. For users working in FL Studio, explain how to load the generated script from **Piano roll scripts**, select an instrument, and import one channel into an empty piano roll. Set the host tempo and meter shown in the script. MIDI and audio stems can instead be imported into other DAWs.

For native stdio, launch `cargo run --quiet --release --bin sona-mcp` from the repository root. `sona produce groove.sona` reads `workplace/input/groove.sona` and writes WAV and MP3 to a new `workplace/output/` take. MP3 requires `ffmpeg` on `PATH` or its executable path in `SONA_FFMPEG`.

For WASM stdio, build with `npm --prefix wasm run build` after installing the `wasm32-unknown-unknown` Rust target. Launch `node wasm/mcp.js`. This server supports composition, inspection and history. Discover supported operations with `tools/list`.
