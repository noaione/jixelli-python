//! JPEG (jpegli) encoder bindings.

mod config;
mod encode;
mod formats;
mod optimize;
mod quant_tables;

use pyo3::prelude::*;

/// Returns (jpegli version, libjpeg ABI version, git sha) of the JPEG encoder.
#[pyfunction]
fn jpegli_version() -> (String, u32, Option<&'static str>) {
    let version = jpegli_bridge::get_version();
    (
        version.version_string(),
        version.libjpeg_version,
        version.git_sha,
    )
}

/// Maps a libjpeg-style quality (1..100) onto jpegli's butteraugli distance.
#[pyfunction]
fn quality_to_distance(quality: u8) -> f32 {
    jpegli_bridge::quality_to_distance(quality)
}

/// Registers the JPEG entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_jpeg, module)?)?;
    module.add_function(wrap_pyfunction!(optimize::optimize_jpeg, module)?)?;
    module.add_function(wrap_pyfunction!(jpegli_version, module)?)?;
    module.add_function(wrap_pyfunction!(quality_to_distance, module)?)?;
    Ok(())
}
