use jpegli_bridge::{ColorSpace, JpegConfig, OptimizeConfig, optimize_jpeg};

#[test]
fn quality_100_defaults_to_ycbcr() {
    let pixels = vec![128; 16 * 16 * 3];
    let mut config = JpegConfig::new(16, 16);
    config.quality = Some(100);
    let ycbcr = config.encode_u8(&pixels).expect("encode YCbCr");
    optimize_jpeg(&ycbcr.data, &OptimizeConfig::default()).expect("optimize YCbCr");

    config.yuv = false;
    let rgb = config.encode_u8(&pixels).expect("encode RGB");
    assert!(optimize_jpeg(&rgb.data, &OptimizeConfig::default()).is_err());
}

#[test]
fn auto_color_shift_correction_reads_rgb_channels_for_bgr_and_argb() {
    let bgr = [40u8, 120, 180].repeat(16 * 16);
    let mut auto = JpegConfig::new(16, 16)
        .with_color_space(ColorSpace::ExtBgr)
        .with_quality(85);
    let mut forced = auto.clone();
    forced.color_shift_correction = Some(1.0);
    assert_eq!(
        auto.encode_u8(&bgr).unwrap().data,
        forced.encode_u8(&bgr).unwrap().data
    );

    let argb = [255u8, 180, 120, 40].repeat(16 * 16);
    auto.color_space = ColorSpace::ExtArgb;
    let mut forced_argb = auto.clone();
    forced_argb.color_shift_correction = Some(1.0);
    assert_eq!(
        auto.encode_u8(&argb).unwrap().data,
        forced_argb.encode_u8(&argb).unwrap().data
    );
}

#[test]
fn convert_rgb_respects_sequential_layout_when_search_is_off() {
    let pixels: Vec<u8> = (0..32 * 32 * 3).map(|i| (i * 11 % 256) as u8).collect();
    let mut enc = JpegConfig::new(32, 32).with_quality(100);
    enc.yuv = false;
    let rgb_jpeg = enc.encode_u8(&pixels).expect("encode RGB").data;

    let seq = optimize_jpeg(
        &rgb_jpeg,
        &OptimizeConfig {
            convert_rgb: true,
            progressive_search: false,
            progressive_level: 0,
            ..Default::default()
        },
    )
    .expect("convert_rgb sequential");
    assert!(seq.windows(2).any(|w| w == [0xFF, 0xC0]), "expected SOF0");
    assert!(
        !seq.windows(2).any(|w| w == [0xFF, 0xC2]),
        "unexpected SOF2"
    );
}
