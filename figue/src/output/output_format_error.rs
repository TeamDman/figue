use std::{fmt, io, string::FromUtf8Error};

/// A registry, serialization or writer failure. I/O errors retain their kind
/// and typed source, so BrokenPipe/cancellation does not become an opaque string.
#[derive(Debug)]
pub enum OutputFormatError {
    /// Invalid format, unsupported value, or host-supplied diagnostic.
    Message(String),
    /// Original writer (or serialization) I/O error.
    Io(io::Error),
    /// A custom streaming format emitted invalid UTF-8 when rendered as text.
    InvalidUtf8(FromUtf8Error),
}
impl OutputFormatError {
    /// Construct a host-supplied diagnostic.
    pub fn new(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}
impl From<io::Error> for OutputFormatError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
impl fmt::Display for OutputFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message) => f.write_str(message),
            Self::Io(error) => error.fmt(f),
            Self::InvalidUtf8(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for OutputFormatError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::InvalidUtf8(error) => Some(error),
            Self::Message(_) => None,
        }
    }
}
