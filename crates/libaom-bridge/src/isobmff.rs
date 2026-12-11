//! Minimal AVIF (ISO BMFF) writer for one still image with an optional alpha
//! plane, written from ISO/IEC 14496-12, 23008-12 (HEIF) and the AVIF spec.

use crate::AomError;

/// What `av1C` and the sequence header say about a coded stream.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StreamInfo {
    pub profile: u8,
    pub level: u8,
    pub tier: u8,
    pub bit_depth: u8,
    pub monochrome: bool,
    pub subsampling_x: bool,
    pub subsampling_y: bool,
    pub chroma_position: u8,
}

/// One coded AV1 image item and the sequence header OBU that opens it.
pub(crate) struct CodedImage {
    pub data: Vec<u8>,
    pub sequence_header: Vec<u8>,
    pub info: StreamInfo,
}

/// Colour description written as a `colr` property.
pub(crate) enum Colour<'a> {
    Nclx {
        primaries: u16,
        transfer: u16,
        matrix: u16,
        full_range: bool,
    },
    Icc(&'a [u8]),
}

pub(crate) struct Container<'a> {
    pub width: u32,
    pub height: u32,
    pub colour: Colour<'a>,
    pub exif: Option<&'a [u8]>,
    /// EXIF orientation, 1 to 8.
    pub orientation: u8,
    pub content_light_level: Option<(u16, u16)>,
}

/// Splits an OBU stream and returns the first sequence header OBU whole.
pub(crate) fn find_sequence_header(stream: &[u8]) -> Result<(Vec<u8>, StreamInfo), AomError> {
    let mut at = 0;
    while at < stream.len() {
        let start = at;
        let header = stream[at];
        let kind = (header >> 3) & 0xF;
        let extension = (header >> 2) & 1 == 1;
        let has_size = (header >> 1) & 1 == 1;
        at += 1 + usize::from(extension);
        if !has_size {
            return Err(AomError::Stream("an OBU without a size field".into()));
        }
        let mut size = 0usize;
        for index in 0..8 {
            let byte = *stream
                .get(at)
                .ok_or_else(|| AomError::Stream("truncated OBU size".into()))?;
            at += 1;
            size |= usize::from(byte & 0x7F) << (7 * index);
            if byte & 0x80 == 0 {
                break;
            }
        }
        let end = at
            .checked_add(size)
            .filter(|&end| end <= stream.len())
            .ok_or_else(|| AomError::Stream("truncated OBU payload".into()))?;
        if kind == 1 {
            let info = parse_sequence_header(&stream[at..end])?;
            return Ok((stream[start..end].to_vec(), info));
        }
        at = end;
    }
    Err(AomError::Stream("no sequence header in the frame".into()))
}

pub(crate) struct Bits<'a> {
    pub(crate) data: &'a [u8],
    pub(crate) position: usize,
}

impl Bits<'_> {
    pub(crate) fn read(&mut self, count: usize) -> Result<u32, AomError> {
        let mut value = 0u32;
        for _ in 0..count {
            let byte = *self
                .data
                .get(self.position / 8)
                .ok_or_else(|| AomError::Stream("truncated AV1 header".into()))?;
            value = (value << 1) | u32::from((byte >> (7 - self.position % 8)) & 1);
            self.position += 1;
        }
        Ok(value)
    }
}

/// Reads profile, level and tier, then the colour config for the bit depth.
fn parse_sequence_header(payload: &[u8]) -> Result<StreamInfo, AomError> {
    let mut bits = Bits {
        data: payload,
        position: 0,
    };
    let profile = bits.read(3)? as u8;
    let _still_picture = bits.read(1)?;
    let reduced = bits.read(1)? == 1;
    let (level, tier);
    if reduced {
        level = bits.read(5)? as u8;
        tier = 0;
    } else {
        if bits.read(1)? == 1 {
            return Err(AomError::Stream(
                "timing info in a still sequence header".into(),
            ));
        }
        let _initial_display_delay_present = bits.read(1)?;
        let operating_points = bits.read(5)? + 1;
        let mut first = (0u8, 0u8);
        for index in 0..operating_points {
            let _idc = bits.read(12)?;
            let idx = bits.read(5)? as u8;
            let tier_bit = if idx > 7 { bits.read(1)? as u8 } else { 0 };
            if index == 0 {
                first = (idx, tier_bit);
            }
        }
        level = first.0;
        tier = first.1;
    }
    // The bit depth and sampling come from the encoder parameters, which the
    // caller overwrites; only the fields above need the stream.
    Ok(StreamInfo {
        profile,
        level,
        tier,
        bit_depth: 8,
        monochrome: false,
        subsampling_x: true,
        subsampling_y: true,
        chroma_position: 0,
    })
}

struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }
    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }
    fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_be_bytes());
    }
    fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_be_bytes());
    }
    fn raw(&mut self, value: &[u8]) {
        self.bytes.extend_from_slice(value);
    }
    /// Writes a box: the closure fills the payload.
    fn boxed(&mut self, kind: &[u8; 4], fill: impl FnOnce(&mut Writer)) {
        let start = self.bytes.len();
        self.u32(0);
        self.raw(kind);
        fill(self);
        let size = (self.bytes.len() - start) as u32;
        self.bytes[start..start + 4].copy_from_slice(&size.to_be_bytes());
    }
    /// A full box adds a version and 24 bits of flags.
    fn full(&mut self, kind: &[u8; 4], version: u8, flags: u32, fill: impl FnOnce(&mut Writer)) {
        self.boxed(kind, |writer| {
            writer.u32((u32::from(version) << 24) | (flags & 0x00FF_FFFF));
            fill(writer);
        });
    }
}

fn av1c(info: &StreamInfo, sequence_header: &[u8]) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(0x81);
    writer.u8((info.profile << 5) | info.level);
    writer.u8((info.tier << 7)
        | (u8::from(info.bit_depth > 8) << 6)
        | (u8::from(info.bit_depth == 12) << 5)
        | (u8::from(info.monochrome) << 4)
        | (u8::from(info.subsampling_x) << 3)
        | (u8::from(info.subsampling_y) << 2)
        | info.chroma_position);
    writer.u8(0);
    writer.raw(sequence_header);
    writer.bytes
}

/// (irot quarter turns, imir axis) for each EXIF orientation.
fn transforms(orientation: u8) -> (u8, Option<u8>) {
    match orientation {
        2 => (0, Some(1)),
        3 => (2, None),
        4 => (0, Some(0)),
        5 => (3, Some(1)),
        6 => (3, None),
        7 => (1, Some(1)),
        8 => (1, None),
        _ => (0, None),
    }
}

const ALPHA_URN: &[u8] = b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha\0";

/// Builds the file. The color item is id 1, alpha id 2 and Exif id 3.
pub(crate) fn write(
    container: &Container<'_>,
    color: &CodedImage,
    alpha: Option<&CodedImage>,
) -> Vec<u8> {
    let exif_payload = container.exif.map(|exif| {
        let mut payload = Vec::with_capacity(exif.len() + 4);
        // The leading Exif\0\0 marker is not part of the HEIF item.
        let tiff = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(tiff);
        payload
    });

    let mut payloads: Vec<(u16, &[u8])> = vec![(1, &color.data)];
    if let Some(alpha) = alpha {
        payloads.push((2, &alpha.data));
    }
    if let Some(exif) = exif_payload.as_deref() {
        payloads.push((3, exif));
    }

    let ftyp = {
        let mut writer = Writer::new();
        writer.boxed(b"ftyp", |w| {
            w.raw(b"avif");
            w.u32(0);
            w.raw(b"avifmif1miaf");
        });
        writer.bytes
    };

    // Offsets are fixed-width, so the meta box has the same size whatever they
    // hold: build it once with zeros to learn where mdat starts.
    let probe = meta(
        container,
        color,
        alpha,
        exif_payload.is_some(),
        &payloads,
        &[],
    );
    let mdat_data_start = (ftyp.len() + probe.len() + 8) as u32;
    let mut offsets = Vec::with_capacity(payloads.len());
    let mut cursor = mdat_data_start;
    for (_, payload) in &payloads {
        offsets.push(cursor);
        cursor += payload.len() as u32;
    }
    let meta_box = meta(
        container,
        color,
        alpha,
        exif_payload.is_some(),
        &payloads,
        &offsets,
    );

    let mut file = ftyp;
    file.extend_from_slice(&meta_box);
    let mut writer = Writer { bytes: file };
    writer.boxed(b"mdat", |w| {
        for (_, payload) in &payloads {
            w.raw(payload);
        }
    });
    writer.bytes
}

fn meta(
    container: &Container<'_>,
    color: &CodedImage,
    alpha: Option<&CodedImage>,
    has_exif: bool,
    payloads: &[(u16, &[u8])],
    offsets: &[u32],
) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.full(b"meta", 0, 0, |w| {
        w.full(b"hdlr", 0, 0, |w| {
            w.u32(0);
            w.raw(b"pict");
            w.raw(&[0; 12]);
            w.u8(0);
        });
        w.full(b"pitm", 0, 0, |w| w.u16(1));
        w.full(b"iloc", 0, 0, |w| {
            // 4-byte offsets and lengths, no base offset or extent index.
            w.u8(0x44);
            w.u8(0x00);
            w.u16(payloads.len() as u16);
            for (index, (id, payload)) in payloads.iter().enumerate() {
                w.u16(*id);
                w.u16(0);
                w.u16(1);
                w.u32(offsets.get(index).copied().unwrap_or(0));
                w.u32(payload.len() as u32);
            }
        });
        w.full(b"iinf", 0, 0, |w| {
            w.u16(payloads.len() as u16);
            for (id, _) in payloads {
                let kind: &[u8; 4] = if *id == 3 { b"Exif" } else { b"av01" };
                w.full(b"infe", 2, 0, |w| {
                    w.u16(*id);
                    w.u16(0);
                    w.raw(kind);
                    w.u8(0);
                });
            }
        });
        if alpha.is_some() || has_exif {
            w.full(b"iref", 0, 0, |w| {
                if alpha.is_some() {
                    w.boxed(b"auxl", |w| {
                        w.u16(2);
                        w.u16(1);
                        w.u16(1);
                    });
                }
                if has_exif {
                    w.boxed(b"cdsc", |w| {
                        w.u16(3);
                        w.u16(1);
                        w.u16(1);
                    });
                }
            });
        }
        w.boxed(b"iprp", |w| properties(w, container, color, alpha));
    });
    writer.bytes
}

fn properties(
    writer: &mut Writer,
    container: &Container<'_>,
    color: &CodedImage,
    alpha: Option<&CodedImage>,
) {
    // Properties are numbered from 1 in the order they are written.
    let mut color_links: Vec<(u8, bool)> = Vec::new();
    let mut alpha_links: Vec<(u8, bool)> = Vec::new();
    let mut next = 0u8;
    let mut add = |links: &mut Vec<(u8, bool)>, essential: bool| {
        next += 1;
        links.push((next, essential));
    };

    writer.boxed(b"ipco", |w| {
        w.full(b"ispe", 0, 0, |w| {
            w.u32(container.width);
            w.u32(container.height);
        });
        add(&mut color_links, false);
        let channels = if color.info.monochrome { 1 } else { 3 };
        w.full(b"pixi", 0, 0, |w| {
            w.u8(channels);
            for _ in 0..channels {
                w.u8(color.info.bit_depth);
            }
        });
        add(&mut color_links, false);
        w.boxed(b"av1C", |w| {
            w.raw(&av1c(&color.info, &color.sequence_header))
        });
        add(&mut color_links, true);
        match &container.colour {
            Colour::Nclx {
                primaries,
                transfer,
                matrix,
                full_range,
            } => w.boxed(b"colr", |w| {
                w.raw(b"nclx");
                w.u16(*primaries);
                w.u16(*transfer);
                w.u16(*matrix);
                w.u8(u8::from(*full_range) << 7);
            }),
            Colour::Icc(profile) => w.boxed(b"colr", |w| {
                w.raw(b"prof");
                w.raw(profile);
            }),
        }
        add(&mut color_links, false);
        let (rotation, mirror) = transforms(container.orientation);
        if rotation != 0 {
            w.boxed(b"irot", |w| w.u8(rotation));
            add(&mut color_links, true);
        }
        if let Some(axis) = mirror {
            w.boxed(b"imir", |w| w.u8(axis));
            add(&mut color_links, true);
        }
        if let Some((max_content, max_average)) = container.content_light_level {
            w.boxed(b"clli", |w| {
                w.u16(max_content);
                w.u16(max_average);
            });
            add(&mut color_links, false);
        }
        if let Some(alpha) = alpha {
            // The alpha item shares ispe (property 1) with the color item.
            alpha_links.push((1, false));
            w.full(b"pixi", 0, 0, |w| {
                w.u8(1);
                w.u8(alpha.info.bit_depth);
            });
            add(&mut alpha_links, false);
            w.boxed(b"av1C", |w| {
                w.raw(&av1c(&alpha.info, &alpha.sequence_header))
            });
            add(&mut alpha_links, true);
            w.full(b"auxC", 0, 0, |w| w.raw(ALPHA_URN));
            add(&mut alpha_links, true);
        }
    });
    writer.full(b"ipma", 0, 0, |w| {
        w.u32(if alpha.is_some() { 2 } else { 1 });
        for (id, links) in [(1u16, &color_links), (2u16, &alpha_links)] {
            if links.is_empty() {
                continue;
            }
            w.u16(id);
            w.u8(links.len() as u8);
            for (index, essential) in links {
                w.u8((u8::from(*essential) << 7) | index);
            }
        }
    });
}
