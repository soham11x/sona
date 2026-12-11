# Sona

Write a score as text, render a stereo master without an audio driver, and take the notes or stems into a DAW. Sona's native CLI and MCP server share a Rust parser, scheduler and synthesis engine. A local WebAssembly build also runs in Node and browsers.

```sh
cargo run --release -- eval --emit wav,midi,fl_piano_roll,stems examples/groove.sona
```

The JSON response lists the paths in a fresh `workplace/output/` take. Add `mp3` to the list for an encoded master (requires FFmpeg), or `spectrogram` for a PNG. `cargo run -- spec` prints the score syntax; `cargo run -- spec --gbnf` emits the constrained-decoding grammar.

**Continue in FL Studio:** copy the generated `Sona Performance.pyscript` into **Piano roll scripts** under your FL Studio user data `Settings` folder. Set the project tempo and meter as shown in the script dialog. Open an instrument's empty piano roll, select the script from its Scripts menu, choose the Sona channel, and apply. Repeat on another instrument for another channel. The script appends notes at the host's PPQ; applying it twice adds the notes twice. Your FL instruments supply the sounds. Use the master for the exact Sona mix or place the channel stems at bar 1 to remix. See [Image-Line's Piano Roll scripting reference](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll_scripting_api.htm).

**Connect an agent:** use [`.mcp.json`](.mcp.json) from the project root and the [agent skill](SKILL.md). [improved_spec.md](improved_spec.md) defines the implemented integration contract and its limits.
