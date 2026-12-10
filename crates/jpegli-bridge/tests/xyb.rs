use jpegli_bridge::{
    ColorSpace, JpegConfig, OptimizeConfig, Subsampling, estimate_quality, optimize_jpeg,
};

/// The 24x24 image the fixtures under tests/data were made from.
fn pixels() -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..24u32 {
        for x in 0..24u32 {
            data.extend([
                ((x * 10 + y * 3) % 256) as u8,
                ((y * 10 + x * 2) % 256) as u8,
                ((x * y) % 256) as u8,
            ]);
        }
    }
    data
}

fn xyb_config() -> JpegConfig {
    let mut config = JpegConfig::new(24, 24);
    config.xyb = true;
    config
}

/// Marker codes of every segment before the first scan, with their payloads.
fn segments(data: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = Vec::new();
    let mut pos = 2;
    while pos + 4 <= data.len() {
        let marker = data[pos + 1];
        let length = usize::from(u16::from_be_bytes([data[pos + 2], data[pos + 3]]));
        out.push((marker, &data[pos + 4..pos + 2 + length]));
        if marker == 0xDA {
            break;
        }
        pos += 2 + length;
    }
    out
}

/// `(id, h, v)` of every frame component.
fn components(data: &[u8]) -> Vec<(u8, u8, u8)> {
    let (_, sof) = segments(data)
        .into_iter()
        .find(|(marker, _)| matches!(marker, 0xC0..=0xC2))
        .expect("SOF");
    sof[6..6 + 3 * usize::from(sof[5])]
        .chunks(3)
        .map(|c| (c[0], c[1] >> 4, c[1] & 0x0F))
        .collect()
}

/// The encoder is the same code `cjpegli --xyb` runs, so the bytes must match.
#[test]
fn output_is_byte_identical_to_cjpegli() {
    let mut cases: Vec<(JpegConfig, &[u8])> = Vec::new();
    let mut config = xyb_config();
    config.quality = Some(75);
    cases.push((config, include_bytes!("data/xyb_q75.jpg")));
    for (subsampling, fixture) in [
        (
            Subsampling::S420,
            &include_bytes!("data/xyb_420_q60.jpg")[..],
        ),
        (
            Subsampling::S422,
            &include_bytes!("data/xyb_422_q60.jpg")[..],
        ),
        (
            Subsampling::S440,
            &include_bytes!("data/xyb_440_q60.jpg")[..],
        ),
    ] {
        let mut config = xyb_config();
        config.quality = Some(60);
        config.subsampling = subsampling;
        cases.push((config, fixture));
    }
    let mut config = xyb_config();
    config.distance = Some(3.0);
    config.progressive_level = 0;
    cases.push((config, include_bytes!("data/xyb_d3_p0.jpg")));

    for (config, fixture) in cases {
        let ours = config.encode_u8(&pixels()).expect("encode").data;
        assert!(
            ours == fixture,
            "{:?}: {} bytes vs cjpegli's {}",
            config.subsampling,
            ours.len(),
            fixture.len()
        );
    }
}

#[test]
fn markers_describe_an_rgb_tagged_xyb_file() {
    let mut config = xyb_config();
    config.quality = Some(80);
    let data = config.encode_u8(&pixels()).expect("encode").data;
    let markers = segments(&data);

    assert!(markers.iter().all(|(marker, _)| *marker != 0xE0), "no JFIF");
    assert!(
        markers
            .iter()
            .any(|(marker, body)| *marker == 0xEE && body.starts_with(b"Adobe"))
    );
    let icc: Vec<u8> = markers
        .iter()
        .filter(|(marker, body)| *marker == 0xE2 && body.starts_with(b"ICC_PROFILE\0"))
        .flat_map(|(_, body)| body[14..].iter().copied())
        .collect();
    assert_eq!(icc.len(), 720);
    assert_eq!(&icc[36..40], b"acsp");
    assert_eq!(
        components(&data),
        [(b'R', 1, 1), (b'G', 1, 1), (b'B', 1, 1)]
    );
}

#[test]
fn subsampling_follows_cjpegli_swapped_factors() {
    let expect = |subsampling: Subsampling, factors: [(u8, u8); 3]| {
        let mut config = xyb_config();
        config.quality = Some(60);
        config.subsampling = subsampling;
        let data = config.encode_u8(&pixels()).expect("encode").data;
        let got: Vec<(u8, u8)> = components(&data)
            .into_iter()
            .map(|(_, h, v)| (h, v))
            .collect();
        assert_eq!(got, factors, "{subsampling:?}");
    };
    expect(Subsampling::Auto, [(1, 1); 3]);
    expect(Subsampling::S444, [(1, 1); 3]);
    expect(Subsampling::S420, [(2, 2), (2, 2), (1, 1)]);
    expect(Subsampling::S422, [(2, 2), (2, 2), (1, 2)]);
    expect(Subsampling::S440, [(2, 2), (2, 2), (2, 1)]);
}

#[test]
fn estimator_reads_the_quality_back() {
    for quality in [20, 60, 90] {
        let mut config = xyb_config();
        config.quality = Some(quality);
        let data = config.encode_u8(&pixels()).expect("encode").data;
        let estimate = estimate_quality(&data).expect("estimate");
        assert_eq!(
            (estimate.quality, estimate.table),
            (Some(quality), "jpegli")
        );
    }
}

#[test]
fn wider_samples_encode_the_same_picture() {
    let mut config = xyb_config();
    config.quality = Some(85);
    let narrow = config.encode_u8(&pixels()).expect("u8").data;

    let wide: Vec<u16> = pixels().iter().map(|&v| u16::from(v) * 257).collect();
    let from_u16 = config.encode_u16(&wide).expect("u16").data;
    let float: Vec<f32> = pixels().iter().map(|&v| f32::from(v) / 255.0).collect();
    let from_f32 = config.encode_f32(&float).expect("f32").data;

    for other in [&from_u16, &from_f32] {
        // Float rounding may move a coefficient by one, so compare size, not bytes.
        let (a, b) = (narrow.len() as f64, other.len() as f64);
        assert!((a - b).abs() / a < 0.02, "{a} vs {b}");
        assert_eq!(components(&narrow), components(other));
    }
}

#[test]
fn incompatible_options_are_rejected() {
    let reject = |edit: fn(&mut JpegConfig)| {
        let mut config = xyb_config();
        edit(&mut config);
        assert!(config.encode_u8(&pixels()).is_err());
    };
    reject(|c| c.rgb = true);
    reject(|c| c.std_quant = true);
    reject(|c| c.sharp_yuv = true);
    reject(|c| c.quant_tables = Some(([8; 64], [8; 64])));
    reject(|c| c.icc_profile = Some(vec![0; 128]));
    reject(|c| c.cicp_transfer_function = Some(13));

    let mut gray = JpegConfig::new(24, 24);
    gray.xyb = true;
    gray.color_space = ColorSpace::Gray;
    assert!(gray.encode_u8(&vec![0u8; 24 * 24]).is_err());
}

#[test]
fn the_optimizer_will_not_convert_xyb_as_if_it_were_rgb() {
    let mut config = xyb_config();
    config.quality = Some(80);
    let data = config.encode_u8(&pixels()).expect("encode").data;

    let options = OptimizeConfig {
        convert_rgb: true,
        ..OptimizeConfig::default()
    };
    let error = optimize_jpeg(&data, &options).expect_err("must refuse");
    assert!(error.to_string().contains("XYB"), "{error}");
    // Without the conversion it is refused like any other RGB JPEG.
    assert!(optimize_jpeg(&data, &OptimizeConfig::default()).is_err());
}

#[test]
fn estimator_flags_xyb_by_tables_and_by_profile() {
    for fixture in [
        &include_bytes!("data/xyb_q75.jpg")[..],
        &include_bytes!("data/xyb_420_q60.jpg")[..],
        &include_bytes!("data/xyb_d3_p0.jpg")[..],
    ] {
        assert!(estimate_quality(fixture).unwrap().xyb);
    }
    assert!(
        !estimate_quality(include_bytes!("data/ycbcr444_q90.jpg"))
            .unwrap()
            .xyb
    );

    // Different tables stop the inversion, but the embedded profile still says XYB.
    let mut config = xyb_config();
    config.quality = Some(80);
    config.wasserstein_quant = true;
    let data = config.encode_u8(&pixels()).expect("encode").data;
    let estimate = estimate_quality(&data).unwrap();
    assert_eq!(estimate.table, "unknown");
    assert!(estimate.xyb);
}
