//! Quality estimation for WebP files.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Reads (lossless, base y_ac_qi, per-segment quantizer indices, quality) from a WebP file's VP8 frame header.
#[pyfunction]
pub(crate) fn estimate_webp_quantizers(
    py: Python<'_>,
    data: &[u8],
) -> PyResult<(bool, u8, Vec<u8>, Option<f32>)> {
    let estimate = py
        .detach(|| libwebp_bridge::estimate_webp(data))
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok((
        estimate.lossless,
        estimate.base_q,
        estimate.segment_q,
        estimate.quality,
    ))
}
