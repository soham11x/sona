use crate::Result;
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub struct Score {
    pub project: Option<Project>,
    pub channels: BTreeMap<String, Voice>,
    pub patterns: BTreeMap<String, Pattern>,
    pub buses: BTreeMap<String, Vec<String>>,
    pub mixer: BTreeMap<String, Vec<Fx>>,
    pub playlist: Option<Vec<Section>>,
}
#[derive(Clone)]
pub struct Project {
    pub bpm: f64,
    pub meter: (u32, u32),
    pub rate: u32,
    pub swing: f64,
    pub strict: bool,
    pub strict_clip: bool,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            bpm: 120.,
            meter: (4, 4),
            rate: 44100,
            swing: 0.,
            strict: true,
            strict_clip: true,
        }
    }
}
impl Project {
    pub fn bar(&self) -> f64 {
        240. / self.bpm * self.meter.0 as f64 / self.meter.1 as f64
    }
}
#[derive(Clone)]
pub struct Voice {
    pub sample: Option<std::sync::Arc<crate::sample::Sample>>,
    pub kind: String,
    pub decay: f64,
}
#[derive(Clone)]
pub enum Fx {
    Gain(f64),
    Pan(f64),
    Clip(f64),
    Limit(f64),
}
#[derive(Clone)]
pub struct Section {
    pub name: String,
    pub first: u32,
    pub last: u32,
    pub patterns: Vec<String>,
}
#[derive(Clone)]
pub struct Pattern {
    pub bars: u32,
    pub events: Vec<Event>,
    pub lanes: Vec<String>,
}
#[derive(Clone)]
pub enum Time {
    Grid(f64, bool),
    Position(u32, u32),
}
#[derive(Clone)]
pub struct Event {
    pub lane: String,
    pub when: Time,
    pub duration: f64,
    pub pitch: i32,
    pub vel: f64,
    pub chance: f64,
}

struct Parser<'a> {
    tokens: Vec<(&'a str, usize)>,
    at: usize,
}
fn tokenize(source: &str) -> Result<Parser<'_>> {
    let mut tokens = Vec::new();
    let mut i = 0;
    let b = source.as_bytes();
    let punct = b"{}()[]:=,|@*?";
    while i < b.len() {
        let start = i;
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if source[i..].starts_with("//") {
            i += source[i..].find('\n').unwrap_or(b.len() - i);
            continue;
        }
        if source[i..].starts_with("/*") {
            i += source[i + 2..].find("*/").ok_or("unterminated comment")? + 4;
            continue;
        }
        if b[i] == b'"' {
            i += source[i + 1..].find('"').ok_or("unterminated string")? + 2
        } else if punct.contains(&b[i]) {
            i += 1
        } else {
            while i < b.len()
                && !b[i].is_ascii_whitespace()
                && !punct.contains(&b[i])
                && b[i] != b'"'
                && !b[i..].starts_with(b"//")
                && !b[i..].starts_with(b"/*")
            {
                i += 1
            }
        }
        tokens.push((&source[start..i], start));
    }
    Ok(Parser { tokens, at: 0 })
}
fn number(s: &str, lo: f64, hi: f64) -> Result<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|v| (lo..=hi).contains(v))
        .ok_or_else(|| format!("expected number in {lo}..{hi}, got {s}"))
}
fn integer(s: &str, max: u32) -> Result<u32> {
    s.parse::<u32>()
        .ok()
        .filter(|v| *v > 0 && *v <= max)
        .ok_or_else(|| format!("invalid positive integer: {s}"))
}
fn unit<'a>(s: &'a str, u: &str) -> Result<&'a str> {
    s.strip_suffix(u)
        .ok_or_else(|| format!("expected {u} on {s}"))
}
fn pair<'a>(s: &'a str, sep: &str) -> Result<(&'a str, &'a str)> {
    s.split_once(sep)
        .ok_or_else(|| format!("expected {sep} in {s}"))
}
fn fraction(s: &str) -> Result<f64> {
    let (s, mul) = if let Some(v) = s.strip_suffix('t') {
        (v, 2. / 3.)
    } else if let Some(v) = s.strip_suffix('d') {
        (v, 1.5)
    } else {
        (s, 1.)
    };
    let (a, b) = pair(s, "/")?;
    Ok(integer(a, 256)? as f64 / integer(b, 256)? as f64 * mul)
}
fn pitch(s: &str) -> Result<i32> {
    let base = match s.as_bytes().first() {
        Some(b'C') => 0,
        Some(b'D') => 2,
        Some(b'E') => 4,
        Some(b'F') => 5,
        Some(b'G') => 7,
        Some(b'A') => 9,
        Some(b'B') => 11,
        _ => return Err(format!("invalid note {s}")),
    };
    let rest = &s[1..];
    let (rest, offset) = if let Some(v) = rest.strip_prefix('#') {
        (v, 1)
    } else if let Some(v) = rest.strip_prefix('b') {
        (v, -1)
    } else {
        (rest, 0)
    };
    let octave = rest
        .parse::<i8>()
        .map_err(|_| format!("invalid octave {s}"))? as i32;
    let n = (octave + 1) * 12 + base + offset;
    if !(0..128).contains(&n) {
        return Err(format!("note out of range {s}"));
    }
    Ok(n)
}
fn insert<T>(map: &mut BTreeMap<String, T>, key: String, value: T) -> Result<()> {
    if map.insert(key.clone(), value).is_some() {
        Err(format!("duplicate declaration {key}"))
    } else {
        Ok(())
    }
}
impl<'a> Parser<'a> {
    fn peek(&self) -> &'a str {
        self.tokens.get(self.at).map_or("", |t| t.0)
    }
    fn next(&mut self) -> Result<&'a str> {
        let v = self.peek();
        if v.is_empty() {
            return Err("unexpected end of score".into());
        }
        self.at += 1;
        Ok(v)
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.peek() == s {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(format!("expected {s}, found '{}'", self.peek()))
        }
    }
    fn id(&mut self) -> Result<String> {
        let s = self.next()?;
        if s.bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_alphabetic() || b == b'_' || (i > 0 && b.is_ascii_digit()))
        {
            Ok(s.into())
        } else {
            Err(format!("invalid identifier {s}"))
        }
    }
    fn list(&mut self, end: &str) -> Result<Vec<String>> {
        let mut v = vec![self.id()?];
        while self.eat(",") {
            v.push(self.id()?)
        }
        self.need(end)?;
        Ok(v)
    }
    fn project(&mut self) -> Result<Project> {
        if !self.next()?.starts_with('"') {
            return Err("expected quoted project title".into());
        }
        self.need("{")?;
        let mut p = Project::default();
        while !self.eat("}") {
            let key = self.next()?;
            self.need(":")?;
            let v = self.next()?;
            match key {
                "bpm" => p.bpm = number(v, 30., 600.)?,
                "meter" => {
                    let (a, b) = pair(v, "/")?;
                    p.meter = (integer(a, 64)?, integer(b, 64)?)
                }
                "sample_rate" => {
                    p.rate = integer(v, 96000)?;
                    if ![44100, 48000, 88200, 96000].contains(&p.rate) {
                        return Err("unsupported sample rate".into());
                    }
                }
                "strict" => p.strict = v.parse().map_err(|_| "expected boolean")?,
                "strict_clip" => p.strict_clip = v.parse().map_err(|_| "expected boolean")?,
                "swing" => p.swing = number(unit(v, "%")?, 0., 100.)? / 100.,
                _ => return Err(format!("unknown project property {key}")),
            }
        }
        Ok(p)
    }
    fn voice(&mut self) -> Result<Voice> {
        let generator = self.next()?;
        if generator == "sampler" {
            self.need("(")?;
            let file = self
                .next()?
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or("expected quoted WAV path")?;
            self.need(")")?;
            let sample = crate::sample::Sample::load(std::path::Path::new(file))?;
            return Ok(Voice {
                kind: "sampler".into(),
                decay: sample.frames.len() as f64 / sample.rate as f64,
                sample: Some(std::sync::Arc::new(sample)),
            });
        }
        let mut kind = match generator {
            "drum_synth" => "kick",
            "va_synth" => "sine",
            _ => return Err(format!("unknown generator {generator}")),
        };
        let mut decay = 0.2;
        self.need("(")?;
        if !self.eat(")") {
            loop {
                let key = self.next()?;
                self.need(":")?;
                let v = self.next()?;
                match (generator, key, v) {
                    ("drum_synth", "type", "kick" | "808" | "snare" | "closed_hat")
                    | ("va_synth", "wave", "sine" | "saw" | "tri" | "pulse") => kind = v,
                    ("drum_synth", "decay", _) => {
                        decay = if let Some(ms) = v.strip_suffix("ms") {
                            number(ms, 1., 10000.)? / 1000.
                        } else {
                            number(unit(v, "s")?, 0.001, 10.)?
                        }
                    }
                    _ => return Err(format!("unsupported {generator} setting {key}: {v}")),
                }
                if self.eat(")") {
                    break;
                }
                self.need(",")?
            }
        }
        Ok(Voice {
            sample: None,
            kind: kind.into(),
            decay,
        })
    }
    fn steps(&mut self, p: &mut Pattern) -> Result<()> {
        self.need("(")?;
        let grid = fraction(self.next()?)?;
        self.need(")")?;
        self.need("{")?;
        while !self.eat("}") {
            let lane = self.id()?;
            p.lanes.push(lane.clone());
            self.need(":")?;
            let mut i = 0;
            loop {
                if self.eat("|") {
                    continue;
                }
                if self.tokens.get(self.at + 1).map(|v| v.0) == Some(":") || self.peek() == "}" {
                    break;
                }
                let hit = self.next()?;
                let mut vel = match hit {
                    "X" => 1.,
                    "x" => 0.8,
                    "o" => 0.4,
                    "." => 0.,
                    _ => return Err(format!("invalid step {hit}")),
                };
                let mut rolls = 1;
                let mut chance = 1.;
                loop {
                    if self.eat("*") {
                        rolls = integer(self.next()?, 64)?
                    } else if self.eat("@") {
                        vel = number(self.next()?, 0., 1.)?
                    } else if self.eat("?") {
                        chance = number(self.next()?, 0., 1.)?
                    } else {
                        break;
                    }
                }
                if hit != "." {
                    for r in 0..rolls {
                        p.events.push(Event {
                            lane: lane.clone(),
                            when: Time::Grid(
                                (i as f64 + r as f64 / rolls as f64) * grid,
                                i % 2 == 1,
                            ),
                            duration: grid / rolls as f64,
                            pitch: 36,
                            vel,
                            chance,
                        })
                    }
                }
                i += 1;
            }
            if i == 0 {
                return Err(format!("empty lane {lane}"));
            }
        }
        Ok(())
    }
    fn notes(&mut self, p: &mut Pattern) -> Result<()> {
        self.need("(")?;
        if self.peek() == "channel" && self.tokens.get(self.at + 1).map(|v| v.0) == Some(":") {
            self.at += 2
        }
        let lane = self.id()?;
        p.lanes.push(lane.clone());
        self.need(")")?;
        self.need("{")?;
        while !self.eat("}") {
            let chord = self.eat("[");
            let mut pitches = vec![pitch(self.next()?)?];
            if chord {
                while self.eat(",") {
                    pitches.push(pitch(self.next()?)?)
                }
                self.need("]")?
            }
            self.need("@")?;
            let (b, n) = pair(self.next()?, ".")?;
            let when = Time::Position(integer(b, p.bars)?, integer(n, 64)?);
            self.need(":")?;
            let duration = fraction(self.next()?)?;
            let vel = if self.eat("(") {
                self.need("vel")?;
                self.need(":")?;
                let v = number(self.next()?, 0., 1.)?;
                self.need(")")?;
                v
            } else {
                0.8
            };
            for pitch in pitches {
                p.events.push(Event {
                    lane: lane.clone(),
                    when: when.clone(),
                    duration,
                    pitch,
                    vel,
                    chance: 1.,
                })
            }
        }
        Ok(())
    }
    fn score(&mut self) -> Result<Score> {
        let mut s = Score::default();
        while !self.peek().is_empty() {
            match self.next()? {
                "project" => {
                    if s.project.is_some() {
                        return Err("duplicate project".into());
                    }
                    s.project = Some(self.project()?)
                }
                "channel" => {
                    let id = self.id()?;
                    self.need("=")?;
                    insert(&mut s.channels, id, self.voice()?)?
                }
                "bus" => {
                    let id = self.id()?;
                    self.need("=")?;
                    self.need("[")?;
                    insert(&mut s.buses, id, self.list("]")?)?
                }
                "pattern" => {
                    let id = self.id()?;
                    self.need("(")?;
                    self.need("len")?;
                    self.need(":")?;
                    let bars = integer(unit(self.next()?, "bar")?, 4096)?;
                    self.need(")")?;
                    self.need("{")?;
                    let mut p = Pattern {
                        bars,
                        events: vec![],
                        lanes: vec![],
                    };
                    while !self.eat("}") {
                        match self.next()? {
                            "step" => self.steps(&mut p)?,
                            "notes" => self.notes(&mut p)?,
                            v => return Err(format!("unknown pattern block {v}")),
                        }
                    }
                    insert(&mut s.patterns, id, p)?
                }
                "playlist" => {
                    if s.playlist.is_some() {
                        return Err("duplicate playlist".into());
                    }
                    self.need("{")?;
                    let mut sections = vec![];
                    while !self.eat("}") {
                        self.need("section")?;
                        let name = self.id()?;
                        self.need("(")?;
                        self.need("bars")?;
                        self.need(":")?;
                        let (a, b) = pair(self.next()?, "..")?;
                        let first = integer(a, 65535)?;
                        let last = integer(b, 65535)?;
                        self.need(")")?;
                        self.need("{")?;
                        sections.push(Section {
                            name,
                            first,
                            last,
                            patterns: self.list("}")?,
                        })
                    }
                    s.playlist = Some(sections)
                }
                v if v.starts_with("mixer.") => {
                    let mut chain = vec![];
                    self.need("|")?;
                    loop {
                        let fx = self.next()?;
                        self.need("(")?;
                        let stage = match fx {
                            "gain" => Fx::Gain(db(self.next()?, "dB")?),
                            "pan" => Fx::Pan(number(self.next()?, -1., 1.)?),
                            "soft_clip" => {
                                self.need("drive")?;
                                self.need(":")?;
                                Fx::Clip(db(self.next()?, "dB")?)
                            }
                            "limiter" => {
                                self.need("ceiling")?;
                                self.need(":")?;
                                let ceiling = db(self.next()?, "dBFS")?;
                                if ceiling > 1. {
                                    return Err("positive limiter ceiling".into());
                                }
                                Fx::Limit(ceiling)
                            }
                            _ => return Err(format!("unknown effect {fx}")),
                        };
                        self.need(")")?;
                        chain.push(stage);
                        if !self.eat("|") {
                            break;
                        }
                    }
                    insert(&mut s.mixer, v[6..].into(), chain)?
                }
                v => return Err(format!("unknown declaration {v}")),
            }
        }
        Ok(s)
    }
}
fn db(s: &str, u: &str) -> Result<f64> {
    Ok(10f64.powf(number(unit(s, u)?, -120., 36.)? / 20.))
}
pub fn parse(source: &str) -> Result<Score> {
    let mut p = tokenize(source)?;
    p.score().map_err(|e| {
        let offset = p.tokens.get(p.at.saturating_sub(1)).map_or(0, |t| t.1);
        format!(
            "line {}: {e}",
            source[..offset].bytes().filter(|b| *b == b'\n').count() + 1
        )
    })
}
impl Score {
    pub fn strict(&self) -> bool {
        self.project.as_ref().is_none_or(|project| project.strict)
    }

    pub fn overlay(&mut self, other: Score) {
        if other.project.is_some() {
            self.project = other.project
        }
        if other.playlist.is_some() {
            self.playlist = other.playlist
        }
        self.channels.extend(other.channels);
        self.patterns.extend(other.patterns);
        self.buses.extend(other.buses);
        self.mixer.extend(other.mixer);
    }
}
