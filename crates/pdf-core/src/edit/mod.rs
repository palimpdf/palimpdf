//! Stage 4 — **edit**. Apply the user's [`Edit`]s on top of the original document.
//!
//! - `TransformImage`: implemented in [`image`] — wraps the image's `Do` in
//!   `q <correction> cm … Q`, so the image lands in the new bounding box.
//! - `OverlayText`: planned — append a content stream with a white rectangle over
//!   `cover`, then text in an embedded font (see `fonts`).
//!
//! Always start from [`Document::original_bytes`], never from a previous output.
//! If the same element is edited several times, only the last edit counts.

mod image;

use std::collections::BTreeMap;

use crate::{Document, Edit, PdfError, Rect, write};

/// Apply edits and return the new PDF bytes.
pub fn apply(doc: &Document, edits: &[Edit]) -> Result<Vec<u8>, PdfError> {
    if edits.is_empty() {
        return Ok(doc.original_bytes().to_vec());
    }

    // page → (image number → new bbox). A later edit of the same image replaces an earlier one.
    let mut image_moves: BTreeMap<usize, BTreeMap<usize, Rect>> = BTreeMap::new();

    for edit in edits {
        match edit {
            Edit::TransformImage { element_id, bbox } => {
                let (page, image_no) = image::parse_image_id(element_id)
                    .ok_or(PdfError::InvalidEdit("unknown element id"))?;
                doc.page_id(page)?; // validate early
                image_moves.entry(page).or_default().insert(image_no, *bbox);
            }
            Edit::OverlayText { .. } => return Err(PdfError::NotImplemented("overlay text")),
        }
    }

    // A fresh copy of the original, which we modify and save.
    let mut out = lopdf::Document::load_mem(doc.original_bytes())
        .map_err(|e| PdfError::Parse(e.to_string()))?;

    for (page, moves) in image_moves {
        image::transform_images_on_page(doc, &mut out, page, &moves)?;
    }

    write::to_bytes(&mut out)
}
