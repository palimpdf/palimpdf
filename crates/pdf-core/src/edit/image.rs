//! Moving / scaling images.
//!
//! An image is drawn with `/Name Do`; it fills the unit square transformed by the current
//! transformation matrix (CTM), which we know from the interpreter. To put it somewhere
//! else we wrap that one `Do` like this:
//!
//! ```text
//! q  <correction> cm  /Im1 Do  Q
//! ```
//!
//! `q`/`Q` save and restore the graphics state, so nothing drawn after the image is affected.
//! `cm` multiplies the CTM: new CTM = correction × old CTM. [`correction_matrix`] computes
//! the correction so the image ends up exactly in the requested bounding box — this also
//! works for rotated images, because we scale/move in page space.

use std::collections::BTreeMap;

use lopdf::content::{Content, Operation};

use crate::content::Matrix;
use crate::{Document, PdfError, Rect, extract};

/// `"p0-img2"` → `Some((0, 2))` (page index, image number on that page).
/// Anything else → `None`. The format comes from `extract::image_id`.
///
/// TASK 02 — step 2. Tests: `cargo test -p pdf-core parse` / `rejects_other_ids`
/// Hints: `str::strip_prefix`, `str::split_once`, `"12".parse::<usize>()` (returns `Result`).
pub(crate) fn parse_image_id(id: &str) -> Option<(usize, usize)> {
    let rest: &str = id.strip_prefix("p")?;
    let (page, image_no) = rest.split_once("-img")?;
    let page: usize = page.parse().ok()?;
    let image_no: usize = image_no.parse().ok()?;
    Some((page, image_no))
}

/// The matrix to put in `cm` right before `Do`, so that an image drawn with `ctm`
/// (currently covering `old`) ends up covering `new`.
///
/// `None` if it can't be done: `new` or `old` has no positive width/height, or `ctm`
/// has no inverse.
///
/// TASK 02 — step 3. Recipe:
/// ```text
/// 1. sx = new.width / old.width          sy = new.height / old.height
/// 2. page_move = [sx  0  0  sy   new.x − old.x·sx   new.y − old.y·sy]
///    (in page space: scale `old` to the size of `new`, then move it onto `new`)
/// 3. we want:     final CTM = ctm × page_move
///    `cm` gives:  final CTM = correction × ctm
///    so:          correction = ctm × page_move × ctm⁻¹
/// ```
/// `a × b` is `a.multiply(&b)`. Tests: `cargo test -p pdf-core edit::image`
pub(crate) fn correction_matrix(ctm: Matrix, old: Rect, new: Rect) -> Option<Matrix> {
    if new.width <= 0.0 || new.height <= 0.0 || old.width <= 0.0 || old.height <= 0.0 {
        return None;
    }

    let sx: f64 = new.width / old.width;
    let sy: f64 = new.height / old.height;
    let tx: f64 = new.x - old.x * sx;
    let ty: f64 = new.y - old.y * sy;
    let page_move: Matrix = Matrix::new(sx, 0.0, 0.0, sy, tx, ty);

    Some(ctm.multiply(&page_move).multiply(&ctm.inverse()?))
}

/// Apply all image moves of one page (`moves`: image number → new bbox) to `out`.
pub(crate) fn transform_images_on_page(
    doc: &Document,
    out: &mut lopdf::Document,
    page: usize,
    moves: &BTreeMap<usize, Rect>,
) -> Result<(), PdfError> {
    let images = extract::page_images(doc, page)?;

    // op index of the `Do` → correction matrix
    let mut corrections = BTreeMap::new();
    for (&image_no, &new_bbox) in moves {
        let image = images
            .get(image_no)
            .ok_or(PdfError::InvalidEdit("unknown element id"))?;
        let correction = correction_matrix(image.ctm, image.ctm.unit_square_bbox(), new_bbox)
            .ok_or(PdfError::InvalidEdit(
                "image bbox must have a positive size",
            ))?;
        corrections.insert(image.op_index, correction);
    }

    let ops = wrap_draws(doc.page_operations(page)?, &corrections);
    let bytes = Content { operations: ops }
        .encode()
        .map_err(|e| PdfError::Write(e.to_string()))?;
    out.change_page_content(doc.page_id(page)?, bytes)
        .map_err(|e| PdfError::Write(e.to_string()))
}

/// Copy `ops`, wrapping the operators at the given indices in `q <m> cm … Q`.
fn wrap_draws(ops: Vec<Operation>, corrections: &BTreeMap<usize, Matrix>) -> Vec<Operation> {
    let mut out = Vec::with_capacity(ops.len() + corrections.len() * 3);
    for (index, op) in ops.into_iter().enumerate() {
        match corrections.get(&index) {
            Some(m) => {
                out.push(Operation::new("q", vec![]));
                out.push(Operation::new("cm", m.to_operands()));
                out.push(op);
                out.push(Operation::new("Q", vec![]));
            }
            None => out.push(op),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn assert_rect_eq(got: Rect, want: Rect) {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(
            close(got.x, want.x)
                && close(got.y, want.y)
                && close(got.width, want.width)
                && close(got.height, want.height),
            "{got:?} != {want:?}"
        );
    }

    #[test]
    fn parses_image_ids() {
        assert_eq!(parse_image_id("p0-img0"), Some((0, 0)));
        assert_eq!(parse_image_id("p12-img3"), Some((12, 3)));
    }

    #[test]
    fn rejects_other_ids() {
        assert_eq!(parse_image_id(""), None);
        assert_eq!(parse_image_id("banana"), None);
        assert_eq!(parse_image_id("p0-txt1"), None);
        assert_eq!(parse_image_id("p-img1"), None);
        assert_eq!(parse_image_id("px-img1"), None);
        assert_eq!(parse_image_id("p1-img"), None);
        assert_eq!(parse_image_id("p1-img-2"), None);
    }

    /// The check that matters: after `cm correction`, the image covers `new`.
    fn lands_in(ctm: Matrix, new: Rect) {
        let correction =
            correction_matrix(ctm, ctm.unit_square_bbox(), new).expect("should be possible");
        assert_rect_eq(correction.multiply(&ctm).unit_square_bbox(), new);
    }

    #[test]
    fn moves_an_image() {
        lands_in(
            Matrix::new(200.0, 0.0, 0.0, 150.0, 50.0, 400.0),
            rect(100.0, 300.0, 200.0, 150.0),
        );
    }

    #[test]
    fn scales_an_image() {
        lands_in(
            Matrix::new(200.0, 0.0, 0.0, 150.0, 50.0, 400.0),
            rect(50.0, 400.0, 400.0, 300.0),
        );
    }

    #[test]
    fn moves_and_scales_a_rotated_image() {
        // Image rotated 90°: unit square → x 50..200, y 400..600
        lands_in(
            Matrix::new(0.0, 200.0, -150.0, 0.0, 200.0, 400.0),
            rect(10.0, 20.0, 75.0, 100.0),
        );
    }

    #[test]
    fn refuses_empty_target() {
        let ctm = Matrix::new(200.0, 0.0, 0.0, 150.0, 50.0, 400.0);
        let old = ctm.unit_square_bbox();
        assert_eq!(correction_matrix(ctm, old, rect(0.0, 0.0, 0.0, 10.0)), None);
        assert_eq!(
            correction_matrix(ctm, old, rect(0.0, 0.0, 10.0, -5.0)),
            None
        );
    }
}
