//! Quality estimation from the quantization tables of a JPEG.
//!
//! Tables written by jpegli are inverted into the distance that produced them
//! and the result is checked by re-deriving every entry, so a hit is exact.
//! Tables that are an IJG-scaled mozjpeg preset report the IJG quality.
//! Anything else (cameras, Photoshop, wasserstein_quant, XYB) is reported as
//! unknown rather than guessed.

use crate::error::JpegError;
use crate::jpegli_tables::{
    BASE_YCBCR, DIST0, EXPONENT, GLOBAL_SCALE_420, GLOBAL_SCALE_YCBCR, RESCALE_420,
};
use crate::quant_tables::quant_presets;

/// What the quantization tables of a JPEG say about how it was encoded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualityEstimate {
    /// libjpeg-style quality, or None when the tables are not recognised.
    pub quality: Option<u8>,
    /// `"jpegli"`, a preset name such as `"annex_k"`, or `"unknown"`.
    pub table: &'static str,
    /// The jpegli butteraugli distance the tables were derived from.
    pub distance: Option<f32>,
}

const UNKNOWN: QualityEstimate = QualityEstimate {
    quality: None,
    table: "unknown",
    distance: None,
};

// ITU-T T.81 zig-zag index -> natural (row-major) index.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

#[derive(Clone, Copy)]
struct Table {
    values: [u16; 64],
    max: u16,
}

#[derive(Clone, Copy)]
struct Component {
    h: u8,
    v: u8,
    table: usize,
}

struct Header {
    tables: [Option<Table>; 4],
    components: Vec<Component>,
}

fn invalid(message: &str) -> JpegError {
    JpegError::InvalidInput(message.to_string())
}

fn is_sof(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
}

/// Reads the DQT and SOF segments in front of the first scan.
fn parse(data: &[u8]) -> Result<Header, JpegError> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return Err(invalid("not a JPEG: missing SOI marker"));
    }
    let mut header = Header {
        tables: [None; 4],
        components: Vec::new(),
    };
    let mut pos = 2;
    while pos + 4 <= data.len() {
        if data[pos] != 0xFF {
            return Err(invalid("malformed JPEG: expected a marker"));
        }
        let marker = data[pos + 1];
        if marker == 0xFF {
            pos += 1; // fill byte
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            pos += 2;
            continue;
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        let length = usize::from(u16::from_be_bytes([data[pos + 2], data[pos + 3]]));
        let segment = data
            .get(pos + 4..pos + 2 + length)
            .ok_or_else(|| invalid("malformed JPEG: truncated segment"))?;
        if marker == 0xDB {
            read_tables(segment, &mut header.tables)?;
        } else if is_sof(marker) {
            header.components = read_components(segment)?;
        }
        pos += 2 + length;
    }
    Ok(header)
}

fn read_tables(mut segment: &[u8], tables: &mut [Option<Table>; 4]) -> Result<(), JpegError> {
    while let Some(&info) = segment.first() {
        let wide = info >> 4 != 0;
        let id = usize::from(info & 0x0F);
        let size = if wide { 128 } else { 64 };
        let entries = segment
            .get(1..=size)
            .ok_or_else(|| invalid("malformed JPEG: truncated quantization table"))?;
        if id >= 4 {
            return Err(invalid(
                "malformed JPEG: quantization table id out of range",
            ));
        }
        let mut values = [0u16; 64];
        for (index, &natural) in ZIGZAG.iter().enumerate() {
            values[natural] = if wide {
                u16::from_be_bytes([entries[2 * index], entries[2 * index + 1]])
            } else {
                u16::from(entries[index])
            };
        }
        tables[id] = Some(Table {
            values,
            max: if wide { 32767 } else { 255 },
        });
        segment = &segment[size + 1..];
    }
    Ok(())
}

fn read_components(segment: &[u8]) -> Result<Vec<Component>, JpegError> {
    let count = usize::from(
        *segment
            .get(5)
            .ok_or_else(|| invalid("malformed JPEG: short SOF"))?,
    );
    let entries = segment
        .get(6..6 + 3 * count)
        .ok_or_else(|| invalid("malformed JPEG: short SOF"))?;
    Ok(entries
        .as_chunks::<3>()
        .0
        .iter()
        .map(|entry| Component {
            h: entry[1] >> 4,
            v: entry[1] & 0x0F,
            table: usize::from(entry[2] & 0x03),
        })
        .collect())
}

/// Estimates the quality a JPEG was encoded at from its quantization tables.
///
/// Only headers are read, so progressive and arithmetic-coded files work too.
pub fn estimate_quality(data: &[u8]) -> Result<QualityEstimate, JpegError> {
    let header = parse(data)?;
    let first = header
        .components
        .first()
        .ok_or_else(|| invalid("JPEG has no frame header"))?;
    let luma =
        header.tables[first.table].ok_or_else(|| invalid("JPEG has no luma quantization table"))?;

    // Every encoder writes all-ones luma at quality 100; check before the
    // flat preset and the jpegli inversion both claim it.
    if luma.values.iter().all(|&value| value == 1) {
        return Ok(QualityEstimate {
            quality: Some(100),
            ..UNKNOWN
        });
    }
    for preset in quant_presets() {
        if let Some(quality) = match_ijg_scaled(&luma, preset.luma) {
            return Ok(QualityEstimate {
                quality: Some(quality),
                table: preset.name,
                distance: None,
            });
        }
    }

    // jpegli reuses the Cr base matrix for the chroma table (Cb may be blended
    // towards it), so Cr is the component that identifies the tables.
    let chroma = header
        .components
        .get(2)
        .and_then(|component| header.tables[component.table]);
    let is_420 = matches!(header.components.as_slice(), [y, cb, cr, ..]
        if (y.h, y.v) == (2, 2) && (cb.h, cb.v) == (1, 1) && (cr.h, cr.v) == (1, 1));
    // Stock libjpegli never rescales 4:2:0, jpegli-redux does; try both.
    let attempts: &[(f32, bool)] = if is_420 {
        &[
            (GLOBAL_SCALE_YCBCR * GLOBAL_SCALE_420, true),
            (GLOBAL_SCALE_YCBCR, false),
        ]
    } else {
        &[(GLOBAL_SCALE_YCBCR, false)]
    };
    for &(global_scale, rescale) in attempts {
        let luma_spec = Spec::new(&luma, 0, false);
        let mut candidates = Vec::new();
        // A matching Cr table makes a hit stronger; luma alone still decides.
        if let Some(table) = chroma {
            candidates.push(vec![luma_spec.clone(), Spec::new(&table, 2, rescale)]);
        }
        candidates.push(vec![luma_spec]);
        for specs in candidates {
            if let Some(distance) = invert(&specs, global_scale) {
                return Ok(QualityEstimate {
                    quality: Some(distance_to_quality(distance)),
                    table: "jpegli",
                    distance: Some(distance as f32),
                });
            }
        }
    }
    Ok(UNKNOWN)
}

fn ijg_scale(quality: u32) -> u32 {
    if quality < 50 {
        5000 / quality
    } else {
        200 - 2 * quality
    }
}

/// The highest quality at which `base` scaled the IJG way equals `table`.
/// Searching downwards matters for flat tables, where neighbours coincide.
fn match_ijg_scaled(table: &Table, base: &[u16; 64]) -> Option<u8> {
    (1u32..=99).rev().find_map(|quality| {
        let scale = ijg_scale(quality);
        let exact = table.values.iter().zip(base).all(|(&value, &base)| {
            let expected = ((u32::from(base) * scale + 50) / 100).clamp(1, u32::from(table.max));
            u32::from(value) == expected
        });
        exact.then_some(quality as u8)
    })
}

/// One quantization table together with how jpegli would have built it.
#[derive(Clone)]
struct Spec {
    table: [u16; 64],
    max: u16,
    base: [f32; 64],
    rescale: [f32; 64],
}

impl Spec {
    /// `base_index` picks the Y (0), Cb (1) or Cr (2) matrix.
    fn new(table: &Table, base_index: usize, rescale: bool) -> Self {
        let mut base = [0.0; 64];
        base.copy_from_slice(&BASE_YCBCR[base_index * 64..(base_index + 1) * 64]);
        Spec {
            table: table.values,
            max: table.max,
            base,
            rescale: if rescale { RESCALE_420 } else { [1.0; 64] },
        }
    }
}

/// jpegli's `DistanceToScale`, in the same float/double mix as the encoder.
fn distance_to_scale(distance: f32, k: usize) -> f32 {
    if distance < DIST0 {
        return distance;
    }
    let exponent = EXPONENT[k];
    let multiplier = f64::from(DIST0).powf(1.0 - f64::from(exponent)) as f32;
    let scale = multiplier * distance.powf(exponent);
    if k == 0 {
        scale
    } else {
        scale.max(0.5 * distance)
    }
}

/// jpegli's `ScaleToDistance`.
fn scale_to_distance(scale: f64, k: usize) -> f64 {
    let dist0 = f64::from(DIST0);
    if scale < dist0 {
        return scale;
    }
    let exponent = 1.0 / f64::from(EXPONENT[k]);
    let distance = dist0.powf(1.0 - exponent) * scale.powf(exponent);
    if k == 0 {
        distance
    } else {
        distance.min(2.0 * scale)
    }
}

const DISTANCE_MAX: f64 = 10_000.0;

/// Finds the one distance that reproduces every table exactly, if any.
fn invert(specs: &[Spec], global_scale: f32) -> Option<f64> {
    let (mut low, mut high) = (0.0f64, DISTANCE_MAX);
    for spec in specs {
        for k in 0..64 {
            let multiplier =
                f64::from(global_scale) * f64::from(spec.rescale[k]) * f64::from(spec.base[k]);
            let value = f64::from(spec.table[k]);
            if spec.table[k] > 1 {
                low = low.max(scale_to_distance((value - 0.5) / multiplier, k));
            }
            if spec.table[k] < spec.max {
                high = high.min(scale_to_distance((value + 0.5) / multiplier, k));
            }
            if low > high + 1e-5 {
                return None;
            }
        }
    }
    // The middle of the interval is the value furthest from a rounding edge.
    let distance = if low == 0.0 {
        high
    } else if high >= DISTANCE_MAX - 1.0 {
        low
    } else {
        0.5 * (low + high)
    };
    let distance_f32 = distance as f32;
    let exact = specs.iter().all(|spec| {
        (0..64).all(|k| {
            let scale = global_scale * distance_to_scale(distance_f32, k) * spec.rescale[k];
            let expected = (scale * spec.base[k])
                .round()
                .clamp(1.0, f32::from(spec.max)) as u16;
            spec.table[k] == expected
        })
    });
    exact.then_some(distance)
}

/// Inverse of jpegli's quality-to-distance mapping.
fn distance_to_quality(distance: f64) -> u8 {
    if distance <= 0.055 {
        return 100;
    }
    // Midway between quality 30 (6.4) and 29 (6.5077).
    if distance <= 6.45 {
        return (100.0 - (distance - 0.1) / 0.09).round().clamp(30.0, 99.0) as u8;
    }
    // Solve 53/3000 q^2 - 23/20 q + 25 = distance for q in 1..=29.
    let (a, b, c) = (53.0 / 3000.0, -23.0 / 20.0, 25.0 - distance);
    let discriminant = (b * b - 4.0 * a * c).max(0.0);
    ((-b - discriminant.sqrt()) / (2.0 * a))
        .round()
        .clamp(1.0, 29.0) as u8
}
