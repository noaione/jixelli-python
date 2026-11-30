//! Interleaved RGB(A) or gray(A) to planar YCbCr, in Rust, so libaom receives
//! ready planes instead of an RGB copy it would convert itself.
//!
//! The colour matrices go through yuvutils-rs (`yuv`), which is SIMD on x86-64
//! and arm64: on a 12 MP image it was 19x faster than a scalar fixed-point loop
//! at 8-bit and 5x at 10-bit (single thread each), within one level of it.
//! Only the identity matrix (G, B, R stored as Y, Cb, Cr), gray and the alpha
//! plane are handled here, because they are plain copies.

use yuv::{
    BufferStoreMut, YuvChromaSubsampling, YuvConversionMode, YuvError, YuvPlanarImageMut, YuvRange,
    YuvStandardMatrix,
};

use crate::{AomError, Subsampling};

/// Y, U and V planes.
type YuvPlanes<T> = (Vec<T>, Vec<T>, Vec<T>);

/// A sample type: 8-bit bytes or 16-bit words.
pub trait Sample: Copy + Default + 'static {
    /// The planes hold 16-bit samples, so libaom needs its high bit depth path.
    const WIDE: bool;
    fn to_i32(self) -> i32;
    fn from_i32(value: i32) -> Self;

    /// Converts a non-identity RGB or RGBA buffer to Y, U and V planes.
    #[doc(hidden)]
    fn rgb_to_planes(source: &[Self], layout: &Layout) -> Result<YuvPlanes<Self>, AomError>;
}

/// How the interleaved source is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

impl SourceFormat {
    /// Samples per pixel.
    pub fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }

    pub fn has_alpha(self) -> bool {
        matches!(self, Self::GrayAlpha | Self::Rgba)
    }

    pub fn is_gray(self) -> bool {
        matches!(self, Self::Gray | Self::GrayAlpha)
    }
}

/// The RGB to YCbCr matrix; identity stores G, B, R as Y, Cb, Cr.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matrix {
    Identity,
    Bt601,
    Bt709,
    Bt2020,
}

impl Matrix {
    fn standard(self) -> YuvStandardMatrix {
        match self {
            Self::Bt709 => YuvStandardMatrix::Bt709,
            Self::Bt2020 => YuvStandardMatrix::Bt2020,
            // Identity never reaches yuv; it is a plane copy below.
            Self::Bt601 | Self::Identity => YuvStandardMatrix::Bt601,
        }
    }
}

pub struct Planes<T> {
    pub y: Vec<T>,
    pub u: Vec<T>,
    pub v: Vec<T>,
    pub alpha: Option<Vec<T>>,
    /// Samples per row of the chroma planes.
    pub chroma_width: usize,
}

pub struct Layout {
    pub width: usize,
    pub height: usize,
    pub format: SourceFormat,
    pub subsampling: Subsampling,
    pub matrix: Matrix,
    pub bit_depth: u8,
}

impl Layout {
    fn yuv_subsampling(&self) -> YuvChromaSubsampling {
        match self.subsampling {
            Subsampling::S420 => YuvChromaSubsampling::Yuv420,
            Subsampling::S422 => YuvChromaSubsampling::Yuv422,
            Subsampling::S444 => YuvChromaSubsampling::Yuv444,
        }
    }

    fn row_stride(&self) -> u32 {
        (self.width * self.format.channels()) as u32
    }
}

/// yuv hands back owned planes sized exactly width * height (and the matching
/// chroma size), so they can go to libaom as they are.
fn owned<T: Copy + std::fmt::Debug>(store: BufferStoreMut<'_, T>) -> Vec<T> {
    match store {
        BufferStoreMut::Owned(plane) => plane,
        BufferStoreMut::Borrowed(plane) => plane.to_vec(),
    }
}

fn into_planes<T: Copy + std::fmt::Debug>(image: YuvPlanarImageMut<'_, T>) -> YuvPlanes<T> {
    (
        owned(image.y_plane),
        owned(image.u_plane),
        owned(image.v_plane),
    )
}

fn yuv_error(error: YuvError) -> AomError {
    AomError::invalid(format!("colour conversion failed: {error}"))
}

impl Sample for u8 {
    const WIDE: bool = false;
    fn to_i32(self) -> i32 {
        i32::from(self)
    }
    fn from_i32(value: i32) -> Self {
        value as u8
    }

    fn rgb_to_planes(source: &[Self], layout: &Layout) -> Result<YuvPlanes<Self>, AomError> {
        let mut image = YuvPlanarImageMut::<u8>::alloc(
            layout.width as u32,
            layout.height as u32,
            layout.yuv_subsampling(),
        );
        let stride = layout.row_stride();
        let (range, matrix, mode) = (
            YuvRange::Full,
            layout.matrix.standard(),
            YuvConversionMode::Balanced,
        );
        let rgba = layout.format == SourceFormat::Rgba;
        match (rgba, layout.subsampling) {
            (false, Subsampling::S420) => {
                yuv::rgb_to_yuv420(&mut image, source, stride, range, matrix, mode)
            }
            (false, Subsampling::S422) => {
                yuv::rgb_to_yuv422(&mut image, source, stride, range, matrix, mode)
            }
            (false, Subsampling::S444) => {
                yuv::rgb_to_yuv444(&mut image, source, stride, range, matrix, mode)
            }
            (true, Subsampling::S420) => {
                yuv::rgba_to_yuv420(&mut image, source, stride, range, matrix, mode)
            }
            (true, Subsampling::S422) => {
                yuv::rgba_to_yuv422(&mut image, source, stride, range, matrix, mode)
            }
            (true, Subsampling::S444) => {
                yuv::rgba_to_yuv444(&mut image, source, stride, range, matrix, mode)
            }
        }
        .map_err(yuv_error)?;
        Ok(into_planes(image))
    }
}

impl Sample for u16 {
    const WIDE: bool = true;
    fn to_i32(self) -> i32 {
        i32::from(self)
    }
    fn from_i32(value: i32) -> Self {
        value as u16
    }

    fn rgb_to_planes(source: &[Self], layout: &Layout) -> Result<YuvPlanes<Self>, AomError> {
        let mut image = YuvPlanarImageMut::<u16>::alloc(
            layout.width as u32,
            layout.height as u32,
            layout.yuv_subsampling(),
        );
        let stride = layout.row_stride();
        let (range, matrix) = (YuvRange::Full, layout.matrix.standard());
        let rgba = layout.format == SourceFormat::Rgba;
        match (layout.bit_depth, rgba, layout.subsampling) {
            (10, false, Subsampling::S420) => {
                yuv::rgb10_to_i010(&mut image, source, stride, range, matrix)
            }
            (10, false, Subsampling::S422) => {
                yuv::rgb10_to_i210(&mut image, source, stride, range, matrix)
            }
            (10, false, Subsampling::S444) => {
                yuv::rgb10_to_i410(&mut image, source, stride, range, matrix)
            }
            (10, true, Subsampling::S420) => {
                yuv::rgba10_to_i010(&mut image, source, stride, range, matrix)
            }
            (10, true, Subsampling::S422) => {
                yuv::rgba10_to_i210(&mut image, source, stride, range, matrix)
            }
            (10, true, Subsampling::S444) => {
                yuv::rgba10_to_i410(&mut image, source, stride, range, matrix)
            }
            (12, false, Subsampling::S420) => {
                yuv::rgb12_to_i012(&mut image, source, stride, range, matrix)
            }
            (12, false, Subsampling::S422) => {
                yuv::rgb12_to_i212(&mut image, source, stride, range, matrix)
            }
            (12, false, Subsampling::S444) => {
                yuv::rgb12_to_i412(&mut image, source, stride, range, matrix)
            }
            (12, true, Subsampling::S420) => {
                yuv::rgba12_to_i012(&mut image, source, stride, range, matrix)
            }
            (12, true, Subsampling::S422) => {
                yuv::rgba12_to_i212(&mut image, source, stride, range, matrix)
            }
            (12, true, Subsampling::S444) => {
                yuv::rgba12_to_i412(&mut image, source, stride, range, matrix)
            }
            (depth, _, _) => {
                return Err(AomError::invalid(format!(
                    "no 16-bit conversion for {depth}-bit input"
                )));
            }
        }
        .map_err(yuv_error)?;
        Ok(into_planes(image))
    }
}

/// Splits the interleaved buffer into planes, converting colour on the way.
pub fn convert<T: Sample>(source: &[T], layout: &Layout) -> Result<Planes<T>, AomError> {
    let Layout {
        width,
        height,
        format,
        ..
    } = *layout;
    let channels = format.channels();
    let expected = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(channels))
        .ok_or_else(|| AomError::invalid("width * height * channels overflows"))?;
    if source.len() != expected {
        return Err(AomError::invalid(format!(
            "the pixel buffer holds {} samples, expected {expected}",
            source.len()
        )));
    }

    let alpha = format.has_alpha().then(|| {
        source
            .chunks_exact(channels)
            .map(|pixel| pixel[channels - 1])
            .collect::<Vec<T>>()
    });

    if format.is_gray() {
        let y = source
            .chunks_exact(channels)
            .map(|pixel| pixel[0])
            .collect();
        return Ok(Planes {
            y,
            u: Vec::new(),
            v: Vec::new(),
            alpha,
            chroma_width: 0,
        });
    }

    if layout.matrix == Matrix::Identity {
        // 4:4:4 only: G, B, R go straight into the three planes.
        let mut y = Vec::with_capacity(width * height);
        let mut u = Vec::with_capacity(width * height);
        let mut v = Vec::with_capacity(width * height);
        for pixel in source.chunks_exact(channels) {
            y.push(pixel[1]);
            u.push(pixel[2]);
            v.push(pixel[0]);
        }
        return Ok(Planes {
            y,
            u,
            v,
            alpha,
            chroma_width: width,
        });
    }

    let (y, u, v) = T::rgb_to_planes(source, layout)?;
    let chroma_width = match layout.subsampling {
        Subsampling::S444 => width,
        Subsampling::S420 | Subsampling::S422 => width.div_ceil(2),
    };
    Ok(Planes {
        y,
        u,
        v,
        alpha,
        chroma_width,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(format: SourceFormat, subsampling: Subsampling, matrix: Matrix) -> Layout {
        Layout {
            width: 13,
            height: 11,
            format,
            subsampling,
            matrix,
            bit_depth: 8,
        }
    }

    fn source(channels: usize) -> Vec<u8> {
        (0..13 * 11 * channels)
            .map(|i| (i * 37 % 256) as u8)
            .collect()
    }

    #[test]
    fn grey_colours_stay_neutral() {
        let data = vec![128u8; 13 * 11 * 3];
        let layout = layout(SourceFormat::Rgb, Subsampling::S420, Matrix::Bt601);
        let planes = convert(&data, &layout).unwrap();
        assert!(planes.y.iter().all(|&y| y.abs_diff(128) <= 1));
        assert!(
            planes
                .u
                .iter()
                .chain(&planes.v)
                .all(|&c| c.abs_diff(128) <= 1)
        );
    }

    #[test]
    fn white_and_black_hit_the_range_ends() {
        let layout = layout(SourceFormat::Rgb, Subsampling::S444, Matrix::Bt601);
        let white = convert(&vec![255u8; 13 * 11 * 3], &layout).unwrap();
        assert!(white.y.iter().all(|&y| y >= 254));
        let black = convert(&vec![0u8; 13 * 11 * 3], &layout).unwrap();
        assert!(black.y.iter().all(|&y| y <= 1));
        assert!(black.u.iter().all(|&c| c.abs_diff(128) <= 1));
    }

    #[test]
    fn chroma_planes_cover_odd_sizes() {
        let layout = layout(SourceFormat::Rgb, Subsampling::S420, Matrix::Bt601);
        let planes = convert(&source(3), &layout).unwrap();
        assert_eq!(planes.y.len(), 13 * 11);
        assert_eq!(planes.chroma_width, 7);
        assert_eq!(planes.u.len(), 7 * 6);
        assert_eq!(planes.v.len(), 7 * 6);
    }

    #[test]
    fn rgba_matches_rgb_and_keeps_alpha() {
        let rgba = source(4);
        let rgb: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        let with_alpha = convert(
            &rgba,
            &layout(SourceFormat::Rgba, Subsampling::S420, Matrix::Bt709),
        )
        .unwrap();
        let without = convert(
            &rgb,
            &layout(SourceFormat::Rgb, Subsampling::S420, Matrix::Bt709),
        )
        .unwrap();
        assert_eq!(with_alpha.y, without.y);
        assert_eq!(with_alpha.u, without.u);
        let expected: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        assert_eq!(with_alpha.alpha, Some(expected));
    }

    #[test]
    fn identity_stores_g_b_r() {
        let data = [10u8, 20, 30].repeat(13 * 11);
        let layout = layout(SourceFormat::Rgb, Subsampling::S444, Matrix::Identity);
        let planes = convert(&data, &layout).unwrap();
        assert!(planes.y.iter().all(|&y| y == 20));
        assert!(planes.u.iter().all(|&b| b == 30));
        assert!(planes.v.iter().all(|&r| r == 10));
    }

    #[test]
    fn wide_samples_convert_at_10_and_12_bit() {
        for depth in [10u8, 12] {
            let max = (1u16 << depth) - 1;
            let data = vec![max; 13 * 11 * 3];
            let mut wide = layout(SourceFormat::Rgb, Subsampling::S422, Matrix::Bt2020);
            wide.bit_depth = depth;
            let planes = convert(&data, &wide).unwrap();
            assert!(planes.y.iter().all(|&y| y >= max - 1), "{depth}-bit white");
            assert_eq!(planes.chroma_width, 7);
        }
    }
}
