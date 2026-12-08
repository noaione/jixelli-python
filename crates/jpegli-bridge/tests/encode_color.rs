use jpegli_bridge::{JpegConfig, OptimizeConfig, optimize_jpeg};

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
