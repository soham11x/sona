use serde_json::{json, Value};
use sona::session::Session;
use std::io::{self, BufRead, Write};
fn schemas() -> Value {
    let string = json!({"type":"string"});
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}});
    json!({"tools":[
        tool("eval","Validate, audition and commit a Sona score.",json!({"code":string,"mode":{"enum":["replace","patch"]},"strict":{"type":"boolean"},"preview_range":string}),&["code"]),
        tool("inspect","Measure a mixer insert or playlist range.",json!({"target":string,"range":string,"render_png":{"enum":["none","spectrogram","pianoroll","both"]}}),&[]),
        tool("tx","Manage session snapshots.",json!({"op":{"enum":["checkpoint","rollback","undo","redo","reset","list"]},"label":string}),&["op"]),
        tool("export","Write audio, MIDI or arrangement files.",json!({"formats":{"type":"array","items":{"enum":["wav","stems","midi","svg_arrangement"]}},"out_dir":string,"bit_depth":{"enum":[16,24,32]}}),&["formats","out_dir"])
    ]})
}
fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn request(s: &mut Session, line: &str) -> Option<Value> {
    let q: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(error(&Value::Null, -32700, "parse error")),
    };
    let id = &q["id"];
    if q["jsonrpc"] != "2.0" || !q["method"].is_string() {
        return Some(error(id, -32600, "invalid request"));
    }
    q.get("id")?;
    let result = match q["method"].as_str()? {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"sona-mcp","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => schemas(),
        "tools/call" => {
            let p = &q["params"];
            let Some(name) = p["name"].as_str() else {
                return Some(error(id, -32602, "expected tool name"));
            };
            let empty = json!({});
            let result = s.call(name, p.get("arguments").unwrap_or(&empty));
            match result {
                Ok(mut v) => {
                    let mut content = vec![];
                    if let Some(Value::Array(images)) =
                        v.as_object_mut().and_then(|o| o.remove("images"))
                    {
                        content = images
                    }
                    content.insert(0, json!({"type":"text","text":v.to_string()}));
                    json!({"isError":false,"content":content})
                }
                Err(e) => json!({"isError":true,"content":[{"type":"text","text":e}]}),
            }
        }
        _ => return Some(error(id, -32601, "unknown method")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn main() -> io::Result<()> {
    let mut session = Session::default();
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        if let Some(r) = request(&mut session, &line?) {
            writeln!(out, "{r}")?;
            out.flush()?
        }
    }
    Ok(())
}
