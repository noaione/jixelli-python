//! lukisan entry point for the hpvca HEIC encoder.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::hpvca::config::{HpvcaSettings, Samples};
use crate::options;

/// Encodes an interleaved pixel buffer into a HEIC file with hpvca.
///
/// 8-bit input is a buffer of bytes, 10 and 12-bit input is a buffer of
/// 16-bit samples holding values in 0..2^depth.
#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_hpvca(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the hpvca options")?;
    let settings = HpvcaSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;
    // check_size bounds both dimensions to 16384.
    let (w, h) = (width as u32, height as u32);

    let output = if settings.bit_depth == 8 {
        buffer::with_u8(py, data, expected, |pixels| {
            settings.encode(Samples::Eight(pixels), w, h)
        })?
    } else {
        let limit = (1u32 << settings.bit_depth) - 1;
        buffer::with_u16(py, data, expected, |pixels| {
            if pixels.iter().any(|&sample| u32::from(sample) > limit) {
                return Err(PyValueError::new_err(format!(
                    "pixel values must be in 0..={limit} for a {}-bit encode",
                    settings.bit_depth
                )));
            }
            Ok(settings.encode(Samples::Wide(pixels), w, h))
        })??
    };
    let output = output.map_err(|error| errors::hpvca(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
