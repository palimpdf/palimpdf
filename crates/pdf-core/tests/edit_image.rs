//! Moving / scaling images, end to end:
//! open image.pdf → apply `TransformImage` → open the result → the image is where we asked.

use pdf_core::{Document, Edit, PageElement, Rect, edit, extract};

const IMAGE: &[u8] = include_bytes!("../../../fixtures/pdfs/image.pdf");

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn move_to(element_id: &str, bbox: Rect) -> Edit {
    Edit::TransformImage {
        element_id: element_id.into(),
        bbox,
    }
}

/// Bbox of the first image on page 0 of a PDF.
fn image_bbox(pdf: &[u8]) -> Rect {
    let doc = Document::open(pdf.to_vec()).expect("output must be a valid PDF");
    let elements = extract::page_elements(&doc, 0).unwrap();
    let images: Vec<Rect> = elements
        .iter()
        .filter_map(|e| match e {
            PageElement::Image { bbox, .. } => Some(*bbox),
            PageElement::Text { .. } => None,
        })
        .collect();
    match images.as_slice() {
        [bbox] => *bbox,
        other => panic!("expected exactly one image, got {other:?}"),
    }
}

/// PDF numbers are written with limited precision — compare with a tolerance.
fn assert_close(got: Rect, want: Rect) {
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    assert!(
        close(got.x, want.x)
            && close(got.y, want.y)
            && close(got.width, want.width)
            && close(got.height, want.height),
        "{got:?} != {want:?}"
    );
}

#[test]
fn moves_an_image() {
    let doc = Document::open(IMAGE.to_vec()).unwrap();
    let target = rect(100.0, 300.0, 200.0, 150.0);
    let out = edit::apply(&doc, &[move_to("p0-img0", target)]).unwrap();
    assert_close(image_bbox(&out), target);
}

#[test]
fn scales_an_image_uniformly() {
    let doc = Document::open(IMAGE.to_vec()).unwrap();
    let target = rect(50.0, 400.0, 400.0, 300.0); // ×2, same corner
    let out = edit::apply(&doc, &[move_to("p0-img0", target)]).unwrap();
    assert_close(image_bbox(&out), target);
}

#[test]
fn last_edit_of_the_same_image_wins() {
    let doc = Document::open(IMAGE.to_vec()).unwrap();
    let last = rect(10.0, 10.0, 100.0, 75.0);
    let out = edit::apply(
        &doc,
        &[
            move_to("p0-img0", rect(300.0, 300.0, 50.0, 50.0)),
            move_to("p0-img0", last),
        ],
    )
    .unwrap();
    assert_close(image_bbox(&out), last);
}

#[test]
fn keeps_the_rest_of_the_page() {
    let doc = Document::open(IMAGE.to_vec()).unwrap();
    let out = edit::apply(&doc, &[move_to("p0-img0", rect(100.0, 100.0, 20.0, 15.0))]).unwrap();

    let edited = Document::open(out).unwrap();
    assert_eq!(edited.page_count(), 1);
    let operators: Vec<String> = edited
        .page_operations(0)
        .unwrap()
        .into_iter()
        .map(|op| op.operator)
        .collect();
    assert!(
        operators.contains(&"Tj".to_string()),
        "text must still be drawn: {operators:?}"
    );
    // The original document is never modified.
    assert_eq!(doc.original_bytes(), IMAGE);
}

#[test]
fn unknown_element_is_an_invalid_edit() {
    let doc = Document::open(IMAGE.to_vec()).unwrap();
    for id in ["p0-img7", "banana"] {
        let err = edit::apply(&doc, &[move_to(id, rect(0.0, 0.0, 10.0, 10.0))]).unwrap_err();
        assert_eq!(err.code(), "INVALID_EDIT", "id {id}");
    }
}

#[test]
fn empty_target_is_an_invalid_edit() {
    let doc = Document::open(IMAGE.to_vec()).unwrap();
    let err = edit::apply(&doc, &[move_to("p0-img0", rect(0.0, 0.0, 0.0, 10.0))]).unwrap_err();
    assert_eq!(err.code(), "INVALID_EDIT");
}
