//! Gray with alpha, which image-tiff has no colour type for. Its
//! `extra_samples` helper is not a substitute: the predictor would still step
//! one sample at a time and corrupt the image.

use tiff::encoder::colortype::ColorType;
use tiff::tags::{PhotometricInterpretation, SampleFormat};

macro_rules! gray_alpha {
    ($name:ident, $sample:ty, $bits:literal, $format:ident, $predict:item) => {
        pub(super) struct $name;

        impl ColorType for $name {
            type Inner = $sample;
            const TIFF_VALUE: PhotometricInterpretation = PhotometricInterpretation::BlackIsZero;
            const BITS_PER_SAMPLE: &'static [u16] = &[$bits, $bits];
            const SAMPLE_FORMAT: &'static [SampleFormat] = &[SampleFormat::$format; 2];

            $predict
        }
    };
}

macro_rules! gray_alpha_integer {
    ($name:ident, $sample:ty, $bits:literal) => {
        gray_alpha!(
            $name,
            $sample,
            $bits,
            Uint,
            fn horizontal_predict(row: &[$sample], result: &mut Vec<$sample>) {
                result.extend_from_slice(&row[..2]);
                result.extend(
                    row.iter()
                        .zip(&row[2..])
                        .map(|(previous, current)| current.wrapping_sub(*previous)),
                );
            }
        );
    };
}

gray_alpha_integer!(GrayAlpha8, u8, 8);
gray_alpha_integer!(GrayAlpha16, u16, 16);
gray_alpha!(
    GrayAlpha32Float,
    f32,
    32,
    IEEEFP,
    // image-tiff rejects the horizontal predictor for float before calling this.
    fn horizontal_predict(_: &[f32], _: &mut Vec<f32>) {
        unreachable!()
    }
);
