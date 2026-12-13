//! Thin JS boundary over `pdf-core`. Keep logic out of here:
//! convert inputs, call `pdf_core`, convert outputs and errors.
//!
//! Return values are plain JS objects whose shapes are the generated types in
//! `packages/pdf-wasm/types/core.ts`. Errors are thrown as `{ code, message }`.

use pdf_core::{Edit, ErrorPayload, PdfError};
use wasm_bindgen::prelude::*;

/// Called once automatically after the module is instantiated.
/// Turns Rust panics into readable `console.error` stack traces.
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

/// Crate version, handy for error reports.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// An opened document kept in wasm memory, so the PDF is parsed once.
/// Call `.free()` from JS when done.
#[wasm_bindgen]
pub struct PdfSession {
    doc: pdf_core::Document,
}

#[wasm_bindgen]
impl PdfSession {
    /// Parse a PDF. Throws `{ code, message }` on failure.
    pub fn open(bytes: Vec<u8>) -> Result<PdfSession, JsValue> {
        let doc = pdf_core::Document::open(bytes).map_err(js_error)?;
        Ok(PdfSession { doc })
    }

    /// `DocumentInfo`
    pub fn info(&self) -> Result<JsValue, JsValue> {
        to_js(&self.doc.info())
    }

    /// `PageInfo` (boxes + rotation) for a 0-based page index.
    #[wasm_bindgen(js_name = pageInfo)]
    pub fn page_info(&self, page: usize) -> Result<JsValue, JsValue> {
        let info = pdf_core::geometry::page_info(&self.doc, page).map_err(js_error)?;
        to_js(&info)
    }

    /// `PageInfo[]` for all pages, in order.
    pub fn pages(&self) -> Result<JsValue, JsValue> {
        to_js(&pdf_core::geometry::all_page_infos(&self.doc))
    }

    /// `PageElement[]` for a 0-based page index.
    #[wasm_bindgen(js_name = pageElements)]
    pub fn page_elements(&self, page: usize) -> Result<JsValue, JsValue> {
        let elements = pdf_core::extract::page_elements(&self.doc, page).map_err(js_error)?;
        to_js(&elements)
    }

    /// Apply `Edit[]` to the original document and return the new PDF bytes.
    pub fn apply(&self, edits: JsValue) -> Result<Vec<u8>, JsValue> {
        let edits: Vec<Edit> = serde_wasm_bindgen::from_value(edits)
            .map_err(|_| js_error(PdfError::InvalidEdit("could not decode edits")))?;
        pdf_core::edit::apply(&self.doc, &edits).map_err(js_error)
    }
}

fn js_error(err: PdfError) -> JsValue {
    to_js(&ErrorPayload::from(&err)).unwrap_or_else(|e| e)
}

fn to_js<T: serde::Serialize>(value: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(value).map_err(|e| JsValue::from_str(&e.to_string()))
}
