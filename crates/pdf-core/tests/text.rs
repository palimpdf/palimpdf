//! TASK 03 — text positions from a real content stream.
//! `fixtures/pdfs/text.pdf` uses every text positioning operator; expected positions
//! below were worked out by hand from its content stream (see comments).

use pdf_core::Document;
use pdf_core::extract::{self, TextRun};

const TEXT: &[u8] = include_bytes!("../../../fixtures/pdfs/text.pdf");

fn runs() -> Vec<TextRun> {
    let doc = Document::open(TEXT.to_vec()).unwrap();
    extract::page_text_runs(&doc, 0).unwrap()
}

/// (raw text, font, x, y, size) of every run.
fn summary() -> Vec<(String, String, f64, f64, f64)> {
    runs()
        .into_iter()
        .map(|r| (r.raw, r.font.unwrap_or_default(), r.x, r.y, r.size))
        .collect()
}

fn row(raw: &str, font: &str, x: f64, y: f64, size: f64) -> (String, String, f64, f64, f64) {
    (raw.into(), font.into(), x, y, size)
}

#[test]
fn finds_every_text_run_with_its_position() {
    assert_eq!(
        summary(),
        vec![
            row("Title", "F1", 72.0, 750.0, 24.0),        // 72 750 Td
            row("First line", "F2", 72.0, 710.0, 12.0),   // 0 -40 Td
            row("Second line", "F2", 72.0, 696.0, 12.0),  // T*  (TL 14)
            row("Third line", "F2", 72.0, 682.0, 12.0),   // '   = T* + Tj
            row("Kerned", "F2", 72.0, 682.0, 12.0), // TJ — same start: no advance before task 04
            row("After TD", "F2", 72.0, 662.0, 12.0), // 0 -20 TD  (also sets TL 20)
            row("Leading 20", "F2", 72.0, 642.0, 12.0), // T*  (TL 20)
            row("Moved by Tm", "F2", 300.0, 500.0, 12.0), // 1 0 0 1 300 500 Tm
            row("Spaced", "F2", 300.0, 480.0, 12.0), // 2 1 (…) "  = Tw/Tc + T*
            row("Outside BT, still drawn", "F2", 300.0, 480.0, 12.0), // lenient: last position
            row("Scaled by cm", "F1", 100.0, 206.0, 20.0), // q 2× cm, 150 Tz, 3 Ts, 50 100 Td
            row("After Q", "F2", 72.0, 60.0, 12.0), // Q restored F2 12, Tz 100, Ts 0
        ]
    );
}

#[test]
fn remembers_which_operator_drew_each_run() {
    let runs = runs();
    let doc = Document::open(TEXT.to_vec()).unwrap();
    let ops = doc.page_operations(0).unwrap();
    for run in runs {
        let operator = &ops[run.op_index].operator;
        assert!(
            ["Tj", "TJ", "'", "\""].contains(&operator.as_str()),
            "{operator}"
        );
    }
}

#[test]
fn other_fixtures_have_their_text_too() {
    let doc = Document::open(include_bytes!("../../../fixtures/pdfs/hello.pdf").to_vec()).unwrap();
    let runs = extract::page_text_runs(&doc, 0).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        (runs[0].raw.as_str(), runs[0].x, runs[0].y, runs[0].size),
        ("Hello, PDF editor!", 72.0, 760.0, 24.0)
    );
}
