use serde_json::{json, Value};
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn stdio_session_returns_metrics_images_and_rollback() {
    let root = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_sona-mcp"))
        .current_dir(root.path())
        .env("SONA_FFMPEG", root.path().join("absent"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let call = |name: &str, args: Value| json!({"name":name,"arguments":args});
    for (i, (method, params)) in [
        ("initialize", json!({})),
        ("tools/list", json!({})),
        (
            "tools/call",
            call(
                "eval",
                json!({"code":include_str!("../examples/groove.sona"),"preview_range":"section:intro","out":["wav","fl_piano_roll"]}),
            ),
        ),
        (
            "tools/call",
            call("tx", json!({"op":"checkpoint","label":"initial"})),
        ),
        (
            "tools/call",
            call(
                "eval",
                json!({"mode":"patch","code":"channel bogus = absent()"}),
            ),
        ),
        (
            "tools/call",
            call("tx", json!({"op":"rollback","label":"initial"})),
        ),
        (
            "tools/call",
            call(
                "inspect",
                json!({"range":"section:groove","render_png":"both"}),
            ),
        ),
        ("resources/list", json!({})),
        ("resources/read", json!({"uri":"sona://grammar"})),
        ("tools/call", call("eval", json!({"mode":"patch","code":"mixer.keys | gain(-10dB)","out":["wav","mp3"]}))),
        ("tools/call", call("tx", json!({"op":"list"}))),
    ]
    .into_iter()
    .enumerate()
    {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":i,"method":method,"params":params})
        )
        .unwrap()
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 11);
    assert!(replies[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|tool| tool["name"] == "produce"));
    for i in [2, 3, 5, 6] {
        assert_eq!(replies[i]["result"]["isError"], false)
    }
    assert_eq!(replies[4]["result"]["isError"], true);
    let content = &replies[6]["result"]["content"];
    for i in [1, 2] {
        assert!(content[i]["data"]
            .as_str()
            .unwrap()
            .starts_with("iVBORw0KGgo"))
    }
    let metrics: Value = serde_json::from_str(content[0]["text"].as_str().unwrap()).unwrap();
    assert!(metrics["integrated_lufs"].is_number());
    assert_eq!(
        replies[7]["result"]["resources"].as_array().unwrap().len(),
        2
    );
    assert_eq!(replies[8]["result"]["contents"][0]["text"], sona::GRAMMAR);
    assert_eq!(replies[9]["result"]["isError"], true);
    let payload = |i: usize| {
        serde_json::from_str::<Value>(replies[i]["result"]["content"][0]["text"].as_str().unwrap())
            .unwrap()
    };
    assert_eq!(payload(10)["undo"], 2);
    let delivered = payload(2);
    let wav = hound::WavReader::open(delivered["files"][0].as_str().unwrap()).unwrap();
    let preview = delivered["duration_sec"].as_f64().unwrap();
    assert!((wav.duration() as f64 / wav.spec().sample_rate as f64 - 2. * preview).abs() < 0.001);
    assert!(std::path::Path::new(delivered["files"][1].as_str().unwrap()).is_file());
    assert_eq!(
        root.path()
            .join("workplace/output")
            .read_dir()
            .unwrap()
            .count(),
        1
    );
}
