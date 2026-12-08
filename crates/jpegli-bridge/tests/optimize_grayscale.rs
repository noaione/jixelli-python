use jpegli_bridge::{
    ColorSpace, JpegConfig, JpegError, OptimizeConfig, Scan, Subsampling, optimize_jpeg,
};

fn parse_segments(data: &[u8]) -> Vec<(u8, Vec<u8>)> {
    assert!(data.starts_with(&[0xff, 0xd8]), "not a JPEG");
    let mut segments = Vec::new();
    let mut pos = 2usize;
    while pos + 1 < data.len() {
        if data[pos] != 0xff {
            break;
        }
        let marker = data[pos + 1];
        pos += 2;
        if marker == 0xd8 || marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if marker == 0xd9 {
            break;
        }
        let len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        let payload = data[pos + 2..pos + len].to_vec();
        segments.push((marker, payload));
        pos += len;
        if marker == 0xda {
            break;
        }
    }
    segments
}

fn frame_info(data: &[u8]) -> (u8, u16, u16, u8, Vec<(u8, u8)>) {
    for (marker, payload) in parse_segments(data) {
        if !matches!(marker, 0xc0..=0xc2) {
            continue;
        }
        let height = u16::from_be_bytes([payload[1], payload[2]]);
        let width = u16::from_be_bytes([payload[3], payload[4]]);
        let components = payload[5];
        let mut sampling = Vec::new();
        for c in 0..usize::from(components) {
            let factor = payload[6 + 3 * c + 1];
            sampling.push((factor >> 4, factor & 0x0f));
        }
        return (marker, width, height, components, sampling);
    }
    panic!("no SOF marker found");
}

fn dqt_table_ids(data: &[u8]) -> Vec<u8> {
    let mut ids = Vec::new();
    for (marker, payload) in parse_segments(data) {
        if marker != 0xdb {
            continue;
        }
        let mut pos = 0usize;
        while pos < payload.len() {
            let info = payload[pos];
            let precision = info >> 4;
            ids.push(info & 0x0f);
            pos += 1 + 64 * if precision == 0 { 1 } else { 2 };
        }
    }
    ids
}

fn has_icc_profile(data: &[u8]) -> bool {
    parse_segments(data)
        .into_iter()
        .any(|(marker, payload)| marker == 0xe2 && payload.starts_with(b"ICC_PROFILE\0"))
}

fn has_exif(data: &[u8]) -> bool {
    parse_segments(data)
        .into_iter()
        .any(|(marker, payload)| marker == 0xe1 && payload.starts_with(b"Exif\0\0"))
}

fn rgb_gradient(width: usize, height: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            out.push(((x * 7 + y * 3) % 256) as u8);
            out.push(((y * 11 + x * 2) % 256) as u8);
            out.push(((x * 5 + y * 13) % 256) as u8);
        }
    }
    out
}

fn app_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len() + 2).expect("segment length");
    let mut out = Vec::with_capacity(4 + payload.len());
    out.push(0xff);
    out.push(marker);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

#[test]
fn grayscale_drops_chroma_and_unused_dqt() {
    let pixels = rgb_gradient(65, 33);
    for subsampling in [Subsampling::S444, Subsampling::S420] {
        let mut enc = JpegConfig::new(65, 33)
            .with_color_space(ColorSpace::Rgb)
            .with_quality(88)
            .with_subsampling(subsampling);
        enc.progressive_level = 0;
        let source = enc.encode_u8(&pixels).expect("encode").data;

        let (_, w, h, src_comps, _) = frame_info(&source);
        assert_eq!((w, h, src_comps), (65, 33, 3));

        for search in [true, false] {
            let opt = OptimizeConfig {
                grayscale: true,
                progressive_search: search,
                progressive_level: if search { 2 } else { 0 },
                ..Default::default()
            };
            let gray = optimize_jpeg(&source, &opt).expect("optimize grayscale");
            let (marker, gw, gh, comps, sampling) = frame_info(&gray);
            assert_eq!((gw, gh, comps), (65, 33, 1));
            assert_eq!(sampling, vec![(1, 1)]);
            assert_eq!(marker, if search { 0xc2 } else { 0xc0 });
            assert_eq!(dqt_table_ids(&gray), vec![0]);
            assert!(gray.len() < source.len());
        }
    }
}

#[test]
fn grayscale_drops_rgb_icc_but_keeps_other_markers() {
    let pixels = rgb_gradient(64, 64);
    let mut enc = JpegConfig::new(64, 64)
        .with_color_space(ColorSpace::Rgb)
        .with_quality(88)
        .with_icc_profile(b"fake-rgb-icc-profile".repeat(4));
    let mut markers = app_segment(0xe1, b"Exif\0\0II*\0\x08\0\0\0\0\0\0\0");
    markers.extend_from_slice(&app_segment(0xe0, b"JFIF\0\x01\x01\x01\0\x48\0\x48\0\0"));
    enc.app_markers = Some(markers);
    let source = enc.encode_u8(&pixels).expect("encode").data;
    assert!(has_icc_profile(&source));
    assert!(has_exif(&source));

    let opt = OptimizeConfig {
        grayscale: true,
        keep_icc: true,
        keep_exif: true,
        ..Default::default()
    };
    let gray = optimize_jpeg(&source, &opt).expect("optimize grayscale");
    assert!(!has_icc_profile(&gray));
    assert!(has_exif(&gray));
    assert_eq!(frame_info(&gray).3, 1);
}

#[test]
fn grayscale_on_only_icc_marker_succeeds() {
    let pixels = rgb_gradient(32, 32);
    let mut enc = JpegConfig::new(32, 32)
        .with_color_space(ColorSpace::Rgb)
        .with_quality(88)
        .with_icc_profile(b"fake-rgb-icc".repeat(4));
    enc.jfif = Some(false);
    let source = enc.encode_u8(&pixels).expect("encode").data;
    assert!(has_icc_profile(&source));

    let opt = OptimizeConfig {
        grayscale: true,
        ..Default::default()
    };
    let gray = optimize_jpeg(&source, &opt).expect("optimize grayscale with only ICC");
    assert!(!has_icc_profile(&gray));
    assert_eq!(frame_info(&gray).3, 1);
}

#[test]
fn grayscale_on_already_grayscale_keeps_gray_icc() {
    let pixels: Vec<u8> = (0..(48 * 48)).map(|i| ((i * 7) % 256) as u8).collect();
    let enc = JpegConfig::new(48, 48)
        .with_color_space(ColorSpace::Gray)
        .with_quality(88)
        .with_icc_profile(b"fake-gray-icc".repeat(4));
    let source = enc.encode_u8(&pixels).expect("encode gray").data;
    assert!(has_icc_profile(&source));

    let opt = OptimizeConfig {
        grayscale: true,
        keep_icc: true,
        ..Default::default()
    };
    let gray = optimize_jpeg(&source, &opt).expect("optimize already-grayscale");
    assert!(has_icc_profile(&gray));
    assert_eq!(frame_info(&gray).3, 1);
    assert_eq!(frame_info(&gray).4, vec![(1, 1)]);
}

#[test]
fn grayscale_parallel_search_matches_serial() {
    let pixels = rgb_gradient(256, 256);
    let source = JpegConfig::new(256, 256)
        .with_color_space(ColorSpace::Rgb)
        .with_quality(90)
        .with_subsampling(Subsampling::S420)
        .encode_u8(&pixels)
        .expect("encode")
        .data;

    let serial = optimize_jpeg(
        &source,
        &OptimizeConfig {
            grayscale: true,
            threads: 1,
            ..Default::default()
        },
    )
    .expect("serial");
    let parallel = optimize_jpeg(
        &source,
        &OptimizeConfig {
            grayscale: true,
            threads: 2,
            ..Default::default()
        },
    )
    .expect("parallel");
    assert_eq!(serial, parallel);
    assert_eq!(frame_info(&serial).3, 1);
}

#[test]
fn grayscale_custom_scan_script_and_validation() {
    let pixels = rgb_gradient(32, 32);
    let source = JpegConfig::new(32, 32)
        .with_color_space(ColorSpace::Rgb)
        .with_quality(90)
        .encode_u8(&pixels)
        .expect("encode")
        .data;

    let valid = optimize_jpeg(
        &source,
        &OptimizeConfig {
            grayscale: true,
            progressive_search: false,
            scans: Some(vec![Scan {
                components: vec![0],
                spectral: (0, 63),
                approximation: (0, 0),
            }]),
            ..Default::default()
        },
    )
    .expect("single-component scan script");
    assert_eq!(frame_info(&valid).0, 0xc0);
    assert_eq!(frame_info(&valid).3, 1);

    let err = optimize_jpeg(
        &source,
        &OptimizeConfig {
            grayscale: true,
            progressive_search: false,
            scans: Some(vec![Scan {
                components: vec![0, 1, 2],
                spectral: (0, 63),
                approximation: (0, 0),
            }]),
            ..Default::default()
        },
    )
    .expect_err("3-component scan script must fail with grayscale=true");
    assert!(matches!(err, JpegError::Jpegli { .. }));
}
