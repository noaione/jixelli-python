//! Quality estimation for AVIF files.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::libaom::config::TUNE_CHOICES;
use crate::options;

/// Reads (base_q_idx, quantizer, (lowest quality, highest quality)) from an AVIF file's first frame header.
#[pyfunction]
#[pyo3(signature = (data, tune))]
pub(crate) fn estimate_avif_quality(
    py: Python<'_>,
    data: &[u8],
    tune: &str,
) -> PyResult<(u8, u8, (u8, u8))> {
    let tune = options::choice(tune, "tune", TUNE_CHOICES)?;
    let estimate = py
        .detach(|| libaom_bridge::estimate_avif(data, Some(tune)))
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok((estimate.base_q_idx, estimate.quantizer, estimate.quality))
}
