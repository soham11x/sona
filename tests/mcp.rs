use serde_json::{json, Value};
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn stdio_session_returns_metrics_images_and_rollback() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sona-mcp"))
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
                json!({"code":include_str!("../examples/groove.sona")}),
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
    assert_eq!(replies.len(), 7);
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 4);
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
}
