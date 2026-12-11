use crate::{
    audio::render,
    lang::{parse, Score},
    Result,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Arc};

pub const EXPORT_FORMATS: &[&str] = &["wav", "stems", "midi", "fl_piano_roll", "svg_arrangement"];

type Snapshot = Option<Arc<Score>>;
#[derive(Default)]
pub struct Session {
    current: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    labels: BTreeMap<String, Snapshot>,
}
impl Session {
    fn commit(&mut self, next: Snapshot) {
        self.undo.push(std::mem::replace(&mut self.current, next));
        self.redo.clear()
    }
    pub fn call(&mut self, tool: &str, a: &Value) -> Result<Value> {
        let obj = a.as_object().ok_or("expected argument object")?;
        let allowed: &[&str] = match tool {
            #[cfg(not(target_arch = "wasm32"))]
            "eval" => &["code", "mode", "strict", "preview_range", "out"],
            #[cfg(target_arch = "wasm32")]
            "eval" => &["code", "mode", "strict", "preview_range"],
            "inspect" => &["target", "range", "render_png"],
            "tx" => &["op", "label"],
            #[cfg(not(target_arch = "wasm32"))]
            "export" => &["formats", "out_dir", "bit_depth"],
            #[cfg(not(target_arch = "wasm32"))]
            "produce" => &["file"],
            _ => return Err(format!("unknown tool {tool}")),
        };
        for key in obj.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(format!("unknown argument {key}"));
            }
        }
        let text = |k: &str| -> Result<&str> {
            a[k].as_str().ok_or_else(|| format!("expected string {k}"))
        };
        let opt = |k: &str| -> Result<Option<&str>> {
            if obj.contains_key(k) {
                text(k).map(Some)
            } else {
                Ok(None)
            }
        };
        match tool {
            #[cfg(not(target_arch = "wasm32"))]
            "produce" => crate::workplace::produce(opt("file")?, self.current.as_deref()),
            "eval" => {
                let patch = parse(text("code")?)?;
                let score = match opt("mode")?.unwrap_or("replace") {
                    "replace" => patch,
                    "patch" => {
                        let mut base = self.current.as_deref().cloned().unwrap_or_default();
                        base.overlay(patch);
                        base
                    }
                    v => return Err(format!("unknown eval mode {v}")),
                };
                let strict = if obj.contains_key("strict") {
                    a["strict"].as_bool().ok_or("strict must be boolean")?
                } else {
                    score.strict()
                };
                let full = render(&score, "mixer.master", None, strict)?;
                let range = opt("preview_range")?;
                let metrics = if range.is_some() {
                    render(&score, "mixer.master", range, false)?.metrics("mixer.master")?
                } else {
                    full.metrics("mixer.master")?
                };
                #[cfg(not(target_arch = "wasm32"))]
                let metrics = if let Some(out) = obj.get("out") {
                    let mut metrics = metrics;
                    let formats = out
                        .as_array()
                        .ok_or("out must be an array")?
                        .iter()
                        .map(|f| f.as_str().ok_or_else(|| "expected format name".to_string()))
                        .collect::<Result<Vec<_>>>()?;
                    metrics["files"] = json!(crate::workplace::write_take(
                        &score, &full, "mix", &formats
                    )?);
                    metrics
                } else {
                    metrics
                };
                self.commit(Some(Arc::new(score)));
                Ok(metrics)
            }
            "tx" => {
                match text("op")? {
                    "checkpoint" => {
                        self.labels
                            .insert(text("label")?.into(), self.current.clone());
                    }
                    "rollback" => {
                        let next = self
                            .labels
                            .get(text("label")?)
                            .ok_or("unknown checkpoint")?
                            .clone();
                        self.commit(next)
                    }
                    "undo" => {
                        let prior = self.undo.pop().ok_or("nothing to undo")?;
                        self.redo.push(std::mem::replace(&mut self.current, prior))
                    }
                    "redo" => {
                        let next = self.redo.pop().ok_or("nothing to redo")?;
                        self.undo.push(std::mem::replace(&mut self.current, next))
                    }
                    "reset" => self.commit(None),
                    "list" => (),
                    _ => return Err("unknown transaction operation".into()),
                }
                Ok(
                    json!({"ok":true,"active":self.current.is_some(),"undo":self.undo.len(),"redo":self.redo.len(),"checkpoints":self.labels.keys().collect::<Vec<_>>()}),
                )
            }
            "inspect" => {
                let target = opt("target")?.unwrap_or("mixer.master");
                use base64::Engine;
                let score = self.active()?;
                let range = opt("range")?;
                let audio = render(score, target, range, false)?;
                let mut metrics = audio.metrics(target)?;
                let mut images = vec![];
                let mode = opt("render_png")?.unwrap_or("none");
                if !["none", "spectrogram", "pianoroll", "both"].contains(&mode) {
                    return Err("unknown preview type".into());
                }
                for kind in ["spectrogram", "pianoroll"] {
                    if mode == kind || mode == "both" {
                        let bytes = if kind == "spectrogram" {
                            crate::output::spectrogram(&audio)?
                        } else {
                            crate::output::pianoroll(score, range, target)?
                        };
                        images.push(json!({"type":"image","mimeType":"image/png","data":base64::engine::general_purpose::STANDARD.encode(bytes)}));
                    }
                }
                if !images.is_empty() {
                    metrics["images"] = Value::Array(images)
                }
                Ok(metrics)
            }
            #[cfg(not(target_arch = "wasm32"))]
            "export" => {
                let formats = a["formats"].as_array().ok_or("expected formats array")?;
                if formats.is_empty() {
                    return Err("empty formats".into());
                }
                let score = self.active()?;
                let formats: Vec<_> = formats.iter().map(|f| f.as_str().unwrap_or("")).collect();
                if formats.iter().any(|f| !EXPORT_FORMATS.contains(f)) {
                    return Err(format!("supported formats: {}", EXPORT_FORMATS.join(", ")));
                }
                let bits = if obj.contains_key("bit_depth") {
                    a["bit_depth"]
                        .as_u64()
                        .filter(|v| [16, 24, 32].contains(v))
                        .ok_or("invalid bit depth")? as u16
                } else {
                    24
                };
                let dir = std::path::Path::new(text("out_dir")?);
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                let mut paths = vec![];
                for format in formats {
                    match format {
                        "wav" => {
                            let path = dir.join("mix.wav");
                            render(score, "mixer.master", None, false)?.wav(&path, bits)?;
                            paths.push(path);
                        }
                        "stems" => {
                            for channel in score.channels.keys() {
                                let path = dir.join(format!("stem-{channel}.wav"));
                                render(score, &format!("mixer.{channel}"), None, false)?
                                    .wav(&path, bits)?;
                                paths.push(path);
                            }
                        }
                        _ => paths.push(crate::output::score_file(score, format, dir)?),
                    }
                }
                Ok(json!({"ok":true,"files":paths}))
            }
            _ => Err(format!("unknown tool {tool}")),
        }
    }
    pub fn active(&self) -> Result<&Score> {
        self.current
            .as_deref()
            .ok_or_else(|| "no active project".into())
    }
}
