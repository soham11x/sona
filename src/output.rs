use crate::{
    audio::{timeline, Render},
    lang::Score,
    Result,
};
use std::{f64::consts::TAU, path::Path};

fn save(path: &Path, data: &[u8]) -> Result<()> {
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn score_file(score: &Score, format: &str, dir: &Path) -> Result<std::path::PathBuf> {
    let write = |name: &str, writer: fn(&Score, &Path) -> Result<()>| {
        let path = dir.join(name);
        writer(score, &path)?;
        Ok(path)
    };
    match format {
        "midi" => write("score.mid", midi),
        "fl_piano_roll" => write("Sona Performance.pyscript", fl_piano_roll),
        "svg_arrangement" => write("arrangement.svg", svg),
        _ => Err(format!("unknown score file format {format}")),
    }
}
fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend(name);
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(data)
}
fn variable(out: &mut Vec<u8>, mut n: u32) {
    let mut bytes = [0; 5];
    let mut i = 4;
    bytes[i] = (n & 127) as u8;
    n >>= 7;
    while n > 0 {
        i -= 1;
        bytes[i] = (n & 127) as u8 | 128;
        n >>= 7
    }
    out.extend(&bytes[i..])
}
pub fn midi(s: &Score, path: &Path) -> Result<()> {
    let (_, end, lanes) = timeline(s, None)?;
    let p = s.project.as_ref().unwrap();
    if !p.meter.1.is_power_of_two() {
        return Err("MIDI meter denominator must be a power of two".into());
    }
    if lanes.len() > 16 {
        return Err("MIDI supports up to 16 channels".into());
    }
    let tick = |frame: usize| (frame as f64 / p.rate as f64 * p.bpm * 480. / 60.).round() as u32;
    let mut out = vec![];
    let count = 1 + lanes.len() as u16;
    let [hi, lo] = count.to_be_bytes();
    chunk(&mut out, b"MThd", &[0, 1, hi, lo, 1, 224]);
    let tempo = (60_000_000. / p.bpm).round() as u32;
    let mut track = vec![0, 255, 81, 3];
    track.extend(&tempo.to_be_bytes()[1..]);
    track.extend([
        0,
        255,
        88,
        4,
        p.meter.0 as u8,
        p.meter.1.trailing_zeros() as u8,
        24,
        8,
    ]);
    variable(&mut track, tick(end));
    track.extend([255, 47, 0]);
    chunk(&mut out, b"MTrk", &track);
    for (ch, (name, hits)) in lanes.into_iter().enumerate() {
        track.clear();
        track.extend([0, 255, 3]);
        variable(&mut track, name.len() as u32);
        track.extend(name.as_bytes());
        let mut events = vec![];
        for h in hits {
            let start = tick(h.start);
            events.push((start, 0x90, h.note as u8, (127. * h.vel).round() as u8));
            events.push((tick(h.end).max(start + 1), 0x80, h.note as u8, 0))
        }
        events.sort_unstable();
        let mut prev = 0;
        for (t, status, note, vel) in events {
            variable(&mut track, t - prev);
            track.extend([status | ch as u8, note, vel]);
            prev = t
        }
        track.extend([0, 255, 47, 0]);
        chunk(&mut out, b"MTrk", &track)
    }
    save(path, &out)
}

/// Embed plain performance data so the desktop host needs no local Sona installation.
pub fn fl_piano_roll(score: &Score, path: &Path) -> Result<()> {
    let (_, _, lanes) = timeline(score, None)?;
    let project = score.project.as_ref().unwrap();
    let mut channels = serde_json::Map::new();
    for name in score.channels.keys() {
        let notes: Vec<_> = lanes
            .get(name.as_str())
            .into_iter()
            .flatten()
            .map(|h| (h.start, h.end, h.note, h.vel))
            .collect();
        channels.insert(name.clone(), serde_json::json!(notes));
    }
    if channels.is_empty() {
        return Err("FL Studio handoff requires at least one channel".into());
    }
    let script = format!(
        "import flpianoroll as flp\n\nCHANNELS = {}\nBPM = {}\nRATE = {}\nMETER = '{}/{}'\n{}",
        serde_json::Value::Object(channels),
        project.bpm,
        project.rate,
        project.meter.0,
        project.meter.1,
        include_str!("../integrations/fl-studio/performance.py")
    );
    save(path, script.as_bytes())
}
pub fn svg(s: &Score, path: &Path) -> Result<()> {
    use std::fmt::Write;
    let sections = s.playlist.as_deref().ok_or("missing playlist")?;
    let last = sections.last().ok_or("empty playlist")?.last;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 {}"><rect width="100%" height="100%" fill="#192331"/>"##,
        sections.len() * 36
    );
    for (i, sec) in sections.iter().enumerate() {
        let x = 960. * (sec.first - 1) as f64 / last as f64;
        let w = 960. * (sec.last - sec.first + 1) as f64 / last as f64;
        let y = i * 36;
        write!(svg,r##"<g><title>Bars {}–{}: {}</title><rect x="{x}" y="{y}" width="{w}" height="34" fill="#307b75"/><text x="{}" y="{}" fill="white">{}</text></g>"##,sec.first,sec.last,sec.patterns.join(", "),x+4.,y+22,sec.name).unwrap()
    }
    svg.push_str("</svg>");
    save(path, svg.as_bytes())
}
const W: usize = 640;
const H: usize = 128;
fn encode(img: &[u8]) -> Result<Vec<u8>> {
    let mut out = vec![];
    {
        let mut encoder = png::Encoder::new(&mut out, W as u32, H as u32);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .map_err(|e| e.to_string())?
            .write_image_data(img)
            .map_err(|e| e.to_string())?;
    }
    Ok(out)
}
pub fn pianoroll(s: &Score, range: Option<&str>, target: &str) -> Result<Vec<u8>> {
    let (begin, end, lanes) = timeline(s, range)?;
    let mut img = vec![12; W * H];
    let name = target
        .strip_prefix("mixer.")
        .ok_or("expected mixer insert")?;
    for (lane, hits) in lanes {
        if name != "master"
            && name != lane
            && !s
                .buses
                .get(name)
                .is_some_and(|b| b.iter().any(|s| s == lane))
        {
            continue;
        }
        for hit in hits {
            let start = (hit.start.saturating_sub(begin) * W / (end - begin)).min(W - 1);
            let stop = ((hit.end.min(end) - begin) * W / (end - begin)).max(start + 1);
            let row = (127 - hit.note as usize) * W;
            img[row + start..row + stop].fill((80. + 175. * hit.vel) as u8)
        }
    }
    encode(&img)
}
pub fn spectrogram(audio: &Render) -> Result<Vec<u8>> {
    const N: usize = 1024;
    let mut img = vec![0; W * H];
    let mut re = [0.; N];
    let mut im = [0.; N];
    let window: Vec<_> = (0..N)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / (N - 1) as f64).cos())
        .collect();
    for x in 0..W {
        let center = x * audio.samples.len() / W;
        for (i, &win) in window.iter().enumerate() {
            let j = i.reverse_bits() >> (usize::BITS - N.ilog2());
            re[j] = (center + i)
                .checked_sub(N / 2)
                .and_then(|k| audio.samples.get(k))
                .map_or(0., |f| (f[0] + f[1]) * 0.5 * win);
            im[j] = 0.
        }
        let mut span = 2;
        while span <= N {
            for k in 0..span / 2 {
                let (sin, cos) = (-TAU * k as f64 / span as f64).sin_cos();
                for a in (k..N).step_by(span) {
                    let b = a + span / 2;
                    let r = re[b] * cos - im[b] * sin;
                    let i = re[b] * sin + im[b] * cos;
                    re[b] = re[a] - r;
                    im[b] = im[a] - i;
                    re[a] += r;
                    im[a] += i
                }
            }
            span *= 2
        }
        for y in 0..H {
            let mel = |h: f64| 2595. * (1. + h / 700.).log10();
            let hz = 700. * (10f64.powf(mel(20000.) * y as f64 / (H - 1) as f64 / 2595.) - 1.);
            let k = (hz * N as f64 / audio.rate as f64).round() as usize;
            let db = 20. * (re[k].hypot(im[k]) / (N as f64 / 4.)).log10();
            img[(H - 1 - y) * W + x] = ((db + 90.) / 90. * 255.).clamp(0., 255.) as u8
        }
    }
    encode(&img)
}
