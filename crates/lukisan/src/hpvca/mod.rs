//! HEIC (hpvca) encoder bindings.

mod config;
mod encode;

use pyo3::prelude::*;

/// Registers the hpvca entry points on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(encode::encode_hpvca, module)?)?;
    Ok(())
}
