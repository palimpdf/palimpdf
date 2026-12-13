//! TASK 01 — page geometry against real fixture files.
//! `fixtures/pdfs/geometry.pdf`:
//!   - `/Pages` node: `/MediaBox [0 0 612 792]`, `/Rotate 90` (inherited by both pages)
//!   - page 0: only `/CropBox [36 36 576 756]`
//!   - page 1: `/MediaBox [400 500 100 100]` (swapped corners), `/CropBox [0 0 1000 1000]`
//!     (bigger than the MediaBox), `/Rotate -90`

use pdf_core::{Document, PageInfo, Rect, geometry};

const HELLO: &[u8] = include_bytes!("../../../fixtures/pdfs/hello.pdf");
const GEOMETRY: &[u8] = include_bytes!("../../../fixtures/pdfs/geometry.pdf");

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn simple_a4_page() {
    let doc = Document::open(HELLO.to_vec()).unwrap();
    let a4 = rect(0.0, 0.0, 595.0, 842.0);
    assert_eq!(
        geometry::page_info(&doc, 0).unwrap(),
        PageInfo {
            index: 0,
            media_box: a4,
            crop_box: a4,
            rotation: 0
        }
    );
}

#[test]
fn inherits_media_box_and_rotation_from_parent() {
    let doc = Document::open(GEOMETRY.to_vec()).unwrap();
    assert_eq!(
        geometry::page_info(&doc, 0).unwrap(),
        PageInfo {
            index: 0,
            media_box: rect(0.0, 0.0, 612.0, 792.0),
            crop_box: rect(36.0, 36.0, 540.0, 720.0),
            rotation: 90
        }
    );
}

#[test]
fn own_values_override_parent_and_crop_box_is_clipped() {
    let doc = Document::open(GEOMETRY.to_vec()).unwrap();
    let media = rect(100.0, 100.0, 300.0, 400.0);
    assert_eq!(
        geometry::page_info(&doc, 1).unwrap(),
        PageInfo {
            index: 1,
            media_box: media,
            crop_box: media,
            rotation: 270
        }
    );
}

#[test]
fn all_pages() {
    let doc = Document::open(GEOMETRY.to_vec()).unwrap();
    let rotations: Vec<u16> = geometry::all_page_infos(&doc)
        .iter()
        .map(|p| p.rotation)
        .collect();
    assert_eq!(rotations, vec![90, 270]);
}

#[test]
fn out_of_range_page_is_an_error() {
    let doc = Document::open(HELLO.to_vec()).unwrap();
    assert_eq!(
        geometry::page_info(&doc, 1).unwrap_err().code(),
        "PAGE_OUT_OF_RANGE"
    );
}
