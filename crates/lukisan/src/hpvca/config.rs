//! Parsed options for one hpvca encode.

use hpvca::{
    BitDepth, ChromaFormat, Cicp, ContentLightLevel, EncodeConfig, EncodeError, MatrixCoefficients,
    Orientation, ParallelismStrategy, Speed, Yuv,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

/// Largest dimension hpvca accepts.
const MAX_DIMENSION: usize = 16_384;

pub(crate) const HPVCA_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "quality",
    "lossless",
    "chroma",
    "speed",
    "parallelism",
    "threads",
    "sao",
    "screen_content",
    "color",
    "icc_profile",
    "exif",
    "orientation",
    "content_light_level",
];

/// Interleaved layouts the encoder takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

const FORMAT_CHOICES: &[(&str, Format)] = &[
    ("gray", Format::Gray),
    ("graya", Format::GrayAlpha),
    ("rgb", Format::Rgb),
    ("rgba", Format::Rgba),
];

const CHROMA_CHOICES: &[(&str, ChromaFormat)] = &[
    ("420", ChromaFormat::Yuv420),
    ("422", ChromaFormat::Yuv422),
    ("444", ChromaFormat::Yuv444),
];

const SPEED_CHOICES: &[(&str, Speed)] = &[("fast", Speed::Fast), ("slow", Speed::Slow)];

const PARALLELISM_CHOICES: &[(&str, ParallelismStrategy)] = &[
    ("single", ParallelismStrategy::Single),
    ("wpp", ParallelismStrategy::Wpp),
    ("tiles_wpp", ParallelismStrategy::TilesWpp),
    ("grid", ParallelismStrategy::Grid),
    ("grid_wpp", ParallelismStrategy::GridWpp),
];

const COLOR_CHOICES: &[(&str, Cicp)] = &[
    ("srgb", Cicp::srgb()),
    ("bt709", Cicp::bt709()),
    ("bt2020_pq", Cicp::bt2020_pq()),
    ("unspecified", Cicp::unspecified()),
];

const ORIENTATION_CHOICES: &[(&str, Orientation)] = &[
    ("normal", Orientation::Normal),
    ("flip_h", Orientation::FlipH),
    ("rotate_180", Orientation::Rotate180),
    ("flip_v", Orientation::FlipV),
    ("transpose", Orientation::Transpose),
    ("rotate_90", Orientation::Rotate90),
    ("transverse", Orientation::Transverse),
    ("rotate_270", Orientation::Rotate270),
];

/// Sample storage for the input buffer.
pub(crate) enum Samples<'a> {
    Eight(&'a [u8]),
    Wide(&'a [u16]),
}

pub(crate) struct HpvcaSettings {
    format: Format,
    pub(crate) bit_depth: u8,
    config: EncodeConfig,
}

impl HpvcaSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, HPVCA_KEYS, "hpvca")?;
        let format =
            options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?.unwrap_or(Format::Rgb);
        let bit_depth = options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8);
        if !matches!(bit_depth, 8 | 10 | 12) {
            return Err(PyValueError::new_err(format!(
                "option 'bit_depth' must be 8, 10 or 12, got {bit_depth}"
            )));
        }

        let mut config = EncodeConfig::new();
        if let Some(quality) = options::u8_opt(options_dict, "quality")? {
            if !(1..=100).contains(&quality) {
                return Err(PyValueError::new_err(format!(
                    "option 'quality' must be in 1..=100, got {quality}"
                )));
            }
            config = config.with_quality(quality);
        }
        if let Some(lossless) = options::bool_opt(options_dict, "lossless")? {
            config = config.with_lossless(lossless);
        }
        if let Some(chroma) = options::str_choice_opt(options_dict, "chroma", CHROMA_CHOICES)? {
            config = config.with_chroma(chroma);
        }
        if let Some(speed) = options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)? {
            config = config.with_speed(speed);
        }
        if let Some(parallelism) =
            options::str_choice_opt(options_dict, "parallelism", PARALLELISM_CHOICES)?
        {
            config = config.with_parallelism(parallelism);
        }
        if let Some(threads) = options::usize_opt(options_dict, "threads")? {
            config = config.with_threads(threads);
        }
        if let Some(sao) = options::bool_opt(options_dict, "sao")? {
            config = config.with_sao(sao);
        }
        if let Some(value) = options::bool_opt(options_dict, "screen_content")? {
            config = config.with_screen_content(value);
        }
        if let Some(cicp) = options::str_choice_opt(options_dict, "color", COLOR_CHOICES)? {
            config = config.with_cicp(cicp);
        }
        if let Some(icc) = options::bytes_opt(options_dict, "icc_profile")? {
            config = config.with_icc_profile(icc);
        }
        if let Some(exif) = options::bytes_opt(options_dict, "exif")? {
            config = config.with_exif(exif);
        }
        if let Some(orientation) =
            options::str_choice_opt(options_dict, "orientation", ORIENTATION_CHOICES)?
        {
            config = config.with_orientation(orientation);
        }
        if let Some((max_cll, max_fall)) =
            options::u16_pair_opt(options_dict, "content_light_level")?
        {
            config = config.with_content_light_level(ContentLightLevel::new(max_cll, max_fall));
        }

        Ok(Self {
            format,
            bit_depth,
            config,
        })
    }

    /// Validates the geometry and returns the sample count of the buffer.
    pub(crate) fn check_size(&self, width: usize, height: usize) -> PyResult<usize> {
        if width == 0 || height == 0 {
            return Err(PyValueError::new_err("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(PyValueError::new_err(format!(
                "image dimensions must not exceed {MAX_DIMENSION}"
            )));
        }
        let channels = match self.format {
            Format::Gray => 1,
            Format::GrayAlpha => 2,
            Format::Rgb => 3,
            Format::Rgba => 4,
        };
        Ok(width * height * channels)
    }

    pub(crate) fn encode(
        &self,
        samples: Samples<'_>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, EncodeError> {
        let config = &self.config;
        if config.lossless && self.format == Format::Rgba {
            return match samples {
                Samples::Eight(pixels) => self.lossless_rgba(pixels, width, height),
                Samples::Wide(pixels) => self.lossless_rgba(pixels, width, height),
            };
        }
        // The `_with_alpha` entry points keep alpha; the plain ones drop it.
        macro_rules! dispatch {
            ($pixels:ident, $gray:ident, $gray_alpha:ident, $rgb:ident, $rgba:ident) => {
                match self.format {
                    Format::Gray => hpvca::$gray($pixels, width, height, config),
                    Format::GrayAlpha => hpvca::$gray_alpha($pixels, width, height, config),
                    Format::Rgb => hpvca::$rgb($pixels, width, height, config),
                    Format::Rgba => hpvca::$rgba($pixels, width, height, config),
                }
            };
        }
        match samples {
            Samples::Eight(pixels) => dispatch!(
                pixels,
                encode_gray,
                encode_gray_alpha_with_alpha,
                encode_rgb,
                encode_rgba_with_alpha
            ),
            Samples::Wide(pixels) if self.bit_depth == 10 => dispatch!(
                pixels,
                encode_gray10,
                encode_gray_alpha10_with_alpha,
                encode_rgb10,
                encode_rgba10_with_alpha
            ),
            Samples::Wide(pixels) => dispatch!(
                pixels,
                encode_gray12,
                encode_gray_alpha12_with_alpha,
                encode_rgb12,
                encode_rgba12_with_alpha
            ),
        }
    }

    /// hpvca 0.2.4 converts RGBA to YCbCr even when lossless, so the exact path
    /// is built here the way it does for RGB: G, B, R planes, identity matrix.
    fn lossless_rgba<T: Copy + Into<u16>>(
        &self,
        pixels: &[T],
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, EncodeError> {
        let plane = |channel: usize| -> Vec<u16> {
            pixels
                .iter()
                .skip(channel)
                .step_by(4)
                .map(|&sample| sample.into())
                .collect()
        };
        let yuv = Yuv::from_planes(
            plane(1),
            plane(2),
            plane(0),
            width,
            height,
            ChromaFormat::Yuv444,
            BitDepth::from_bits(self.bit_depth),
        )?;
        let base = self.config.color.cicp.unwrap_or(Cicp::srgb());
        let config = self.config.clone().with_cicp(Cicp {
            matrix: MatrixCoefficients::Identity,
            full_range: true,
            ..base
        });
        hpvca::encode_yuv_with_alpha(&yuv, &plane(3), &config)
    }
}
