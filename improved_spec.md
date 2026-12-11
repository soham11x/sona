# Sona: headless composition and DAW handoff

## Product contract

A musician or agent describes instruments, patterns, mixer chains, and playlist sections in a `.sona` score. Sona schedules and synthesizes it offline. A desktop DAW is optional: use Sona alone for the final master, or continue editing the performance in FL Studio or another workstation. This is the music equivalent of [Sculta's](https://github.com/wrong-nebula/sculta) headless modeling and desktop export workflow.

| Sculta workflow | Sona contract |
|---|---|
| Named parts and geometric selectors | Named channels, buses, patterns, playlist sections and bar ranges |
| Strict evaluation with snapshots | Render the candidate before committing it; preserve history on validation or delivery failure |
| Fused evaluation and batch output | Request a set of artifacts in one CLI invocation or MCP `eval`; preview ranges affect observations only |
| Numerical inspection and studio previews | Loudness, true peak, correlation, frequency-band energy, piano roll and spectrogram |
| Desktop bridge and neutral formats | FL Studio Piano Roll script for editable notes, multitrack MIDI for other instruments, aligned stems for audio editing |
| Language reference, agent skill and constrained decoding | Discoverable MCP resources, CLI grammar output, agent runbook and installable skill instructions |

## Native interface

`sona eval [--strict] [--emit wav,mp3,midi,stems,fl_piano_roll,spectrogram] FILE|-` accepts disk or stdin input. `sona spec --gbnf` prints the bundled complete-score generation grammar. Existing `eval --out`, `inspect`, `export`, `render`, `produce`, and MCP history commands retain their meanings.

MCP `eval` accepts optional `out`, a nonempty array from the `--emit` vocabulary. Successful delivery adds `files` to the normal metrics. Full master audio is rendered once for this batch. All files belong to a unique take under `workplace/output`; ordinary errors clean up the take before returning. File delivery, validation and preview measurement must succeed before the edit enters undo history. FFmpeg is required only if MP3 is requested. Agents discover syntax and the grammar via `resources/list` and `resources/read`.

## What survives desktop handoff

- WAV and MP3 carry the master including bus and master processing. Stems start at frame zero and include channel processing only.
- MIDI carries tempo, meter and scheduled note events. Existing MIDI format constraints (16 channels, power-of-two meter denominator) apply to MIDI only.
- A self-contained `.pyscript` imports one named channel at a time into the current FL Studio piano roll. Numeric pitch, velocity, chord simultaneity, swing, repetitions and section offsets come from the renderer's timeline. Convert sample positions to the destination project's PPQ. Show the required tempo and meter. Append notes; do not clear the user's score. Synthesis, routing and plug-in state are not transferred by a note export.
- The local browser/Node WASM renderer provides PCM and metrics, plus one in-memory MCP session per instance. A Node stdio adapter exposes the same resource, eval, inspect and history protocol as native. Only the native server advertises filesystem delivery. Published npm distribution, native FLP project serialization, live DAW transport and VST hosting are separate milestones.

## Acceptance

1. Render the example from stdin and obtain aligned audio, MIDI, a spectrogram and an FL script in one take.
2. Exercise resource discovery and fused output over the MCP transport. An invalid format or a failed writer must not replace the active project or leave partial deliverables.
3. Exercise the generated FL script against the documented host interface at different PPQs. Keep host-API simulation distinct from an in-app audition.
4. Preserve the native test suite and the existing JS rendering entry point. Performance and cross-platform bit identity require measurements; Sculta's benchmark results do not transfer to Sona.
