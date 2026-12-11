use crate::Result;
use std::path::Path;

pub struct Sample {
    pub frames: Vec<[f64; 2]>,
    pub rate: u32,
}
impl Sample {
    pub fn load(path: &Path) -> Result<Self> {
        let mut reader =
            hound::WavReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let spec = reader.spec();
        if ![1, 2].contains(&spec.channels)
            || spec.sample_rate == 0
            || reader.duration() == 0
            || reader.duration() > 8_000_000
        {
            return Err("expected nonempty mono/stereo WAV up to 8 million frames".into());
        }
        let mut frames = Vec::with_capacity(reader.duration() as usize);
        let mut collect = |iter: &mut dyn Iterator<
            Item = std::result::Result<f64, hound::Error>,
        >|
         -> Result<()> {
            while let Some(left) = iter.next() {
                let l = left.map_err(|e| e.to_string())?;
                let r = if spec.channels == 2 {
                    iter.next()
                        .ok_or("truncated stereo sample")?
                        .map_err(|e| e.to_string())?
                } else {
                    l
                };
                if !l.is_finite() || !r.is_finite() {
                    return Err("non-finite WAV sample".into());
                }
                frames.push([l, r])
            }
            Ok(())
        };
        match spec.sample_format {
            hound::SampleFormat::Float => {
                collect(&mut reader.samples::<f32>().map(|v| v.map(f64::from)))?
            }
            hound::SampleFormat::Int => {
                let scale = 2f64.powi(spec.bits_per_sample as i32 - 1);
                collect(&mut reader.samples::<i32>().map(|v| v.map(|n| n as f64 / scale)))?
            }
        }
        Ok(Self {
            frames,
            rate: spec.sample_rate,
        })
    }
    pub fn frame(&self, position: f64) -> [f64; 2] {
        let index = position as usize;
        let Some(a) = self.frames.get(index) else {
            return [0.; 2];
        };
        let b = self.frames.get(index + 1).unwrap_or(a);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * position.fract())
    }
}
