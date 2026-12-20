//! Editing text lines, end to end: apply → open the result → extract again.

use pdf_core::{Document, Edit, EditSpan, PageElement, Rect, edit, extract};

const HELLO: &[u8] = include_bytes!("../../../fixtures/pdfs/hello.pdf");
const TEXT: &[u8] = include_bytes!("../../../fixtures/pdfs/text.pdf");
const IMAGE: &[u8] = include_bytes!("../../../fixtures/pdfs/image.pdf");
const CHROME: &[u8] = include_bytes!("../../../fixtures/pdfs/chrome-polish.pdf");
const PARAGRAPHS: &[u8] = include_bytes!("../../../fixtures/pdfs/chrome-paragraphs.pdf");
const LO_PARAGRAPHS: &[u8] = include_bytes!("../../../fixtures/pdfs/libreoffice-paragraphs.pdf");

/// New text for a line, all in the style of its first span.
fn edit_text(id: &str, text: &str) -> Edit {
    edit_spans(id, &[(text, 0)])
}

fn edit_spans(id: &str, spans: &[(&str, usize)]) -> Edit {
    Edit::EditText {
        element_id: id.into(),
        spans: spans
            .iter()
            .map(|(text, style)| EditSpan {
                text: (*text).into(),
                style: *style,
            })
            .collect(),
    }
}

/// (text, font name) of each span of the text lines of page 0.
fn spans(pdf: &[u8]) -> Vec<Vec<(String, Option<String>)>> {
    let doc = Document::open(pdf.to_vec()).unwrap();
    extract::page_elements(&doc, 0)
        .unwrap()
        .into_iter()
        .filter_map(|e| match e {
            PageElement::Text { spans, .. } => {
                Some(spans.into_iter().map(|s| (s.text, s.font_name)).collect())
            }
            PageElement::Image { .. } => None,
        })
        .collect()
}

fn apply(pdf: &[u8], edits: &[Edit]) -> Vec<u8> {
    let doc = Document::open(pdf.to_vec()).unwrap();
    edit::apply(&doc, edits).unwrap()
}

/// Text lines of page 0: (text, bbox).
fn lines(pdf: &[u8]) -> Vec<(String, Rect)> {
    let doc = Document::open(pdf.to_vec()).expect("output must be a valid PDF");
    extract::page_elements(&doc, 0)
        .unwrap()
        .into_iter()
        .filter_map(|e| match e {
            PageElement::Text { text, bbox, .. } => Some((text, bbox)),
            PageElement::Image { .. } => None,
        })
        .collect()
}

fn texts(pdf: &[u8]) -> Vec<String> {
    lines(pdf).into_iter().map(|(t, _)| t).collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn replaces_a_line_with_its_own_font() {
    let out = apply(HELLO, &[edit_text("p0-txt0", "Hello, editor!")]);
    let after = lines(&out);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].0, "Hello, editor!");
    let before = lines(HELLO);
    assert_eq!(
        after[0].1.x, before[0].1.x,
        "starts where the old line started"
    );
    assert_eq!(after[0].1.y, before[0].1.y, "same baseline and font");
    assert!(
        !contains(&out, b"PalimSans"),
        "every letter was already on the page"
    );
}

#[test]
fn falls_back_to_the_embedded_font_for_new_letters() {
    let out = apply(HELLO, &[edit_text("p0-txt0", "Zażółć gęślą jaźń")]);
    assert_eq!(texts(&out), vec!["Zażółć gęślą jaźń"]);
    assert!(contains(&out, b"/PalimSans"));
    assert!(contains(&out, b"/FontFile2"), "the font is embedded");
}

#[test]
fn other_paragraphs_stay_where_they_were() {
    let before = lines(TEXT);
    assert_eq!(before[1].0, "First line Second line Third lineKerned");
    let out = apply(TEXT, &[edit_text("p0-txt0", "New title")]);
    let after = lines(&out);

    let mut expected = before.clone();
    expected.remove(0);
    let mut others = after.clone();
    let edited = others
        .iter()
        .position(|(t, _)| t == "New title")
        .expect("new paragraph is there");
    let (_, new_bbox) = others.remove(edited);
    assert_eq!(
        others, expected,
        "everything else is unchanged, to the 1/1000 pt"
    );
    assert_eq!(new_bbox.x, before[0].1.x);
    assert!(
        (new_bbox.y - before[0].1.y).abs() < 1.0,
        "same baseline (the font differs)"
    );
}

#[test]
fn reuses_an_embedded_subset_font() {
    let out = apply(CHROME, &[edit_text("p0-txt0", "Faktura nr 21/2026")]);
    // New text is drawn after the page content, so it is now the last line.
    let mut expected = texts(CHROME);
    expected.remove(0);
    expected.push("Faktura nr 21/2026".into());
    assert_eq!(texts(&out), expected);
    assert!(
        !contains(&out, b"PalimSans"),
        "every letter of the new text is in the heading font's subset"
    );
}

#[test]
fn the_fallback_font_looks_like_the_original() {
    // Line 2 starts in DejaVuSerif-Bold ("Pogrubienie"), whose subset lacks most letters.
    let out = apply(CHROME, &[edit_text("p0-txt2", "Nowa cena: 999 zł")]);
    assert!(contains(&out, b"+PalimSerif-Bold"));
    assert!(!contains(&out, b"+PalimSans"));
    assert!(texts(&out).contains(&"Nowa cena: 999 zł".to_string()));
}

#[test]
fn every_piece_keeps_its_own_style() {
    // "Pogrubienie i kursywa, cena: 1 234,56 zł — „cudzysłów”." — bold, regular, italic, regular.
    let before = spans(CHROME)[2].clone();
    let fonts: Vec<Option<&str>> = before.iter().map(|(_, f)| f.as_deref()).collect();
    assert_eq!(
        fonts,
        vec![
            Some("DejaVuSerif-Bold"),
            Some("DejaVuSerif"),
            Some("DejaVuSerif-Italic"),
            Some("DejaVuSerif")
        ]
    );

    let out = apply(
        CHROME,
        &[edit_spans(
            "p0-txt2",
            &[
                ("Pogrubienie ", 0),
                ("i ", 1),
                ("kursywa", 2),
                (", cena: 1 234 zł.", 3),
            ],
        )],
    );
    let after = spans(&out);
    let edited = after.last().expect("the new line is drawn last");
    // All letters exist in the original subsets, so every piece keeps its original font.
    assert_eq!(
        edited,
        &vec![
            (
                "Pogrubienie ".to_string(),
                Some("DejaVuSerif-Bold".to_string())
            ),
            ("i ".to_string(), Some("DejaVuSerif".to_string())),
            (
                "kursywa".to_string(),
                Some("DejaVuSerif-Italic".to_string())
            ),
            (
                ", cena: 1 234 zł.".to_string(),
                Some("DejaVuSerif".to_string())
            ),
        ]
    );
}

#[test]
fn only_missing_letters_fall_back() {
    // "9" isn't in the regular serif subset → only "999" needs Palim Serif.
    let out = apply(
        CHROME,
        &[edit_spans(
            "p0-txt2",
            &[("Pogrubienie ", 0), ("i 999 zł", 1)],
        )],
    );
    let after = spans(&out);
    let pieces: Vec<(String, String)> = after
        .last()
        .unwrap()
        .iter()
        .map(|(t, f)| (t.clone(), f.clone().unwrap_or_default()))
        .collect();
    let want = [
        ("Pogrubienie ", "DejaVuSerif-Bold"),
        ("i ", "DejaVuSerif"),
        ("999 ", "PalimSerif"),
        ("zł", "DejaVuSerif"),
    ];
    assert_eq!(
        pieces,
        want.map(|(t, f)| (t.to_string(), f.to_string())).to_vec()
    );
}

#[test]
fn unknown_style_is_an_invalid_edit() {
    let doc = Document::open(HELLO.to_vec()).unwrap();
    let err = edit::apply(&doc, &[edit_spans("p0-txt0", &[("x", 7)])]).unwrap_err();
    assert_eq!(err.code(), "INVALID_EDIT");
}

#[test]
fn empty_text_deletes_the_line() {
    let out = apply(TEXT, &[edit_text("p0-txt0", "")]);
    let after = texts(&out);
    assert!(!after.contains(&"Title".to_string()));
    assert_eq!(after.len(), texts(TEXT).len() - 1);
}

#[test]
fn last_edit_of_a_line_wins() {
    let out = apply(
        HELLO,
        &[
            edit_text("p0-txt0", "first"),
            edit_text("p0-txt0", "second"),
        ],
    );
    assert_eq!(texts(&out), vec!["second"]);
}

#[test]
fn text_and_image_edits_on_one_page() {
    let moved = Rect {
        x: 100.0,
        y: 300.0,
        width: 200.0,
        height: 150.0,
    };
    let out = apply(
        IMAGE,
        &[
            Edit::TransformImage {
                element_id: "p0-img0".into(),
                bbox: moved,
            },
            edit_text("p0-txt0", "Moved image"),
        ],
    );
    let doc = Document::open(out).unwrap();
    let elements = extract::page_elements(&doc, 0).unwrap();
    assert!(matches!(&elements[0], PageElement::Text { text, .. } if text == "Moved image"));
    match &elements[1] {
        PageElement::Image { bbox, .. } => {
            assert!((bbox.x - 100.0).abs() < 0.01 && (bbox.y - 300.0).abs() < 0.01)
        }
        other => panic!("expected the image, got {other:?}"),
    }
}

#[test]
fn errors_have_stable_codes() {
    let doc = Document::open(HELLO.to_vec()).unwrap();
    let code = |edits: &[Edit]| match edit::apply(&doc, edits) {
        Ok(_) => "OK",
        Err(e) => e.code(),
    };
    assert_eq!(code(&[edit_text("p0-txt9", "x")]), "INVALID_EDIT");
    assert_eq!(code(&[edit_text("p7-txt0", "x")]), "PAGE_OUT_OF_RANGE");
    assert_eq!(
        code(&[edit_text("p0-txt0", "Привіт")]),
        "OK",
        "Cyrillic is in the font"
    );
    assert_eq!(code(&[edit_text("p0-txt0", "你好")]), "UNSUPPORTED_TEXT");
}

/// The paragraphs of page 0 as the core sees them.
fn paragraphs(pdf: &[u8]) -> Vec<PageElement> {
    let doc = Document::open(pdf.to_vec()).unwrap();
    extract::page_elements(&doc, 0)
        .unwrap()
        .into_iter()
        .filter(|e| matches!(e, PageElement::Text { .. }))
        .collect()
}

/// (line texts, line baselines, line widths, align) of a paragraph.
fn shape(p: &PageElement) -> (Vec<String>, Vec<[f64; 2]>, Vec<f64>, pdf_core::TextAlign) {
    let PageElement::Text { lines, align, .. } = p else {
        panic!("not text")
    };
    (
        lines.iter().map(|l| l.text.clone()).collect(),
        lines.iter().map(|l| l.baseline).collect(),
        lines.iter().map(|l| l.width).collect(),
        *align,
    )
}

/// The same text again: every paragraph comes out laid out as it was. (Positions within
/// 1%: we measure with the fonts' advance widths, producers may kern or round.)
#[test]
fn unchanged_text_is_laid_out_the_same_way() {
    for pdf in [PARAGRAPHS, LO_PARAGRAPHS] {
        let before = paragraphs(pdf);
        for (no, p) in before.iter().enumerate() {
            let PageElement::Text { id, spans, .. } = p else {
                continue;
            };
            let same: Vec<(&str, usize)> = spans
                .iter()
                .enumerate()
                .map(|(i, s)| (s.text.as_str(), i))
                .collect();
            let out = apply(pdf, &[edit_spans(id, &same)]);
            let after = paragraphs(&out);
            let redone = after.last().expect("the edited paragraph is drawn last");
            let (texts, baselines, widths, align) = shape(redone);
            let (texts0, baselines0, widths0, align0) = shape(&before[no]);
            assert_eq!(texts, texts0, "{id}: same line breaks");
            assert_eq!(align, align0, "{id}: same alignment");
            for ((b, b0), w0) in baselines.iter().zip(&baselines0).zip(&widths0) {
                assert!(
                    (b[0] - b0[0]).abs() < 0.01 * w0 && (b[1] - b0[1]).abs() < 0.01,
                    "{id}: {b:?} vs {b0:?}"
                );
            }
            for (w, w0) in widths.iter().zip(&widths0) {
                assert!((w - w0).abs() < 0.01 * w0, "{id}: width {w} vs {w0}");
            }
        }
    }
}

#[test]
fn longer_text_wraps_and_stays_justified() {
    let before = paragraphs(PARAGRAPHS);
    let PageElement::Text {
        spans,
        left,
        width,
        indent,
        leading,
        ..
    } = &before[1]
    else {
        panic!()
    };
    let longer = format!(
        "{} Dodatkowe zdanie, które nie zmieściłoby się w ostatniej linii akapitu.",
        spans[0].text
    );
    let out = apply(PARAGRAPHS, &[edit_spans("p0-txt1", &[(&longer, 0)])]);
    let after = paragraphs(&out);
    let p = after.last().unwrap();
    let (texts, baselines, widths, align) = shape(p);
    assert_eq!(align, pdf_core::TextAlign::Justify);
    assert_eq!(texts.join(" "), longer.replace("  ", " "));
    assert!(texts.len() > 5, "{texts:?}");
    for (i, (b, w)) in baselines.iter().zip(&widths).enumerate() {
        let x = if i == 0 { left + indent } else { *left };
        assert!((b[0] - x).abs() < 0.6, "line {i} starts at {}", b[0]);
        if i > 0 {
            let gap = baselines[i - 1][1] - b[1];
            assert!(
                (gap - leading).abs() < 1.0,
                "line {i}: gap {gap} vs leading {leading}"
            );
        }
        if i + 1 < texts.len() {
            let full = if i == 0 { width - indent } else { *width };
            assert!(
                (w - full).abs() < 0.6,
                "line {i} is justified: {w} vs {full}"
            );
        }
    }
}

#[test]
fn centred_text_stays_centred() {
    let before = paragraphs(LO_PARAGRAPHS);
    let PageElement::Text {
        left, width, align, ..
    } = &before[3]
    else {
        panic!()
    };
    assert_eq!(*align, pdf_core::TextAlign::Center);
    let out = apply(
        LO_PARAGRAPHS,
        &[edit_spans(
            "p0-txt3",
            &[(
                "Krótszy tekst na środku, w dwóch liniach? Nie, w jednej.",
                0,
            )],
        )],
    );
    let (_, baselines, widths, _) = shape(paragraphs(&out).last().unwrap());
    let centre = left + width / 2.0;
    for (b, w) in baselines.iter().zip(&widths) {
        assert!((b[0] + w / 2.0 - centre).abs() < 0.6);
    }
}
