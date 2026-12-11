//! Quality estimation for AVIF files.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::libaom::config::TUNE_CHOICES;
use crate::maroontree;
use crate::options;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoder {
    Libaom,
    Maroontree,
}

const ENCODER_CHOICES: &[(&str, Encoder)] = &[
    ("libaom", Encoder::Libaom),
    ("maroontree", Encoder::Maroontree),
];

/// Reads (base_q_idx, quantizer, (lowest quality, highest quality)) from an AVIF file's first frame header.
///
/// `encoder` picks the curve that turns the index into a quality; `tune` only matters for libaom.
#[pyfunction]
#[pyo3(signature = (data, encoder, tune))]
pub(crate) fn estimate_avif_quality(
    py: Python<'_>,
    data: &[u8],
    encoder: &str,
    tune: &str,
) -> PyResult<(u8, u8, (u8, u8))> {
    let encoder = options::choice(encoder, "encoder", ENCODER_CHOICES)?;
    let tune = options::choice(tune, "tune", TUNE_CHOICES)?;
    let estimate = py
        .detach(|| libaom_bridge::estimate_avif(data, Some(tune)))
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
    let quality = match encoder {
        Encoder::Libaom => estimate.quality,
        Encoder::Maroontree => {
            let exact = maroontree::quality_from_q_idx(estimate.base_q_idx);
            (exact, exact)
        }
    };
    Ok((estimate.base_q_idx, estimate.quantizer, quality))
}
