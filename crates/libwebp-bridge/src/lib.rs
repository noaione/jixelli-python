//! Safe bridge to libwebp for still images.
//!
//! libwebp-sys compiles the library; every `unsafe` call to it lives here.

use std::ffi::{CStr, c_int};

use libwebp_sys as ffi;
use thiserror::Error;

/// Largest width or height a WebP image can hold.
pub const MAX_DIMENSION: usize = 16_383;

/// Interleaved 8-bit layouts. WebP stores no gray, so gray is expanded to RGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

impl Layout {
    /// Samples per pixel of the input buffer.
    pub fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// Encoder settings; `None` keeps the libwebp default.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub quality: Option<f32>,
    pub lossless: Option<bool>,
    pub method: Option<u8>,
    pub alpha_quality: Option<u8>,
    pub sharp_yuv: Option<bool>,
    pub exact: Option<bool>,
    pub threads: Option<bool>,
}

/// Container metadata; any of these switches the file to the extended format.
#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub icc_profile: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
}

/// Failures from libwebp or from the input checks.
#[derive(Debug, Error)]
pub enum WebpError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("libwebp failed: {0}")]
    Encoder(String),
}

/// Version of the compiled libwebp encoder.
pub fn version() -> String {
    // SAFETY: takes no arguments and reads a compile-time constant.
    let packed = unsafe { ffi::WebPGetEncoderVersion() };
    format!(
        "{}.{}.{}",
        packed >> 16,
        (packed >> 8) & 0xFF,
        packed & 0xFF
    )
}

/// Frees the planes libwebp allocated for a picture.
struct Picture(ffi::WebPPicture);

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: the picture was initialised by libwebp; freeing is idempotent.
        unsafe { ffi::WebPPictureFree(&mut self.0) }
    }
}

/// Owns the growing output buffer of an encode.
struct Writer(ffi::WebPMemoryWriter);

impl Drop for Writer {
    fn drop(&mut self) {
        // SAFETY: initialised by WebPMemoryWriterInit before this is built.
        unsafe { ffi::WebPMemoryWriterClear(&mut self.0) }
    }
}

/// Encodes one interleaved 8-bit image into a WebP file.
pub fn encode(
    pixels: &[u8],
    width: usize,
    height: usize,
    layout: Layout,
    config: &Config,
    metadata: &Metadata,
) -> Result<Vec<u8>, WebpError> {
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(WebpError::Invalid("width and height must be in 1..=16383"));
    }
    if pixels.len() != width * height * layout.channels() {
        return Err(WebpError::Invalid(
            "the pixel buffer does not match the size",
        ));
    }

    let mut settings =
        ffi::WebPConfig::new().map_err(|()| WebpError::Invalid("libwebp version mismatch"))?;
    if let Some(quality) = config.quality {
        settings.quality = quality;
    }
    if let Some(lossless) = config.lossless {
        settings.lossless = c_int::from(lossless);
    }
    if let Some(method) = config.method {
        settings.method = c_int::from(method);
    }
    if let Some(quality) = config.alpha_quality {
        settings.alpha_quality = c_int::from(quality);
    }
    if let Some(sharp) = config.sharp_yuv {
        settings.use_sharp_yuv = c_int::from(sharp);
    }
    if let Some(exact) = config.exact {
        settings.exact = c_int::from(exact);
    }
    if let Some(threads) = config.threads {
        settings.thread_level = c_int::from(threads);
    }
    // SAFETY: settings is a fully initialised config.
    if unsafe { ffi::WebPValidateConfig(&settings) } == 0 {
        return Err(WebpError::Invalid("libwebp rejected the configuration"));
    }

    let expanded;
    let (data, channels) = match layout {
        Layout::Rgb => (pixels, 3),
        Layout::Rgba => (pixels, 4),
        Layout::Gray => {
            expanded = pixels.iter().flat_map(|&y| [y, y, y]).collect::<Vec<_>>();
            (expanded.as_slice(), 3)
        }
        Layout::GrayAlpha => {
            expanded = pixels
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|&[y, a]| [y, y, y, a])
                .collect::<Vec<_>>();
            (expanded.as_slice(), 4)
        }
    };

    let mut picture = Picture(
        ffi::WebPPicture::new().map_err(|()| WebpError::Invalid("libwebp version mismatch"))?,
    );
    // Import as ARGB; WebPEncode converts to YUV itself, honouring sharp_yuv.
    picture.0.use_argb = 1;
    picture.0.width = width as c_int;
    picture.0.height = height as c_int;
    let stride = (width * channels) as c_int;
    // SAFETY: data holds height rows of stride bytes, checked above.
    let imported = unsafe {
        if channels == 3 {
            ffi::WebPPictureImportRGB(&mut picture.0, data.as_ptr(), stride)
        } else {
            ffi::WebPPictureImportRGBA(&mut picture.0, data.as_ptr(), stride)
        }
    };
    if imported == 0 {
        return Err(failure(&picture.0));
    }

    // SAFETY: WebPMemoryWriterInit initialises every field of the zeroed struct.
    let mut writer = Writer(unsafe {
        let mut writer = std::mem::zeroed();
        ffi::WebPMemoryWriterInit(&mut writer);
        writer
    });
    picture.0.writer = Some(ffi::WebPMemoryWrite);
    picture.0.custom_ptr = (&raw mut writer.0).cast();
    // SAFETY: config and picture are initialised, and the writer outlives the call.
    if unsafe { ffi::WebPEncode(&settings, &mut picture.0) } == 0 {
        return Err(failure(&picture.0));
    }
    // SAFETY: after a successful encode mem points at size written bytes.
    let image = unsafe { std::slice::from_raw_parts(writer.0.mem, writer.0.size) };

    attach(image, metadata)
}

fn failure(picture: &ffi::WebPPicture) -> WebpError {
    WebpError::Encoder(format!("{:?}", picture.error_code))
}

/// Frees a mux object.
struct Mux(*mut ffi::WebPMux);

impl Drop for Mux {
    fn drop(&mut self) {
        // SAFETY: the pointer came from WebPMuxNew; null is accepted.
        unsafe { ffi::WebPMuxDelete(self.0) }
    }
}

/// Rewraps the encoded image with the requested metadata chunks.
fn attach(image: &[u8], metadata: &Metadata) -> Result<Vec<u8>, WebpError> {
    let chunks: [(&CStr, &Option<Vec<u8>>); 3] = [
        (c"ICCP", &metadata.icc_profile),
        (c"EXIF", &metadata.exif),
        (c"XMP ", &metadata.xmp),
    ];
    if chunks.iter().all(|(_, chunk)| chunk.is_none()) {
        return Ok(image.to_vec());
    }
    let borrow = |bytes: &[u8]| ffi::WebPData {
        bytes: bytes.as_ptr(),
        size: bytes.len(),
    };
    let check = |status: ffi::WebPMuxError| match status {
        ffi::WebPMuxError::WEBP_MUX_OK => Ok(()),
        error => Err(WebpError::Encoder(format!("{error:?}"))),
    };

    let mux = Mux(ffi::WebPMuxNew());
    if mux.0.is_null() {
        return Err(WebpError::Encoder("WEBP_MUX_MEMORY_ERROR".into()));
    }
    let mut assembled = ffi::WebPData::default();
    // SAFETY: the mux is live, and with copy_data = 0 every borrowed slice
    // outlives it: image and metadata are borrowed for this whole function.
    unsafe {
        check(ffi::WebPMuxSetImage(mux.0, &borrow(image), 0))?;
        for (name, chunk) in chunks {
            if let Some(bytes) = chunk {
                check(ffi::WebPMuxSetChunk(
                    mux.0,
                    name.as_ptr(),
                    &borrow(bytes),
                    0,
                ))?;
            }
        }
        check(ffi::WebPMuxAssemble(mux.0, &mut assembled))?;
        let output = std::slice::from_raw_parts(assembled.bytes, assembled.size).to_vec();
        ffi::WebPDataClear(&mut assembled);
        Ok(output)
    }
}
