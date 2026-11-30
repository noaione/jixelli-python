use thiserror::Error;

/// Failures from the libaom bridge or the AVIF writer.
#[derive(Debug, Error)]
pub enum AomError {
    /// libaom (or the bridge around it) rejected the encode.
    #[error("{message}")]
    Encoder { code: i32, message: String },
    /// The caller passed a geometry or buffer the encoder cannot take.
    #[error("{0}")]
    Invalid(String),
    /// libaom produced a stream the AVIF writer cannot describe.
    #[error("{0}")]
    Stream(String),
}

impl AomError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}
