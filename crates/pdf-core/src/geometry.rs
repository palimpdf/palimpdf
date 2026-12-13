//! Page geometry: page boxes and rotation.
//!
//! Spec: ISO 32000-1, §7.7.3.3 (page attributes, incl. inheritance) and §14.11.2 (page boundaries).
//!
//! Rules:
//! - `/MediaBox`, `/CropBox` and `/Rotate` are *inheritable*: if a page doesn't have one,
//!   look at its `/Parent` (a `/Pages` node), then that node's parent, and so on.
//! - `/MediaBox` is required by the spec, but be lenient: if missing or invalid,
//!   fall back to US Letter `[0 0 612 792]`.
//! - `/CropBox` defaults to the MediaBox. The visible area is CropBox ∩ MediaBox.
//! - Rectangles are `[x1 y1 x2 y2]`, but the corners may come in any order — normalize.
//! - `/Rotate` is a multiple of 90 (may be negative or ≥ 360). Normalize to 0, 90, 180, 270.
//!   Anything that isn't a multiple of 90 → treat as 0.
//! - Never fail because of a weird page — only `PageOutOfRange` is an error here.

use lopdf::{Object, ObjectId};

use crate::{Document, PageInfo, PdfError, Rect};

/// US Letter, used when a page has no valid `/MediaBox`.
pub const DEFAULT_MEDIA_BOX: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 612.0,
    height: 792.0,
};

/// Parents are followed at most this many levels up (protects against reference cycles).
const MAX_INHERITANCE_DEPTH: usize = 32;

/// Geometry of a page (0-based index).
///
/// Hints: [`Document::page_id`], [`inherited`], [`rect_from_array`], [`intersect`],
/// [`normalize_rotation`]. `Object::as_i64()` reads an integer.
pub fn page_info(doc: &Document, page: usize) -> Result<PageInfo, PdfError> {
    let id: (u32, u16) = doc.page_id(page)?;

    let media_box: Rect = inherited(doc, id, b"MediaBox")
        .and_then(rect_from_array)
        .unwrap_or(DEFAULT_MEDIA_BOX);

    let crop_box: Rect = inherited(doc, id, b"CropBox")
        .and_then(rect_from_array)
        .map(|crop| intersect(crop, media_box))
        .unwrap_or(media_box);

    let rotation: u16 = inherited(doc, id, b"Rotate")
        .and_then(|obj| obj.as_i64().ok())
        .map(normalize_rotation)
        .unwrap_or(0);

    Ok(PageInfo {
        index: page,
        media_box,
        crop_box,
        rotation,
    })
}

/// Geometry of all pages, in order.
pub fn all_page_infos(doc: &Document) -> Vec<PageInfo> {
    (0..doc.page_count())
        .filter_map(|p| page_info(doc, p).ok())
        .collect()
}

/// Find `key` on the page dictionary or, if missing, on its ancestors via `/Parent`.
/// Returns the object already resolved (references followed).
///
/// Hints: `doc.lopdf().get_dictionary(id)`, `dict.get(b"Parent")`, `doc.resolve(obj)`.
/// `/Parent` is an `Object::Reference(id)`.
pub(crate) fn inherited<'a>(
    doc: &'a Document,
    page_id: ObjectId,
    key: &[u8],
) -> Option<&'a Object> {
    let mut current_id: (u32, u16) = page_id;
    for _ in 0..MAX_INHERITANCE_DEPTH {
        let dict: &lopdf::Dictionary = doc.lopdf().get_dictionary(current_id).ok()?;

        if let Ok(value) = dict.get(key) {
            return doc.resolve(value);
        }

        match dict.get(b"Parent") {
            Ok(Object::Reference(parent_id)) => current_id = *parent_id,
            _ => return None,
        }
    }

    None
}

/// `[x1 y1 x2 y2]` → normalized [`Rect`] (positive width/height).
/// `None` if it's not an array of exactly 4 numbers (integers or reals).
///
/// Hints: `obj.as_array()`, `item.as_float_f64()`, `f64::min` / `f64::max`.
pub(crate) fn rect_from_array(obj: &Object) -> Option<Rect> {
    let items: &Vec<Object> = obj.as_array().ok()?;

    if items.len() != 4 {
        return None;
    }

    let x1: f64 = items[0].as_float_f64().ok()?;
    let y1: f64 = items[1].as_float_f64().ok()?;
    let x2: f64 = items[2].as_float_f64().ok()?;
    let y2: f64 = items[3].as_float_f64().ok()?;

    let left: f64 = x1.min(x2);
    let right: f64 = x1.max(x2);
    let bottom: f64 = y1.min(y2);
    let top: f64 = y1.max(y2);

    Some(Rect {
        x: left,
        y: bottom,
        width: right - left,
        height: top - bottom,
    })
}

/// Overlap of two rectangles. If they don't overlap at all, return `a` unchanged
/// (a broken CropBox must not make the page disappear).
pub(crate) fn intersect(a: Rect, b: Rect) -> Rect {
    let left: f64 = a.x.max(b.x);
    let bottom: f64 = a.y.max(b.y);
    let right: f64 = (a.x + a.width).min(b.x + b.width);
    let top: f64 = (a.y + a.height).min(b.y + b.height);

    if right <= left || top <= bottom {
        return a;
    }

    Rect {
        x: left,
        y: bottom,
        width: right - left,
        height: top - bottom,
    }
}

/// Normalize `/Rotate` to 0, 90, 180 or 270. Hint: `i64::rem_euclid`.
pub(crate) fn normalize_rotation(value: i64) -> u16 {
    if value % 90 != 0 {
        return 0;
    }
    value.rem_euclid(360) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arr(values: &[f64]) -> Object {
        Object::Array(values.iter().map(|&v| Object::Real(v)).collect())
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn rect_from_array_reads_four_numbers() {
        assert_eq!(
            rect_from_array(&arr(&[0.0, 0.0, 595.0, 842.0])),
            Some(rect(0.0, 0.0, 595.0, 842.0))
        );
    }

    #[test]
    fn rect_from_array_accepts_integers() {
        let obj = Object::Array(vec![10.into(), 20.into(), 110.into(), 220.into()]);
        assert_eq!(rect_from_array(&obj), Some(rect(10.0, 20.0, 100.0, 200.0)));
    }

    #[test]
    fn rect_from_array_normalizes_swapped_corners() {
        assert_eq!(
            rect_from_array(&arr(&[400.0, 500.0, 100.0, 100.0])),
            Some(rect(100.0, 100.0, 300.0, 400.0))
        );
    }

    #[test]
    fn rect_from_array_rejects_bad_input() {
        assert_eq!(rect_from_array(&arr(&[0.0, 0.0, 1.0])), None);
        assert_eq!(rect_from_array(&Object::Integer(5)), None);
        let with_name = Object::Array(vec![
            0.into(),
            0.into(),
            1.into(),
            Object::Name(b"x".to_vec()),
        ]);
        assert_eq!(rect_from_array(&with_name), None);
    }

    #[test]
    fn intersect_clips_to_overlap() {
        let media = rect(0.0, 0.0, 612.0, 792.0);
        let crop = rect(36.0, -10.0, 1000.0, 500.0);
        assert_eq!(intersect(crop, media), rect(36.0, 0.0, 576.0, 490.0));
    }

    #[test]
    fn intersect_without_overlap_keeps_first() {
        let a = rect(0.0, 0.0, 10.0, 10.0);
        assert_eq!(intersect(a, rect(100.0, 100.0, 10.0, 10.0)), a);
    }

    #[test]
    fn normalize_rotation_cases() {
        assert_eq!(normalize_rotation(0), 0);
        assert_eq!(normalize_rotation(90), 90);
        assert_eq!(normalize_rotation(-90), 270);
        assert_eq!(normalize_rotation(450), 90);
        assert_eq!(normalize_rotation(-540), 180);
        assert_eq!(normalize_rotation(45), 0);
    }
}
