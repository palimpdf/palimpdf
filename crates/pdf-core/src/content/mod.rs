//! Stage 2 — **interpret**. Walks a page's content stream and emits [`Event`]s
//! with positions already resolved through the graphics state.
//!
//! - [`ops`]: raw lopdf operations → typed [`Op`]s
//! - [`state`]: [`Matrix`], graphics + text state stack (`q` / `Q` / `cm`), text object
//!
//! Text: every show operator (`Tj`, `TJ`, `'`, `"`) becomes an [`Event::Text`] with the
//! decoded text and where it starts and ends. After each glyph the text matrix moves by
//! the glyph's width (needs the page's [`FontMap`]), so the next show operator on the
//! same line starts where this one ended.
//! TODO(forms): recurse into Form XObjects with their own matrix and resources.
//! TODO: vertical writing (Identity-V moves down, not right).

pub mod ops;
pub mod state;

pub use ops::{Op, TextItem};
pub use state::{
    FillColor, GraphicsStateStack, Matrix, TextObject, TextState, adjust_advance, glyph_advance,
    rendering_matrix,
};

use crate::fonts::{Font, FontMap};

/// Something drawn on the page, in page coordinates.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `/Name Do` — an XObject (image or form) drawn with this current transformation matrix.
    /// An image occupies the unit square transformed by `ctm`.
    /// `op_index` is the position of the `Do` operator in the page's operation list
    /// (needed by `edit` to change exactly this drawing).
    XObject {
        name: String,
        ctm: Matrix,
        op_index: usize,
    },
    /// A text show operator (`Tj`, `TJ`, `'`, `"`).
    Text {
        /// Font resource name (`/F1` → `"F1"`), if a `Tf` came before.
        font: Option<String>,
        /// Text rendering matrix at the start of the text: its origin `(e, f)` is
        /// where the baseline starts on the page.
        matrix: Matrix,
        /// Text rendering matrix after the last glyph (where the next text would start).
        end: Matrix,
        /// Decoded text (U+FFFD for glyphs the font can't explain).
        text: String,
        /// Raw glyph codes, `TJ` parts joined.
        bytes: Vec<u8>,
        /// Every glyph with where its baseline starts and ends on the page.
        glyphs: Vec<ShownGlyph>,
        /// Text state when shown — needed to turn a glyph's advance into a `TJ` number.
        font_size: f64,
        horizontal_scaling: f64,
        fill: FillColor,
        /// The font's extent above / below the baseline, in 1/1000 em (descent < 0).
        /// Multiply by the rendering matrix's y axis `(c, d)` for page space.
        ascent: f64,
        descent: f64,
        op_index: usize,
    },
}

/// One glyph as drawn: its text and its piece of the baseline, in page space.
/// The gap between one glyph's `end` and the next one's `origin` is where `TJ` numbers
/// (or separate show operators) moved the pen — usually a word space.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownGlyph {
    pub text: String,
    /// The glyph's code bytes in the content stream.
    pub code: Vec<u8>,
    pub origin: (f64, f64),
    pub end: (f64, f64),
    /// How far the pen moved, in text space (`tx` in ISO 32000-1 §9.4.4).
    pub advance: f64,
}

/// Interpret typed operators into events. `fonts` are the page's fonts by resource
/// name; an unknown font is measured with [`Font::fallback`].
pub fn interpret(ops: &[Op], fonts: &FontMap) -> Vec<Event> {
    let fallback = Font::fallback();
    let mut gs = GraphicsStateStack::default();
    // Lenient: real viewers also draw text shown outside BT…ET, using the last position.
    let mut text = TextObject::default();
    let mut events = Vec::new();

    for (op_index, op) in ops.iter().enumerate() {
        let mut show = |parts: &[TextItem], text: &mut TextObject, gs: &GraphicsStateStack| {
            let state = gs.text();
            let font = state
                .font
                .as_ref()
                .and_then(|f| fonts.get(f))
                .unwrap_or(&fallback);
            let matrix = rendering_matrix(state, text.tm, gs.ctm());
            let (mut decoded, mut bytes, mut glyphs) = (String::new(), Vec::new(), Vec::new());
            let pen = |text: &TextObject| {
                let m = rendering_matrix(state, text.tm, gs.ctm());
                (m.e, m.f)
            };
            for part in parts {
                match part {
                    TextItem::Text(b) => {
                        let mut rest = b.as_slice();
                        for glyph in font.glyphs(b) {
                            let (code, tail) = rest.split_at(glyph.len.min(rest.len()));
                            rest = tail;
                            let origin = pen(text);
                            let advance = glyph_advance(glyph.width, state, glyph.is_word_space());
                            text.advance(advance);
                            decoded.push_str(&glyph.text);
                            glyphs.push(ShownGlyph {
                                text: glyph.text,
                                code: code.to_vec(),
                                origin,
                                end: pen(text),
                                advance,
                            });
                        }
                        bytes.extend_from_slice(b);
                    }
                    TextItem::Adjust(adjust) => text.advance(adjust_advance(*adjust, state)),
                }
            }
            events.push(Event::Text {
                font: state.font.clone(),
                matrix,
                end: rendering_matrix(state, text.tm, gs.ctm()),
                text: decoded,
                bytes,
                glyphs,
                font_size: state.font_size,
                horizontal_scaling: state.horizontal_scaling,
                fill: gs.fill(),
                ascent: font.ascent,
                descent: font.descent,
                op_index,
            });
        };

        match op {
            Op::Save => gs.save(),
            Op::Restore => gs.restore(),
            Op::Concat(m) => gs.concat(*m),
            Op::SetFillColor(fill) => gs.set_fill(*fill),
            Op::DrawXObject(name) => events.push(Event::XObject {
                name: name.clone(),
                ctm: gs.ctm(),
                op_index,
            }),

            Op::BeginText => text = TextObject::default(),
            Op::EndText => {}

            Op::SetFont { name, size } => {
                gs.text_mut().font = Some(name.clone());
                gs.text_mut().font_size = *size;
            }
            Op::SetCharSpacing(v) => gs.text_mut().char_spacing = *v,
            Op::SetWordSpacing(v) => gs.text_mut().word_spacing = *v,
            Op::SetHorizontalScaling(percent) => gs.text_mut().horizontal_scaling = percent / 100.0,
            Op::SetLeading(v) => gs.text_mut().leading = *v,
            Op::SetTextRise(v) => gs.text_mut().rise = *v,

            Op::MoveText { tx, ty } => text.move_line(*tx, *ty),
            Op::MoveTextSetLeading { tx, ty } => {
                gs.text_mut().leading = -ty;
                text.move_line(*tx, *ty);
            }
            Op::SetTextMatrix(m) => text.set_matrix(*m),
            Op::NextLine => text.next_line(gs.text().leading),

            Op::ShowText(bytes) => show(&[TextItem::Text(bytes.clone())], &mut text, &gs),
            Op::ShowTextArray(items) => show(items, &mut text, &gs),
            Op::NextLineShowText(bytes) => {
                text.next_line(gs.text().leading);
                show(&[TextItem::Text(bytes.clone())], &mut text, &gs);
            }
            Op::NextLineShowTextSpaced {
                word_spacing,
                char_spacing,
                text: bytes,
            } => {
                gs.text_mut().word_spacing = *word_spacing;
                gs.text_mut().char_spacing = *char_spacing;
                text.next_line(gs.text().leading);
                show(&[TextItem::Text(bytes.clone())], &mut text, &gs);
            }

            Op::Other(_) => {}
        }
    }

    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xobject_gets_ctm_and_restore_drops_it() {
        let ops = vec![
            Op::Save,
            Op::Concat(Matrix::new(200.0, 0.0, 0.0, 150.0, 50.0, 400.0)),
            Op::DrawXObject("Im1".into()),
            Op::Restore,
            Op::DrawXObject("Im2".into()),
        ];
        let events = interpret(&ops, &FontMap::new());
        assert_eq!(
            events,
            vec![
                Event::XObject {
                    name: "Im1".into(),
                    ctm: Matrix::new(200.0, 0.0, 0.0, 150.0, 50.0, 400.0),
                    op_index: 2,
                },
                Event::XObject {
                    name: "Im2".into(),
                    ctm: Matrix::IDENTITY,
                    op_index: 4,
                },
            ]
        );
    }

    fn text_events(ops: &[Op]) -> Vec<(Option<String>, f64, f64, Vec<u8>)> {
        interpret(ops, &FontMap::new())
            .into_iter()
            .filter_map(|e| match e {
                Event::Text {
                    font,
                    matrix,
                    bytes,
                    ..
                } => Some((font, matrix.e, matrix.f, bytes)),
                Event::XObject { .. } => None,
            })
            .collect()
    }

    #[test]
    fn text_is_placed_by_td_and_tl() {
        let ops = vec![
            Op::BeginText,
            Op::SetFont {
                name: "F1".into(),
                size: 12.0,
            },
            Op::SetLeading(14.0),
            Op::MoveText {
                tx: 72.0,
                ty: 700.0,
            },
            Op::ShowText(b"one".to_vec()),
            Op::NextLineShowText(b"two".to_vec()),
            Op::EndText,
        ];
        assert_eq!(
            text_events(&ops),
            vec![
                (Some("F1".into()), 72.0, 700.0, b"one".to_vec()),
                (Some("F1".into()), 72.0, 686.0, b"two".to_vec()),
            ]
        );
    }

    #[test]
    fn bt_resets_the_text_position() {
        let ops = vec![
            Op::BeginText,
            Op::MoveText {
                tx: 100.0,
                ty: 100.0,
            },
            Op::EndText,
            Op::BeginText,
            Op::ShowText(b"x".to_vec()),
            Op::EndText,
        ];
        assert_eq!(text_events(&ops), vec![(None, 0.0, 0.0, b"x".to_vec())]);
    }

    #[test]
    fn tj_parts_are_joined() {
        let ops = vec![Op::ShowTextArray(vec![
            TextItem::Text(b"Ke".to_vec()),
            TextItem::Adjust(120.0),
            TextItem::Text(b"rned".to_vec()),
        ])];
        assert_eq!(text_events(&ops)[0].3, b"Kerned".to_vec());
    }

    fn font_f1(size: f64) -> Op {
        Op::SetFont {
            name: "F1".into(),
            size,
        }
    }

    /// (start x, end x, text) of each text event. Unknown fonts are 500 units wide.
    fn spans(ops: &[Op]) -> Vec<(f64, f64, String)> {
        interpret(ops, &FontMap::new())
            .into_iter()
            .filter_map(|e| match e {
                Event::Text {
                    matrix, end, text, ..
                } => Some((matrix.e, end.e, text)),
                Event::XObject { .. } => None,
            })
            .collect()
    }

    #[test]
    fn glyphs_advance_the_text_position() {
        let ops = vec![
            font_f1(10.0),
            Op::ShowText(b"ab".to_vec()),
            Op::ShowText(b"c".to_vec()),
        ];
        assert_eq!(
            spans(&ops),
            vec![(0.0, 10.0, "ab".into()), (10.0, 15.0, "c".into())]
        );
    }

    #[test]
    fn tj_numbers_kern_and_word_spacing_hits_spaces() {
        let ops = vec![
            font_f1(10.0),
            Op::SetWordSpacing(4.0),
            Op::ShowTextArray(vec![
                TextItem::Text(b"a".to_vec()),
                TextItem::Adjust(-1000.0), // one em to the right
                TextItem::Text(b" b".to_vec()),
            ]),
        ];
        // a: 5, adjust: +10, space: 5 + 4, b: 5
        assert_eq!(spans(&ops), vec![(0.0, 29.0, "a b".into())]);
    }

    #[test]
    fn next_line_returns_to_the_line_start() {
        let ops = vec![
            font_f1(10.0),
            Op::SetLeading(12.0),
            Op::MoveText { tx: 72.0, ty: 0.0 },
            Op::ShowText(b"abcd".to_vec()),
            Op::NextLineShowText(b"x".to_vec()),
        ];
        assert_eq!(
            spans(&ops),
            vec![(72.0, 92.0, "abcd".into()), (72.0, 77.0, "x".into())]
        );
    }

    #[test]
    fn text_remembers_its_fill_color_and_q_restores_it() {
        let ops = super::ops::from_operations(&[
            lopdf::content::Operation::new("q", vec![]),
            lopdf::content::Operation::new("rg", vec![1.into(), 0.into(), 0.5.into()]),
            lopdf::content::Operation::new("Tj", vec![lopdf::Object::string_literal("red")]),
            lopdf::content::Operation::new("Q", vec![]),
            lopdf::content::Operation::new("Tj", vec![lopdf::Object::string_literal("black")]),
            lopdf::content::Operation::new("cs", vec!["Pattern".into()]),
            lopdf::content::Operation::new("Tj", vec![lopdf::Object::string_literal("?")]),
        ]);
        let fills: Vec<FillColor> = interpret(&ops, &FontMap::new())
            .into_iter()
            .filter_map(|e| match e {
                Event::Text { fill, .. } => Some(fill),
                Event::XObject { .. } => None,
            })
            .collect();
        assert_eq!(
            fills,
            vec![
                FillColor::Rgb([1.0, 0.0, 0.5]),
                FillColor::Gray(0.0),
                FillColor::Other
            ]
        );
    }
}
