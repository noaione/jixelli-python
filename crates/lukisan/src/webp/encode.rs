//! lukisan entry point for the libwebp WebP encoder.

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::buffer;
use crate::errors;
use crate::options;
use crate::webp::config::WebpSettings;

/// Encodes an interleaved 8-bit pixel buffer into a WebP file.
#[pyfunction]
#[pyo3(signature = (data, width, height, options))]
pub(crate) fn encode_webp(
    py: Python<'_>,
    data: &Bound<'_, PyAny>,
    width: usize,
    height: usize,
    options: &Bound<'_, PyAny>,
) -> PyResult<Py<PyBytes>> {
    let options_dict = options::as_dict(options, "the webp options")?;
    let settings = WebpSettings::parse(options_dict)?;
    let expected = settings.check_size(width, height)?;

    let output = buffer::with_u8(py, data, expected, |pixels| {
        libwebp_bridge::encode(
            pixels,
            width,
            height,
            settings.layout,
            &settings.config,
            &settings.metadata,
        )
    })?;
    let output = output.map_err(|error| errors::webp(error.to_string()))?;
    Ok(PyBytes::new(py, &output).unbind())
}
