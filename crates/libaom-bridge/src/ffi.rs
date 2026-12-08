//! Raw FFI declarations for the libaom bridge (ffi/bridge.c).
//!
//! Field-for-field mirror of ffi/bridge.h; the safe surface is in crate::encode.

use std::os::raw::{c_char, c_void};

pub(crate) const ERR_MSG_LEN: usize = 256;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct RawConfig {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u32,
    pub subsampling: u32,
    pub monochrome: u32,
    pub full_range: u32,
    pub color_primaries: u32,
    pub transfer: u32,
    pub matrix: u32,
    pub quantizer: u32,
    pub cpu_used: u32,
    pub threads: u32,
    pub tune: i32,
    pub row_mt: i32,
    pub tile_columns_log2: i32,
    pub tile_rows_log2: i32,
    pub auto_tiles: i32,
    pub sharpness: i32,
    pub deltaq_mode: i32,
    pub enable_qm: i32,
    pub qm_min: i32,
    pub qm_max: i32,
    pub chroma_position: u32,
}

#[repr(C)]
pub(crate) struct RawImage {
    pub planes: [*const c_void; 3],
    pub strides: [usize; 3],
    pub wide: u32,
}

#[repr(C)]
pub(crate) struct RawResult {
    pub data: *mut u8,
    pub size: usize,
    pub error_code: i32,
    pub error_message: [c_char; ERR_MSG_LEN],
}

unsafe extern "C" {
    fn lukisan_aom_encode(
        config: *const RawConfig,
        image: *const RawImage,
        result: *mut RawResult,
    ) -> i32;
    fn lukisan_aom_free(result: *mut RawResult);
    fn lukisan_aom_version() -> *const c_char;
}

/// Runs one encode and copies the temporal unit out of the C allocation.
///
/// # Safety
/// The planes in `image` must be valid for the strides and the geometry in
/// `config` for the whole call, and `wide` must match the sample type behind
/// them.
pub(crate) unsafe fn encode(
    config: &RawConfig,
    image: &RawImage,
) -> Result<Vec<u8>, (i32, String)> {
    let mut result = RawResult {
        data: std::ptr::null_mut(),
        size: 0,
        error_code: 0,
        error_message: [0; ERR_MSG_LEN],
    };
    // SAFETY: the pointers refer to live stack values and the caller upholds
    // the plane contract documented above.
    let code = unsafe { lukisan_aom_encode(config, image, &mut result) };
    let outcome = if code == 0 && !result.data.is_null() {
        // SAFETY: on success the bridge returns `size` initialised bytes.
        Ok(unsafe { std::slice::from_raw_parts(result.data, result.size) }.to_vec())
    } else {
        let bytes: Vec<u8> = result
            .error_message
            .iter()
            .take_while(|&&byte| byte != 0)
            .map(|&byte| byte as u8)
            .collect();
        Err((code, String::from_utf8_lossy(&bytes).into_owned()))
    };
    // SAFETY: result was filled by the bridge and is freed exactly once.
    unsafe { lukisan_aom_free(&mut result) };
    outcome
}

/// libaom's version string.
pub(crate) fn version() -> String {
    // SAFETY: the bridge returns a pointer to a static NUL-terminated string.
    unsafe { std::ffi::CStr::from_ptr(lukisan_aom_version()) }
        .to_string_lossy()
        .into_owned()
}
