use crate::{lang::*, Result};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::TAU,
    io::Write,
    path::Path,
};

pub type Frame = [f64; 2];
type Lanes<'a> = BTreeMap<&'a str, Vec<Hit>>;
pub struct Render {
    pub samples: Vec<Frame>,
    pub rate: u32,
}
pub(crate) struct Hit {
    pub start: usize,
    pub end: usize,
    pub note: i32,
    pub vel: f64,
    seed: u64,
}
struct Plan<'a> {
    project: &'a Project,
    sections: &'a [Section],
    owners: BTreeMap<&'a str, &'a str>,
    last: u32,
}
impl<'a> Plan<'a> {
    fn new(s: &'a Score) -> Result<Self> {
        let project = s.project.as_ref().ok_or("missing project")?;
        let sections = s
            .playlist
            .as_deref()
            .filter(|v| !v.is_empty())
            .ok_or("missing playlist sections")?;
        let mut owners = BTreeMap::new();
        for (bus, inputs) in &s.buses {
            if s.channels.contains_key(bus) || bus == "master" {
                return Err(format!("reserved or duplicate bus {bus}"));
            }
            for input in inputs {
                if !s.channels.contains_key(input) {
                    return Err(format!("bus {bus}: expected channel, got {input}"));
                }
                if owners.insert(input.as_str(), bus.as_str()).is_some() {
                    return Err(format!("multiple routes from {input}"));
                }
            }
        }
        if s.channels.contains_key("master") {
            return Err("reserved channel master".into());
        }
        for key in s.mixer.keys() {
            if key != "master" && !s.channels.contains_key(key) && !s.buses.contains_key(key) {
                return Err(format!("unknown mixer insert {key}"));
            }
        }
        for (name, p) in &s.patterns {
            for lane in &p.lanes {
                if !s.channels.contains_key(lane) {
                    return Err(format!("pattern {name}: unknown channel {lane}"));
                }
            }
            for event in &p.events {
                match event.when {
                    Time::Position(_, beat) if beat > project.meter.0 => {
                        return Err(format!("beat outside meter in {name}"))
                    }
                    Time::Grid(t, _)
                        if t >= p.bars as f64 * project.meter.0 as f64 / project.meter.1 as f64 =>
                    {
                        return Err(format!("step outside pattern {name}"))
                    }
                    _ => (),
                }
            }
        }
        let mut last = 0;
        let mut names = BTreeSet::new();
        for section in sections {
            if section.first <= last || section.first > section.last || !names.insert(&section.name)
            {
                return Err(format!(
                    "invalid section order, range or name: {}",
                    section.name
                ));
            }
            for name in &section.patterns {
                if !s.patterns.contains_key(name) {
                    return Err(format!("unknown pattern {name}"));
                }
            }
            last = section.last
        }
        Ok(Self {
            project,
            sections,
            owners,
            last,
        })
    }
    fn range(&self, range: Option<&str>) -> Result<(u32, u32)> {
        match range {
            None => Ok((1, self.last)),
            Some(r) if r.starts_with("section:") => self
                .sections
                .iter()
                .find(|s| s.name == r[8..])
                .map(|s| (s.first, s.last))
                .ok_or_else(|| format!("unknown {r}")),
            Some(r) => {
                let (a, b) = r
                    .strip_prefix("bar(")
                    .and_then(|s| s.strip_suffix(')'))
                    .and_then(|s| s.split_once(".."))
                    .ok_or("expected section:name or bar(first..last)")?;
                let first = a.parse().map_err(|_| "invalid first bar")?;
                let last = b.parse().map_err(|_| "invalid last bar")?;
                if first == 0 || first > last || last > self.last {
                    return Err("bar range outside playlist".into());
                }
                Ok((first, last))
            }
        }
    }
}
fn hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn uniform(x: u64) -> f64 {
    (hash(x) >> 11) as f64 / (1u64 << 53) as f64
}
fn chain(s: &Score, name: &str, frames: &mut [Frame]) {
    if let Some(fx) = s.mixer.get(name) {
        for op in fx {
            for frame in &mut *frames {
                match *op {
                    Fx::Gain(g) => {
                        frame[0] *= g;
                        frame[1] *= g
                    }
                    Fx::Pan(p) => {
                        frame[0] *= (1. - p).min(1.);
                        frame[1] *= (1. + p).min(1.)
                    }
                    Fx::Clip(g) => {
                        for x in frame {
                            *x = (*x * g).tanh()
                        }
                    }
                    Fx::Limit(g) => {
                        let peak = frame[0].abs().max(frame[1].abs());
                        if peak > g {
                            for x in frame {
                                *x *= g / peak
                            }
                        }
                    }
                }
            }
        }
    }
}
fn add(to: &mut [Frame], from: &[Frame]) {
    for (a, b) in to.iter_mut().zip(from) {
        a[0] += b[0];
        a[1] += b[1]
    }
}
fn audit(name: &str, frames: &[Frame], check_clip: bool) -> Result<()> {
    let mut sum = [0.; 2];
    for f in frames {
        for i in 0..2 {
            if !f[i].is_finite() {
                return Err(format!("mixer.{name}: non-finite sample"));
            }
            if check_clip && f[i].abs() > 1. {
                return Err(format!("mixer.{name}: sample peak exceeds 0 dBFS"));
            }
            sum[i] += f[i]
        }
    }
    if sum.iter().any(|v| v.abs() / frames.len() as f64 > 0.02) {
        return Err(format!("mixer.{name}: DC offset exceeds 0.02"));
    }
    Ok(())
}
pub fn render(s: &Score, target: &str, range: Option<&str>, strict: bool) -> Result<Render> {
    let plan = Plan::new(s)?;
    let p = plan.project;
    let target = target.strip_prefix("mixer.").ok_or("expected mixer.name")?;
    if target != "master" && !s.channels.contains_key(target) && !s.buses.contains_key(target) {
        return Err(format!("unknown insert {target}"));
    }
    let (first, last) = plan.range(range)?;
    let rate = p.rate as f64;
    let frame = |sec: f64| (sec * rate).round() as usize;
    let begin = frame((first - 1) as f64 * p.bar());
    let end = frame(last as f64 * p.bar());
    let len = end - begin;
    if len > 16_000_000 {
        return Err("render exceeds 16 million frames; select a shorter range".into());
    }
    let lanes = schedule(s, &plan, begin, end);
    mix(s, &plan, lanes, target, begin, end, strict)
}
fn schedule<'a>(
    s: &'a Score,
    plan: &Plan,
    begin: usize,
    end: usize,
) -> BTreeMap<&'a str, Vec<Hit>> {
    let p = plan.project;
    let frame = |sec: f64| (sec * p.rate as f64).round() as usize;
    let mut lanes: BTreeMap<&str, Vec<Hit>> = BTreeMap::new();
    let mut seed = 0u64;
    for sec in plan.sections {
        let stop = frame(sec.last as f64 * p.bar());
        for name in &sec.patterns {
            let pattern = &s.patterns[name];
            for bar in (sec.first..=sec.last).step_by(pattern.bars as usize) {
                let base = (bar - 1) as f64 * p.bar();
                for e in &pattern.events {
                    seed += 1;
                    if uniform(seed) >= e.chance {
                        continue;
                    }
                    let t = match e.when {
                        Time::Grid(t, odd) => {
                            (t + if odd { p.swing / 32. } else { 0. }) * 240. / p.bpm
                        }
                        Time::Position(b, n) => {
                            (b - 1) as f64 * p.bar()
                                + (n - 1) as f64 * 240. / p.bpm / p.meter.1 as f64
                        }
                    };
                    let start = frame(base + t);
                    let v = &s.channels[&e.lane];
                    let dur = match v.kind.as_str() {
                        "sampler" => v.decay / 2f64.powf((e.pitch - 36) as f64 / 12.),
                        "kick" | "808" | "closed_hat" | "snare" => v.decay,
                        _ => e.duration * 240. / p.bpm,
                    };
                    let finish = (start + frame(dur)).min(stop);
                    if finish > begin && start < end && finish > start {
                        lanes.entry(&e.lane).or_default().push(Hit {
                            start,
                            end: finish,
                            note: e.pitch,
                            vel: e.vel,
                            seed,
                        })
                    }
                }
            }
        }
    }
    lanes
}
pub(crate) fn timeline<'a>(s: &'a Score, range: Option<&str>) -> Result<(usize, usize, Lanes<'a>)> {
    let plan = Plan::new(s)?;
    let (first, last) = plan.range(range)?;
    let boundary =
        |bars: u32| (bars as f64 * plan.project.bar() * plan.project.rate as f64).round() as usize;
    let begin = boundary(first - 1);
    let end = boundary(last);
    Ok((begin, end, schedule(s, &plan, begin, end)))
}
fn mix(
    s: &Score,
    plan: &Plan,
    lanes: BTreeMap<&str, Vec<Hit>>,
    target: &str,
    begin: usize,
    end: usize,
    strict: bool,
) -> Result<Render> {
    let p = plan.project;
    let rate = p.rate as f64;
    let len = end - begin;
    let mut mix = vec![[0.; 2]; len];
    // Sum one bus at a time to keep scratch space independent of channel count.
    for bus in std::iter::once("").chain(s.buses.keys().map(String::as_str)) {
        let mut group = vec![[0.; 2]; len];
        for (name, v) in &s.channels {
            if plan.owners.get(name.as_str()).copied().unwrap_or("") != bus {
                continue;
            }
            if target != "master" && target != bus && target != name {
                continue;
            }
            let mut track = vec![[0.; 2]; len];
            if let Some(hits) = lanes.get(name.as_str()) {
                for h in hits {
                    let hz = 440. * 2f64.powf((h.note - 69) as f64 / 12.);
                    if let Some(sample) = &v.sample {
                        let step =
                            sample.rate as f64 / rate * 2f64.powf((h.note - 36) as f64 / 12.);
                        for i in h.start.max(begin)..h.end.min(end) {
                            let f = sample.frame((i - h.start) as f64 * step);
                            for c in 0..2 {
                                track[i - begin][c] += f[c] * h.vel
                            }
                        }
                        continue;
                    }
                    for i in h.start.max(begin)..h.end.min(end) {
                        let age = i - h.start;
                        let t = age as f64 / rate;
                        let phase = t * hz;
                        let noise = || uniform(hash(h.seed) ^ age as u64) * 2. - 1.;
                        let dur = (h.end - h.start) as f64 / rate;
                        let envelope = match v.kind.as_str() {
                            "sine" | "tri" | "pulse" | "saw" => {
                                (t / 0.004).min(1.) * ((dur - t) / 0.012).min(1.)
                            }
                            _ => (-6. * t / v.decay).exp() * ((dur - t) / 0.002).min(1.),
                        };
                        let x = match v.kind.as_str() {
                            "kick" => (TAU * (50. * t + 2. * (1. - (-48. * t).exp()))).sin(),
                            "808" => (TAU * (phase + 0.8 * (1. - (-60. * t).exp()))).sin(),
                            "snare" => 0.75 * noise() + 0.25 * (TAU * 185. * t).sin(),
                            "closed_hat" => noise(),
                            "sine" => (TAU * phase).sin(),
                            "tri" => 1. - 4. * (phase.fract() - 0.5).abs(),
                            "saw" => 2. * phase.fract() - 1.,
                            _ => {
                                if phase.fract() < 0.5 {
                                    1.
                                } else {
                                    -1.
                                }
                            }
                        };
                        let sample = x * envelope * h.vel * 0.22;
                        track[i - begin][0] += sample;
                        track[i - begin][1] += sample;
                    }
                }
            }
            chain(s, name, &mut track);
            if strict {
                audit(name, &track, false)?
            }
            if target == name {
                return Ok(Render {
                    samples: track,
                    rate: p.rate,
                });
            }
            add(&mut group, &track)
        }
        chain(s, bus, &mut group);
        if strict && !bus.is_empty() {
            audit(bus, &group, false)?
        }
        if bus == target {
            return Ok(Render {
                samples: group,
                rate: p.rate,
            });
        }
        add(&mut mix, &group)
    }
    chain(s, "master", &mut mix);
    let result = Render {
        samples: mix,
        rate: p.rate,
    };
    if strict {
        audit("master", &result.samples, p.strict_clip)?;
        if p.strict_clip && result.loudness()?.2 > 1.0 {
            return Err("master true peak exceeds 0 dBFS".into());
        }
    }
    Ok(result)
}
impl Render {
    /// RMS energy after parallel octave-band style bandpass filters. Each
    /// biquad's -3 dB edges are prewarped to the named frequencies.
    fn spectrum(&self) -> Value {
        let mut values = serde_json::Map::new();
        for (key, low, high) in [
            ("sub_20_60", 20., 60.),
            ("bass_60_250", 60., 250.),
            ("low_mid_250_500", 250., 500.),
            ("mid_500_2k", 500., 2000.),
            ("high_mid_2k_6k", 2000., 6000.),
            ("air_6k_20k", 6000., 20000.),
        ] {
            let prewarp = |hz: f64| (std::f64::consts::PI * hz / self.rate as f64).tan();
            let l = prewarp(low);
            let h = prewarp(high);
            let bw = h - l;
            let center = l * h;
            let norm = 1. + bw + center;
            let b = bw / norm;
            let a1 = 2. * (center - 1.) / norm;
            let a2 = (1. - bw + center) / norm;
            let mut z1 = [0.; 2];
            let mut z2 = [0.; 2];
            let mut energy = 0.;
            for frame in &self.samples {
                for c in 0..2 {
                    let y = b * frame[c] + z1[c];
                    z1[c] = z2[c] - a1 * y;
                    z2[c] = -b * frame[c] - a2 * y;
                    energy += y * y
                }
            }
            values.insert(
                key.into(),
                json!(10. * (energy / (2. * self.samples.len() as f64)).log10()),
            );
        }
        Value::Object(values)
    }
    fn loudness(&self) -> Result<(f64, f64, f64)> {
        use ebur128::{EbuR128, Mode};
        let measure = || -> std::result::Result<_, ebur128::Error> {
            let mut meter = EbuR128::new(2, self.rate, Mode::I | Mode::S | Mode::TRUE_PEAK)?;
            let mut short = f64::NEG_INFINITY;
            for frames in self.samples.chunks(self.rate as usize / 10) {
                meter.add_frames_f64(frames.as_flattened())?;
                short = short.max(meter.loudness_shortterm()?)
            }
            Ok((
                meter.loudness_global()?,
                short,
                meter.true_peak(0)?.max(meter.true_peak(1)?),
            ))
        };
        measure().map_err(|e| e.to_string())
    }
    pub fn metrics(&self, target: &str) -> Result<Value> {
        let mut peak: f64 = 0.;
        let mut power = [0.; 2];
        let mut cross = 0.;
        for f in &self.samples {
            for i in 0..2 {
                peak = peak.max(f[i].abs());
                power[i] += f[i] * f[i]
            }
            cross += f[0] * f[1]
        }
        let n = self.samples.len() as f64;
        let rms = ((power[0] + power[1]) / (2. * n)).sqrt();
        let corr = cross / (power[0] * power[1]).sqrt();
        let (integrated, short, true_peak) = self.loudness()?;
        Ok(json!({
            "ok":true,"target":target,"duration_sec":n/self.rate as f64,
            "integrated_lufs":integrated,"short_term_max_lufs":short,
            "true_peak_dbfs":20.*true_peak.log10(),"sample_peak_dbfs":20.*peak.log10(),
            "rms_dbfs":20.*rms.log10(),"crest_factor_db":20.*(peak/rms).log10(),
            "stereo_correlation":corr,"spectrum_db":self.spectrum(),
            "warnings":if rms<0.0001{vec!["silent or below -80 dBFS RMS"]}else if corr<0.{vec!["negative stereo correlation"]}else{vec![]}
        }))
    }
    pub fn wav(&self, path: &Path, bits: u16) -> Result<()> {
        if ![16, 24, 32].contains(&bits) {
            return Err("expected 16, 24 or 32 bit PCM".into());
        }
        let block = bits / 4;
        let size = self.samples.len() as u32 * block as u32;
        let write = || -> std::io::Result<()> {
            let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
            f.write_all(b"RIFF")?;
            f.write_all(&(36 + size).to_le_bytes())?;
            f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
            f.write_all(&self.rate.to_le_bytes())?;
            f.write_all(&(self.rate * block as u32).to_le_bytes())?;
            f.write_all(&block.to_le_bytes())?;
            f.write_all(&bits.to_le_bytes())?;
            f.write_all(b"data")?;
            f.write_all(&size.to_le_bytes())?;
            let scale = (1u64 << (bits - 1)) as f64;
            for frame in &self.samples {
                for &x in frame {
                    let value = (x * scale).round().clamp(-scale, scale - 1.) as i32;
                    f.write_all(&value.to_le_bytes()[..bits as usize / 8])?
                }
            }
            f.flush()
        };
        write().map_err(|e| format!("{}: {e}", path.display()))
    }
}
