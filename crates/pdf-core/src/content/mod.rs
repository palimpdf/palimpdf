//! Stage 2 — **interpret**. Walks a page's content stream and emits [`Event`]s
//! with positions already resolved through the graphics state.
//!
//! - [`ops`]: raw lopdf operations → typed [`Op`]s
//! - [`state`]: [`Matrix`] + graphics state stack (`q` / `Q` / `cm`)
//!
//! TODO(text): text state (`BT`/`ET`, `Tf`, `Tm`, `Td`, `Tj`, `TJ`) → `Event::Glyphs`.
//! TODO(forms): recurse into Form XObjects with their own matrix and resources.

pub mod ops;
pub mod state;

pub use ops::Op;
pub use state::{GraphicsStateStack, Matrix};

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
}

/// Interpret typed operators into events.
pub fn interpret(ops: &[Op]) -> Vec<Event> {
    let mut gs = GraphicsStateStack::default();
    let mut events = Vec::new();

    for (op_index, op) in ops.iter().enumerate() {
        match op {
            Op::Save => gs.save(),
            Op::Restore => gs.restore(),
            Op::Concat(m) => gs.concat(*m),
            Op::DrawXObject(name) => events.push(Event::XObject {
                name: name.clone(),
                ctm: gs.ctm(),
                op_index,
            }),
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
}
