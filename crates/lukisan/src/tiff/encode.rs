//! lukisan entry point for the TIFF encoder.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::options;
use crate::tiff::config::{Samples, TiffSettings};

/// Encodes an interleaved pixel buffer into a TIFF file.
///
/// 8-bit input is a buffer of bytes, 16-bit input is 16-bit samples and
/// bit_depth 32 is float samples.
#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_tiff(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the tiff options")?;
    let settings = TiffSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;
    // check_size bounds both dimensions to 32 bits.
    let (w, h) = (width as u32, height as u32);

    let output = match settings.bit_depth {
        8 => buffer::with_u8(py, data, expected, |pixels| {
            settings.encode(Samples::Eight(pixels), w, h)
        })?,
        16 => buffer::with_u16(py, data, expected, |pixels| {
            settings.encode(Samples::Sixteen(pixels), w, h)
        })?,
        _ => buffer::with_f32(py, data, expected, |pixels| {
            settings.encode(Samples::Float(pixels), w, h)
        })?,
    };
    let output = output.map_err(|error| errors::tiff(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
