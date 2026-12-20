//! Runs `pdf-core` against the shared PDF corpus in `/fixtures/pdfs`.
//! Add every "weird" PDF you find (Word, LaTeX, Chrome, scans...) to that folder —
//! `extraction_snapshots` picks it up automatically.
//!
//! Review snapshot changes with `cargo insta review` (install: `cargo install cargo-insta`).

use std::path::{Path, PathBuf};

use pdf_core::{Document, PdfError, Rect, edit, extract, inspect};

const HELLO: &[u8] = include_bytes!("../../../fixtures/pdfs/hello.pdf");
const IMAGE: &[u8] = include_bytes!("../../../fixtures/pdfs/image.pdf");

fn fixture_paths() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pdfs");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "pdf"))
        .collect();
    paths.sort();
    paths
}

#[test]
fn inspects_hello_fixture() {
    let info = inspect(HELLO).expect("fixture should parse");
    assert_eq!(info.page_count, 1);
    assert_eq!(info.version, "1.7");
    assert_eq!(info.producer.as_deref(), Some("pdf-editor test fixture"));
    assert_eq!(info.size_bytes, HELLO.len());
}

#[test]
fn rejects_garbage_with_stable_code() {
    let err = inspect(b"definitely not a pdf").unwrap_err();
    assert!(matches!(err, PdfError::Parse(_)));
    assert_eq!(err.code(), "PARSE_FAILED");
}

#[test]
fn finds_text_and_image_with_their_bboxes() {
    let doc = Document::open(IMAGE.to_vec()).unwrap();
    let elements = extract::page_elements(&doc, 0).unwrap();
    assert_eq!(
        elements,
        vec![
            pdf_core::PageElement::Text {
                id: "p0-txt0".into(),
                page: 0,
                // Helvetica 18 at (72, 760): widths 5780/1000 em, ascent 718, descent −207
                bbox: Rect {
                    x: 72.0,
                    y: 756.274,
                    width: 104.04,
                    height: 16.65
                },
                text: "Image fixture".into(),
                font_size: 18.0,
                spans: vec![pdf_core::TextSpan {
                    text: "Image fixture".into(),
                    font_name: Some("Helvetica".into()),
                    color: "#000000".into(),
                }],
                angle: 0.0,
                lines: vec![pdf_core::TextLineBox {
                    baseline: [72.0, 760.0],
                    width: 104.04,
                    text: "Image fixture".into(),
                }],
                align: pdf_core::TextAlign::Left,
                leading: 21.6,
                left: 72.0,
                width: 104.04,
                indent: 0.0,
            },
            pdf_core::PageElement::Image {
                id: "p0-img0".into(),
                page: 0,
                bbox: Rect {
                    x: 50.0,
                    y: 400.0,
                    width: 200.0,
                    height: 150.0
                },
            }
        ]
    );
}

#[test]
fn page_out_of_range_has_stable_code() {
    let doc = Document::open(HELLO.to_vec()).unwrap();
    let err = extract::page_elements(&doc, 5).unwrap_err();
    assert_eq!(err.code(), "PAGE_OUT_OF_RANGE");
}

#[test]
fn applying_no_edits_returns_original_bytes() {
    let doc = Document::open(HELLO.to_vec()).unwrap();
    assert_eq!(edit::apply(&doc, &[]).unwrap(), HELLO);
}

/// Snapshot of info + (elements, text runs) of every page, for every fixture.
#[test]
fn extraction_snapshots() {
    for path in fixture_paths() {
        let doc = Document::open(std::fs::read(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let pages: Vec<_> = (0..doc.page_count())
            .map(|p| {
                (
                    extract::page_elements(&doc, p).unwrap(),
                    extract::page_text_runs(&doc, p).unwrap(),
                )
            })
            .collect();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        insta::assert_json_snapshot!(name, (doc.info(), pages));
    }
}
