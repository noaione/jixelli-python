//! Safe AVIF still-image encoding on top of libaom.
//!
//! libaom is built from third_party/libaom and reached through a small C
//! bridge (ffi/bridge.c). Colour conversion and the AVIF container are done in
//! Rust: libaom only ever sees ready YCbCr planes and returns one AV1 frame.

mod csc;
mod error;
mod ffi;
mod isobmff;

pub use csc::{Matrix, Sample, SourceFormat};
pub use error::AomError;

use csc::Layout;
use isobmff::{CodedImage, Colour, Container};

/// Chroma sampling of the coded image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subsampling {
    S420,
    S422,
    S444,
}

/// libaom tuning mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tune {
    Psnr,
    Ssim,
    Butteraugli,
    Iq,
    Ssimulacra2,
}

impl Tune {
    fn raw(self) -> i32 {
        match self {
            Self::Psnr => 0,
            Self::Ssim => 1,
            Self::Butteraugli => 8,
            Self::Iq => 10,
            Self::Ssimulacra2 => 11,
        }
    }
}

/// CICP colour signalling and the matrix used for the conversion.
#[derive(Debug, Clone, Copy)]
pub struct Color {
    pub primaries: u8,
    pub transfer: u8,
    pub matrix_coefficients: u8,
    pub full_range: bool,
    pub matrix: Matrix,
}

impl Color {
    /// sRGB primaries and transfer with the BT.601 matrix, full range.
    pub const fn srgb_ycbcr() -> Self {
        Self {
            primaries: 1,
            transfer: 13,
            matrix_coefficients: 6,
            full_range: true,
            matrix: Matrix::Bt601,
        }
    }
    /// sRGB stored as G, B, R planes; needs 4:4:4.
    pub const fn srgb_identity() -> Self {
        Self {
            primaries: 1,
            transfer: 13,
            matrix_coefficients: 0,
            full_range: true,
            matrix: Matrix::Identity,
        }
    }
    pub const fn bt709() -> Self {
        Self {
            primaries: 1,
            transfer: 1,
            matrix_coefficients: 1,
            full_range: true,
            matrix: Matrix::Bt709,
        }
    }
    pub const fn bt2020_pq() -> Self {
        Self {
            primaries: 9,
            transfer: 16,
            matrix_coefficients: 9,
            full_range: true,
            matrix: Matrix::Bt2020,
        }
    }
}

/// Encoder knobs shared by the colour and alpha images. `None` keeps libaom's
/// own default.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tuning {
    pub tune: Option<Tune>,
    pub row_mt: Option<bool>,
    pub tile_columns_log2: Option<u8>,
    pub tile_rows_log2: Option<u8>,
    pub sharpness: Option<u8>,
    pub deltaq_mode: Option<u8>,
    pub enable_qm: Option<bool>,
    pub qm_min: Option<u8>,
    pub qm_max: Option<u8>,
}

/// Everything one AVIF encode needs.
#[derive(Debug, Clone)]
pub struct AvifParams {
    pub width: usize,
    pub height: usize,
    pub bit_depth: u8,
    pub format: SourceFormat,
    pub subsampling: Subsampling,
    pub color: Color,
    /// libaom quantizer, 0 (best) to 63.
    pub quantizer: u8,
    pub alpha_quantizer: u8,
    /// libaom cpu-used, 0 (slowest) to 9.
    pub speed: u8,
    /// 0 uses every core.
    pub threads: usize,
    pub tuning: Tuning,
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    /// EXIF orientation, 1 to 8.
    pub orientation: u8,
    pub content_light_level: Option<(u16, u16)>,
}

/// Maps a 0..=100 quality to libaom's 63..=0 quantizer, as libavif does.
pub fn quality_to_quantizer(quality: u8) -> u8 {
    ((u32::from(100 - quality.min(100)) * 63 + 50) / 100) as u8
}

/// libaom's version string.
pub fn version() -> String {
    ffi::version()
}

fn encode_plane_set<T: Sample>(
    params: &AvifParams,
    quantizer: u8,
    monochrome: bool,
    planes: [&[T]; 3],
    chroma_width: usize,
    threads: usize,
) -> Result<CodedImage, AomError> {
    let size = std::mem::size_of::<T>();
    let tuning = &params.tuning;
    let optional = |value: Option<u8>| value.map_or(-1, i32::from);
    let subsampling = match params.subsampling {
        Subsampling::S420 => 0,
        Subsampling::S422 => 1,
        Subsampling::S444 => 2,
    };
    let config = ffi::RawConfig {
        width: params.width as u32,
        height: params.height as u32,
        bit_depth: u32::from(params.bit_depth),
        subsampling,
        monochrome: u32::from(monochrome),
        full_range: u32::from(params.color.full_range),
        color_primaries: u32::from(params.color.primaries),
        transfer: u32::from(params.color.transfer),
        matrix: u32::from(params.color.matrix_coefficients),
        quantizer: u32::from(quantizer),
        cpu_used: u32::from(params.speed),
        threads: threads as u32,
        tune: tuning.tune.map_or(-1, Tune::raw),
        row_mt: tuning.row_mt.map_or(-1, i32::from),
        tile_columns_log2: optional(tuning.tile_columns_log2),
        tile_rows_log2: optional(tuning.tile_rows_log2),
        sharpness: optional(tuning.sharpness),
        deltaq_mode: optional(tuning.deltaq_mode),
        enable_qm: tuning.enable_qm.map_or(-1, i32::from),
        qm_min: optional(tuning.qm_min),
        qm_max: optional(tuning.qm_max),
    };
    // Monochrome ignores the chroma planes, so they point at luma.
    let (u, v, chroma_stride) = if monochrome {
        (planes[0], planes[0], params.width)
    } else {
        (planes[1], planes[2], chroma_width)
    };
    let image = ffi::RawImage {
        planes: [
            planes[0].as_ptr().cast(),
            u.as_ptr().cast(),
            v.as_ptr().cast(),
        ],
        strides: [
            params.width * size,
            chroma_stride * size,
            chroma_stride * size,
        ],
        wide: u32::from(T::WIDE),
    };
    // SAFETY: the planes outlive the call, their strides and sizes match the
    // geometry in `config`, and `wide` follows the sample type.
    let data = unsafe { ffi::encode(&config, &image) }
        .map_err(|(code, message)| AomError::Encoder { code, message })?;

    let (sequence_header, mut info) = isobmff::find_sequence_header(&data)?;
    info.bit_depth = params.bit_depth;
    info.monochrome = monochrome;
    (info.subsampling_x, info.subsampling_y) = match (monochrome, params.subsampling) {
        (true, _) | (_, Subsampling::S420) => (true, true),
        (_, Subsampling::S422) => (true, false),
        (_, Subsampling::S444) => (false, false),
    };
    Ok(CodedImage {
        data,
        sequence_header,
        info,
    })
}

/// Encodes an interleaved pixel buffer into an AVIF file.
pub fn encode_avif<T: Sample>(source: &[T], params: &AvifParams) -> Result<Vec<u8>, AomError> {
    if params.width == 0 || params.height == 0 {
        return Err(AomError::invalid("width and height must be non-zero"));
    }
    if params.width > 65_536 || params.height > 65_536 {
        return Err(AomError::invalid("image dimensions must not exceed 65536"));
    }
    if !matches!(params.bit_depth, 8 | 10 | 12) || (params.bit_depth > 8) != T::WIDE {
        return Err(AomError::invalid(
            "bit_depth must be 8 for byte samples, or 10 or 12 for 16-bit samples",
        ));
    }
    if params.quantizer > 63 || params.alpha_quantizer > 63 || params.speed > 9 {
        return Err(AomError::invalid(
            "quantizer must be 0..=63 and speed 0..=9",
        ));
    }
    if params.color.matrix == Matrix::Identity
        && (params.subsampling != Subsampling::S444 || params.format.is_gray())
    {
        return Err(AomError::invalid(
            "the identity matrix needs 4:4:4 colour input",
        ));
    }
    let max = (1u32 << params.bit_depth) - 1;
    if T::WIDE && source.iter().any(|sample| sample.to_i32() as u32 > max) {
        return Err(AomError::invalid(format!(
            "pixel values must be in 0..={max} for a {}-bit encode",
            params.bit_depth
        )));
    }

    let threads = if params.threads == 0 {
        std::thread::available_parallelism().map_or(1, usize::from)
    } else {
        params.threads
    };
    let mono = params.format.is_gray();
    let planes = csc::convert(
        source,
        &Layout {
            width: params.width,
            height: params.height,
            format: params.format,
            subsampling: params.subsampling,
            matrix: params.color.matrix,
            bit_depth: params.bit_depth,
            threads,
        },
    )?;

    let color = encode_plane_set(
        params,
        params.quantizer,
        mono,
        [&planes.y, &planes.u, &planes.v],
        planes.chroma_width,
        threads,
    )?;
    let alpha = planes
        .alpha
        .as_deref()
        .map(|plane| {
            // Alpha is always a full-range monochrome image.
            let mut alpha_params = params.clone();
            alpha_params.color.full_range = true;
            alpha_params.color.matrix_coefficients = 2;
            encode_plane_set(
                &alpha_params,
                params.alpha_quantizer,
                true,
                [plane, plane, plane],
                0,
                threads,
            )
        })
        .transpose()?;

    let container = Container {
        width: params.width as u32,
        height: params.height as u32,
        colour: match &params.icc_profile {
            Some(profile) => Colour::Icc(profile),
            None => Colour::Nclx {
                primaries: u16::from(params.color.primaries),
                transfer: u16::from(params.color.transfer),
                matrix: u16::from(params.color.matrix_coefficients),
                full_range: params.color.full_range,
            },
        },
        exif: params.exif.as_deref(),
        orientation: params.orientation,
        content_light_level: params.content_light_level,
    };
    Ok(isobmff::write(&container, &color, alpha.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(format: SourceFormat) -> AvifParams {
        AvifParams {
            width: 17,
            height: 9,
            bit_depth: 8,
            format,
            subsampling: Subsampling::S420,
            color: Color::srgb_ycbcr(),
            quantizer: 20,
            alpha_quantizer: 20,
            speed: 9,
            threads: 1,
            tuning: Tuning::default(),
            icc_profile: None,
            exif: None,
            orientation: 1,
            content_light_level: None,
        }
    }

    #[test]
    fn quality_maps_to_the_libavif_quantizer() {
        assert_eq!(quality_to_quantizer(100), 0);
        assert_eq!(quality_to_quantizer(0), 63);
        assert_eq!(quality_to_quantizer(60), 25);
    }

    #[test]
    fn encodes_every_format_into_an_avif_file() {
        for format in [
            SourceFormat::Gray,
            SourceFormat::GrayAlpha,
            SourceFormat::Rgb,
            SourceFormat::Rgba,
        ] {
            let source = vec![90u8; 17 * 9 * format.channels()];
            let file = encode_avif(&source, &params(format)).expect("encode");
            assert_eq!(&file[4..12], b"ftypavif", "{format:?}");
        }
    }

    #[test]
    fn rejects_a_wrong_buffer_length() {
        let result = encode_avif(&[0u8; 10], &params(SourceFormat::Rgb));
        assert!(matches!(result, Err(AomError::Invalid(_))));
    }

    #[test]
    fn rejects_a_bit_depth_that_does_not_match_the_samples() {
        let mut wide = params(SourceFormat::Rgb);
        wide.bit_depth = 10;
        let result = encode_avif(&vec![0u8; 17 * 9 * 3], &wide);
        assert!(matches!(result, Err(AomError::Invalid(_))));
    }

    #[test]
    fn identity_matrix_needs_444() {
        let mut identity = params(SourceFormat::Rgb);
        identity.color = Color::srgb_identity();
        let result = encode_avif(&vec![0u8; 17 * 9 * 3], &identity);
        assert!(matches!(result, Err(AomError::Invalid(_))));
    }
}
