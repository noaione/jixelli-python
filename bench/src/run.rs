use crate::config::Config;
use crate::encode::{self, Params, Profile};
use crate::metrics::{self, Scores};
use crate::source::{self, Item};
use anyhow::Result;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

struct Job {
    label: String,
    encoder: String,
    profile: Profile,
    speed: String,
    quality: u8,
    depth: u8,
    extra: Vec<String>,
    dedupe_gray: bool,
}

impl Job {
    /// identity of one result; labels must be unique per distinct settings (checked at startup)
    fn key(&self, it: &Item) -> String {
        format!(
            "{}/{}|{}|{}|{}|{}|q{}",
            it.dataset,
            it.name,
            self.label,
            self.profile.name(),
            self.speed,
            self.depth,
            self.quality
        )
    }
}

/// Written to encodes.jsonl the moment an encode finishes (phase 1), read back by phase 2 and by resume.
#[derive(Serialize, Deserialize, Clone)]
struct EncRec {
    key: String,
    dataset: String,
    image: String,
    encoder: String,
    profile: String,
    speed: String,
    depth: u8,
    quality: u8,
    avif: PathBuf,
    bytes: usize,
    enc_ms: Vec<f64>,
    /// concurrent encodes while this was timed; >1 = timing not clean
    dispatch: usize,
    /// threads this encode got (= total threads / dispatch)
    #[serde(default)]
    threads: usize,
    error: Option<String>,
}

#[derive(Serialize)]
struct Row<'a> {
    run: &'a str,
    dataset: &'a str,
    image: &'a str,
    w: usize,
    h: usize,
    tags: &'a [String],
    source_gray: bool,
    encoder: &'a str,
    profile: &'a str,
    speed: &'a str,
    quality: u8,
    depth: u8,
    bytes: usize,
    bpp: f64,
    enc_ms: &'a [f64],
    enc_ms_med: f64,
    dispatch: usize,
    threads: usize,
    dec_ms: Option<f64>,
    #[serde(flatten)]
    scores: Scores,
    error: Option<String>,
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    s.get(s.len() / 2).copied().unwrap_or(f64::NAN)
}

/// Append one JSON line and flush, so a killed run loses at most the in-flight work.
fn append<T: Serialize>(f: &Mutex<std::fs::File>, v: &T) -> Result<()> {
    let mut f = f.lock().unwrap();
    writeln!(f, "{}", serde_json::to_string(v)?)?;
    f.flush()?;
    Ok(())
}

fn read_jsonl<T: for<'de> Deserialize<'de>>(p: &Path) -> Vec<T> {
    // a half-written last line (killed mid-write) is skipped, not fatal
    std::fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn open_append(p: &Path) -> Result<Mutex<std::fs::File>> {
    Ok(Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)?,
    ))
}

pub fn run(
    cfg: &Config,
    out_root: &Path,
    res_root: &Path,
    dispatch: Option<usize>,
    fresh: bool,
) -> Result<()> {
    anyhow::ensure!(
        !cfg!(debug_assertions) || std::env::var("ALLOW_DEBUG").is_ok(),
        "run with --release (timings are meaningless otherwise)"
    );
    let id = &cfg.run.id;
    let (out, res) = (out_root.join(id), res_root.join(id));
    if fresh {
        let _ = std::fs::remove_dir_all(&out);
        let _ = std::fs::remove_dir_all(&res);
    }
    for d in ["src", "enc", "dec"] {
        std::fs::create_dir_all(out.join(d))?;
    }
    std::fs::create_dir_all(&res)?;
    let mut dispatch = dispatch.unwrap_or(cfg.run.dispatch);
    let total = cfg.run.threads.max(1);
    if dispatch == 0 {
        dispatch = total;
    }
    anyhow::ensure!(
        dispatch <= total,
        "dispatch {dispatch} exceeds threads {total}: each encode needs at least 1 thread (raise [run].threads)"
    );
    let per_encode = total / dispatch;
    if !total.is_multiple_of(dispatch) {
        eprintln!(
            "note: {} of {total} threads unused ({total} / {dispatch} = {per_encode} per encode)",
            total - per_encode * dispatch
        );
    }
    // a resumed run never overwrites the first meta.json
    let meta = res.join("meta.json");
    let meta = if meta.exists() {
        res.join(format!(
            "meta.resumed-{}.json",
            std::time::UNIX_EPOCH.elapsed()?.as_secs()
        ))
    } else {
        meta
    };
    crate::meta::write(cfg, dispatch, per_encode, &meta)?;

    let mut jobs = vec![];
    for e in &cfg.encoders {
        for pr in &e.profiles {
            let profile = Profile::parse(pr)?;
            if !encode::supported(&e.name, profile) {
                continue;
            }
            for s in &e.speeds {
                for &depth in &e.depths {
                    if !encode::supported_depth(&e.name, depth) {
                        continue;
                    }
                    for &q in e.quality.as_ref().unwrap_or(&cfg.sweep.quality) {
                        jobs.push(Job {
                            label: e.label(),
                            encoder: e.name.clone(),
                            profile,
                            speed: s.to_string(),
                            quality: q,
                            depth,
                            extra: e.extra_args.clone(),
                            dedupe_gray: e.dedupe_gray,
                        });
                    }
                }
            }
        }
    }
    let mut seen = HashSet::new();
    for j in &jobs {
        let k = (&j.label, j.profile.name(), &j.speed, j.depth, j.quality);
        anyhow::ensure!(
            seen.insert(k),
            "duplicate encoder settings under label '{}': give each variant its own `label`",
            j.label
        );
    }
    let items: Vec<Item> = cfg
        .datasets
        .iter()
        .map(source::list)
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();

    // Resume state: what is already encoded (file still exists) and what is already scored.
    let enc_path = res.join("encodes.jsonl");
    let rows_path = res.join("rows.jsonl");
    let done: HashMap<String, EncRec> = read_jsonl::<EncRec>(&enc_path)
        .into_iter()
        .filter(|r| r.error.is_none() && r.avif.exists())
        .map(|r| (r.key.clone(), r))
        .collect();
    #[derive(Deserialize)]
    struct Prev {
        dataset: String,
        image: String,
        encoder: String,
        profile: String,
        speed: String,
        depth: Option<u8>,
        quality: u8,
        error: Option<String>,
    }
    let prev: Vec<Prev> = read_jsonl(&rows_path);
    let pk = |p: &Prev| {
        format!(
            "{}/{}|{}|{}|{}|{}|q{}",
            p.dataset,
            p.image,
            p.encoder,
            p.profile,
            p.speed,
            p.depth.unwrap_or(8),
            p.quality
        )
    };
    let scored: HashSet<String> = prev.iter().filter(|p| p.error.is_none()).map(pk).collect();
    let errored: HashSet<String> = prev.iter().filter(|p| p.error.is_some()).map(pk).collect();
    eprintln!(
        "{} images x up to {} jobs, dispatch {dispatch} x {per_encode} thread(s){}; {} encoded, {} scored already",
        items.len(),
        jobs.len(),
        if dispatch > 1 {
            " (timings NOT clean)"
        } else {
            ""
        },
        done.len(),
        scored.len()
    );
    let enc_f = open_append(&enc_path)?;
    let rows = open_append(&rows_path)?;

    // Per job, inline: encode (if missing) -> decode + score (if missing). Both are appended the moment they finish.
    // encoded+scored: skipped; only scoring left: score only; neither: both.
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(dispatch)
        .build()?;
    for (ii, it) in items.iter().enumerate() {
        let applicable = |j: &Job, gray: bool| {
            !((j.profile == Profile::Gray && !gray)
                || (j.dedupe_gray && gray && j.profile != Profile::Gray))
        };
        let Some(src) = source::load(&it.path)? else {
            eprintln!("skip (alpha) {}", it.name);
            continue;
        };
        let gray = src.gray.is_some();
        let pending: Vec<&Job> = jobs
            .iter()
            .filter(|j| {
                let k = j.key(it);
                applicable(j, gray) && !(done.contains_key(&k) && scored.contains(&k))
            })
            .collect();
        if pending.is_empty() {
            continue;
        }
        let tag = format!("{}__{}", it.dataset, it.name);
        let png = out.join("src").join(format!("{tag}.png"));
        let png_rgb = out.join("src").join(format!("{tag}_rgb.png"));
        if !png.exists() {
            source::write_png(&src, &png, false)?;
        }
        if gray && !png_rgb.exists() {
            source::write_png(&src, &png_rgb, true)?;
        }
        pool.install(|| {
            pending
                .par_iter()
                .enumerate()
                .try_for_each(|(n, j)| -> Result<()> {
                    let key = j.key(it);
                    let avif = out.join("enc").join(format!(
                        "{}.{}",
                        key.replace(['/', '|'], "_"),
                        encode::extension(&j.encoder)
                    ));
                    let label = format!(
                        "[{}/{}] {} {} {} {} {}bit q{} ({}/{})",
                        ii + 1,
                        items.len(),
                        it.name,
                        j.label,
                        j.profile.name(),
                        j.speed,
                        j.depth,
                        j.quality,
                        n + 1,
                        pending.len()
                    );
                    let rec = if let Some(r) = done.get(&key) {
                        r.clone()
                    } else {
                        let p = Params {
                            encoder: &j.encoder,
                            profile: j.profile,
                            speed: &j.speed,
                            quality: j.quality,
                            depth: j.depth,
                            threads: per_encode,
                            extra: &j.extra,
                        };
                        let input = if j.profile == Profile::Gray || !gray {
                            &png
                        } else {
                            &png_rgb
                        };
                        let mut ms = vec![];
                        let mut last: Result<Vec<u8>> = Err(anyhow::anyhow!("no runs"));
                        for r in 0..cfg.run.warmup + cfg.run.repeats {
                            let t = Instant::now();
                            last = encode::encode(&src, input, &avif, &p);
                            if r >= cfg.run.warmup {
                                ms.push(t.elapsed().as_secs_f64() * 1e3);
                            }
                            if last.is_err() {
                                break;
                            }
                        }
                        eprintln!(
                            "{label} enc: {}",
                            match &last {
                                Ok(b) => format!("{} B, {:.0} ms", b.len(), median(&ms)),
                                Err(e) => format!("ERR {e}"),
                            }
                        );
                        let (bytes, error) = match last {
                            Ok(b) => {
                                std::fs::write(&avif, &b)?;
                                (b.len(), None)
                            }
                            Err(e) => (0, Some(e.to_string())),
                        };
                        let rec = EncRec {
                            key: key.clone(),
                            dataset: it.dataset.clone(),
                            image: it.name.clone(),
                            encoder: j.label.clone(),
                            profile: j.profile.name().into(),
                            speed: j.speed.clone(),
                            depth: j.depth,
                            quality: j.quality,
                            avif: avif.clone(),
                            bytes,
                            enc_ms: ms,
                            dispatch,
                            threads: per_encode,
                            error,
                        };
                        append(&enc_f, &rec)?;
                        rec
                    };
                    if scored.contains(&key) || (rec.error.is_some() && errored.contains(&key)) {
                        return Ok(());
                    }
                    let (mut scores, mut dec_ms, mut error) =
                        (Scores::default(), None, rec.error.clone());
                    if error.is_none() {
                        let dpng = out
                            .join("dec")
                            .join(avif.file_name().unwrap())
                            .with_extension("png");
                        match encode::decode(&avif, &dpng) {
                            Ok((rgb, w, h, ms)) if (w, h) == (src.w, src.h) => {
                                dec_ms = Some(ms);
                                scores = metrics::score(&src, &rgb);
                            }
                            Ok((_, w, h, _)) => {
                                error =
                                    Some(format!("decoded {w}x{h}, expected {}x{}", src.w, src.h))
                            }
                            Err(err) => error = Some(err.to_string()),
                        }
                        let _ = std::fs::remove_file(&dpng);
                    }
                    append(
                        &rows,
                        &Row {
                            run: id,
                            dataset: &it.dataset,
                            image: &it.name,
                            w: src.w,
                            h: src.h,
                            tags: &it.tags,
                            source_gray: gray,
                            encoder: &rec.encoder,
                            profile: &rec.profile,
                            speed: &rec.speed,
                            quality: rec.quality,
                            depth: rec.depth,
                            bytes: rec.bytes,
                            bpp: rec.bytes as f64 * 8.0 / (src.w * src.h) as f64,
                            enc_ms: &rec.enc_ms,
                            enc_ms_med: median(&rec.enc_ms),
                            dispatch: rec.dispatch,
                            threads: rec.threads,
                            dec_ms,
                            scores,
                            error,
                        },
                    )
                })
        })?;
    }
    eprintln!("done: {}", rows_path.display());
    Ok(())
}
