//! Stage 3 — **extract**. Interpreter events → selectable [`PageElement`]s.
//!
//! Implemented: images drawn directly in the page content; raw text runs (debug).
//! TODO: text blocks as `PageElement::Text` (needs `fonts` for text + widths),
//! images inside Form XObjects.

use lopdf::Object;
use serde::Serialize;

use crate::content::{self, Event, Matrix};
use crate::{Document, PageElement, PdfError};

/// An image drawn on a page, and where in the content stream it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ImageHit {
    /// Index of the `Do` operator in the page's operation list.
    pub op_index: usize,
    /// Transformation the image is drawn with (unit square → page).
    pub ctm: Matrix,
}

/// Element id of the `image_no`-th image on a page, e.g. `p0-img2`.
/// `edit` parses these back — keep both in sync.
pub(crate) fn image_id(page: usize, image_no: usize) -> String {
    format!("p{page}-img{image_no}")
}

/// All selectable elements on a page (0-based page index).
pub fn page_elements(doc: &Document, page: usize) -> Result<Vec<PageElement>, PdfError> {
    let elements = page_images(doc, page)?
        .into_iter()
        .enumerate()
        .map(|(image_no, hit)| PageElement::Image {
            id: image_id(page, image_no),
            page,
            bbox: hit.ctm.unit_square_bbox(),
        })
        .collect();
    Ok(elements)
}

/// Images drawn directly in the page content, in drawing order.
pub(crate) fn page_images(doc: &Document, page: usize) -> Result<Vec<ImageHit>, PdfError> {
    let ops = content::ops::from_operations(&doc.page_operations(page)?);
    let mut hits = Vec::new();

    for event in content::interpret(&ops) {
        match event {
            Event::XObject {
                name,
                ctm,
                op_index,
            } => {
                if is_image_xobject(doc, page, &name)? {
                    hits.push(ImageHit { op_index, ctm });
                }
            }
            Event::Text { .. } => {}
        }
    }

    Ok(hits)
}

/// One text show operator as found on the page. A debugging/inspection view of what
/// the interpreter sees — the editor will work with text blocks (task 05) instead.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRun {
    /// Index of the show operator in the page's operation list.
    pub op_index: usize,
    /// Font resource name, e.g. `"F1"`.
    pub font: Option<String>,
    /// Where the baseline starts, in page space (points).
    pub x: f64,
    pub y: f64,
    /// Font size as it appears on the page (after `Tm` and `cm` scaling).
    pub size: f64,
    /// Glyph codes as Latin-1 text — correct only for simple fonts. Task 04 decodes properly.
    pub raw: String,
}

/// All text show operators on a page, in drawing order.
pub fn page_text_runs(doc: &Document, page: usize) -> Result<Vec<TextRun>, PdfError> {
    let ops = content::ops::from_operations(&doc.page_operations(page)?);
    let runs = content::interpret(&ops)
        .into_iter()
        .filter_map(|event| match event {
            Event::Text {
                font,
                matrix,
                bytes,
                op_index,
            } => Some(TextRun {
                op_index,
                font,
                x: round(matrix.e),
                y: round(matrix.f),
                size: round(matrix.c.hypot(matrix.d)),
                raw: bytes.iter().map(|&b| b as char).collect(),
            }),
            Event::XObject { .. } => None,
        })
        .collect();
    Ok(runs)
}

/// Round to 1/1000 pt so snapshots don't change because of float noise.
fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Is `/Name` in the page's `/XObject` resources an image (vs. a form)?
fn is_image_xobject(doc: &Document, page: usize, name: &str) -> Result<bool, PdfError> {
    for resources in doc.page_resources(page)? {
        let Some(xobjects) = resources
            .get(b"XObject")
            .ok()
            .and_then(|o| doc.resolve(o))
            .and_then(|o| o.as_dict().ok())
        else {
            continue;
        };
        if let Some(Object::Stream(stream)) = xobjects
            .get(name.as_bytes())
            .ok()
            .and_then(|o| doc.resolve(o))
        {
            return Ok(matches!(stream.dict.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Image"));
        }
    }
    Ok(false)
}
