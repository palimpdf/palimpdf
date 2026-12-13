//! Stage 3 — **extract**. Interpreter events → selectable [`PageElement`]s.
//!
//! Implemented: images drawn directly in the page content.
//! TODO: text blocks (needs `content` text state + `fonts`), images inside Form XObjects.

use lopdf::Object;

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
        }
    }

    Ok(hits)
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
