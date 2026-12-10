use jpegli_bridge::{
    ColorSpace, JpegConfig, Subsampling, estimate_quality, quant_preset, quant_presets,
};

fn pixels(channels: usize) -> Vec<u8> {
    (0..32 * 32 * channels)
        .map(|i| (i * 7 % 251) as u8)
        .collect()
}

fn encode(quality: u8, color_space: ColorSpace, subsampling: Subsampling) -> Vec<u8> {
    let mut config = JpegConfig::new(32, 32);
    config.color_space = color_space;
    config.subsampling = subsampling;
    config.quality = Some(quality);
    config
        .encode_u8(&pixels(color_space.channels()))
        .expect("encode")
        .data
}

#[test]
fn jpegli_quality_round_trips_for_every_layout() {
    let layouts = [
        (ColorSpace::Rgb, Subsampling::S444),
        (ColorSpace::Rgb, Subsampling::S420),
        (ColorSpace::Rgb, Subsampling::S422),
        (ColorSpace::Gray, Subsampling::Auto),
    ];
    for (color_space, subsampling) in layouts {
        for quality in 1..=99 {
            let data = encode(quality, color_space, subsampling);
            let estimate = estimate_quality(&data).expect("estimate");
            assert_eq!(
                (estimate.quality, estimate.table),
                (Some(quality), "jpegli"),
                "quality {quality} {color_space:?} {subsampling:?}"
            );
        }
    }
}

#[test]
fn quality_100_is_reported() {
    let data = encode(100, ColorSpace::Rgb, Subsampling::S444);
    assert_eq!(estimate_quality(&data).unwrap().quality, Some(100));
}

#[test]
fn distance_is_reported_for_jpegli() {
    let mut config = JpegConfig::new(32, 32);
    config.distance = Some(2.5);
    let data = config.encode_u8(&pixels(3)).unwrap().data;
    let estimate = estimate_quality(&data).unwrap();
    assert!(
        (estimate.distance.unwrap() - 2.5).abs() < 0.05,
        "{estimate:?}"
    );
}

#[test]
fn std_quant_is_not_mistaken_for_jpegli() {
    let mut config = JpegConfig::new(32, 32);
    config.quality = Some(80);
    config.std_quant = true;
    let data = config.encode_u8(&pixels(3)).unwrap().data;
    let estimate = estimate_quality(&data).unwrap();
    assert_eq!((estimate.quality, estimate.table), (Some(80), "annex_k"));
}

#[test]
fn presets_are_recognised_at_ijg_scales() {
    // At quality 50 the scale is 100%, so the base table is written as is.
    for preset in quant_presets().filter(|preset| preset.name != "flat") {
        let mut config = JpegConfig::new(32, 32);
        config.quality = Some(50);
        config.quant_tables = Some((*preset.luma, *preset.chroma));
        let data = config.encode_u8(&pixels(3)).unwrap().data;
        let estimate = estimate_quality(&data).unwrap();
        assert_eq!(
            (estimate.quality, estimate.table),
            (Some(50), preset.name),
            "{}",
            preset.name
        );
    }
    assert!(quant_preset("Improved-Detection-Model").is_some());
    assert!(quant_preset("nope").is_none());
}

#[test]
fn garbage_is_rejected() {
    assert!(estimate_quality(b"not a jpeg").is_err());
    assert!(estimate_quality(&[0xFF, 0xD8, 0xFF, 0xD9]).is_err());
}

#[test]
fn unknown_tables_get_a_guess_that_follows_coarseness() {
    // Scrambled so no preset or jpegli table can match.
    let table = |offset: u16| {
        let mut table = [0u16; 64];
        for (index, value) in table.iter_mut().enumerate() {
            *value = (index as u16 * 37) % 90 + offset;
        }
        table
    };
    let guess = |offset: u16| {
        let mut config = JpegConfig::new(32, 32);
        config.quality = Some(50);
        config.quant_tables = Some((table(offset), table(offset)));
        let data = config.encode_u8(&pixels(3)).unwrap().data;
        let estimate = estimate_quality(&data).unwrap();
        assert_eq!(estimate.table, "unknown");
        estimate.quality.expect("a guess")
    };
    assert!(guess(120) < guess(20));
}

/// Real `cjpegli` output (jpegli-redux built from the vendored source), 24x24.
#[test]
fn real_cjpegli_files_are_recognised() {
    let cases: [(&[u8], u8, &str); 4] = [
        (include_bytes!("data/xyb_q75.jpg"), 75, "jpegli"),
        (include_bytes!("data/ycbcr420_q40.jpg"), 40, "jpegli"),
        (include_bytes!("data/ycbcr444_q90.jpg"), 90, "jpegli"),
        (include_bytes!("data/std_q95.jpg"), 95, "annex_k"),
    ];
    for (data, quality, table) in cases {
        let estimate = estimate_quality(data).expect("estimate");
        assert_eq!((estimate.quality, estimate.table), (Some(quality), table));
        // Only the first fixture is XYB.
        assert_eq!(estimate.xyb, data == include_bytes!("data/xyb_q75.jpg"));
    }
}

#[test]
fn presets_and_std_quant_match_at_every_quality() {
    for quality in 1..=100 {
        let mut config = JpegConfig::new(32, 32);
        config.quality = Some(quality);
        config.std_quant = true;
        let data = config.encode_u8(&pixels(3)).unwrap().data;
        let estimate = estimate_quality(&data).unwrap();
        let expected_table = if quality == 100 { "unknown" } else { "annex_k" };
        assert_eq!(
            (estimate.quality, estimate.table),
            (Some(quality), expected_table),
            "std_quant {quality}"
        );

        // Below quality 10 the luma tables of different presets clamp to (almost)
        // the same 255s, so the first matching preset is as good as any.
        if quality < 10 {
            continue;
        }
        let preset = quant_preset("imagemagick").unwrap();
        config.std_quant = false;
        config.quant_tables = Some((*preset.luma, *preset.chroma));
        let data = config.encode_u8(&pixels(3)).unwrap().data;
        let estimate = estimate_quality(&data).unwrap();
        assert_eq!(
            (estimate.quality, estimate.table),
            (Some(quality), "imagemagick"),
            "preset {quality}"
        );
    }
}

#[test]
fn guess_quality_does_not_double_count_when_slot_zero_is_empty() {
    let entries: Vec<u8> = (0..64).map(|i| ((i * 37) % 90 + 20) as u8).collect();
    let mut data = vec![0xFF, 0xD8, 0xFF, 0xDB, 0x00, 67, 1];
    data.extend_from_slice(&entries);
    data.extend([0xFF, 0xC0, 0x00, 11, 8, 0, 8, 0, 8, 1, 1, 0x11, 1]);
    data.extend([0xFF, 0xD9]);
    let estimate = estimate_quality(&data).expect("estimate");
    assert_eq!(estimate.table, "unknown");
    let single_guess = estimate.quality.expect("quality");

    let mut doubled = vec![0xFF, 0xD8, 0xFF, 0xDB, 0x00, 67, 0];
    doubled.extend_from_slice(&entries);
    doubled.extend([0xFF, 0xC0, 0x00, 11, 8, 0, 8, 0, 8, 1, 1, 0x11, 0]);
    doubled.extend([0xFF, 0xD9]);
    assert_eq!(
        estimate_quality(&doubled).unwrap().quality,
        Some(single_guess)
    );
}
