use serde::Serialize;

/// All errors produced by `pdf-core`.
///
/// Each variant has a stable [`PdfError::code`] that the frontend logger uses.
/// Never rename an existing code. Messages must never contain document content
/// (text, file names, bytes).
#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("could not parse PDF: {0}")]
    Parse(String),

    #[error("encrypted PDFs are not supported yet")]
    Encrypted,

    #[error("page {page} out of range (document has {page_count} pages)")]
    PageOutOfRange { page: usize, page_count: usize },

    #[error("could not read page content: {0}")]
    Content(String),

    #[error("could not write PDF: {0}")]
    Write(String),

    #[error("invalid edit: {0}")]
    InvalidEdit(&'static str),

    #[error("feature not implemented yet: {0}")]
    NotImplemented(&'static str),

    /// New text has a character no available font can show. (Which one is document
    /// content — never put it in the message.)
    #[error("the new text has a character that can't be shown with the available fonts")]
    UnsupportedText,
}

impl PdfError {
    /// Stable, machine-readable error code (used for logging and UI messages).
    pub fn code(&self) -> &'static str {
        match self {
            PdfError::Parse(_) => "PARSE_FAILED",
            PdfError::Encrypted => "ENCRYPTED_UNSUPPORTED",
            PdfError::PageOutOfRange { .. } => "PAGE_OUT_OF_RANGE",
            PdfError::Content(_) => "CONTENT_FAILED",
            PdfError::Write(_) => "WRITE_FAILED",
            PdfError::InvalidEdit(_) => "INVALID_EDIT",
            PdfError::NotImplemented(_) => "NOT_IMPLEMENTED",
            PdfError::UnsupportedText => "UNSUPPORTED_TEXT",
        }
    }
}

/// Shape of an error as it crosses into JavaScript.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "core.ts"))]
pub struct ErrorPayload {
    pub code: &'static str,
    pub message: String,
}

impl From<&PdfError> for ErrorPayload {
    fn from(err: &PdfError) -> Self {
        Self {
            code: err.code(),
            message: err.to_string(),
        }
    }
}
