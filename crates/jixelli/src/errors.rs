//! Python exception types raised by jixelli.

use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;

create_exception!(
    jixelli,
    EncodeError,
    PyException,
    "Base class for every encoder failure raised by jixelli."
);
create_exception!(
    jixelli,
    JxlEncodeError,
    EncodeError,
    "Raised when the JPEG XL encoder (jixel) fails."
);
create_exception!(
    jixelli,
    JpegliError,
    EncodeError,
    "Raised when the JPEG encoder (jpegli) fails. Exposes code and message."
);
create_exception!(
    jixelli,
    Jhm17Error,
    EncodeError,
    "Raised when the JPEG encoder (jhm17) fails."
);

create_exception!(
    jixelli,
    MaroontreeError,
    EncodeError,
    "Raised when the AVIF encoder (maroontree) fails."
);

create_exception!(
    jixelli,
    LibaomError,
    EncodeError,
    "Raised when the AVIF encoder (libaom) fails."
);

/// Builds a JPEG XL encoder error.
pub(crate) fn jxl(message: impl Into<String>) -> PyErr {
    PyErr::new::<JxlEncodeError, _>(message.into())
}

/// Builds a JPEG encoder error carrying the libjpeg message code.
pub(crate) fn jpegli(py: Python<'_>, code: i32, message: String) -> PyErr {
    let error = PyErr::new::<JpegliError, _>(message.clone());
    {
        let value = error.value(py);
        let _ = value.setattr("code", code);
        let _ = value.setattr("message", message);
    }
    error
}

/// Builds a jhm17 encoder error.
pub(crate) fn jhm17(message: impl Into<String>) -> PyErr {
    PyErr::new::<Jhm17Error, _>(message.into())
}

/// Builds a maroontree encoder error.
pub(crate) fn maroontree(message: impl Into<String>) -> PyErr {
    PyErr::new::<MaroontreeError, _>(message.into())
}

/// Builds a libaom encoder error.
pub(crate) fn libaom(message: impl Into<String>) -> PyErr {
    PyErr::new::<LibaomError, _>(message.into())
}

/// Registers the exception types on the native module.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    module.add("EncodeError", py.get_type::<EncodeError>())?;
    module.add("JxlEncodeError", py.get_type::<JxlEncodeError>())?;
    module.add("JpegliError", py.get_type::<JpegliError>())?;
    module.add("Jhm17Error", py.get_type::<Jhm17Error>())?;
    module.add("MaroontreeError", py.get_type::<MaroontreeError>())?;
    module.add("LibaomError", py.get_type::<LibaomError>())?;
    Ok(())
}
