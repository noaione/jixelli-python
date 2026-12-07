//! Python exception types raised by lukisan.

use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;

create_exception!(
    lukisan,
    EncodeError,
    PyException,
    "Base class for every encoder failure raised by lukisan."
);
create_exception!(
    lukisan,
    JxlEncodeError,
    EncodeError,
    "Raised when the JPEG XL encoder (jixel) fails."
);
create_exception!(
    lukisan,
    JpegliError,
    EncodeError,
    "Raised when the JPEG encoder (jpegli) fails. Exposes code and message."
);
create_exception!(
    lukisan,
    Jhm17Error,
    EncodeError,
    "Raised when the JPEG encoder (jhm17) fails."
);

create_exception!(
    lukisan,
    MaroontreeError,
    EncodeError,
    "Raised when the AVIF encoder (maroontree) fails."
);

create_exception!(
    lukisan,
    LibaomError,
    EncodeError,
    "Raised when the AVIF encoder (libaom) fails."
);

create_exception!(
    lukisan,
    HpvcaError,
    EncodeError,
    "Raised when the HEIC encoder (hpvca) fails."
);

create_exception!(
    lukisan,
    PngError,
    EncodeError,
    "Raised when the PNG encoder fails."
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

/// Builds a hpvca encoder error.
pub(crate) fn hpvca(message: impl Into<String>) -> PyErr {
    PyErr::new::<HpvcaError, _>(message.into())
}

/// Builds a PNG encoder error.
pub(crate) fn png(message: impl Into<String>) -> PyErr {
    PyErr::new::<PngError, _>(message.into())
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
    module.add("HpvcaError", py.get_type::<HpvcaError>())?;
    module.add("PngError", py.get_type::<PngError>())?;
    Ok(())
}
