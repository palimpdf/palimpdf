//! Decoding and measuring text with real fonts.
//!
//! - `fonts.pdf` (hand-built, `scripts/fixtures/fonts_pdf.py`): one font of each kind with
//!   numbers that are easy to check by hand — see the comments.
//! - `chrome-polish.pdf`, `libreoffice-polish.pdf`: real files with embedded subset fonts
//!   and Polish text. Positions were cross-checked against PDFium (Chrome's PDF engine).

use pdf_core::Document;
use pdf_core::extract::{self, TextRun};

fn runs(pdf: &[u8]) -> Vec<TextRun> {
    let doc = Document::open(pdf.to_vec()).unwrap();
    extract::page_text_runs(&doc, 0).unwrap()
}

/// (text, x, end x) of every run.
fn spans(pdf: &[u8]) -> Vec<(String, f64, f64)> {
    runs(pdf)
        .into_iter()
        .map(|r| (r.text, r.x, r.end_x))
        .collect()
}

fn span(text: &str, x: f64, end_x: f64) -> (String, f64, f64) {
    (text.into(), x, end_x)
}

#[test]
fn every_kind_of_font_is_decoded_and_measured() {
    assert_eq!(
        spans(include_bytes!("../../../fixtures/pdfs/fonts.pdf")),
        vec![
            // F1: /Differences 128.. → ą ł ź ż; own /Widths: Z a 500, ą ł ź ż 600, ␠ 250.
            // (500 + 500 + 4 × 600 + 250) × 20/1000 = 73
            span("Zaąłźż ", 72.0, 145.0),
            span("next", 145.0, 185.0), // 4 × 500 × 0.02
            // 5 Tw 1 Tc, size 10: a 5+1, ␠ 2.5+1+5, b 5+1
            span("a b", 72.0, 92.5),
            span("a b", 92.5, 102.75), // 50 Tz: everything × 0.5
            // F2: /ToUnicode wins over the encoding (A → Ł); no /Widths, but "ArialMT" is
            // Helvetica's twin: A 667, a 556, b 556, c 500
            span("ŁąĆć", 72.0, 94.79),
            // F3 Identity-H: two bytes per glyph; /W: H 600, i 700
            span("Hi", 72.0, 85.0),
            // fi 400, −500 → +5, 😀 400, ␠ 400 (no Tw: two-byte code), unmapped code 5 → /DW 1000
            span("fi😀 \u{FFFD}😀", 85.0, 116.0),
            span("abc", 72.0, 87.0), // F9 isn't in /Resources → fallback, 500 each
        ]
    );
}

#[test]
fn chrome_pdf_polish_text() {
    let runs = runs(include_bytes!("../../../fixtures/pdfs/chrome-polish.pdf"));
    // Chrome draws one glyph per show operator; joined they are the page text.
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    assert!(text.contains("Faktura nr 12/2026"), "{text}");
    assert!(
        text.contains("Zażółć gęślą jaźń. ZAŻÓŁĆ GĘŚLĄ JAŹŃ."),
        "{text}"
    );
    assert!(text.contains("„cudzysłów”"), "{text}");
    assert!(
        !text.contains('\u{FFFD}'),
        "everything has /ToUnicode: {text}"
    );

    // Same origins as PDFium reports for the first glyphs of the heading.
    let xs: Vec<f64> = runs.iter().take(3).map(|r| r.x).collect();
    assert_eq!(xs, vec![56.684, 70.42, 85.263]);
}

#[test]
fn libreoffice_pdf_polish_text() {
    let runs = runs(include_bytes!(
        "../../../fixtures/pdfs/libreoffice-polish.pdf"
    ));
    assert_eq!(runs[0].text, "Zażółć gęślą jaźń.");
    // Liberation Mono: 18 glyphs × 600 × 10/1000 — PDFium agrees.
    assert_eq!((runs[0].x, runs[0].end_x), (56.8, 164.8));
    assert_eq!(runs[2].text, "Cena 1 234,56 zł.");
}
