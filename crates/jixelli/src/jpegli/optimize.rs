//! Lossless JPEG optimization.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::jpegli::encode::map_error;

/// Re-encodes an existing JPEG losslessly with optimized tables and scans.
#[pyfunction]
#[pyo3(signature = (data))]
pub(crate) fn optimize_jpeg(py: Python<'_>, data: &Bound<'_, PyBytes>) -> PyResult<Py<PyBytes>> {
    let owned = data.as_bytes().to_vec();
    let original = owned.clone();
    let output = py
        .detach(move || jpegli_bridge::optimize_jpeg(&owned))
        .map_err(|error| map_error(py, error))?;
    let best = if output.len() < original.len() {
        output
    } else {
        original
    };
    Ok(PyBytes::new(py, &best).unbind())
}
