//! Parsed options for one WebP encode.

use libwebp_bridge::{Config, Layout, MAX_DIMENSION, Metadata};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

pub(crate) const WEBP_KEYS: &[&str] = &[
    "format",
    "quality",
    "lossless",
    "method",
    "alpha_quality",
    "sharp_yuv",
    "exact",
    "threads",
    "icc_profile",
    "exif",
    "xmp",
];

const FORMAT_CHOICES: &[(&str, Layout)] = &[
    ("gray", Layout::Gray),
    ("graya", Layout::GrayAlpha),
    ("rgb", Layout::Rgb),
    ("rgba", Layout::Rgba),
];

pub(crate) struct WebpSettings {
    pub(crate) layout: Layout,
    pub(crate) config: Config,
    pub(crate) metadata: Metadata,
}

impl WebpSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, WEBP_KEYS, "webp")?;
        let quality = options::f32_opt(options_dict, "quality")?;
        if quality.is_some_and(|quality| !(0.0..=100.0).contains(&quality)) {
            return Err(PyValueError::new_err("option 'quality' must be in 0..=100"));
        }
        let method = options::u8_opt(options_dict, "method")?;
        if method.is_some_and(|method| method > 6) {
            return Err(PyValueError::new_err("option 'method' must be in 0..=6"));
        }
        let alpha_quality = options::u8_opt(options_dict, "alpha_quality")?;
        if alpha_quality.is_some_and(|quality| quality > 100) {
            return Err(PyValueError::new_err(
                "option 'alpha_quality' must be in 0..=100",
            ));
        }

        Ok(Self {
            layout: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
                .unwrap_or(Layout::Rgb),
            config: Config {
                quality,
                lossless: options::bool_opt(options_dict, "lossless")?,
                method,
                alpha_quality,
                sharp_yuv: options::bool_opt(options_dict, "sharp_yuv")?,
                exact: options::bool_opt(options_dict, "exact")?,
                threads: options::bool_opt(options_dict, "threads")?,
            },
            metadata: Metadata {
                icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
                exif: options::bytes_opt(options_dict, "exif")?,
                xmp: options::bytes_opt(options_dict, "xmp")?,
            },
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
        Ok(width * height * self.layout.channels())
    }
}
