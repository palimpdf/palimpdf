//! Stage 5 — **write**. Serialize a document to bytes.
//!
//! TODO: incremental save (append only the changed objects to the original bytes),
//! which keeps signatures/structure intact and is much faster for big files.

use crate::PdfError;

/// Full rewrite of a lopdf document.
pub fn to_bytes(doc: &mut lopdf::Document) -> Result<Vec<u8>, PdfError> {
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| PdfError::Write(e.to_string()))?;
    Ok(out)
}
