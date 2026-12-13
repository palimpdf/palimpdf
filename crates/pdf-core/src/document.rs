//! Stage 1 — **parse**. Owns the original bytes and the parsed object tree.

use lopdf::content::Operation;
use lopdf::{Dictionary, Object, ObjectId};

use crate::{DocumentInfo, PdfError};

/// An opened PDF. The original bytes are kept: edits are always applied on top of them.
pub struct Document {
    bytes: Vec<u8>,
    inner: lopdf::Document,
    /// Page object ids in page order (index 0 = first page).
    pages: Vec<ObjectId>,
}

impl Document {
    pub fn open(bytes: Vec<u8>) -> Result<Self, PdfError> {
        let inner =
            lopdf::Document::load_mem(&bytes).map_err(|e| PdfError::Parse(e.to_string()))?;
        if inner.is_encrypted() {
            return Err(PdfError::Encrypted);
        }
        let pages = inner.get_pages().into_values().collect();
        Ok(Self {
            bytes,
            inner,
            pages,
        })
    }

    /// Basic, non-sensitive facts about the document.
    pub fn info(&self) -> DocumentInfo {
        DocumentInfo {
            version: self.inner.version.clone(),
            page_count: self.page_count(),
            producer: self.info_string(b"Producer"),
            size_bytes: self.bytes.len(),
        }
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The bytes the document was opened from (never modified).
    pub fn original_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Low-level access for other pipeline stages.
    pub fn lopdf(&self) -> &lopdf::Document {
        &self.inner
    }

    /// Object id of a page. `page` is a 0-based index.
    pub fn page_id(&self, page: usize) -> Result<ObjectId, PdfError> {
        self.pages
            .get(page)
            .copied()
            .ok_or(PdfError::PageOutOfRange {
                page,
                page_count: self.page_count(),
            })
    }

    /// Decoded content-stream operations of a page.
    pub fn page_operations(&self, page: usize) -> Result<Vec<Operation>, PdfError> {
        let content = self
            .inner
            .get_and_decode_page_content(self.page_id(page)?)
            .map_err(|e| PdfError::Content(e.to_string()))?;
        Ok(content.operations)
    }

    /// Resource dictionaries that apply to a page (inline first, then referenced/inherited).
    pub fn page_resources(&self, page: usize) -> Result<Vec<&Dictionary>, PdfError> {
        let (inline, ids) = self
            .inner
            .get_page_resources(self.page_id(page)?)
            .map_err(|e| PdfError::Content(e.to_string()))?;
        let mut dicts: Vec<&Dictionary> = inline.into_iter().collect();
        dicts.extend(
            ids.into_iter()
                .filter_map(|id| self.inner.get_dictionary(id).ok()),
        );
        Ok(dicts)
    }

    /// Follow a reference (if any) to the actual object.
    pub fn resolve<'a>(&'a self, obj: &'a Object) -> Option<&'a Object> {
        match obj {
            Object::Reference(id) => self.inner.get_object(*id).ok(),
            other => Some(other),
        }
    }

    /// Read a string entry from the document's `/Info` dictionary (e.g. `/Producer`).
    fn info_string(&self, key: &[u8]) -> Option<String> {
        let info = self.resolve(self.inner.trailer.get(b"Info").ok()?)?;
        match info.as_dict().ok()?.get(key).ok()? {
            Object::String(bytes, _) => Some(decode_pdf_text(bytes)),
            _ => None,
        }
    }
}

/// Decode a PDF text string: UTF-16BE with BOM, otherwise treat as Latin-1-ish bytes.
/// (Proper PDFDocEncoding belongs in `fonts` later.)
fn decode_pdf_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        bytes.iter().map(|&b| b as char).collect()
    }
}
