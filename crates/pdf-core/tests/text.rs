//! Text positions from a real content stream.
//! `fixtures/pdfs/text.pdf` uses every text positioning operator; expected positions
//! below were worked out by hand from its content stream (see comments).
//! Its fonts are standard 14 fonts without `/Widths`, so widths come from the built-in
//! Adobe metrics (Helvetica, Times-Roman).

use pdf_core::Document;
use pdf_core::extract::{self, TextRun};

const TEXT: &[u8] = include_bytes!("../../../fixtures/pdfs/text.pdf");

fn runs() -> Vec<TextRun> {
    let doc = Document::open(TEXT.to_vec()).unwrap();
    extract::page_text_runs(&doc, 0).unwrap()
}

type Row = (String, String, f64, f64, f64, f64);

/// (text, font, x, y, end x, size) of every run.
fn summary() -> Vec<Row> {
    runs()
        .into_iter()
        .map(|r| {
            (
                r.text,
                r.font.unwrap_or_default(),
                r.x,
                r.y,
                r.end_x,
                r.size,
            )
        })
        .collect()
}

fn row(text: &str, font: &str, x: f64, y: f64, end_x: f64, size: f64) -> Row {
    (text.into(), font.into(), x, y, end_x, size)
}

#[test]
fn finds_every_text_run_with_its_position() {
    assert_eq!(
        summary(),
        vec![
            // 72 750 Td. Helvetica: T 611 + i 222 + t 278 + l 222 + e 556 = 1889 → ×24/1000
            row("Title", "F1", 72.0, 750.0, 117.336, 24.0),
            row("First line", "F2", 72.0, 710.0, 115.008, 12.0), // 0 -40 Td
            row("Second line", "F2", 72.0, 696.0, 128.328, 12.0), // T*  (TL 14)
            // '  = T* + Tj. Times: T 611 h 500 i 278 r 333 d 500 ␠ 250 l 278 i 278 n 500 e 444
            row("Third line", "F2", 72.0, 682.0, 119.664, 12.0),
            // TJ starts where "Third line" ended; 120 pulls "rned" back by 0.12 × 12 = 1.44
            row("Kerned", "F2", 119.664, 682.0, 153.54, 12.0),
            row("After TD", "F2", 72.0, 662.0, 116.316, 12.0), // 0 -20 TD (also TL 20)
            row("Leading 20", "F2", 72.0, 642.0, 126.324, 12.0), // T*  (TL 20)
            row("Moved by Tm", "F2", 300.0, 500.0, 368.664, 12.0), // 1 0 0 1 300 500 Tm
            // 2 1 (…) "  = Tw 2, Tc 1, T*. No space in "Spaced": 6 glyphs × Tc 1 = +6
            row("Spaced", "F2", 300.0, 480.0, 340.656, 12.0),
            // lenient: continues where "Spaced" ended. Widths 9389 × 0.012 + 23 × Tc 1 + 3 spaces × Tw 2
            row(
                "Outside BT, still drawn",
                "F2",
                340.656,
                480.0,
                482.324,
                12.0
            ),
            // q 2× cm, F1 10, 150 Tz, 3 Ts, 50 100 Td → size 20, x stretched by 1.5
            row("Scaled by cm", "F1", 100.0, 206.0, 328.06, 20.0),
            row("After Q", "F2", 72.0, 60.0, 117.984, 12.0), // Q restored F2 12, Tz 100, Ts 0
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
        (runs[0].text.as_str(), runs[0].x, runs[0].y, runs[0].size),
        ("Hello, PDF editor!", 72.0, 760.0, 24.0)
    );
}
