//! Stage 4 — **edit**. Apply the user's [`Edit`]s on top of the original document.
//!
//! - `TransformImage` ([`image`]): wraps the image's `Do` in `q <correction> cm … Q`, so
//!   the image lands in the new bounding box.
//! - `EditText` ([`text`]): removes the line's glyphs (keeping the pen moves) and draws
//!   the new text after the page content.
//!
//! Every edited page's content is rewritten once, from its original operators:
//!
//! ```text
//! q  <original operators, some wrapped or replaced>  Q  <new text>
//! ```
//! (the outer `q … Q` only when there is new text: it resets whatever state the original
//! content left behind, so the new text starts from a clean graphics state).
//!
//! Always start from [`Document::original_bytes`], never from a previous output.
//! If the same element is edited several times, only the last edit counts.

mod image;
mod text;

use std::collections::BTreeMap;

use lopdf::content::{Content, Operation};

use crate::content::{self, Matrix};
use crate::{Document, Edit, EditSpan, PdfError, Rect, fonts, write};

/// Everything that happens to one page.
#[derive(Default)]
struct PageEdits {
    /// image number → new bbox
    image_moves: BTreeMap<usize, Rect>,
    /// line number → new pieces of text
    texts: BTreeMap<usize, Vec<EditSpan>>,
}

/// Apply edits and return the new PDF bytes.
pub fn apply(doc: &Document, edits: &[Edit]) -> Result<Vec<u8>, PdfError> {
    if edits.is_empty() {
        return Ok(doc.original_bytes().to_vec());
    }

    // A later edit of the same element replaces an earlier one (BTreeMap::insert).
    let mut pages: BTreeMap<usize, PageEdits> = BTreeMap::new();
    for edit in edits {
        match edit {
            Edit::TransformImage { element_id, bbox } => {
                let (page, image_no) = image::parse_image_id(element_id)
                    .ok_or(PdfError::InvalidEdit("unknown element id"))?;
                doc.page_id(page)?; // validate early
                pages
                    .entry(page)
                    .or_default()
                    .image_moves
                    .insert(image_no, *bbox);
            }
            Edit::EditText { element_id, spans } => {
                let (page, line_no) = text::parse_text_id(element_id)
                    .ok_or(PdfError::InvalidEdit("unknown element id"))?;
                doc.page_id(page)?;
                pages
                    .entry(page)
                    .or_default()
                    .texts
                    .insert(line_no, spans.clone());
            }
        }
    }

    // 1. Plan every page from the original.
    let mut plans = Vec::new();
    for (page, edits) in &pages {
        let original = doc.page_operations(*page)?;
        let corrections = image::corrections(doc, *page, &edits.image_moves)?;
        let text_changes = if edits.texts.is_empty() {
            text::TextChanges::default()
        } else {
            let ops = content::ops::from_operations(&original);
            let fonts = fonts::page_fonts(doc, *page)?;
            let events = content::interpret(&ops, &fonts);
            text::plan(&edits.texts, &ops, &events, &fonts)?
        };
        plans.push((*page, original, corrections, text_changes));
    }

    // A fresh copy of the original, which we modify and save.
    let mut out = lopdf::Document::load_mem(doc.original_bytes())
        .map_err(|e| PdfError::Parse(e.to_string()))?;

    // 2. One embedded font subset per face for all new text that needs it.
    let mut texts_by_face: BTreeMap<fonts::Face, Vec<&str>> = BTreeMap::new();
    for (_, _, _, changes) in &plans {
        for part in changes.new_lines.iter().flat_map(|line| &line.parts) {
            if let text::PartFont::Embedded { face, text, .. } = &part.font {
                texts_by_face.entry(*face).or_default().push(text);
            }
        }
    }
    let mut embedded = BTreeMap::new();
    for (face, texts) in texts_by_face {
        let font =
            fonts::EmbeddedFont::for_texts(face, texts).map_err(|_| PdfError::UnsupportedText)?;
        let id = font.write(&mut out)?;
        embedded.insert(face, (font, id));
    }

    // 3. Write each page's new content.
    for (page, original, corrections, mut text_changes) in plans {
        text::draw_new_lines(doc, &mut out, page, &mut text_changes, &embedded)?;
        let ops = rewrite_ops(original, &corrections, text_changes);
        let bytes = Content { operations: ops }
            .encode()
            .map_err(|e| PdfError::Write(e.to_string()))?;
        out.change_page_content(doc.page_id(page)?, bytes)
            .map_err(|e| PdfError::Write(e.to_string()))?;
    }

    write::to_bytes(&mut out)
}

/// Copy `ops`: wrap the ones in `corrections` in `q <m> cm … Q`, swap the ones in
/// `text.replacements`, and add `text.appended` at the end.
fn rewrite_ops(
    ops: Vec<Operation>,
    corrections: &BTreeMap<usize, Matrix>,
    mut text: text::TextChanges,
) -> Vec<Operation> {
    let isolate = !text.appended.is_empty();
    let mut out = Vec::with_capacity(ops.len() + corrections.len() * 3 + text.appended.len() + 2);
    if isolate {
        out.push(Operation::new("q", vec![]));
    }
    for (index, op) in ops.into_iter().enumerate() {
        if let Some(m) = corrections.get(&index) {
            out.push(Operation::new("q", vec![]));
            out.push(Operation::new("cm", m.to_operands()));
            out.push(op);
            out.push(Operation::new("Q", vec![]));
        } else if let Some(replacement) = text.replacements.remove(&index) {
            out.extend(replacement);
        } else {
            out.push(op);
        }
    }
    if isolate {
        out.push(Operation::new("Q", vec![]));
        out.append(&mut text.appended);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(ops: &[Operation]) -> Vec<&str> {
        ops.iter().map(|o| o.operator.as_str()).collect()
    }

    #[test]
    fn rewrite_wraps_images_and_swaps_text() {
        let ops = ["BT", "Tj", "ET", "Do"]
            .map(|o| Operation::new(o, vec![]))
            .to_vec();
        let corrections = BTreeMap::from([(3, Matrix::new(1.0, 0.0, 0.0, 1.0, 5.0, 5.0))]);
        let changes = text::TextChanges {
            replacements: BTreeMap::from([(1, vec![Operation::new("TJ", vec![])])]),
            appended: vec![Operation::new("BT", vec![]), Operation::new("ET", vec![])],
            ..Default::default()
        };
        assert_eq!(
            names(&rewrite_ops(ops, &corrections, changes)),
            vec!["q", "BT", "TJ", "ET", "q", "cm", "Do", "Q", "Q", "BT", "ET"]
        );
    }

    #[test]
    fn no_outer_q_without_new_text() {
        let ops = ["BT", "Tj", "ET"]
            .map(|o| Operation::new(o, vec![]))
            .to_vec();
        let changes = text::TextChanges {
            replacements: BTreeMap::from([(1, vec![Operation::new("TJ", vec![])])]),
            ..Default::default()
        };
        assert_eq!(
            names(&rewrite_ops(ops, &BTreeMap::new(), changes)),
            vec!["BT", "TJ", "ET"]
        );
    }
}
