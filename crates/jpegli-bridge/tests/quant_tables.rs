use jpegli_bridge::JpegConfig;

/// Returns `(table id, values in zig-zag order)` for every 8-bit DQT entry.
fn dqt_tables(data: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut tables = Vec::new();
    let mut pos = 2;
    while pos + 4 <= data.len() && data[pos] == 0xFF {
        let marker = data[pos + 1];
        let length = usize::from(u16::from_be_bytes([data[pos + 2], data[pos + 3]]));
        if marker == 0xDB {
            let mut at = pos + 4;
            while at < pos + 2 + length {
                assert_eq!(data[at] >> 4, 0, "expected 8-bit tables");
                tables.push((data[at] & 0x0F, data[at + 1..at + 65].to_vec()));
                at += 65;
            }
        }
        if marker == 0xDA {
            break;
        }
        pos += 2 + length;
    }
    tables
}

fn pixels() -> Vec<u8> {
    (0..16 * 16 * 3).map(|i| (i * 7 % 251) as u8).collect()
}

#[test]
fn custom_tables_replace_jpegli_tables() {
    let mut config = JpegConfig::new(16, 16);
    // quality 50 maps to a 100% scale, so the base tables come out unchanged.
    config.quality = Some(50);
    config.quant_tables = Some(([10; 64], [20; 64]));
    let data = config.encode_u8(&pixels()).expect("encode").data;

    let tables = dqt_tables(&data);
    assert_eq!(tables.len(), 2);
    assert_eq!(tables[0], (0, vec![10; 64]));
    assert_eq!(tables[1], (1, vec![20; 64]));
}

#[test]
fn custom_tables_follow_the_distance() {
    let mut config = JpegConfig::new(16, 16);
    config.quant_tables = Some(([10; 64], [20; 64]));
    config.quality = Some(50);
    let mid = dqt_tables(&config.encode_u8(&pixels()).expect("encode").data);
    config.quality = Some(90);
    let fine = dqt_tables(&config.encode_u8(&pixels()).expect("encode").data);

    assert!(fine[0].1[0] < mid[0].1[0]);
    assert!(fine[1].1[0] < mid[1].1[0]);
}

#[test]
fn custom_tables_reject_conflicting_options_and_zero_entries() {
    let mut config = JpegConfig::new(16, 16);
    config.psnr_target = Some(40.0);
    config.quant_tables = Some(([10; 64], [20; 64]));
    assert!(config.encode_u8(&pixels()).is_err());

    config.psnr_target = None;
    config.std_quant = true;
    assert!(config.encode_u8(&pixels()).is_err());

    config.std_quant = false;
    config.wasserstein_quant = true;
    assert!(config.encode_u8(&pixels()).is_err());

    config.wasserstein_quant = false;
    config.quant_tables = Some(([0; 64], [20; 64]));
    assert!(config.encode_u8(&pixels()).is_err());
}
