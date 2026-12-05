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
create_exception!(
    jixelli,
    MetadataError,
    PyException,
    "Base class for every metadata failure raised by metagambar."
);
create_exception!(
    jixelli,
    UnsupportedFormatError,
    MetadataError,
    "Raised when a file or stream format is not supported by metagambar."
);
create_exception!(
    jixelli,
    InvalidMetadataError,
    MetadataError,
    "Raised when a container, JPEG, or EXIF structure is malformed."
);
create_exception!(
    jixelli,
    UnsupportedTagError,
    MetadataError,
    "Raised when a metadata edit targets an unsupported tag or group."
);
create_exception!(
    jixelli,
    InvalidTagValueError,
    MetadataError,
    "Raised when a metadata tag edit value is invalid."
);
create_exception!(
    jixelli,
    MetadataLimitError,
    MetadataError,
    "Raised when metadata exceeds configured size or format limits."
);
create_exception!(
    jixelli,
    UnsafeRewriteError,
    MetadataError,
    "Raised when rewriting a file could corrupt offsets or unsupported payloads."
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

/// Converts a metagambar error into the matching Python exception.
pub(crate) fn metadata(py: Python<'_>, error: metagambar::Error) -> PyErr {
    let message = error.to_string();
    match error {
        metagambar::Error::Io(io_error) => PyErr::from(io_error),
        metagambar::Error::UnsupportedFormat => PyErr::new::<UnsupportedFormatError, _>(message),
        metagambar::Error::InvalidContainer(_)
        | metagambar::Error::InvalidJpeg(_)
        | metagambar::Error::InvalidExif(_) => PyErr::new::<InvalidMetadataError, _>(message),
        metagambar::Error::UnsupportedTag(tag) => {
            let err = PyErr::new::<UnsupportedTagError, _>(message);
            let _ = err.value(py).setattr("tag", tag.to_string());
            err
        }
        metagambar::Error::InvalidValue { tag, reason } => {
            let err = PyErr::new::<InvalidTagValueError, _>(message);
            let value = err.value(py);
            let _ = value.setattr("tag", tag.to_string());
            let _ = value.setattr("reason", reason);
            err
        }
        metagambar::Error::LimitExceeded(_) | metagambar::Error::ExifTooLarge => {
            PyErr::new::<MetadataLimitError, _>(message)
        }
        metagambar::Error::UnsafeRewrite(_) => PyErr::new::<UnsafeRewriteError, _>(message),
        _ => PyErr::new::<MetadataError, _>(message),
    }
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
    module.add("MetadataError", py.get_type::<MetadataError>())?;
    module.add(
        "UnsupportedFormatError",
        py.get_type::<UnsupportedFormatError>(),
    )?;
    module.add(
        "InvalidMetadataError",
        py.get_type::<InvalidMetadataError>(),
    )?;
    module.add("UnsupportedTagError", py.get_type::<UnsupportedTagError>())?;
    module.add(
        "InvalidTagValueError",
        py.get_type::<InvalidTagValueError>(),
    )?;
    module.add("MetadataLimitError", py.get_type::<MetadataLimitError>())?;
    module.add("UnsafeRewriteError", py.get_type::<UnsafeRewriteError>())?;
    Ok(())
}
