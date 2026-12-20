//! `pdf-core` — the platform-independent heart of the editor.
//!
//! Pipeline: **parse → interpret → extract → edit → write**
//!
//! - [`document`]: open bytes, page access (parse)
//! - [`geometry`]: page boxes and rotation
//! - [`content`]: content-stream interpreter — typed operators + graphics state (interpret)
//! - [`fonts`]: encodings, `/ToUnicode`, glyph widths (used by interpret/extract)
//! - [`extract`]: interpreter events → [`PageElement`]s (extract)
//! - [`edit`]: apply [`Edit`]s to the original document (edit)
//! - [`write`]: serialize to bytes (write)
//!
//! Rules for this crate:
//! - no browser / wasm-specific code (that lives in `pdf-wasm`),
//! - every public result is serde-serializable so it can cross the JS boundary,
//! - errors are typed ([`PdfError`]) with stable codes, never bare strings,
//! - never log or return document *content* inside errors (privacy).

pub mod content;
pub mod document;
pub mod edit;
pub mod extract;
pub mod fonts;
pub mod geometry;
pub mod write;

mod error;
mod model;

pub use document::Document;
pub use error::{ErrorPayload, PdfError};
pub use model::{
    DocumentInfo, Edit, EditSpan, PageElement, PageInfo, Rect, TextAlign, TextLineBox, TextSpan,
};

/// Convenience: open a PDF and return its [`DocumentInfo`].
pub fn inspect(bytes: &[u8]) -> Result<DocumentInfo, PdfError> {
    Ok(Document::open(bytes.to_vec())?.info())
}
