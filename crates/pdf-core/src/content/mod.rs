//! Stage 2 — **interpret**. Walks a page's content stream and emits [`Event`]s
//! with positions already resolved through the graphics state.
//!
//! - [`ops`]: raw lopdf operations → typed [`Op`]s
//! - [`state`]: [`Matrix`], graphics + text state stack (`q` / `Q` / `cm`), text object
//!
//! Text: every show operator (`Tj`, `TJ`, `'`, `"`) becomes an [`Event::Text`] with the
//! position where it *starts*.
//! TODO(task 04): advance the text matrix by the width of the shown glyphs (needs `fonts`),
//! so several show operators on one line get their real positions.
//! TODO(forms): recurse into Form XObjects with their own matrix and resources.

pub mod ops;
pub mod state;

pub use ops::{Op, TextItem};
pub use state::{GraphicsStateStack, Matrix, TextObject, TextState, rendering_matrix};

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
        /// Raw glyph codes, `TJ` parts joined. Decoding them needs the font (task 04).
        bytes: Vec<u8>,
        op_index: usize,
    },
}

/// Interpret typed operators into events.
pub fn interpret(ops: &[Op]) -> Vec<Event> {
    let mut gs = GraphicsStateStack::default();
    // Lenient: real viewers also draw text shown outside BT…ET, using the last position.
    let mut text = TextObject::default();
    let mut events = Vec::new();

    for (op_index, op) in ops.iter().enumerate() {
        // A text event at the current text position.
        let shown = |bytes: Vec<u8>, text: &TextObject, gs: &GraphicsStateStack| Event::Text {
            font: gs.text().font.clone(),
            matrix: rendering_matrix(gs.text(), text.tm, gs.ctm()),
            bytes,
            op_index,
        };

        match op {
            Op::Save => gs.save(),
            Op::Restore => gs.restore(),
            Op::Concat(m) => gs.concat(*m),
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

            Op::ShowText(bytes) => events.push(shown(bytes.clone(), &text, &gs)),
            Op::ShowTextArray(items) => {
                let bytes = items
                    .iter()
                    .filter_map(|item| match item {
                        TextItem::Text(b) => Some(b.as_slice()),
                        TextItem::Adjust(_) => None,
                    })
                    .collect::<Vec<_>>()
                    .concat();
                events.push(shown(bytes, &text, &gs));
            }
            Op::NextLineShowText(bytes) => {
                text.next_line(gs.text().leading);
                events.push(shown(bytes.clone(), &text, &gs));
            }
            Op::NextLineShowTextSpaced {
                word_spacing,
                char_spacing,
                text: bytes,
            } => {
                gs.text_mut().word_spacing = *word_spacing;
                gs.text_mut().char_spacing = *char_spacing;
                text.next_line(gs.text().leading);
                events.push(shown(bytes.clone(), &text, &gs));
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
        let events = interpret(&ops);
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
        interpret(ops)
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
}
