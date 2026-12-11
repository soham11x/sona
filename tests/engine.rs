use serde_json::json;
use sona::{audio::render, lang::parse, session::Session};

const ODD: &str = r#"project "Seven" { meter: 7/8 bpm: 120 }
channel lead = va_synth(wave: sine)
pattern line (len: 1bar) { notes(lead) { [A4,C5] @ 1.7 : 1/8 } }
playlist { section head (bars: 1..1) { line } section tail (bars: 2..2) { line } }"#;
#[test]
fn odd_meter_positions_and_range_match_full_render() {
    let score = parse(ODD).unwrap();
    let all = render(&score, "mixer.master", None, true).unwrap();
    assert_eq!(all.samples.len(), 154350);
    assert!(all.samples[..66150].iter().all(|f| *f == [0., 0.]));
    assert!(all.samples[66151][0] > 0.);
    let tail = render(&score, "mixer.master", Some("section:tail"), true).unwrap();
    assert_eq!(&all.samples[77175..], tail.samples);
}
#[test]
fn failed_patches_leave_history_and_audio_intact() {
    let mut s = Session::default();
    let original = s.call("eval", &json!({"code":ODD})).unwrap();
    s.call("tx", &json!({"op":"checkpoint","label":"clean"}))
        .unwrap();
    let patch = |code: &str| json!({"code":code,"mode":"patch"});
    assert!(s.call("eval", &patch("mixer.master | gain(36dB)")).is_err());
    assert!(s.call("eval", &patch("bus drums = [absent]")).is_err());
    assert_eq!(s.call("tx", &json!({"op":"list"})).unwrap()["undo"], 1);
    let quieter = s.call("eval", &patch("mixer.master | gain(-6dB)")).unwrap();
    assert!(quieter["true_peak_dbfs"].as_f64() < original["true_peak_dbfs"].as_f64());
    s.call("tx", &json!({"op":"rollback","label":"clean"}))
        .unwrap();
    assert_eq!(s.call("inspect", &json!({})).unwrap(), original);
    s.call("tx", &json!({"op":"undo"})).unwrap();
    assert_eq!(s.call("inspect", &json!({})).unwrap(), quieter);
    s.call("tx", &json!({"op":"redo"})).unwrap();
    assert_eq!(s.call("inspect", &json!({})).unwrap(), original);
}
#[test]
fn repeated_drum_renders_are_identical() {
    let score = parse(include_str!("../examples/groove.sona")).unwrap();
    let range = Some("section:groove");
    let first = render(&score, "mixer.drums", range, false).unwrap();
    let second = render(&score, "mixer.drums", range, false).unwrap();
    assert_eq!(first.samples, second.samples);
    assert!(first.samples.iter().any(|v| v[0].abs() > 0.1));
}
#[test]
fn exported_pcm_round_trips_through_sampler() {
    let dir = std::env::temp_dir().join(format!("sona-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::default();
    s.call("eval", &json!({"code":ODD})).unwrap();
    s.call(
        "export",
        &json!({"formats":["wav","midi","svg_arrangement","stems"],"out_dir":dir,"bit_depth":24}),
    )
    .unwrap();
    let original = render(s.active().unwrap(), "mixer.master", None, false).unwrap();
    let code = format!(
        r#"project "Replay" {{ bpm:120 }}
        channel sound = sampler("{}")
        pattern once (len: 2bar) {{ step(1/4) {{ sound: X }} }}
        playlist {{section replay (bars: 1..2) {{ once }} }}"#,
        dir.join("mix.wav").display()
    );
    let replay = render(&parse(&code).unwrap(), "mixer.master", None, false).unwrap();
    for (a, b) in original.samples.iter().zip(replay.samples) {
        assert!((a[0] - b[0]).abs() < 0.000001)
    }
    assert_eq!(&std::fs::read(dir.join("score.mid")).unwrap()[..4], b"MThd");
    for file in ["score.mid", "arrangement.svg", "mix.wav", "stem-lead.wav"] {
        std::fs::remove_file(dir.join(file)).unwrap()
    }
    std::fs::remove_dir(dir).unwrap();
}
