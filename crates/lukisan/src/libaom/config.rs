//! Parsed options for one libaom AVIF encode.

use gambaran_dasar::python::YuvLayout;
use libaom_bridge::{
    AvifParams, Color, Matrix, SourceFormat, Subsampling, Tune, Tuning, quality_to_quantizer,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

/// libaom's own limit on frame sides.
const MAX_DIMENSION: usize = 65_536;
/// The quality that libavif uses when none is given.
const DEFAULT_QUALITY: u8 = 60;
/// libavif's default cpu-used for stills.
const DEFAULT_SPEED: u8 = 6;

pub(crate) const LIBAOM_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "quality",
    "alpha_quality",
    "chroma",
    "speed",
    "threads",
    "tune",
    "row_mt",
    "tile_columns_log2",
    "tile_rows_log2",
    "tiling",
    "sharpness",
    "deltaq_mode",
    "enable_qm",
    "qm_min",
    "qm_max",
    "color",
    "icc_profile",
    "exif",
    "orientation",
    "content_light_level",
];

const FORMAT_CHOICES: &[(&str, SourceFormat)] = &[
    ("gray", SourceFormat::Gray),
    ("graya", SourceFormat::GrayAlpha),
    ("rgb", SourceFormat::Rgb),
    ("rgba", SourceFormat::Rgba),
];

const CHROMA_CHOICES: &[(&str, Subsampling)] = &[
    ("420", Subsampling::S420),
    ("422", Subsampling::S422),
    ("444", Subsampling::S444),
];

const TUNE_CHOICES: &[(&str, Tune)] = &[
    ("psnr", Tune::Psnr),
    ("ssim", Tune::Ssim),
    ("butteraugli", Tune::Butteraugli),
    ("iq", Tune::Iq),
    ("ssimulacra2", Tune::Ssimulacra2),
];

/// How the frame is split into tiles when no explicit `tile_*_log2` is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tiling {
    /// One tile: the best compression, and libaom's own default.
    None,
    /// libavif's rule, what avifenc does by default.
    Libavif,
    /// libaom's `AV1E_SET_AUTO_TILES`, which follows the thread count.
    Libaom,
}

const TILING_CHOICES: &[(&str, Tiling)] = &[
    ("none", Tiling::None),
    ("libavif", Tiling::Libavif),
    ("libaom", Tiling::Libaom),
];

const COLOR_CHOICES: &[(&str, Color)] = &[
    ("srgb_ycbcr", Color::srgb_ycbcr()),
    ("srgb", Color::srgb_identity()),
    ("bt709", Color::bt709()),
    ("bt2020_pq", Color::bt2020_pq()),
];

/// Option names mapped to the EXIF orientation number.
const ORIENTATION_CHOICES: &[(&str, u8)] = &[
    ("normal", 1),
    ("flip_h", 2),
    ("rotate_180", 3),
    ("flip_v", 4),
    ("transpose", 5),
    ("rotate_90", 6),
    ("transverse", 7),
    ("rotate_270", 8),
];

pub(crate) struct LibaomSettings {
    params: AvifParams,
    tiling: Tiling,
}

fn ranged(options_dict: &Bound<'_, PyDict>, key: &str, max: u8) -> PyResult<Option<u8>> {
    match options::u8_opt(options_dict, key)? {
        Some(value) if value > max => Err(PyValueError::new_err(format!(
            "option '{key}' must be in 0..={max}, got {value}"
        ))),
        other => Ok(other),
    }
}

fn quality(options_dict: &Bound<'_, PyDict>, key: &str) -> PyResult<Option<u8>> {
    match options::u8_opt(options_dict, key)? {
        Some(value) if !(1..=100).contains(&value) => Err(PyValueError::new_err(format!(
            "option '{key}' must be in 1..=100, got {value}"
        ))),
        other => Ok(other),
    }
}

impl LibaomSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, LIBAOM_KEYS, "libaom")?;
        let format = options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
            .unwrap_or(SourceFormat::Rgb);
        let bit_depth = options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8);
        if !matches!(bit_depth, 8 | 10 | 12) {
            return Err(PyValueError::new_err(format!(
                "option 'bit_depth' must be 8, 10 or 12, got {bit_depth}"
            )));
        }
        let quality_value = quality(options_dict, "quality")?.unwrap_or(DEFAULT_QUALITY);
        let alpha_quality = quality(options_dict, "alpha_quality")?.unwrap_or(quality_value);
        let subsampling = options::str_choice_opt(options_dict, "chroma", CHROMA_CHOICES)?
            .unwrap_or(Subsampling::S420);
        let speed = ranged(options_dict, "speed", 9)?.unwrap_or(DEFAULT_SPEED);
        let threads = options::usize_opt(options_dict, "threads")?.unwrap_or(0);
        let color = options::str_choice_opt(options_dict, "color", COLOR_CHOICES)?
            .unwrap_or(Color::srgb_ycbcr());
        if color.matrix == Matrix::Identity
            && (subsampling != Subsampling::S444
                || matches!(format, SourceFormat::Gray | SourceFormat::GrayAlpha))
        {
            return Err(PyValueError::new_err(
                "color \"srgb\" stores G, B, R planes and needs chroma \"444\" with an rgb or rgba format",
            ));
        }

        let tuning = Tuning {
            // libavif defaults to iq as well, and libaom documents it for stills.
            tune: Some(
                options::str_choice_opt(options_dict, "tune", TUNE_CHOICES)?.unwrap_or(Tune::Iq),
            ),
            row_mt: options::bool_opt(options_dict, "row_mt")?,
            tile_columns_log2: ranged(options_dict, "tile_columns_log2", 6)?,
            tile_rows_log2: ranged(options_dict, "tile_rows_log2", 6)?,
            sharpness: ranged(options_dict, "sharpness", 7)?,
            deltaq_mode: ranged(options_dict, "deltaq_mode", 5)?,
            enable_qm: options::bool_opt(options_dict, "enable_qm")?,
            qm_min: ranged(options_dict, "qm_min", 15)?,
            qm_max: ranged(options_dict, "qm_max", 15)?,
            auto_tiles: None,
        };
        let tiling = options::str_choice_opt(options_dict, "tiling", TILING_CHOICES)?
            .unwrap_or(Tiling::None);
        if tiling != Tiling::None
            && (tuning.tile_columns_log2.is_some() || tuning.tile_rows_log2.is_some())
        {
            return Err(PyValueError::new_err(
                "option 'tiling' cannot be combined with 'tile_columns_log2' or 'tile_rows_log2'",
            ));
        }
        let mut tuning = tuning;
        if tiling == Tiling::Libaom {
            tuning.auto_tiles = Some(true);
        }

        Ok(Self {
            params: AvifParams {
                width: 0,
                height: 0,
                bit_depth,
                format,
                subsampling,
                color,
                chroma_position: 0,
                quantizer: quality_to_quantizer(quality_value, tuning.tune),
                // alpha is always tuned for psnr, so it uses the linear map
                alpha_quantizer: quality_to_quantizer(alpha_quality, None),
                speed,
                threads,
                tuning,
                icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
                exif: options::bytes_opt(options_dict, "exif")?,
                orientation: options::str_choice_opt(
                    options_dict,
                    "orientation",
                    ORIENTATION_CHOICES,
                )?
                .unwrap_or(1),
                content_light_level: options::u16_pair_opt(options_dict, "content_light_level")?,
            },
            tiling,
        })
    }

    /// Takes the depth, sampling and colour of YUV planes over the options,
    /// because the planes are coded as they are.
    pub(crate) fn use_planes(&mut self, layout: &YuvLayout) -> PyResult<()> {
        if !matches!(layout.bit_depth, 8 | 10 | 12) {
            return Err(PyValueError::new_err(format!(
                "libaom cannot take {}-bit YUV images",
                layout.bit_depth
            )));
        }
        let subsampling = match layout.subsampling.as_str() {
            "4:2:0" => Subsampling::S420,
            "4:2:2" => Subsampling::S422,
            "4:4:4" => Subsampling::S444,
            other => {
                return Err(PyValueError::new_err(format!(
                    "AV1 has no {other} chroma; call image.convert() first"
                )));
            }
        };
        let site = layout.chroma_site.unwrap_or_default();
        // AV1 cannot say chroma sits right of or below its luma, as flips leave it.
        if site.0 > 0.5 || site.1 > 0.5 {
            return Err(PyValueError::new_err(
                "AV1 cannot describe this chroma position; call image.convert(\"RGB\") first",
            ));
        }
        // Unstated colour is what the interleaved path writes.
        let unstated = Color::srgb_ycbcr();
        let (primaries, transfer, matrix, full_range) = layout.cicp.unwrap_or((
            unstated.primaries,
            unstated.transfer,
            unstated.matrix_coefficients,
            unstated.full_range,
        ));
        self.params.format = if layout.alpha {
            SourceFormat::Rgba
        } else {
            SourceFormat::Rgb
        };
        self.params.bit_depth = layout.bit_depth;
        self.params.subsampling = subsampling;
        self.params.color = Color {
            primaries,
            transfer,
            // 2 is "unspecified", which is read as bt.601; say so.
            matrix_coefficients: if matrix == 2 { 6 } else { matrix },
            full_range,
            // Only whether it is the identity matters when nothing is converted.
            matrix: if matrix == 0 {
                Matrix::Identity
            } else {
                Matrix::Bt601
            },
        };
        // Centred chroma has no code either and stays unknown, as libavif does.
        self.params.chroma_position = match site {
            (0.0, 0.5) => 1,
            (0.0, 0.0) => 2,
            _ => 0,
        };
        Ok(())
    }

    /// Validates the geometry and returns the expected sample count.
    pub(crate) fn check_size(&mut self, width: usize, height: usize) -> PyResult<usize> {
        if width == 0 || height == 0 {
            return Err(PyValueError::new_err("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(PyValueError::new_err(format!(
                "image dimensions must not exceed {MAX_DIMENSION}"
            )));
        }
        self.params.width = width;
        self.params.height = height;
        if self.tiling == Tiling::Libavif {
            let (columns, rows) = libaom_bridge::libavif_tiles(width, height);
            self.params.tuning.tile_columns_log2 = Some(columns);
            self.params.tuning.tile_rows_log2 = Some(rows);
        }
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.params.format.channels()))
            .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))
    }

    pub(crate) fn wide(&self) -> bool {
        self.params.bit_depth > 8
    }

    pub(crate) fn params(&self) -> &AvifParams {
        &self.params
    }
}
