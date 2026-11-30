use crate::source::Source;
use serde::Serialize;

#[derive(Serialize, Default)]
pub struct Scores {
    pub ssim2: Option<f64>,
    pub butteraugli_max: Option<f64>,
    pub butteraugli_3n: Option<f64>,
    /// None when identical (lossless) -- see `lossless` on the row, never a huge number
    pub psnr_y: Option<f64>,
    pub identical: bool,
}

fn luma601(rgb: &[u8]) -> Vec<u8> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .map(|p| ((299 * p[0] as u32 + 587 * p[1] as u32 + 114 * p[2] as u32 + 500) / 1000) as u8)
        .collect()
}

pub fn score(r: &Source, dist: &[u8]) -> Scores {
    use rgb::FromSlice;
    let (w, h) = (r.w, r.h);
    let mut s = Scores::default();
    // PSNR-Y: gray sources compare their own plane, RGB sources BT.601 luma of both sides
    let (ry, dy) = (
        r.gray.clone().unwrap_or_else(|| luma601(&r.rgb)),
        luma601(dist),
    );
    let se: u64 = ry
        .iter()
        .zip(&dy)
        .map(|(&a, &b)| {
            let d = a as i64 - b as i64;
            (d * d) as u64
        })
        .sum();
    s.identical = r.rgb == dist;
    if se > 0 {
        s.psnr_y = Some(10.0 * (255.0f64 * 255.0 * ry.len() as f64 / se as f64).log10());
    }

    use ssimu2_lite::RgbImage;
    s.ssim2 = (|| {
        ssimu2_lite::compare(
            RgbImage::srgb8(&r.rgb, w, h, w * 3).ok()?,
            RgbImage::srgb8(dist, w, h, w * 3).ok()?,
        )
        .ok()
    })();
    let p = butteraugli::ButteraugliParams::new();
    if let Ok(b) = butteraugli::butteraugli(
        imgref::Img::new(r.rgb.as_rgb(), w, h),
        imgref::Img::new(dist.as_rgb(), w, h),
        &p,
    ) {
        s.butteraugli_max = Some(b.score);
        s.butteraugli_3n = Some(b.pnorm_3);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_and_noisy() {
        let rgb: Vec<u8> = (0..64 * 64 * 3).map(|i| (i * 7 % 251) as u8).collect();
        let src = Source {
            w: 64,
            h: 64,
            rgb: rgb.clone(),
            gray: None,
        };
        let s = score(&src, &rgb);
        assert!(s.identical && s.psnr_y.is_none());
        assert!(s.ssim2.unwrap() > 99.0);
        assert!(s.butteraugli_max.unwrap() < 0.01);
        let mut noisy = rgb;
        noisy
            .iter_mut()
            .step_by(5)
            .for_each(|v| *v = v.wrapping_add(20));
        let n = score(&src, &noisy);
        assert!(n.psnr_y.unwrap() < 60.0 && n.ssim2.unwrap() < s.ssim2.unwrap());
    }
}
