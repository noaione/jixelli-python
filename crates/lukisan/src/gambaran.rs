//! Reading the layout of a `gambaran.Image`; its pixels arrive through the
//! buffer protocol like any other input.

use gambaran_dasar::python::ImageLayout;
use pyo3::exceptions::{PyAttributeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

type Layout<'py> = (
    u32,
    u32,
    String,
    u8,
    bool,
    Option<Bound<'py, PyBytes>>,
    Option<Bound<'py, PyBytes>>,
);

/// `(width, height, mode, bit_depth, float, icc_profile, exif)`.
#[pyfunction]
pub(crate) fn gambaran_layout<'py>(image: &Bound<'py, PyAny>) -> PyResult<Layout<'py>> {
    let py = image.py();
    let layout: ImageLayout = image.extract().map_err(|error: PyErr| {
        if error.is_instance_of::<PyAttributeError>(py) {
            PyTypeError::new_err("expected a gambaran.Image")
        } else {
            error
        }
    })?;
    let bytes = |data: Option<Vec<u8>>| data.map(|data| PyBytes::new(py, &data));
    Ok((
        layout.width,
        layout.height,
        layout.mode,
        layout.bit_depth,
        layout.float,
        bytes(layout.icc_profile),
        bytes(layout.exif),
    ))
}
