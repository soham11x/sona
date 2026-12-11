pub mod audio;
pub mod lang;
pub mod output;
pub mod protocol;
pub mod sample;
pub mod session;
#[cfg(not(target_arch = "wasm32"))]
pub mod workplace;

pub type Result<T> = std::result::Result<T, String>;
pub const GRAMMAR: &str = include_str!("../grammar/sona_pipe.gbnf");

pub const GUIDE: &str = r#"project "title" { bpm: 120 meter: 4/4 swing: 0% sample_rate: 44100 strict: true }
channel name = va_synth(wave: sine|tri|saw|pulse)
channel name = drum_synth(type: kick|808|snare|closed_hat, decay: 180ms)
channel name = sampler("path/to/sample.wav") // one-shot, C2 = original pitch
pattern name (len: 1bar) { step(1/16) { channel_name: | X . x o | }
  notes(channel_name) { [C4,E4,G4] @ 1.1 : 1/4 (vel: 0.8) } }
Steps: x hit, X accent, o ghost, . rest; *N ratchet, @velocity, ?probability.
bus name = [channel_a, channel_b]
mixer.name | gain(-3dB) | pan(-0.2) | soft_clip(drive: 2dB)
mixer.master | limiter(ceiling: -1dBFS)
playlist { section name (bars: 1..4) { pattern_a, pattern_b } }
Ranges: section:name or bar(first..last). BPM uses quarter notes.
Patch mode replaces supplied declarations by name, including whole mixer chains."#;
