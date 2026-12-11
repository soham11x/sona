use crate::{
    audio::render,
    lang::{parse, Score},
    Result,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path, sync::Arc};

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
            "eval" => &["code", "mode", "strict", "preview_range"],
            "inspect" => &["target", "range", "render_png"],
            "tx" => &["op", "label"],
            "export" => &["formats", "out_dir", "bit_depth"],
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
                    score.project.as_ref().is_none_or(|p| p.strict)
                };
                let full = render(&score, "mixer.master", None, strict)?;
                let range = opt("preview_range")?;
                let preview = if range.is_some() {
                    drop(full);
                    render(&score, "mixer.master", range, false)?
                } else {
                    full
                };
                let metrics = preview.metrics("mixer.master")?;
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
            _ => {
                let formats = a["formats"].as_array().ok_or("expected formats array")?;
                let mut names = vec![];
                if formats.is_empty() {
                    return Err("empty formats".into());
                }
                let score = self.active()?;
                for format in formats {
                    match format.as_str() {
                        Some("wav") => {
                            names.push(("mixer.master".to_owned(), "mix.wav".to_owned()))
                        }
                        Some("stems") => names.extend(
                            score
                                .channels
                                .keys()
                                .map(|k| (format!("mixer.{k}"), format!("stem-{k}.wav"))),
                        ),
                        Some("midi") => names.push(("midi".into(), "score.mid".into())),
                        Some("svg_arrangement") => {
                            names.push(("svg".into(), "arrangement.svg".into()))
                        }
                        _ => {
                            return Err(
                                "supported formats: wav, stems, midi, svg_arrangement".into()
                            )
                        }
                    }
                }
                let bits = if obj.contains_key("bit_depth") {
                    a["bit_depth"]
                        .as_u64()
                        .filter(|v| [16, 24, 32].contains(v))
                        .ok_or("invalid bit depth")? as u16
                } else {
                    24
                };
                let dir = Path::new(text("out_dir")?);
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                let mut paths = vec![];
                for (target, file) in names {
                    let path = dir.join(file);
                    match target.as_str() {
                        "midi" => crate::output::midi(score, &path)?,
                        "svg" => crate::output::svg(score, &path)?,
                        _ => render(score, &target, None, false)?.wav(&path, bits)?,
                    }
                    paths.push(path)
                }
                Ok(json!({"ok":true,"files":paths}))
            }
        }
    }
    pub fn active(&self) -> Result<&Score> {
        self.current
            .as_deref()
            .ok_or_else(|| "no active project".into())
    }
}
