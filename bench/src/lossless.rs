use crate::config::Config;
use crate::encode::{self, Params, Profile};
use crate::source::{self, Item};
use anyhow::Result;
use serde::Serialize;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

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
    profile: &'static str,
    speed: &'a str,
    bytes: usize,
    bpp: f64,
    /// size of the original file on disk (png/jpg), and avif/original
    orig_bytes: u64,
    ratio_vs_orig: f64,
    enc_ms: Vec<f64>,
    enc_ms_med: f64,
    dec_ms: Option<f64>,
    /// bit-exact round trip through avifdec. false = FAIL: exclude from tables, report loudly
    exact: bool,
    mismatched_samples: Option<usize>,
    error: Option<String>,
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    s.get(s.len() / 2).copied().unwrap_or(f64::NAN)
}

/// Sequential on purpose: encode time and decode time are both measured here.
pub fn run(cfg: &Config, out_root: &Path, res_root: &Path) -> Result<()> {
    anyhow::ensure!(
        !cfg!(debug_assertions) || std::env::var("ALLOW_DEBUG").is_ok(),
        "run with --release"
    );
    let id = &cfg.run.id;
    let (out, res) = (out_root.join(id), res_root.join(id));
    for d in ["src", "enc", "dec"] {
        std::fs::create_dir_all(out.join(d))?;
    }
    std::fs::create_dir_all(&res)?;
    crate::meta::write(cfg, 1, cfg.run.threads, &res.join("meta.json"))?;
    let mut f = std::fs::File::create(res.join("lossless.jsonl"))?;
    let items: Vec<Item> = cfg
        .datasets
        .iter()
        .map(source::list)
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let (mut n, mut fails) = (0, 0);
    for (ii, it) in items.iter().enumerate() {
        let Some(src) = source::load(&it.path)? else {
            eprintln!("skip (alpha) {}", it.name);
            continue;
        };
        let tag = format!("{}__{}", it.dataset, it.name);
        let png = out.join("src").join(format!("{tag}.png"));
        let png_rgb = out.join("src").join(format!("{tag}_rgb.png"));
        source::write_png(&src, &png, false)?;
        if src.gray.is_some() {
            source::write_png(&src, &png_rgb, true)?;
        }
        let orig_bytes = std::fs::metadata(&it.path)?.len();
        for e in &cfg.encoders {
            let label = e.label();
            for pr in &e.profiles {
                let profile = Profile::parse(pr)?;
                // lossless has no 4:2:0; ravif is 4:4:4 (RGB) only
                if profile == Profile::Yuv420
                    || (e.name == "ravif" && profile == Profile::Gray)
                    || e.name == "libaom"
                {
                    continue;
                }
                if profile == Profile::Gray && src.gray.is_none() {
                    continue;
                }
                for sp in &e.speeds {
                    let speed = sp.to_string();
                    let avif = out.join("enc").join(format!(
                        "{tag}__{label}_{}_{speed}.{}",
                        profile.name(),
                        encode::extension(&e.name)
                    ));
                    let p = Params {
                        encoder: &e.name,
                        profile,
                        speed: &speed,
                        quality: 0,
                        depth: 8,
                        threads: cfg.run.threads,
                        extra: &e.extra_args,
                    };
                    let input = if profile == Profile::Gray || src.gray.is_none() {
                        &png
                    } else {
                        &png_rgb
                    };
                    let (mut ms, mut last) = (vec![], Err(anyhow::anyhow!("no runs")));
                    for r in 0..cfg.run.warmup + cfg.run.repeats {
                        let t = Instant::now();
                        last = encode::encode_lossless(&src, input, &avif, &p);
                        if r >= cfg.run.warmup {
                            ms.push(t.elapsed().as_secs_f64() * 1e3);
                        }
                        if last.is_err() {
                            break;
                        }
                    }
                    let (mut bytes, mut dec_ms, mut exact, mut mism, mut error) =
                        (0, None, false, None, None);
                    match last {
                        Err(err) => error = Some(err.to_string()),
                        Ok(b) => {
                            bytes = b.len();
                            std::fs::write(&avif, &b)?;
                            let dpng = out
                                .join("dec")
                                .join(avif.file_name().unwrap())
                                .with_extension("png");
                            match encode::decode(&avif, &dpng) {
                                Ok((rgb, w, h, d)) if (w, h) == (src.w, src.h) => {
                                    dec_ms = Some(d);
                                    let m =
                                        rgb.iter().zip(&src.rgb).filter(|(a, b)| a != b).count();
                                    exact = m == 0;
                                    mism = Some(m);
                                }
                                Ok((_, w, h, _)) => {
                                    error = Some(format!(
                                        "decoded {w}x{h}, expected {}x{}",
                                        src.w, src.h
                                    ))
                                }
                                Err(err) => error = Some(err.to_string()),
                            }
                            let _ = std::fs::remove_file(&dpng);
                        }
                    }
                    n += 1;
                    if !exact {
                        fails += 1;
                    }
                    eprintln!(
                        "[{}/{}] {} {label} {} {speed}: {}",
                        ii + 1,
                        items.len(),
                        it.name,
                        profile.name(),
                        if exact {
                            format!(
                                "{bytes} B ({:.2}x orig), {:.0} ms, exact",
                                bytes as f64 / orig_bytes as f64,
                                median(&ms)
                            )
                        } else {
                            format!("FAIL {:?} {:?}", mism, error)
                        }
                    );
                    let row = Row {
                        run: id,
                        dataset: &it.dataset,
                        image: &it.name,
                        w: src.w,
                        h: src.h,
                        tags: &it.tags,
                        source_gray: src.gray.is_some(),
                        encoder: &label,
                        profile: profile.name(),
                        speed: &speed,
                        bytes,
                        bpp: bytes as f64 * 8.0 / (src.w * src.h) as f64,
                        orig_bytes,
                        ratio_vs_orig: bytes as f64 / orig_bytes as f64,
                        enc_ms_med: median(&ms),
                        enc_ms: ms,
                        dec_ms,
                        exact,
                        mismatched_samples: mism,
                        error,
                    };
                    writeln!(f, "{}", serde_json::to_string(&row)?)?;
                }
            }
        }
    }
    eprintln!(
        "done: {n} encodes, {fails} not bit-exact -> {}",
        res.join("lossless.jsonl").display()
    );
    Ok(())
}
