use serde::Deserialize;
use std::fmt;

#[derive(Deserialize)]
pub struct Config {
    pub run: Run,
    #[serde(rename = "dataset")]
    pub datasets: Vec<Dataset>,
    #[serde(default)]
    pub sweep: Sweep,
    #[serde(rename = "encoder")]
    pub encoders: Vec<EncoderCfg>,
}

#[derive(Deserialize)]
pub struct Run {
    pub id: String,
    /// TOTAL thread budget. Each encode gets threads / dispatch (the libaom/ravif/maroontree thread count).
    /// Timing headline = 1 thread, dispatch 1.
    #[serde(default = "one")]
    pub threads: usize,
    #[serde(default = "three")]
    pub repeats: usize,
    #[serde(default)]
    pub warmup: usize,
    /// encodes run concurrently (1 = sequential, clean timing; 0 = as many as `threads`). Must be <= threads: an
    /// encode never gets less than 1 thread. CLI `--dispatch` overrides.
    /// >1 makes timings unreliable (shared cores, memory bandwidth): rows are marked with `dispatch`.
    #[serde(default = "one")]
    pub dispatch: usize,
}

#[derive(Deserialize)]
pub struct Dataset {
    pub path: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// first N images (sorted by path); for smoke runs
    pub limit: Option<usize>,
}

#[derive(Deserialize, Default)]
pub struct Sweep {
    pub quality: Vec<u8>,
}

#[derive(Deserialize)]
pub struct EncoderCfg {
    /// maroontree | ravif | cjxl (libjxl CLI, "jxl (cjxl)") | jixel (in process, "jxl (jixel)") | avifenc (the avifenc CLI, shown as "libaom (avifenc)") | libaom (in-process libaom-bridge, shown
    /// as "libaom (jixelli)", no lossless)
    pub name: String,
    /// distinguishes tuned variants, defaults to `name`
    pub label: Option<String>,
    /// numbers for ravif/avifenc/libaom, fast|medium|slow|extraslow for maroontree
    pub speeds: Vec<SpeedVal>,
    /// gray | 444 | 420 (gray only runs on grayscale sources)
    pub profiles: Vec<String>,
    #[serde(default)]
    pub extra_args: Vec<String>,
    /// on gray sources skip the non-gray profiles of this entry (libaom: gray is its own 4:0:0 encode, 444 on a gray source is a separate curve)
    #[serde(default)]
    pub dedupe_gray: bool,
    /// output bit depths to encode, 8 | 10 | 12 (default [8]). 8-bit sources are scaled up; decoding is always compared at 8-bit.
    /// ravif has no 12-bit. Never run unless listed: nothing is added to existing configs.
    #[serde(default = "eight")]
    pub depths: Vec<u8>,
    /// overrides [sweep].quality (quality knobs are not comparable across encoders)
    pub quality: Option<Vec<u8>>,
}

impl EncoderCfg {
    /// the name results are filed under: the explicit `label`, else a display name that tells the two libaom
    /// arms apart
    pub fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| {
            match self.name.as_str() {
                "avifenc" => "libaom (avifenc)",
                "cjxl" => "jxl (cjxl)",
                "jixel" => "jxl (jixel)",
                "libaom" => "libaom (jixelli)",
                other => other,
            }
            .to_string()
        })
    }
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum SpeedVal {
    N(u8),
    S(String),
}

impl fmt::Display for SpeedVal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SpeedVal::N(n) => write!(f, "{n}"),
            SpeedVal::S(s) => write!(f, "{s}"),
        }
    }
}

fn eight() -> Vec<u8> {
    vec![8]
}

fn one() -> usize {
    1
}
fn three() -> usize {
    3
}

#[cfg(test)]
mod tests {
    /// every shipped config must parse (checked here instead of by launching a benchmark)
    #[test]
    fn all_configs_parse() {
        for e in std::fs::read_dir("configs").unwrap() {
            let p = e.unwrap().path();
            let s = std::fs::read_to_string(&p).unwrap();
            toml::from_str::<super::Config>(&s).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        }
    }
}
