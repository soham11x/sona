use crate::{
    audio::{render, Render},
    lang::{parse, Score},
    output, Result,
};
use serde_json::{json, Value};
use std::{env, fs, path::Path, process::Command};

/// A file name selects an input; omitting it renders the MCP session's current score.
pub fn produce(file: Option<&str>, active: Option<&Score>) -> Result<Value> {
    let loaded;
    let (score, stem) = match file {
        Some(name) => {
            let path = Path::new(name);
            if path.file_name().and_then(|s| s.to_str()) != Some(name)
                || path.extension().and_then(|s| s.to_str()) != Some("sona")
            {
                return Err("expected a .sona filename from workplace/input".into());
            }
            let input = Path::new("workplace/input").join(path);
            let source =
                fs::read_to_string(&input).map_err(|e| format!("{}: {e}", input.display()))?;
            loaded = parse(&source)?;
            (&loaded, path.file_stem().unwrap().to_str().unwrap())
        }
        None => (
            active.ok_or("provide an input filename or eval a score first")?,
            "mix",
        ),
    };
    let audio = render(score, "mixer.master", None, score.strict())?;
    let files = write_take(score, &audio, stem, &["wav", "mp3"])?;
    Ok(json!({"ok":true,"files":files}))
}

pub const FORMATS: &[&str] = &[
    "wav",
    "mp3",
    "midi",
    "stems",
    "fl_piano_roll",
    "spectrogram",
];

pub(crate) fn write_take(
    score: &Score,
    audio: &Render,
    stem: &str,
    formats: &[&str],
) -> Result<Vec<std::path::PathBuf>> {
    if formats.is_empty() || formats.iter().any(|f| !FORMATS.contains(f)) {
        return Err(format!(
            "expected one or more formats: {}",
            FORMATS.join(", ")
        ));
    }
    let output = Path::new("workplace/output");
    fs::create_dir_all(output).map_err(|e| e.to_string())?;
    // Keep the take only after every requested file has been written.
    let take = tempfile::Builder::new()
        .prefix(&format!("{stem}-"))
        .tempdir_in(output)
        .map_err(|e| e.to_string())?;
    let wav = take.path().join("mix.wav");
    let mut files = Vec::new();
    if formats.contains(&"wav") || formats.contains(&"mp3") {
        audio.wav(&wav, 24)?;
        if formats.contains(&"wav") {
            files.push(wav.clone());
        }
        if formats.contains(&"mp3") {
            let mp3 = take.path().join("mix.mp3");
            encode_mp3(&wav, &mp3)?;
            files.push(mp3);
            if !formats.contains(&"wav") {
                fs::remove_file(&wav).map_err(|e| e.to_string())?;
            }
        }
    }
    for format in ["midi", "fl_piano_roll"] {
        if formats.contains(&format) {
            files.push(output::score_file(score, format, take.path())?);
        }
    }
    if formats.contains(&"stems") {
        for (i, channel) in score.channels.keys().enumerate() {
            let path = take.path().join(format!("stem-{i:02}-{channel}.wav"));
            render(score, &format!("mixer.{channel}"), None, false)?.wav(&path, 24)?;
            files.push(path);
        }
    }
    if formats.contains(&"spectrogram") {
        let path = take.path().join("spectrogram.png");
        fs::write(&path, output::spectrogram(audio)?).map_err(|e| e.to_string())?;
        files.push(path);
    }
    let _ = take.keep();
    Ok(files)
}

fn encode_mp3(wav: &Path, mp3: &Path) -> Result<()> {
    let encoder = env::var_os("SONA_FFMPEG").unwrap_or_else(|| "ffmpeg".into());
    let result = Command::new(encoder)
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(wav)
        .args(["-codec:a", "libmp3lame", "-q:a", "2"])
        .arg(mp3)
        .output()
        .map_err(|e| format!("could not start FFmpeg: {e}; install ffmpeg or set SONA_FFMPEG"))?;
    if !result.status.success() {
        return Err(format!(
            "MP3 encoding failed: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    Ok(())
}
