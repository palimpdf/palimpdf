//! Typed content-stream operators. Add variants as the interpreter learns them;
//! everything unknown stays as [`Op::Other`] so nothing is lost.

use lopdf::Object;
use lopdf::content::Operation;

use super::state::{FillColor, Matrix};

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    // ── graphics state ──────────────────────────────────────────────
    /// `q`
    Save,
    /// `Q`
    Restore,
    /// `a b c d e f cm`
    Concat(Matrix),
    /// `/Name Do`
    DrawXObject(String),
    /// `g`, `rg`, `k` — fill color (used by text); `cs`/`sc`/`scn` → [`FillColor::Other`]
    SetFillColor(FillColor),

    // ── text object ─────────────────────────────────────────────────
    /// `BT` — begin a text object
    BeginText,
    /// `ET` — end a text object
    EndText,

    // ── text state (part of the graphics state, saved by q/Q) ───────
    /// `/F1 12 Tf` — font resource name and size
    SetFont { name: String, size: f64 },
    /// `Tc` — extra space after every glyph
    SetCharSpacing(f64),
    /// `Tw` — extra space after every space character
    SetWordSpacing(f64),
    /// `Tz` — horizontal scaling in percent (100 = normal)
    SetHorizontalScaling(f64),
    /// `TL` — distance between lines, used by `T*`, `'` and `"`
    SetLeading(f64),
    /// `Ts` — move the baseline up/down
    SetTextRise(f64),

    // ── text positioning ────────────────────────────────────────────
    /// `tx ty Td` — move to the start of the next line, offset by (tx, ty)
    MoveText { tx: f64, ty: f64 },
    /// `tx ty TD` — like `Td`, and also sets the leading to `-ty`
    MoveTextSetLeading { tx: f64, ty: f64 },
    /// `a b c d e f Tm` — set the text matrix directly
    SetTextMatrix(Matrix),
    /// `T*` — move to the start of the next line (uses the leading)
    NextLine,

    // ── text showing ────────────────────────────────────────────────
    /// `(text) Tj`
    ShowText(Vec<u8>),
    /// `[(Ke) 120 (rned)] TJ` — strings and position adjustments
    ShowTextArray(Vec<TextItem>),
    /// `(text) '` — `T*` then `Tj`
    NextLineShowText(Vec<u8>),
    /// `aw ac (text) "` — set word and char spacing, then `'`
    NextLineShowTextSpaced {
        word_spacing: f64,
        char_spacing: f64,
        text: Vec<u8>,
    },

    /// Not interpreted (yet). Holds the operator name.
    Other(String),
}

/// One element of a `TJ` array.
#[derive(Debug, Clone, PartialEq)]
pub enum TextItem {
    /// Glyph codes to draw (raw bytes — decoding them needs the font, see `fonts`).
    Text(Vec<u8>),
    /// Move left by this many thousandths of the font size (negative = move right).
    Adjust(f64),
}

impl Op {
    /// Convert a raw operation. Malformed operands degrade to [`Op::Other`]
    /// instead of failing — real-world PDFs are messy.
    pub fn from_operation(op: &Operation) -> Op {
        match op.operator.as_str() {
            "q" => Op::Save,
            "Q" => Op::Restore,
            "cm" => numbers::<6>(&op.operands)
                .map(|[a, b, c, d, e, f]| Op::Concat(Matrix::new(a, b, c, d, e, f)))
                .unwrap_or_else(|| Op::Other(op.operator.clone())),
            "Do" => match op.operands.first() {
                Some(Object::Name(name)) => {
                    Op::DrawXObject(String::from_utf8_lossy(name).into_owned())
                }
                _ => Op::Other(op.operator.clone()),
            },

            "BT" => Op::BeginText,
            "ET" => Op::EndText,
            "Tf" => match op.operands.as_slice() {
                [Object::Name(name), size] => match size.as_float_f64() {
                    Ok(size) => Op::SetFont {
                        name: String::from_utf8_lossy(name).into_owned(),
                        size,
                    },
                    Err(_) => Op::Other(op.operator.clone()),
                },
                _ => Op::Other(op.operator.clone()),
            },
            "g" => numbers::<1>(&op.operands)
                .map(|[g]| Op::SetFillColor(FillColor::Gray(g)))
                .unwrap_or_else(|| Op::Other(op.operator.clone())),
            "rg" => numbers::<3>(&op.operands)
                .map(|rgb| Op::SetFillColor(FillColor::Rgb(rgb)))
                .unwrap_or_else(|| Op::Other(op.operator.clone())),
            "k" => numbers::<4>(&op.operands)
                .map(|cmyk| Op::SetFillColor(FillColor::Cmyk(cmyk)))
                .unwrap_or_else(|| Op::Other(op.operator.clone())),
            "cs" | "sc" | "scn" => Op::SetFillColor(FillColor::Other),
            "Tc" => one_number(op, Op::SetCharSpacing),
            "Tw" => one_number(op, Op::SetWordSpacing),
            "Tz" => one_number(op, Op::SetHorizontalScaling),
            "Ts" => one_number(op, Op::SetTextRise),

            "Td" => numbers::<2>(&op.operands)
                .map(|[tx, ty]| Op::MoveText { tx, ty })
                .unwrap_or_else(|| Op::Other(op.operator.clone())),
            "TL" => one_number(op, Op::SetLeading),
            "Tm" => numbers::<6>(&op.operands)
                .map(|[a, b, c, d, e, f]| Op::SetTextMatrix(Matrix::new(a, b, c, d, e, f)))
                .unwrap_or_else(|| Op::Other(op.operator.clone())),
            "Tj" => match op.operands.first().and_then(string) {
                Some(text) => Op::ShowText(text),
                None => Op::Other(op.operator.clone()),
            },
            "TD" => numbers::<2>(&op.operands)
                .map(|[tx, ty]| Op::MoveTextSetLeading { tx, ty })
                .unwrap_or_else(|| Op::Other(op.operator.clone())),
            "T*" => Op::NextLine,

            "TJ" => match op.operands.first() {
                Some(Object::Array(items)) => Op::ShowTextArray(
                    items
                        .iter()
                        .filter_map(|item| match item {
                            Object::String(bytes, _) => Some(TextItem::Text(bytes.clone())),
                            number => number.as_float_f64().ok().map(TextItem::Adjust),
                        })
                        .collect(),
                ),
                _ => Op::Other(op.operator.clone()),
            },
            "'" => match op.operands.first().and_then(string) {
                Some(text) => Op::NextLineShowText(text),
                None => Op::Other(op.operator.clone()),
            },
            "\"" => match op.operands.as_slice() {
                [aw, ac, text] => match (aw.as_float_f64(), ac.as_float_f64(), string(text)) {
                    (Ok(word_spacing), Ok(char_spacing), Some(text)) => {
                        Op::NextLineShowTextSpaced {
                            word_spacing,
                            char_spacing,
                            text,
                        }
                    }
                    _ => Op::Other(op.operator.clone()),
                },
                _ => Op::Other(op.operator.clone()),
            },

            other => Op::Other(other.to_string()),
        }
    }
}

/// An operator with exactly one number, e.g. `12 TL`.
fn one_number(op: &Operation, make: fn(f64) -> Op) -> Op {
    numbers::<1>(&op.operands)
        .map(|[n]| make(n))
        .unwrap_or_else(|| Op::Other(op.operator.clone()))
}

/// The bytes of a PDF string operand (`(…)` or `<…>`).
fn string(obj: &Object) -> Option<Vec<u8>> {
    match obj {
        Object::String(bytes, _) => Some(bytes.clone()),
        _ => None,
    }
}

/// Convert a whole operation list.
pub fn from_operations(ops: &[Operation]) -> Vec<Op> {
    ops.iter().map(Op::from_operation).collect()
}

fn numbers<const N: usize>(operands: &[Object]) -> Option<[f64; N]> {
    if operands.len() != N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, obj) in out.iter_mut().zip(operands) {
        *slot = obj.as_float_f64().ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cm_and_do() {
        let cm = Operation::new(
            "cm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                10.5.into(),
                20.into(),
            ],
        );
        assert_eq!(
            Op::from_operation(&cm),
            Op::Concat(Matrix::new(1.0, 0.0, 0.0, 1.0, 10.5, 20.0))
        );

        let draw = Operation::new("Do", vec![Object::Name(b"Im1".to_vec())]);
        assert_eq!(Op::from_operation(&draw), Op::DrawXObject("Im1".into()));
    }

    fn op(operator: &str, operands: Vec<Object>) -> Op {
        Op::from_operation(&Operation::new(operator, operands))
    }

    fn text(s: &str) -> Object {
        Object::string_literal(s)
    }

    #[test]
    fn parses_text_object_and_font() {
        assert_eq!(op("BT", vec![]), Op::BeginText);
        assert_eq!(op("ET", vec![]), Op::EndText);
        assert_eq!(
            op("Tf", vec![Object::Name(b"F1".to_vec()), 12.into()]),
            Op::SetFont {
                name: "F1".into(),
                size: 12.0
            }
        );
    }

    #[test]
    fn parses_text_state_numbers() {
        assert_eq!(op("Tc", vec![1.into()]), Op::SetCharSpacing(1.0));
        assert_eq!(op("Tw", vec![2.5.into()]), Op::SetWordSpacing(2.5));
        assert_eq!(op("Tz", vec![150.into()]), Op::SetHorizontalScaling(150.0));
        assert_eq!(op("Ts", vec![3.into()]), Op::SetTextRise(3.0));
    }

    #[test]
    fn parses_td_and_tl() {
        assert_eq!(
            op("Td", vec![72.into(), 750.into()]),
            Op::MoveText {
                tx: 72.0,
                ty: 750.0
            }
        );
        assert_eq!(op("TL", vec![14.into()]), Op::SetLeading(14.0));
    }

    #[test]
    fn parses_tm_and_tj() {
        let tm = vec![
            1.into(),
            0.into(),
            0.into(),
            1.into(),
            300.into(),
            500.into(),
        ];
        assert_eq!(
            op("Tm", tm),
            Op::SetTextMatrix(Matrix::new(1.0, 0.0, 0.0, 1.0, 300.0, 500.0))
        );
        assert_eq!(
            op("Tj", vec![text("Title")]),
            Op::ShowText(b"Title".to_vec())
        );
    }

    #[test]
    fn malformed_text_operators_are_kept_as_other() {
        assert_eq!(op("Td", vec![72.into()]), Op::Other("Td".into()));
        assert_eq!(op("TL", vec![text("x")]), Op::Other("TL".into()));
        assert_eq!(op("Tm", vec![1.into(), 0.into()]), Op::Other("Tm".into()));
        assert_eq!(op("Tj", vec![12.into()]), Op::Other("Tj".into()));
        assert_eq!(op("Tj", vec![]), Op::Other("Tj".into()));
    }

    #[test]
    fn parses_other_positioning() {
        assert_eq!(
            op("TD", vec![0.into(), (-20).into()]),
            Op::MoveTextSetLeading { tx: 0.0, ty: -20.0 }
        );
        assert_eq!(op("T*", vec![]), Op::NextLine);
    }

    #[test]
    fn parses_text_showing() {
        let tj = Object::Array(vec![text("Ke"), 120.into(), text("rned")]);
        assert_eq!(
            op("TJ", vec![tj]),
            Op::ShowTextArray(vec![
                TextItem::Text(b"Ke".to_vec()),
                TextItem::Adjust(120.0),
                TextItem::Text(b"rned".to_vec()),
            ])
        );
        assert_eq!(
            op("'", vec![text("x")]),
            Op::NextLineShowText(b"x".to_vec())
        );
        assert_eq!(
            op("\"", vec![2.into(), 1.into(), text("x")]),
            Op::NextLineShowTextSpaced {
                word_spacing: 2.0,
                char_spacing: 1.0,
                text: b"x".to_vec()
            }
        );
    }

    #[test]
    fn malformed_cm_is_kept_as_other() {
        let cm = Operation::new("cm", vec![1.into()]);
        assert_eq!(Op::from_operation(&cm), Op::Other("cm".into()));
    }
}
