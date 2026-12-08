//! AVIF (libaom) encoder bindings.

mod config;
mod encode;

use pyo3::prelude::*;

/// Registers the libaom entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_libaom, module)?)?;
    module.add_function(wrap_pyfunction!(encode::encode_libaom_yuv, module)?)?;
    module.add_function(wrap_pyfunction!(encode::libaom_version, module)?)?;
    Ok(())
}
