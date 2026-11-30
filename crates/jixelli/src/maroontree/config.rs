//! Parsed options for one maroontree encode.

use maroontree::{
    BitDepth, ChromaFormat, Cicp, ContentLightLevel, EncodeConfig, EncodeError, Orientation,
    PlanarImage, Speed,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

/// Largest dimension maroontree accepts.
const MAX_DIMENSION: usize = 16_383;

pub(crate) const MAROONTREE_KEYS: &[&str] = &[
    "codec",
    "format",
    "bit_depth",
    "quality",
    "alpha_quality",
    "chroma",
    "speed",
    "threads",
    "color",
    "icc_profile",
    "exif",
    "orientation",
    "content_light_level",
    "adaptive_quant",
    "variance_boost",
    "dark_aq",
    "cdef",
    "wiener",
    "quantization_matrices",
    "qmatrix_level",
    "screen_content",
    "intrabc",
    "updating_cdf",
];

/// The AV1 tools that have no AV2 counterpart. AV2 always searches CDEF and
/// codes alpha losslessly, so these are rejected instead of silently ignored.
const AV1_ONLY_KEYS: &[&str] = &[
    "alpha_quality",
    "variance_boost",
    "dark_aq",
    "cdef",
    "wiener",
    "quantization_matrices",
    "qmatrix_level",
    "screen_content",
    "intrabc",
    "updating_cdf",
];

/// Which AV1-family bitstream is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Codec {
    Av1,
    Av2,
}

const CODEC_CHOICES: &[(&str, Codec)] = &[("av1", Codec::Av1), ("av2", Codec::Av2)];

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

impl Format {
    /// Samples per pixel of the interleaved buffer.
    pub(crate) fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

const CHROMA_CHOICES: &[(&str, ChromaFormat)] = &[
    ("420", ChromaFormat::Yuv420),
    ("422", ChromaFormat::Yuv422),
    ("444", ChromaFormat::Yuv444),
];

const SPEED_CHOICES: &[(&str, Speed)] = &[
    ("extra_slow", Speed::ExtraSlow),
    ("slow", Speed::Slow),
    ("medium", Speed::Medium),
    ("fast", Speed::Fast),
];

/// Colour signalling; None leaves the file without a colr box.
const COLOR_CHOICES: &[(&str, Option<Cicp>)] = &[
    ("srgb_ycbcr", Some(Cicp::srgb_ycbcr())),
    ("srgb", Some(Cicp::srgb())),
    ("bt709", Some(Cicp::bt709())),
    ("bt2020_pq", Some(Cicp::bt2020_pq())),
    ("unspecified", Some(Cicp::unspecified())),
    ("none", None),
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

pub(crate) struct MaroontreeSettings {
    pub(crate) format: Format,
    pub(crate) bit_depth: BitDepth,
    codec: Codec,
    config: EncodeConfig,
}

impl MaroontreeSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, MAROONTREE_KEYS, "maroontree")?;
        let codec =
            options::str_choice_opt(options_dict, "codec", CODEC_CHOICES)?.unwrap_or(Codec::Av1);
        if codec == Codec::Av2 {
            for key in AV1_ONLY_KEYS {
                if options::get(options_dict, key)?.is_some() {
                    return Err(PyValueError::new_err(format!(
                        "option '{key}' only applies to codec \"av1\""
                    )));
                }
            }
        }
        let format =
            options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?.unwrap_or(Format::Rgb);
        let bit_depth = match options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8) {
            8 => BitDepth::Eight,
            10 => BitDepth::Ten,
            12 => BitDepth::Twelve,
            other => {
                return Err(PyValueError::new_err(format!(
                    "option 'bit_depth' must be 8, 10 or 12, got {other}"
                )));
            }
        };

        let mut config = EncodeConfig::new();
        if let Some(quality) = options::u8_opt(options_dict, "quality")? {
            if !(1..=100).contains(&quality) {
                return Err(PyValueError::new_err(format!(
                    "option 'quality' must be in 1..=100, got {quality}"
                )));
            }
            config = config.with_quality(quality);
        }
        if let Some(quality) = options::u8_opt(options_dict, "alpha_quality")? {
            if !(1..=100).contains(&quality) {
                return Err(PyValueError::new_err(format!(
                    "option 'alpha_quality' must be in 1..=100, got {quality}"
                )));
            }
            config = config.with_alpha_quality(quality);
        }
        if let Some(chroma) = options::str_choice_opt(options_dict, "chroma", CHROMA_CHOICES)? {
            config = config.with_chroma(chroma);
        }
        if let Some(speed) = options::str_choice_opt(options_dict, "speed", SPEED_CHOICES)? {
            config = config.with_speed(speed);
        }
        if let Some(threads) = options::usize_opt(options_dict, "threads")? {
            config = config.with_threads(threads);
        }
        if let Some(color) = options::str_choice_opt(options_dict, "color", COLOR_CHOICES)? {
            config = match color {
                Some(cicp) => config.with_cicp(cicp),
                None => config.without_cicp(),
            };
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
        if let Some(value) = options::bool_opt(options_dict, "adaptive_quant")? {
            config = config.with_adaptive_quant(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "variance_boost")? {
            config = config.with_variance_boost(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "dark_aq")? {
            config = config.with_dark_aq(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "cdef")? {
            config = config.with_cdef(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "wiener")? {
            config = config.with_wiener(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "quantization_matrices")? {
            config = config.with_quantization_matrices(value);
        }
        if let Some(level) = options::u8_opt(options_dict, "qmatrix_level")? {
            if level > 15 {
                return Err(PyValueError::new_err(format!(
                    "option 'qmatrix_level' must be in 0..=15, got {level}"
                )));
            }
            config = config.with_qmatrix_level(level);
        }
        if let Some(value) = options::bool_opt(options_dict, "screen_content")? {
            config = config.with_screen_content(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "intrabc")? {
            config = config.with_intrabc(value);
        }
        if let Some(value) = options::bool_opt(options_dict, "updating_cdf")? {
            config = config.with_updating_cdf(value);
        }

        Ok(Self {
            format,
            bit_depth,
            codec,
            config,
        })
    }

    /// Validates the geometry the encoder would otherwise reject late.
    pub(crate) fn check_size(&self, width: usize, height: usize) -> PyResult<usize> {
        if width == 0 || height == 0 {
            return Err(PyValueError::new_err("width and height must be non-zero"));
        }
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(PyValueError::new_err(format!(
                "image dimensions must not exceed {MAX_DIMENSION}"
            )));
        }
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.format.channels()))
            .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))
    }

    /// Whether the buffer holds 16-bit samples.
    pub(crate) fn wide(&self) -> bool {
        self.bit_depth != BitDepth::Eight
    }

    /// Splits the interleaved buffer into planes and encodes it.
    pub(crate) fn encode(
        &self,
        samples: Samples<'_>,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>, EncodeError> {
        // The AV1 and AV2 modules export the same function names, so one table
        // serves both.
        macro_rules! dispatch {
            ($module:path) => {{
                use $module as m;
                let config = &self.config;
                match samples {
                    Samples::Eight(pixels) => {
                        let image = planes(pixels, width, height, self.format, self.bit_depth);
                        match self.format {
                            Format::Gray => m::encode_gray8(&image, config),
                            Format::GrayAlpha => m::encode_gray_alpha8(&image, config),
                            Format::Rgb => m::encode_rgb8(&image, config),
                            Format::Rgba => m::encode_rgba8_with_alpha(&image, config),
                        }
                    }
                    Samples::Wide(pixels) => {
                        let image = planes(pixels, width, height, self.format, self.bit_depth);
                        match (self.format, self.bit_depth) {
                            (Format::Gray, BitDepth::Ten) => m::encode_gray10(&image, config),
                            (Format::Gray, _) => m::encode_gray12(&image, config),
                            (Format::GrayAlpha, BitDepth::Ten) => {
                                m::encode_gray_alpha10(&image, config)
                            }
                            (Format::GrayAlpha, _) => m::encode_gray_alpha12(&image, config),
                            (Format::Rgb, BitDepth::Ten) => m::encode_rgb10(&image, config),
                            (Format::Rgb, _) => m::encode_rgb12(&image, config),
                            (Format::Rgba, BitDepth::Ten) => {
                                m::encode_rgba10_with_alpha(&image, config)
                            }
                            (Format::Rgba, _) => m::encode_rgba12_with_alpha(&image, config),
                        }
                    }
                }
            }};
        }
        match self.codec {
            Codec::Av1 => dispatch!(maroontree),
            Codec::Av2 => dispatch!(maroontree::av2_image),
        }
    }
}

/// Deinterleaves into the plane layout maroontree expects: gray uses plane 0,
/// gray with alpha uses planes 0 and 1, rgb(a) uses G, B, R (and A) in planes
/// 0 to 3, the AV1 GBR order.
fn planes<T: maroontree::Pixel>(
    pixels: &[T],
    width: usize,
    height: usize,
    format: Format,
    bit_depth: BitDepth,
) -> PlanarImage<T> {
    let channels = format.channels();
    let count = width * height;
    let order: &[usize] = match format {
        Format::Rgb | Format::Rgba => &[1, 2, 0, 3],
        Format::Gray | Format::GrayAlpha => &[0, 1],
    };
    let mut planes: [Vec<T>; 4] = Default::default();
    for (plane, &source) in planes.iter_mut().zip(order).take(channels) {
        plane.extend(pixels.iter().skip(source).step_by(channels).copied());
        debug_assert_eq!(plane.len(), count);
    }
    PlanarImage {
        width,
        height,
        bit_depth,
        planes,
    }
}
