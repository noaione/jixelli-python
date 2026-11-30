use crate::source::Source;
use anyhow::{Result, bail};
use std::path::Path;
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Profile {
    Gray,
    Yuv444,
    Yuv420,
}

impl Profile {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "gray" => Self::Gray,
            "444" => Self::Yuv444,
            "420" => Self::Yuv420,
            _ => bail!("unknown profile {s}"),
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Yuv444 => "444",
            Self::Yuv420 => "420",
        }
    }
}

pub struct Params<'a> {
    pub encoder: &'a str,
    pub profile: Profile,
    pub speed: &'a str,
    pub quality: u8,
    pub depth: u8,
    pub threads: usize,
    pub extra: &'a [String],
}

/// Does this encoder support the profile? (ravif: 4:4:4 only, so no gray/420; on gray sources its 444 curve stands in for gray)
pub fn supported(encoder: &str, profile: Profile) -> bool {
    match encoder {
        "ravif" => profile == Profile::Yuv444,
        // JPEG XL has no chroma-subsampled VarDCT path to compare with 4:2:0
        "cjxl" | "jixel" => profile != Profile::Yuv420,
        _ => true,
    }
}

/// The JPEG XL arms take 8-bit sources only; the AVIF arms handle every depth in the config.
pub fn supported_depth(encoder: &str, depth: u8) -> bool {
    !matches!(encoder, "cjxl" | "jixel") || depth == 8
}

/// File extension of an encoder's output.
pub fn extension(encoder: &str) -> &'static str {
    if matches!(encoder, "cjxl" | "jixel") {
        "jxl"
    } else {
        "avif"
    }
}

/// One matrix for everyone: BT.601 full range (ravif and maroontree use it internally; avifenc told via --cicp).
pub fn encode(src: &Source, src_png: &Path, tmp_avif: &Path, p: &Params) -> Result<Vec<u8>> {
    match p.encoder {
        "maroontree" => encode_maroontree(src, p),
        "ravif" => encode_ravif(src, p),
        "libaom" => encode_libaom(src, p),
        "avifenc" => encode_avifenc(src_png, tmp_avif, p),
        "cjxl" => encode_cjxl(src_png, tmp_avif, p, false),
        "jixel" => encode_jixel(src, p, false),
        e => bail!("unknown encoder {e}"),
    }
}

/// "jxl (cjxl)": the libjxl CLI on the PNG, lossy `-q` with `-e` effort. Extra flags are passed through as they are.
fn encode_cjxl(src_png: &Path, out: &Path, p: &Params, lossless: bool) -> Result<Vec<u8>> {
    let mut cmd = Command::new("cjxl");
    cmd.arg(src_png).arg(out);
    if lossless {
        cmd.args(["-d", "0"]);
    } else {
        cmd.args(["-q", &p.quality.to_string()]);
    }
    let st = cmd
        .args([
            "-e",
            p.speed,
            "--quiet",
            &format!("--num_threads={}", p.threads),
        ])
        .args(p.extra)
        .output()?;
    if !st.status.success() {
        bail!("cjxl: {}", String::from_utf8_lossy(&st.stderr));
    }
    Ok(std::fs::read(out)?)
}

/// "jxl (jixel)": the pure-Rust encoder in process. Speed is one of jixel's named tiers; quality maps to a distance the
/// way libjxl's does.
fn encode_jixel(src: &Source, p: &Params, lossless: bool) -> Result<Vec<u8>> {
    use jixel::Speed;
    let speed = match p.speed {
        "ultra_fast" => Speed::UltraFast,
        "fastest" => Speed::Fastest,
        "fast" => Speed::Fast,
        "medium" => Speed::Medium,
        "medium_slow" => Speed::MediumSlow,
        "slow" => Speed::Slow,
        "extra_slow" => Speed::ExtraSlow,
        s => bail!("jixel speed {s}"),
    };
    let mut config = jixel::EncodeConfig::default()
        .with_quality(f32::from(p.quality))
        .with_lossless(lossless)
        .with_function_fields_portable(true)
        .with_speed(speed)
        .with_num_threads(p.threads);
    jixel_flags(&mut config, p.extra)?;
    Ok(match (p.profile, &src.gray) {
        (Profile::Gray, Some(gray)) => jixel::encode_image_gray(gray, src.w, src.h, &config)?,
        (Profile::Gray, None) => bail!("gray profile needs a grayscale source"),
        _ => jixel::encode_image(&src.rgb, src.w, src.h, &config)?,
    })
}

/// "libaom (jixelli)": libaom through libaom-bridge (in process, no PNG round trip). Same settings as the avifenc arm: BT.601 full range,
/// libavif's quality->quantizer map, tune=iq.
fn encode_libaom(src: &Source, p: &Params) -> Result<Vec<u8>> {
    use libaom_bridge::{
        AvifParams, Color, SourceFormat, Subsampling, Tuning, quality_to_quantizer,
    };
    let (format, subsampling) = match p.profile {
        Profile::Gray => (SourceFormat::Gray, Subsampling::S420),
        Profile::Yuv444 => (SourceFormat::Rgb, Subsampling::S444),
        Profile::Yuv420 => (SourceFormat::Rgb, Subsampling::S420),
    };
    if p.profile == Profile::Gray && src.gray.is_none() {
        bail!("gray profile needs a grayscale source");
    }
    let mut tuning = Tuning {
        tune: Some(libaom_bridge::Tune::Iq),
        ..Tuning::default()
    };
    libaom_flags(&mut tuning, p.extra, src.w, src.h)?;
    let quantizer = quality_to_quantizer(p.quality, tuning.tune);
    let params = AvifParams {
        width: src.w,
        height: src.h,
        bit_depth: p.depth,
        format,
        subsampling,
        color: Color::srgb_ycbcr(),
        quantizer,
        alpha_quantizer: quantizer,
        speed: p.speed.parse()?,
        threads: p.threads,
        tuning,
        icc_profile: None,
        exif: None,
        orientation: 1,
        content_light_level: None,
    };
    let plane8 = match (p.profile, &src.gray) {
        (Profile::Gray, Some(gray)) => gray,
        _ => &src.rgb,
    };
    Ok(if p.depth == 8 {
        libaom_bridge::encode_avif(plane8, &params)?
    } else {
        libaom_bridge::encode_avif(&scale_up(plane8, p.depth), &params)?
    })
}

/// Extra flags for the jixel arm, `key` or `key=value`: the progressive modes (`progressive` = the cjxl -p shortcut,
/// `qprogressive_ac`, `progressive_passes=N`,
/// `progressive_shifts=2,1,0`, `progressive_dc`, `progressive_dc_levels=N`), `group_order=scanline|center_first|diagonals`
/// and `patches=0|1`. Without any of them the file is not progressive, which is what the default series measure.
fn jixel_flags(config: &mut jixel::EncodeConfig, flags: &[String]) -> Result<()> {
    // `progressive` is the cjxl -p shortcut (what the Python option of the same name does); apply it first so the
    // explicit flags below can still override any of its pieces.
    if flags
        .iter()
        .any(|flag| flag == "progressive" || flag == "progressive=1")
    {
        config.progressive = true;
        config.progressive_dc = true;
        config.group_order = jixel::GroupOrder::CenterFirst;
        config.patches = false;
    }
    for flag in flags {
        let (key, value) = match flag.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (flag.as_str(), None),
        };
        let on = || -> Result<bool> {
            Ok(match value {
                None | Some("1" | "true") => true,
                Some("0" | "false") => false,
                Some(v) => bail!("jixel flag {flag}: expected 0 or 1, got {v}"),
            })
        };
        let number = || -> Result<u32> {
            value
                .ok_or_else(|| anyhow::anyhow!("jixel flag {key} needs a value"))?
                .parse()
                .map_err(Into::into)
        };
        match key {
            "progressive" => {}
            "qprogressive_ac" => config.progressive = on()?,
            "progressive_passes" => config.progressive_passes = Some(number()?),
            "progressive_shifts" => {
                let list =
                    value.ok_or_else(|| anyhow::anyhow!("jixel flag {key} needs a value"))?;
                config.progressive_shifts = Some(
                    list.split(',')
                        .map(|shift| shift.trim().parse())
                        .collect::<Result<_, _>>()?,
                );
            }
            "patches" => config.patches = on()?,
            "progressive_dc" => config.progressive_dc = on()?,
            "progressive_dc_levels" => config.progressive_dc_levels = Some(number()?),
            "group_order" => {
                config.group_order = match value {
                    Some("scanline") => jixel::GroupOrder::Scanline,
                    Some("center_first") => jixel::GroupOrder::CenterFirst,
                    Some("diagonals") => jixel::GroupOrder::Diagonals,
                    v => bail!("jixel group_order {v:?}"),
                }
            }
            _ => bail!("unknown jixel flag {flag}"),
        }
    }
    Ok(())
}

/// Extra flags for the libaom arm: `key=value`, keys as in the Python options (`tune`, `sharpness`, `deltaq_mode`,
/// `enable_qm`, `qm_min`, `qm_max`, `row_mt`, `tile_columns_log2`, `tile_rows_log2`, `tiling=none|libavif|libaom`).
fn libaom_flags(
    tuning: &mut libaom_bridge::Tuning,
    flags: &[String],
    width: usize,
    height: usize,
) -> Result<()> {
    use libaom_bridge::Tune;
    for flag in flags {
        let Some((key, value)) = flag.split_once('=') else {
            bail!("libaom flag {flag} must be key=value");
        };
        let on = || -> Result<bool> { Ok(value.parse::<u8>()? != 0) };
        match key {
            "tiling" => match value {
                "none" => {}
                "libavif" => {
                    let (columns, rows) = libaom_bridge::libavif_tiles(width, height);
                    tuning.tile_columns_log2 = Some(columns);
                    tuning.tile_rows_log2 = Some(rows);
                }
                "libaom" => tuning.auto_tiles = Some(true),
                v => bail!("libaom tiling {v}"),
            },
            "tune" => {
                tuning.tune = Some(match value {
                    "psnr" => Tune::Psnr,
                    "ssim" => Tune::Ssim,
                    "butteraugli" => Tune::Butteraugli,
                    "iq" => Tune::Iq,
                    "ssimulacra2" => Tune::Ssimulacra2,
                    v => bail!("libaom tune {v}"),
                })
            }
            "sharpness" => tuning.sharpness = Some(value.parse()?),
            "deltaq_mode" => tuning.deltaq_mode = Some(value.parse()?),
            "enable_qm" => tuning.enable_qm = Some(on()?),
            "qm_min" => tuning.qm_min = Some(value.parse()?),
            "qm_max" => tuning.qm_max = Some(value.parse()?),
            "row_mt" => tuning.row_mt = Some(on()?),
            "tile_columns_log2" => tuning.tile_columns_log2 = Some(value.parse()?),
            "tile_rows_log2" => tuning.tile_rows_log2 = Some(value.parse()?),
            _ => bail!("unknown libaom flag {flag}"),
        }
    }
    Ok(())
}

fn encode_maroontree(src: &Source, p: &Params) -> Result<Vec<u8>> {
    use maroontree::*;
    let speed = match p.speed {
        "fast" => Speed::Fast,
        "medium" => Speed::Medium,
        "slow" => Speed::Slow,
        "extraslow" => Speed::ExtraSlow,
        s => bail!("maroontree speed {s}"),
    };
    let chroma = match p.profile {
        // encode_gray8 forces 4:0:0 and ignores this; set it anyway (lossless gray *requires* Monochrome)
        Profile::Gray => ChromaFormat::Monochrome,
        Profile::Yuv444 => ChromaFormat::Yuv444,
        Profile::Yuv420 => ChromaFormat::Yuv420,
    };
    let mut cfg = EncodeConfig::new()
        .with_quality(p.quality)
        .with_speed(speed)
        .with_threads(p.threads)
        .with_cicp(Cicp::srgb_ycbcr())
        .with_chroma(chroma);
    cfg = maroontree_flags(cfg, p.extra)?;
    let (w, h) = (src.w, src.h);
    if p.profile == Profile::Gray && src.gray.is_none() {
        bail!("gray profile needs a grayscale source");
    }
    let out = if p.depth == 8 {
        match (p.profile, &src.gray) {
            (Profile::Gray, Some(g)) => {
                encode_gray8(&PlanarImage::from_luma(w, h, BitDepth::Eight, g)?, &cfg)
            }
            _ => encode_rgb8(
                &PlanarImage::from_interleaved_rgb(w, h, BitDepth::Eight, &src.rgb)?,
                &cfg,
            ),
        }
    } else {
        let bd = match p.depth {
            10 => BitDepth::Ten,
            12 => BitDepth::Twelve,
            d => bail!("depth {d}"),
        };
        match (p.profile, &src.gray) {
            (Profile::Gray, Some(g)) => encode_gray10_12(
                &PlanarImage::from_luma(w, h, bd, &scale_up(g, p.depth))?,
                &cfg,
                p.depth,
            ),
            _ => encode_rgb10_12(
                &PlanarImage::from_interleaved_rgb(w, h, bd, &scale_up(&src.rgb, p.depth))?,
                &cfg,
                p.depth,
            ),
        }
    };
    Ok(out?)
}

/// 8-bit -> N-bit by bit replication (255 -> 2^N - 1), the usual full-range promotion.
fn scale_up(v: &[u8], depth: u8) -> Vec<u16> {
    let s = depth - 8;
    v.iter()
        .map(|&x| ((x as u16) << s) | ((x as u16) >> (8 - s)))
        .collect()
}

fn encode_gray10_12(
    img: &maroontree::PlanarImage<u16>,
    cfg: &maroontree::EncodeConfig,
    depth: u8,
) -> Result<Vec<u8>, maroontree::EncodeError> {
    if depth == 10 {
        maroontree::encode_gray10(img, cfg)
    } else {
        maroontree::encode_gray12(img, cfg)
    }
}

fn encode_rgb10_12(
    img: &maroontree::PlanarImage<u16>,
    cfg: &maroontree::EncodeConfig,
    depth: u8,
) -> Result<Vec<u8>, maroontree::EncodeError> {
    if depth == 10 {
        maroontree::encode_rgb10(img, cfg)
    } else {
        maroontree::encode_rgb12(img, cfg)
    }
}

/// Extra flags: `name`, `no_name` or `name=N`. Defaults in maroontree 0.1.18: aq, variance_boost, dark_aq, qm,
/// screen_content, intrabc are all ON; cdef is on at slow+ only; wiener is off. So `no_*` is the useful form for most.
fn maroontree_flags(
    mut cfg: maroontree::EncodeConfig,
    flags: &[String],
) -> Result<maroontree::EncodeConfig> {
    for a in flags {
        let (neg, name) = a
            .strip_prefix("no_")
            .map_or((false, a.as_str()), |n| (true, n));
        let on = !neg;
        cfg = match name.split_once('=') {
            Some(("qm_level", n)) => cfg.with_qmatrix_level(n.parse()?),
            _ => match name {
                "aq" => cfg.with_adaptive_quant(on),
                "variance_boost" => cfg.with_variance_boost(on),
                "dark_aq" => cfg.with_dark_aq(on),
                "qm" => cfg.with_quantization_matrices(on),
                "screen_content" => cfg.with_screen_content(on),
                "intrabc" => cfg.with_intrabc(on),
                "cdef" => cfg.with_cdef(on),
                "wiener" => cfg.with_wiener(on),
                _ => bail!("unknown maroontree flag {a}"),
            },
        };
    }
    Ok(cfg)
}

fn encode_ravif(src: &Source, p: &Params) -> Result<Vec<u8>> {
    use ravif::*;
    use rgb::FromSlice;
    let speed: u8 = p.speed.parse()?;
    // ravif's default is BitDepth::Auto = 10-bit, so be explicit (results before 2026-11-30 were ravif at 10-bit)
    let depth = match p.depth {
        8 => BitDepth::Eight,
        10 => BitDepth::Ten,
        d => bail!("ravif has no {d}-bit"),
    };
    let enc = Encoder::new()
        .with_bit_depth(depth)
        .with_quality(p.quality as f32)
        .with_speed(speed)
        .with_num_threads(Some(p.threads))
        .with_internal_color_model(ColorModel::YCbCr);
    let img = imgref::Img::new(src.rgb.as_rgb(), src.w, src.h);
    Ok(enc.encode_rgb(img)?.avif_file)
}

fn encode_avifenc(src_png: &Path, out: &Path, p: &Params) -> Result<Vec<u8>> {
    let yuv = match p.profile {
        Profile::Gray => "400",
        Profile::Yuv444 => "444",
        Profile::Yuv420 => "420",
    };
    let st = Command::new("avifenc")
        .args([
            "-q",
            &p.quality.to_string(),
            "-s",
            p.speed,
            "-j",
            &p.threads.to_string(),
            "-y",
            yuv,
            "-d",
            &p.depth.to_string(),
        ])
        .args(["--cicp", "1/13/6", "-r", "full", "--ignore-icc"])
        .args(p.extra)
        .arg(src_png)
        .arg(out)
        .output()?;
    if !st.status.success() {
        bail!("avifenc: {}", String::from_utf8_lossy(&st.stderr));
    }
    Ok(std::fs::read(out)?)
}

/// Decode (avifdec = libavif+dav1d for AVIF, djxl for JPEG XL) for every encoder, always to 8-bit so every depth is scored on the same footing. Returns RGB, ms.
pub fn decode(avif: &Path, png: &Path) -> Result<(Vec<u8>, usize, usize, f64)> {
    let t = std::time::Instant::now();
    // JPEG XL files go through djxl, AVIF through avifdec; both end as an 8-bit PNG.
    let jxl = avif.extension().is_some_and(|e| e == "jxl");
    let (tool, st) = if jxl {
        let st = Command::new("djxl")
            .arg(avif)
            .arg(png)
            .args(["--bits_per_sample=8", "--num_threads=1", "--quiet"])
            .output()?;
        ("djxl", st)
    } else {
        let st = Command::new("avifdec")
            .args(["--png-compress", "0", "-j", "1", "--depth", "8"])
            .arg(avif)
            .arg(png)
            .output()?;
        ("avifdec", st)
    };
    let ms = t.elapsed().as_secs_f64() * 1e3;
    if !st.status.success() {
        bail!("{tool}: {}", String::from_utf8_lossy(&st.stderr));
    }
    let img = image::open(png)?.to_rgb8();
    Ok((
        img.as_raw().clone(),
        img.width() as usize,
        img.height() as usize,
        ms,
    ))
}

/// Lossless encode (profiles gray / 444 only). Quality is ignored. Round trip must be bit-exact; the caller checks.
pub fn encode_lossless(
    src: &Source,
    src_png: &Path,
    tmp_avif: &Path,
    p: &Params,
) -> Result<Vec<u8>> {
    match p.encoder {
        "maroontree" => {
            use maroontree::*;
            let speed = match p.speed {
                "fast" => Speed::Fast,
                "medium" => Speed::Medium,
                "slow" => Speed::Slow,
                "extraslow" => Speed::ExtraSlow,
                s => bail!("maroontree speed {s}"),
            };
            let cfg = EncodeConfig::new()
                .with_speed(speed)
                .with_threads(p.threads);
            let cfg = maroontree_flags(cfg, p.extra)?;
            let (w, h) = (src.w, src.h);
            Ok(match (p.profile, &src.gray) {
                (Profile::Gray, Some(g)) => {
                    let cfg = cfg.with_chroma(ChromaFormat::Monochrome);
                    encode_lossless_gray(&PlanarImage::from_luma(w, h, BitDepth::Eight, g)?, &cfg)?
                }
                (Profile::Gray, None) => bail!("gray profile needs a grayscale source"),
                // default CICP is BT.601; lossless codes G,B,R planes, so it must be signaled as identity RGB
                _ => encode_lossless(
                    &PlanarImage::from_interleaved_rgb(w, h, BitDepth::Eight, &src.rgb)?,
                    &cfg.with_cicp(Cicp::identity_rgb())
                        .with_chroma(ChromaFormat::Yuv444),
                )?,
            })
        }
        "ravif" => {
            // untested assumption: quality 100 -> quantizer 0, RGB model -> identity matrix => AV1 lossless
            use ravif::*;
            use rgb::FromSlice;
            let enc = Encoder::new()
                .with_bit_depth(BitDepth::Eight)
                .with_quality(100.)
                .with_speed(p.speed.parse()?)
                .with_num_threads(Some(p.threads))
                .with_internal_color_model(ColorModel::RGB);
            Ok(enc
                .encode_rgb(imgref::Img::new(src.rgb.as_rgb(), src.w, src.h))?
                .avif_file)
        }
        "libaom" => bail!("libaom-bridge has no lossless mode"),
        "cjxl" => encode_cjxl(src_png, tmp_avif, p, true),
        "jixel" => encode_jixel(src, p, true),
        "avifenc" => {
            let yuv = if p.profile == Profile::Gray {
                "400"
            } else {
                "444"
            };
            let st = Command::new("avifenc")
                .args([
                    "--lossless",
                    "-s",
                    p.speed,
                    "-j",
                    &p.threads.to_string(),
                    "-y",
                    yuv,
                    "--ignore-icc",
                ])
                .args(p.extra)
                .arg(src_png)
                .arg(tmp_avif)
                .output()?;
            if !st.status.success() {
                bail!("avifenc: {}", String::from_utf8_lossy(&st.stderr));
            }
            Ok(std::fs::read(tmp_avif)?)
        }
        e => bail!("unknown encoder {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::scale_up;
    #[test]
    fn scale_up_keeps_endpoints() {
        assert_eq!(scale_up(&[0, 255, 128], 10), vec![0, 1023, 514]);
        assert_eq!(scale_up(&[0, 255], 12), vec![0, 4095]);
    }
}
