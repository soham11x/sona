use serde_json::json;
use sona::{audio::render, lang::parse, session::Session, Result, GUIDE};
use std::path::Path;
const USAGE:&str="sona spec | eval [--strict] [--out mix.wav] FILE | inspect [--range section:name] [--target mixer.name] FILE | render --png FILE.png FILE | export [--stems] [--midi] [--svg-arrangement] [--out-dir DIR] [--bit-depth 16|24|32] FILE";
fn run() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "--help".into());
    if cmd == "--help" || cmd == "-h" {
        println!("{USAGE}");
        return Ok(());
    }
    if cmd == "spec" {
        println!("{GUIDE}");
        return Ok(());
    }
    if !["eval", "inspect", "export", "render"].contains(&cmd.as_str()) {
        return Err(USAGE.into());
    }
    let mut file = None;
    let mut out = None;
    let mut dir = ".".to_owned();
    let mut range = None;
    let mut target = "mixer.master".to_owned();
    let mut strict = false;
    let mut formats = vec!["wav"];
    let mut bits = 24;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("missing value after {arg}"))
        };
        match (cmd.as_str(), arg.as_str()) {
            ("eval", "--strict") => strict = true,
            ("eval", "--out") => out = Some(value()?),
            ("inspect", "--range") => range = Some(value()?),
            ("inspect", "--target") => target = value()?,
            ("export", "--out-dir") => dir = value()?,
            ("export", "--stems") => formats.push("stems"),
            ("export", "--midi") => formats.push("midi"),
            ("export", "--svg-arrangement") => formats.push("svg_arrangement"),
            ("render", "--png") => out = Some(value()?),
            ("export", "--bit-depth") => bits = value()?.parse().map_err(|_| "invalid depth")?,
            (_, v) if !v.starts_with('-') && file.is_none() => file = Some(arg),
            _ => return Err(format!("unexpected argument {arg}\n{USAGE}")),
        }
    }
    let file = file.ok_or(USAGE)?;
    let source = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
    let result = if cmd == "export" {
        let mut s = Session::default();
        s.call("eval", &json!({"code":source}))?;
        s.call(
            "export",
            &json!({"out_dir":dir,"formats":formats,"bit_depth":bits}),
        )?
    } else {
        let score = parse(&source)?;
        let audio = render(
            &score,
            &target,
            range.as_deref(),
            cmd == "eval" && (strict || score.project.as_ref().is_none_or(|p| p.strict)),
        )?;
        if cmd == "render" {
            std::fs::write(
                out.ok_or("expected --png FILE.png")?,
                sona::output::spectrogram(&audio)?,
            )
            .map_err(|e| e.to_string())?
        } else if let Some(path) = out {
            audio.wav(Path::new(&path), 24)?
        }
        audio.metrics(&target)?
    };
    println!("{result}");
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
