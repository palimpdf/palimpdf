//! Typed content-stream operators. Add variants as the interpreter learns them;
//! everything unknown stays as [`Op::Other`] so nothing is lost.

use lopdf::Object;
use lopdf::content::Operation;

use super::state::Matrix;

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// `q`
    Save,
    /// `Q`
    Restore,
    /// `a b c d e f cm`
    Concat(Matrix),
    /// `/Name Do`
    DrawXObject(String),
    /// Not interpreted (yet). Holds the operator name.
    Other(String),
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
            other => Op::Other(other.to_string()),
        }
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

    #[test]
    fn malformed_cm_is_kept_as_other() {
        let cm = Operation::new("cm", vec![1.into()]);
        assert_eq!(Op::from_operation(&cm), Op::Other("cm".into()));
    }
}
