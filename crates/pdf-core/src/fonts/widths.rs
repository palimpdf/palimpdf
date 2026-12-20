//! Glyph widths, in 1/1000 of the font size ("glyph space").
//!
//! - simple fonts: `/FirstChar 32 /Widths [278 278 355 …]` — the width of code `c` is
//!   `Widths[c - FirstChar]`; codes outside the array use `/MissingWidth`.
//! - composite fonts: `/W [ 3 [250 333]  10 20 500 ]` — "CID 3 → 250, CID 4 → 333,
//!   CIDs 10..=20 → 500"; everything else uses `/DW` (default 1000).
//! - a standard font (Helvetica…) without `/Widths`: built-in Adobe metrics.

use std::collections::HashMap;

use lopdf::Object;

use super::tables::StandardMetrics;

/// Used when nothing better is known: roughly an average Latin glyph.
pub(crate) const FALLBACK_WIDTH: f64 = 500.0;
/// Largest `/W` range we expand; protects against hostile files.
const MAX_CID_RANGE: u32 = 0x1_0000;

/// `/FirstChar` + `/Widths` + `/MissingWidth` of a simple font.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SimpleWidths {
    pub first_char: u32,
    pub widths: Vec<f64>,
    pub missing: f64,
}

impl SimpleWidths {
    /// Width of glyph `code`.
    pub fn get(&self, code: u32) -> f64 {
        code.checked_sub(self.first_char)
            .and_then(|i| self.widths.get(i as usize))
            .copied()
            .unwrap_or(self.missing)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Widths {
    Simple(SimpleWidths),
    /// Built-in metrics, looked up by the decoded character.
    Standard(&'static StandardMetrics),
    /// Courier and fonts we know nothing about.
    Fixed(f64),
    Cid {
        widths: HashMap<u32, f64>,
        default: f64,
    },
}

impl Widths {
    /// Width of a glyph: by code, or — for built-in metrics — by its character.
    pub fn get(&self, code: u32, ch: Option<char>) -> f64 {
        match self {
            Widths::Simple(w) => w.get(code),
            Widths::Standard(m) => ch
                .and_then(|ch| m.widths.binary_search_by(|(c, _)| c.cmp(&ch)).ok())
                .map(|i| m.widths[i].1 as f64)
                .unwrap_or(FALLBACK_WIDTH),
            Widths::Fixed(w) => *w,
            Widths::Cid { widths, default } => widths.get(&code).copied().unwrap_or(*default),
        }
    }
}

impl PartialEq for StandardMetrics {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl std::fmt::Debug for StandardMetrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StandardMetrics").finish_non_exhaustive()
    }
}

/// Parse a CIDFont `/W` array. `num` resolves references and reads a number.
pub(crate) fn parse_cid_widths(
    w: &[Object],
    num: impl Fn(&Object) -> Option<f64>,
) -> HashMap<u32, f64> {
    let mut out = HashMap::new();
    let cid = |o: &Object| num(o).filter(|v| *v >= 0.0).map(|v| v as u32);
    let mut i = 0;
    while i < w.len() {
        match (w.get(i).and_then(&cid), w.get(i + 1)) {
            // c [w1 w2 …]
            (Some(first), Some(Object::Array(list))) => {
                for (k, width) in list.iter().enumerate() {
                    if let Some(width) = num(width) {
                        out.insert(first + k as u32, width);
                    }
                }
                i += 2;
            }
            // c_first c_last w
            (Some(first), Some(last)) => {
                if let (Some(last), Some(width)) = (cid(last), w.get(i + 2).and_then(&num))
                    && last >= first
                    && last - first < MAX_CID_RANGE
                {
                    for c in first..=last {
                        out.insert(c, width);
                    }
                }
                i += 3;
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths() -> SimpleWidths {
        SimpleWidths {
            first_char: 32,
            widths: vec![250.0, 333.0, 408.0],
            missing: 111.0,
        }
    }

    #[test]
    fn simple_width_is_found_by_code_minus_first_char() {
        assert_eq!(widths().get(32), 250.0);
        assert_eq!(widths().get(34), 408.0);
    }

    #[test]
    fn simple_width_outside_the_array_is_missing_width() {
        assert_eq!(widths().get(35), 111.0, "after the array");
        assert_eq!(
            widths().get(31),
            111.0,
            "before FirstChar — must not underflow"
        );
        assert_eq!(widths().get(0), 111.0);
    }

    #[test]
    fn cid_widths_both_forms() {
        let n = |v: f64| Object::Real(v);
        let w = vec![
            Object::Integer(3),
            Object::Array(vec![n(250.0), n(333.0)]),
            Object::Integer(10),
            Object::Integer(12),
            n(500.0),
        ];
        let map = parse_cid_widths(&w, |o| o.as_float_f64().ok());
        let cid = Widths::Cid {
            widths: map,
            default: 1000.0,
        };
        assert_eq!(cid.get(3, None), 250.0);
        assert_eq!(cid.get(4, None), 333.0);
        assert_eq!(cid.get(11, None), 500.0);
        assert_eq!(cid.get(13, None), 1000.0);
    }

    #[test]
    fn standard_metrics_by_character() {
        let w = Widths::Standard(&super::super::tables::HELVETICA);
        assert_eq!(w.get(0, Some('A')), 667.0);
        assert_eq!(w.get(0, Some('ł')), 222.0);
        assert_eq!(w.get(0, Some('😀')), FALLBACK_WIDTH);
    }
}
