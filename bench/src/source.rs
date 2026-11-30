use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub struct Item {
    pub dataset: String,
    pub name: String,
    pub path: PathBuf,
    pub tags: Vec<String>,
}

/// Decoded source image. `rgb` is always filled (gray replicated), `gray` only for true grayscale sources.
pub struct Source {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
    pub gray: Option<Vec<u8>>,
}

#[derive(Deserialize)]
struct ManifestRow {
    path: String,
}

pub fn list(cfg: &crate::config::Dataset) -> Result<Vec<Item>> {
    let root = Path::new(&cfg.path);
    let dataset = root.file_name().unwrap().to_string_lossy().into_owned();
    let manifest = root.join("manifest.jsonl");
    let mut paths: Vec<PathBuf> = if manifest.exists() {
        std::fs::read_to_string(&manifest)?
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| Ok(root.join(serde_json::from_str::<ManifestRow>(l)?.path)))
            .collect::<Result<_>>()?
    } else {
        std::fs::read_dir(root)
            .with_context(|| format!("dataset {}", cfg.path))?
            .map(|e| e.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?
            .into_iter()
            .filter(|p| {
                matches!(
                    p.extension().and_then(|e| e.to_str()),
                    Some("png" | "jpg" | "jpeg")
                )
            })
            .collect()
    };
    paths.sort();
    // evenly spaced sample, not the first N: sorted order clusters by series/category
    if let Some(n) = cfg.limit.filter(|&n| n < paths.len()) {
        paths = (0..n).map(|i| paths[i * paths.len() / n].clone()).collect();
    }
    Ok(paths
        .into_iter()
        .map(|path| Item {
            dataset: dataset.clone(),
            name: path.file_stem().unwrap().to_string_lossy().into_owned(),
            path,
            tags: cfg.tags.clone(),
        })
        .collect())
}

/// `Ok(None)` = skipped (real transparency; alpha is out of scope).
pub fn load(path: &Path) -> Result<Option<Source>> {
    use image::ColorType::*;
    let img = image::open(path).with_context(|| path.display().to_string())?;
    if img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] != 255) {
        return Ok(None);
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let gray = matches!(img.color(), L8 | La8).then(|| img.to_luma8().into_raw());
    let rgb = match &gray {
        Some(g) => g.iter().flat_map(|&v| [v, v, v]).collect(),
        None => img.to_rgb8().into_raw(),
    };
    Ok(Some(Source { w, h, rgb, gray }))
}

/// avifenc reads files, so write the (alpha-free) source as PNG once per image. Gray sources need an RGB copy too:
/// avifenc keeps 4:0:0 for gray PNGs and silently ignores `-y 444/420`.
pub fn write_png(src: &Source, path: &Path, force_rgb: bool) -> Result<()> {
    match &src.gray {
        Some(g) if !force_rgb => {
            image::save_buffer(path, g, src.w as u32, src.h as u32, image::ColorType::L8)?
        }
        _ => image::save_buffer(
            path,
            &src.rgb,
            src.w as u32,
            src.h as u32,
            image::ColorType::Rgb8,
        )?,
    }
    Ok(())
}
