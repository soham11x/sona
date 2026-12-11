use std::{fs, process::Command};

#[test]
fn missing_encoder_does_not_leave_a_partial_take() {
    let root = tempfile::tempdir().unwrap();
    let input = root.path().join("workplace/input");
    fs::create_dir_all(&input).unwrap();
    fs::write(
        input.join("song.sona"),
        include_str!("../examples/groove.sona"),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_sona"))
        .current_dir(root.path())
        .env("SONA_FFMPEG", root.path().join("absent-encoder"))
        .args(["produce", "song.sona"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("could not start FFmpeg"));
    assert_eq!(
        fs::read_dir(root.path().join("workplace/output"))
            .unwrap()
            .count(),
        0
    );
}
