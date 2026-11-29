//! Lossless PNG optimization through oxipng.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// Re-compresses an existing PNG losslessly.
#[pyfunction]
#[pyo3(signature = (data, level=2))]
pub(crate) fn optimize_png(
    py: Python<'_>,
    data: &Bound<'_, PyBytes>,
    level: u8,
) -> PyResult<Py<PyBytes>> {
    if level > 6 {
        return Err(PyValueError::new_err(format!(
            "option 'level' must be in 0..=6, got {level}"
        )));
    }
    let owned = data.as_bytes().to_vec();
    let result = py.detach(|| {
        let options = oxipng::Options::from_preset(level);
        oxipng::optimize_from_memory(&owned, &options)
    });
    match result {
        Ok(output) if output.len() < owned.len() => Ok(PyBytes::new(py, &output).unbind()),
        Ok(_) => Ok(PyBytes::new(py, &owned).unbind()),
        Err(error) => Err(PyValueError::new_err(format!("invalid PNG: {error}"))),
    }
}
