//! Buffer-protocol plumbing: validate pixel buffers and lend them to the
//! encoders with the GIL released.

use pyo3::buffer::PyBuffer;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

macro_rules! impl_with_pixels {
    ($name:ident, $ty:ty, $label:literal) => {
        /// Validates a C-contiguous buffer of the expected number of samples
        /// and runs f on it with the GIL released.
        pub(crate) fn $name<R>(
            py: Python<'_>,
            object: &Bound<'_, PyAny>,
            expected: usize,
            f: impl FnOnce(&[$ty]) -> R + Send,
        ) -> PyResult<R>
        where
            R: Send,
        {
            let buffer = PyBuffer::<$ty>::get(object).map_err(|_| {
                PyTypeError::new_err(concat!(
                    "expected a C-contiguous buffer of ",
                    $label,
                    " samples"
                ))
            })?;
            if !buffer.is_c_contiguous() {
                return Err(PyValueError::new_err(concat!(
                    "the ",
                    $label,
                    " pixel buffer must be C-contiguous"
                )));
            }
            if buffer.item_count() != expected {
                return Err(PyValueError::new_err(format!(
                    "the pixel buffer holds {} {} samples, expected {} (width * height * channels)",
                    buffer.item_count(),
                    $label,
                    expected
                )));
            }
            if buffer.readonly() {
                let pointer = buffer.as_slice_ptr().ok_or_else(|| {
                    PyValueError::new_err("the pixel buffer must be C-contiguous")
                })?;
                // SAFETY: a read-only buffer cannot be resized or written while
                // it is exported, so the slice stays valid without the GIL.
                let pixels: &[$ty] = unsafe { pointer.as_ref() };
                Ok(py.detach(|| f(pixels)))
            } else {
                // A writable buffer could be mutated by another Python thread
                // while the GIL is released; copy it once and read the copy.
                let owned: Vec<$ty> = buffer.to_vec(py)?;
                Ok(py.detach(|| f(&owned)))
            }
        }
    };
}

impl_with_pixels!(with_u8, u8, "8-bit unsigned");
impl_with_pixels!(with_u16, u16, "16-bit unsigned");
impl_with_pixels!(with_f32, f32, "32-bit float");

/// Copies a small 8-bit buffer (metadata, gain-map planes) into a Vec.
pub(crate) fn copy_u8(object: &Bound<'_, PyAny>, expected: usize, what: &str) -> PyResult<Vec<u8>> {
    let buffer = PyBuffer::<u8>::get(object)
        .map_err(|_| PyTypeError::new_err(format!("{what} must be a buffer of 8-bit samples")))?;
    if !buffer.is_c_contiguous() {
        return Err(PyValueError::new_err(format!(
            "{what} must be C-contiguous"
        )));
    }
    if buffer.item_count() != expected {
        return Err(PyValueError::new_err(format!(
            "{what} holds {} samples, expected {expected}",
            buffer.item_count()
        )));
    }
    buffer.to_vec(object.py())
}

/// Copies a small 16-bit buffer (gain-map planes) into a Vec.
pub(crate) fn copy_u16(
    object: &Bound<'_, PyAny>,
    expected: usize,
    what: &str,
) -> PyResult<Vec<u16>> {
    let buffer = PyBuffer::<u16>::get(object)
        .map_err(|_| PyTypeError::new_err(format!("{what} must be a buffer of 16-bit samples")))?;
    if !buffer.is_c_contiguous() {
        return Err(PyValueError::new_err(format!(
            "{what} must be C-contiguous"
        )));
    }
    if buffer.item_count() != expected {
        return Err(PyValueError::new_err(format!(
            "{what} holds {} samples, expected {expected}",
            buffer.item_count()
        )));
    }
    buffer.to_vec(object.py())
}

/// Copies any bytes-like object (including memoryview and bytearray).
pub(crate) fn bytes_of(object: &Bound<'_, PyAny>, what: &str) -> PyResult<Vec<u8>> {
    if let Ok(bytes) = object.cast::<PyBytes>() {
        return Ok(bytes.as_bytes().to_vec());
    }
    let buffer = PyBuffer::<u8>::get(object).map_err(|_| {
        PyTypeError::new_err(format!(
            "{what} must be bytes-like (bytes, bytearray or memoryview)"
        ))
    })?;
    if !buffer.is_c_contiguous() {
        return Err(PyValueError::new_err(format!(
            "{what} must be C-contiguous"
        )));
    }
    buffer.to_vec(object.py())
}
