//! Raw FFI declarations for the libjpegli bridge (ffi/bridge.cc).
//!
//! Everything in this module is a one-to-one mirror of ffi/bridge.h. The
//! public, safe surface lives in crate::config.

use std::ffi::c_void;
use std::os::raw::{c_char, c_int, c_uint};

use crate::error::JpegError;

pub(crate) const ERR_MSG_LEN: usize = 256;

/// Input colour space (mirrors lukisan_jpeg_colorspace).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Colorspace {
    Gray = 0,
    Rgb = 1,
    YCbCr = 2,
    Cmyk = 3,
    Ycck = 4,
    ExtRgb = 5,
    ExtRgbx = 6,
    ExtBgr = 7,
    ExtBgrx = 8,
    ExtXbgr = 9,
    ExtXrgb = 10,
    ExtRgba = 11,
    ExtBgra = 12,
    ExtAbgr = 13,
    ExtArgb = 14,
}

/// Chroma subsampling (mirrors lukisan_jpeg_subsampling).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Subsampling {
    Auto = 0,
    S444 = 1,
    S440 = 2,
    S422 = 3,
    S420 = 4,
}

/// Sample type of the input buffer (mirrors lukisan_jpeg_datatype).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DataType {
    U8 = 0,
    U16 = 1,
    F32 = 2,
}

/// One progressive scan (mirrors lukisan_jpeg_scan).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scan {
    pub num_components: c_int,
    pub components: [c_int; 4],
    pub ss: c_int,
    pub se: c_int,
    pub ah: c_int,
    pub al: c_int,
}

/// JPEG optimizer configuration (mirrors lukisan_optimize_config).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct OptimizeConfig {
    pub progressive_search: c_int,
    pub progressive_level: c_int,
    pub scans: *const Scan,
    pub num_scans: c_int,
    pub optimize_huffman: c_int,
    pub restart_interval: c_int,
    pub keep_icc: c_int,
    pub keep_exif: c_int,
    pub keep_xmp: c_int,
    pub keep_comments: c_int,
    pub threads: c_int,
    pub grayscale: c_int,
    pub convert_rgb: c_int,
}

impl Default for OptimizeConfig {
    fn default() -> Self {
        Self {
            progressive_search: 1,
            progressive_level: 2,
            scans: std::ptr::null(),
            num_scans: 0,
            optimize_huffman: 1,
            restart_interval: 0,
            keep_icc: 1,
            keep_exif: 1,
            keep_xmp: 1,
            keep_comments: 1,
            threads: 0,
            grayscale: 0,
            convert_rgb: 0,
        }
    }
}

/// Encoder configuration (mirrors lukisan_jpeg_config).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Config {
    pub width: c_int,
    pub height: c_int,
    pub quality: c_int,
    pub distance: f32,
    pub psnr_target: f32,
    pub psnr_tolerance: f32,
    pub psnr_min_distance: f32,
    pub psnr_max_distance: f32,
    pub colorspace: Colorspace,
    pub subsampling: Subsampling,
    pub datatype: DataType,
    pub progressive_level: c_int,
    pub optimize_coding: c_int,
    pub aq_mode: c_int,
    pub aq_scale: f32,
    pub visual_energy_correction: c_int,
    pub energy_based_rdoq: c_int,
    pub wasserstein_quant: c_int,
    pub std_quant: c_int,
    pub sharp_yuv: c_int,
    pub color_shift_correction: f32,
    pub rgb_colorspace: c_int,
    pub force_yuv: c_int,
    pub cicp_transfer_function: c_int,
    pub smoothing_factor: c_int,
    pub x_dpi: c_int,
    pub y_dpi: c_int,
    pub density_unit: c_int,
    pub write_jfif: c_int,
    pub restart_interval: c_int,
    pub icc: *const u8,
    pub icc_len: usize,
    pub app_markers: *const u8,
    pub app_markers_len: usize,
    pub scans: *const Scan,
    pub num_scans: c_int,
    pub progressive_search: c_int,
    pub threads: c_int,
    pub quant_luma: *const u16,
    pub quant_chroma: *const u16,
    pub xyb: c_int,
}

/// Result buffer returned by the bridge (mirrors lukisan_jpeg_result).
#[repr(C)]
struct RawResult {
    data: *mut u8,
    size: usize,
    success: c_int,
    error_code: c_int,
    error_message: [c_char; ERR_MSG_LEN],
}

/// Version information filled by lukisan_jpeg_get_version.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct RawVersion {
    pub major: c_uint,
    pub minor: c_uint,
    pub patch: c_uint,
    pub libjpeg_version: c_uint,
}

unsafe extern "C" {
    fn lukisan_jpeg_encode(pixels: *const c_void, config: *const Config) -> RawResult;
    fn lukisan_jpeg_optimize(
        data: *const u8,
        size: usize,
        config: *const OptimizeConfig,
    ) -> RawResult;
    fn lukisan_jpeg_free_result(result: RawResult);
    fn lukisan_jpeg_get_version(out_version: *mut RawVersion);
    fn lukisan_jpeg_quality_to_distance(quality: c_int) -> f32;
}

/// Encodes one image. The caller guarantees that pixels holds
/// width * height * channels * bytes_per_sample bytes.
pub(crate) fn encode(pixels: *const u8, config: &Config) -> Result<Vec<u8>, JpegError> {
    // SAFETY: config is a valid #[repr(C)] struct and pixels points at a buffer
    // that lives for the duration of this call.
    let result = unsafe { lukisan_jpeg_encode(pixels.cast::<c_void>(), config) };

    let success = result.success != 0;
    let error_code = result.error_code;
    let message = if success {
        String::new()
    } else {
        // SAFETY: the bridge always NUL-terminates the message buffer.
        unsafe { std::ffi::CStr::from_ptr(result.error_message.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    };

    if !success {
        // SAFETY: freeing a failed result is a no-op on the data pointer.
        unsafe { lukisan_jpeg_free_result(result) };
        return Err(JpegError::Jpegli {
            code: error_code,
            message,
        });
    }

    if result.data.is_null() {
        unsafe { lukisan_jpeg_free_result(result) };
        return Err(JpegError::InvalidInput(
            "jpegli returned an empty output buffer".to_string(),
        ));
    }

    // SAFETY: on success the bridge returns an owned malloc'ed buffer of size
    // bytes, freed immediately after copying it out.
    let bytes = unsafe { std::slice::from_raw_parts(result.data, result.size) }.to_vec();
    unsafe { lukisan_jpeg_free_result(result) };
    Ok(bytes)
}

/// Losslessly re-encodes a JPEG with the given optimizer settings.
pub(crate) fn optimize(data: &[u8], config: &OptimizeConfig) -> Result<Vec<u8>, JpegError> {
    // SAFETY: data points at a valid slice for the duration of the call;
    // the bridge copies everything it needs and returns an owned buffer.
    let result = unsafe { lukisan_jpeg_optimize(data.as_ptr(), data.len(), config) };
    let success = result.success != 0;
    let error_code = result.error_code;
    let message = if success {
        String::new()
    } else {
        // SAFETY: the bridge always NUL-terminates the message buffer.
        unsafe { std::ffi::CStr::from_ptr(result.error_message.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    };

    if !success {
        // SAFETY: freeing a failed result is a no-op on the data pointer.
        unsafe { lukisan_jpeg_free_result(result) };
        return Err(JpegError::Jpegli {
            code: error_code,
            message,
        });
    }

    if result.data.is_null() {
        unsafe { lukisan_jpeg_free_result(result) };
        return Err(JpegError::InvalidInput(
            "jpegli returned an empty optimized buffer".to_string(),
        ));
    }

    // SAFETY: on success the bridge returns an owned buffer of `size` bytes
    // that is freed immediately after copying it out.
    let bytes = unsafe { std::slice::from_raw_parts(result.data, result.size) }.to_vec();
    unsafe { lukisan_jpeg_free_result(result) };
    Ok(bytes)
}

/// Maps a libjpeg quality (1..=100) onto jpegli's butteraugli distance.
pub(crate) fn quality_to_distance(quality: u8) -> f32 {
    unsafe { lukisan_jpeg_quality_to_distance(c_int::from(quality)) }
}

/// Fetches the encoder version.
pub(crate) fn get_version() -> RawVersion {
    let mut version = RawVersion::default();
    unsafe { lukisan_jpeg_get_version(&mut version) };
    version
}
