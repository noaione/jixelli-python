//! Interleaved RGB(A) or gray(A) to planar YCbCr, in Rust, so libaom receives
//! ready planes instead of an RGB copy it would convert itself.

use std::thread;

use crate::{AomError, Subsampling};

/// A sample type: 8-bit bytes or 16-bit words.
pub trait Sample: Copy + Default + Send + Sync + 'static {
    /// The planes hold 16-bit samples, so libaom needs its high bit depth path.
    const WIDE: bool;
    fn to_i32(self) -> i32;
    fn from_i32(value: i32) -> Self;
}

impl Sample for u8 {
    const WIDE: bool = false;
    fn to_i32(self) -> i32 {
        i32::from(self)
    }
    fn from_i32(value: i32) -> Self {
        value as u8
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
    /// The (Kr, Kb) luma weights in 1/16384 units.
    fn weights(self) -> (i32, i32) {
        match self {
            Self::Identity => (0, 0),
            Self::Bt601 => (4899, 1868),
            Self::Bt709 => (3483, 1182),
            Self::Bt2020 => (4303, 972),
        }
    }
}

pub(crate) struct Planes<T> {
    pub y: Vec<T>,
    pub u: Vec<T>,
    pub v: Vec<T>,
    pub alpha: Option<Vec<T>>,
    /// Samples per row of the chroma planes.
    pub chroma_width: usize,
}

const SHIFT: u32 = 14;
const ROUND: i32 = 1 << (SHIFT - 1);

/// Fixed-point constants for one matrix and bit depth.
#[derive(Clone, Copy)]
struct Coefficients {
    kr: i32,
    kg: i32,
    kb: i32,
    cb_scale: i32,
    cr_scale: i32,
    mid: i32,
    max: i32,
}

impl Coefficients {
    fn new(matrix: Matrix, bit_depth: u8) -> Self {
        let (kr, kb) = matrix.weights();
        let one = 1 << SHIFT;
        let max = (1i32 << bit_depth) - 1;
        Self {
            kr,
            kg: one - kr - kb,
            kb,
            // 1 / (2 * (1 - K)) of the blue and red differences.
            cb_scale: ((one as f64) / (2.0 * (1.0 - f64::from(kb) / one as f64))).round() as i32,
            cr_scale: ((one as f64) / (2.0 * (1.0 - f64::from(kr) / one as f64))).round() as i32,
            mid: 1 << (bit_depth - 1),
            max,
        }
    }

    #[inline]
    fn luma(self, r: i32, g: i32, b: i32) -> i32 {
        ((self.kr * r + self.kg * g + self.kb * b + ROUND) >> SHIFT).clamp(0, self.max)
    }

    #[inline]
    fn chroma(self, r: i32, g: i32, b: i32) -> (i32, i32) {
        let y = (self.kr * r + self.kg * g + self.kb * b + ROUND) >> SHIFT;
        let cb = (((b - y) * self.cb_scale + ROUND) >> SHIFT) + self.mid;
        let cr = (((r - y) * self.cr_scale + ROUND) >> SHIFT) + self.mid;
        (cb.clamp(0, self.max), cr.clamp(0, self.max))
    }
}

pub(crate) struct Layout {
    pub width: usize,
    pub height: usize,
    pub format: SourceFormat,
    pub subsampling: Subsampling,
    pub matrix: Matrix,
    pub bit_depth: u8,
    pub threads: usize,
}

fn steps(subsampling: Subsampling) -> (usize, usize) {
    match subsampling {
        Subsampling::S420 => (2, 2),
        Subsampling::S422 => (2, 1),
        Subsampling::S444 => (1, 1),
    }
}

/// Splits the interleaved buffer into planes, converting colour on the way.
pub(crate) fn convert<T: Sample>(source: &[T], layout: &Layout) -> Result<Planes<T>, AomError> {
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

    let mut alpha = format
        .has_alpha()
        .then(|| vec![T::default(); width * height]);
    if format.is_gray() {
        let mut y = vec![T::default(); width * height];
        for (index, sample) in source.chunks_exact(channels).enumerate() {
            y[index] = sample[0];
            if let Some(plane) = alpha.as_mut() {
                plane[index] = sample[1];
            }
        }
        return Ok(Planes {
            y,
            u: Vec::new(),
            v: Vec::new(),
            alpha,
            chroma_width: 0,
        });
    }

    let (hstep, vstep) = steps(layout.subsampling);
    let chroma_width = width.div_ceil(hstep);
    let chroma_height = height.div_ceil(vstep);
    let mut y = vec![T::default(); width * height];
    let mut u = vec![T::default(); chroma_width * chroma_height];
    let mut v = vec![T::default(); chroma_width * chroma_height];

    let coefficients = Coefficients::new(layout.matrix, layout.bit_depth);
    let workers = layout.threads.clamp(1, chroma_height);
    let chroma_rows = chroma_height.div_ceil(workers);
    let luma_rows = chroma_rows * vstep;

    let alpha_chunks: Vec<Option<&mut [T]>> = match alpha.as_mut() {
        Some(plane) => plane.chunks_mut(luma_rows * width).map(Some).collect(),
        None => (0..workers).map(|_| None).collect(),
    };
    let jobs = y
        .chunks_mut(luma_rows * width)
        .zip(u.chunks_mut(chroma_rows * chroma_width))
        .zip(v.chunks_mut(chroma_rows * chroma_width))
        .zip(alpha_chunks)
        .enumerate()
        .map(|(index, (((y, u), v), alpha))| Job {
            first_row: index * luma_rows,
            chunk: Chunk {
                rows: y.len() / width,
                chroma_width,
                y,
                u,
                v,
                alpha,
            },
        });

    let run = |job: Job<'_, T>| {
        let rows = job.chunk.rows;
        let source =
            &source[job.first_row * width * channels..(job.first_row + rows) * width * channels];
        convert_rows(source, layout, coefficients, job.chunk);
    };

    if workers == 1 {
        jobs.for_each(run);
    } else {
        thread::scope(|scope| {
            for job in jobs {
                scope.spawn(move || run(job));
            }
        });
    }

    Ok(Planes {
        y,
        u,
        v,
        alpha,
        chroma_width,
    })
}

struct Job<'a, T> {
    first_row: usize,
    chunk: Chunk<'a, T>,
}

struct Chunk<'a, T> {
    rows: usize,
    chroma_width: usize,
    y: &'a mut [T],
    u: &'a mut [T],
    v: &'a mut [T],
    alpha: Option<&'a mut [T]>,
}

/// Converts a band of whole chroma rows.
fn convert_rows<T: Sample>(
    source: &[T],
    layout: &Layout,
    coefficients: Coefficients,
    chunk: Chunk<'_, T>,
) {
    let width = layout.width;
    let channels = layout.format.channels();
    let (hstep, vstep) = steps(layout.subsampling);
    let identity = layout.matrix == Matrix::Identity;
    let Chunk {
        rows,
        chroma_width,
        y,
        u,
        v,
        mut alpha,
    } = chunk;

    if identity {
        // 4:4:4 only: G, B, R go straight into the three planes.
        for (index, pixel) in source.chunks_exact(channels).enumerate() {
            y[index] = pixel[1];
            u[index] = pixel[2];
            v[index] = pixel[0];
        }
    } else {
        for (row, out) in source
            .chunks_exact(width * channels)
            .zip(y.chunks_exact_mut(width))
        {
            for (pixel, sample) in row.chunks_exact(channels).zip(out.iter_mut()) {
                let value =
                    coefficients.luma(pixel[0].to_i32(), pixel[1].to_i32(), pixel[2].to_i32());
                *sample = T::from_i32(value);
            }
        }
        for (chroma_row, (u_row, v_row)) in u
            .chunks_exact_mut(chroma_width)
            .zip(v.chunks_exact_mut(chroma_width))
            .enumerate()
        {
            let top = chroma_row * vstep;
            let bottom = (top + vstep).min(rows);
            for (cx, (u_out, v_out)) in u_row.iter_mut().zip(v_row.iter_mut()).enumerate() {
                let left = cx * hstep;
                let right = (left + hstep).min(width);
                let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
                for row in top..bottom {
                    for column in left..right {
                        let at = (row * width + column) * channels;
                        r += source[at].to_i32();
                        g += source[at + 1].to_i32();
                        b += source[at + 2].to_i32();
                    }
                }
                let count = ((bottom - top) * (right - left)) as i32;
                let half = count / 2;
                let (cb, cr) =
                    coefficients.chroma((r + half) / count, (g + half) / count, (b + half) / count);
                *u_out = T::from_i32(cb);
                *v_out = T::from_i32(cr);
            }
        }
    }

    if let Some(plane) = alpha.as_mut() {
        for (pixel, out) in source.chunks_exact(channels).zip(plane.iter_mut()) {
            *out = pixel[channels - 1];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(format: SourceFormat, subsampling: Subsampling, threads: usize) -> Layout {
        Layout {
            width: 13,
            height: 11,
            format,
            subsampling,
            matrix: Matrix::Bt601,
            bit_depth: 8,
            threads,
        }
    }

    fn source(channels: usize) -> Vec<u8> {
        (0..13 * 11 * channels)
            .map(|i| (i * 37 % 256) as u8)
            .collect()
    }

    #[test]
    fn thread_count_does_not_change_the_planes() {
        for subsampling in [Subsampling::S420, Subsampling::S422, Subsampling::S444] {
            let data = source(4);
            let one = convert(&data, &layout(SourceFormat::Rgba, subsampling, 1)).unwrap();
            let many = convert(&data, &layout(SourceFormat::Rgba, subsampling, 5)).unwrap();
            assert_eq!(one.y, many.y, "{subsampling:?}");
            assert_eq!(one.u, many.u, "{subsampling:?}");
            assert_eq!(one.v, many.v, "{subsampling:?}");
            assert_eq!(one.alpha, many.alpha, "{subsampling:?}");
        }
    }

    #[test]
    fn grey_colours_stay_neutral() {
        let data = vec![128u8; 13 * 11 * 3];
        let planes = convert(&data, &layout(SourceFormat::Rgb, Subsampling::S420, 2)).unwrap();
        assert!(planes.y.iter().all(|&y| y == 128));
        assert!(planes.u.iter().chain(&planes.v).all(|&c| c == 128));
    }

    #[test]
    fn white_and_black_hit_the_range_ends() {
        let white = convert(
            &vec![255u8; 13 * 11 * 3],
            &layout(SourceFormat::Rgb, Subsampling::S444, 1),
        )
        .unwrap();
        assert!(white.y.iter().all(|&y| y == 255));
        let black = convert(
            &vec![0u8; 13 * 11 * 3],
            &layout(SourceFormat::Rgb, Subsampling::S444, 1),
        )
        .unwrap();
        assert!(black.y.iter().all(|&y| y == 0));
        assert!(black.u.iter().all(|&c| c == 128));
    }

    #[test]
    fn chroma_planes_cover_odd_sizes() {
        let planes = convert(&source(3), &layout(SourceFormat::Rgb, Subsampling::S420, 1)).unwrap();
        assert_eq!(planes.chroma_width, 7);
        assert_eq!(planes.u.len(), 7 * 6);
    }
}
