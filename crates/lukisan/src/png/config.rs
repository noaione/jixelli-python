//! Parsed options for one PNG encode.

use std::borrow::Cow;

use png::{BitDepth, ColorType, DeflateCompression, Encoder, EncodingError, Filter, Info};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::options;

/// Largest dimension the PNG header can state.
const MAX_DIMENSION: usize = 0x7FFF_FFFF;

pub(crate) const PNG_KEYS: &[&str] = &[
    "format",
    "bit_depth",
    "compression",
    "color",
    "icc_profile",
    "exif",
];

const FORMAT_CHOICES: &[(&str, ColorType)] = &[
    ("gray", ColorType::Grayscale),
    ("graya", ColorType::GrayscaleAlpha),
    ("rgb", ColorType::Rgb),
    ("rgba", ColorType::Rgba),
];

/// cICP chunks; a PNG holds RGB, so the matrix is always 0 and the range full.
const COLOR_CHOICES: &[(&str, [u8; 4])] = &[
    ("srgb", [1, 13, 0, 1]),
    ("bt709", [1, 1, 0, 1]),
    ("display_p3", [12, 13, 0, 1]),
    ("bt2020_pq", [9, 16, 0, 1]),
    ("bt2020_hlg", [9, 18, 0, 1]),
];

/// Sample storage for the input buffer.
pub(crate) enum Samples<'a> {
    Eight(&'a [u8]),
    Wide(&'a [u16]),
}

pub(crate) struct PngSettings {
    color_type: ColorType,
    pub(crate) bit_depth: u8,
    compression: u8,
    cicp: Option<[u8; 4]>,
    icc_profile: Option<Vec<u8>>,
    exif: Option<Vec<u8>>,
}

impl PngSettings {
    pub(crate) fn parse(options_dict: &Bound<'_, PyDict>) -> PyResult<Self> {
        options::check_unknown(options_dict, PNG_KEYS, "png")?;
        let bit_depth = options::u8_opt(options_dict, "bit_depth")?.unwrap_or(8);
        if !matches!(bit_depth, 8 | 10 | 12 | 16) {
            return Err(PyValueError::new_err(format!(
                "option 'bit_depth' must be 8, 10, 12 or 16, got {bit_depth}"
            )));
        }
        let compression = options::u8_opt(options_dict, "compression")?.unwrap_or(6);
        if compression > 9 {
            return Err(PyValueError::new_err(format!(
                "option 'compression' must be in 0..=9, got {compression}"
            )));
        }
        Ok(Self {
            color_type: options::str_choice_opt(options_dict, "format", FORMAT_CHOICES)?
                .unwrap_or(ColorType::Rgb),
            bit_depth,
            compression,
            cicp: options::str_choice_opt(options_dict, "color", COLOR_CHOICES)?,
            icc_profile: options::bytes_opt(options_dict, "icc_profile")?,
            exif: options::bytes_opt(options_dict, "exif")?,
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
        width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(self.color_type.samples()))
            // Two bytes a sample at most, so the byte size cannot overflow later.
            .filter(|&samples| samples <= isize::MAX as usize / 2)
            .ok_or_else(|| PyValueError::new_err("width * height * channels overflows"))
    }

    pub(crate) fn encode(
        &self,
        samples: Samples<'_>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, EncodingError> {
        let bytes: Cow<'_, [u8]> = match samples {
            Samples::Eight(pixels) => Cow::Borrowed(pixels),
            Samples::Wide(pixels) => {
                // 10 and 12-bit samples fill the 16-bit word by repeating their
                // high bits, so white stays white and `>> shift` is lossless.
                let bits = u32::from(self.bit_depth);
                Cow::Owned(
                    pixels
                        .iter()
                        .flat_map(|&sample| {
                            let sample = u32::from(sample);
                            let word = (sample << (16 - bits)) | (sample >> (2 * bits - 16));
                            (word as u16).to_be_bytes()
                        })
                        .collect(),
                )
            }
        };

        let mut info = Info::with_size(width, height);
        info.color_type = self.color_type;
        info.bit_depth = if self.bit_depth == 8 {
            BitDepth::Eight
        } else {
            BitDepth::Sixteen
        };
        info.icc_profile = self.icc_profile.as_deref().map(Cow::Borrowed);

        let mut output = Vec::new();
        let mut encoder = Encoder::with_info(&mut output, info)?;
        encoder.set_deflate_compression(match self.compression {
            0 => DeflateCompression::NoCompression,
            level => DeflateCompression::Level(level),
        });
        if self.compression == 0 {
            encoder.set_filter(Filter::NoFilter);
        }
        let mut writer = encoder.write_header()?;
        // `png` writes none of these chunks itself, and all must precede IDAT.
        if matches!(self.bit_depth, 10 | 12) {
            let sbit = vec![self.bit_depth; self.color_type.samples()];
            writer.write_chunk(png::chunk::sBIT, &sbit)?;
        }
        if let Some(cicp) = self.cicp {
            writer.write_chunk(png::chunk::cICP, &cicp)?;
        }
        if let Some(exif) = &self.exif {
            writer.write_chunk(png::chunk::eXIf, exif)?;
        }
        writer.write_image_data(&bytes)?;
        writer.finish()?;
        Ok(output)
    }
}
