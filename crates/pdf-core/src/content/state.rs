//! Graphics state: the current transformation matrix (CTM) and the `q`/`Q` stack.

use crate::Rect;

/// PDF transformation matrix `[a b c d e f]`, i.e.
/// ```text
/// | a b 0 |
/// | c d 0 |
/// | e f 1 |
/// ```
/// Points are row vectors: `[x y 1] × M`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Matrix {
    pub const IDENTITY: Matrix = Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);

    pub const fn new(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Self {
        Self { a, b, c, d, e, f }
    }

    /// `self × other` — apply `self` first, then `other`.
    /// For `cm`: `new_ctm = m.multiply(&ctm)`.
    pub fn multiply(&self, o: &Matrix) -> Matrix {
        Matrix::new(
            self.a * o.a + self.b * o.c,
            self.a * o.b + self.b * o.d,
            self.c * o.a + self.d * o.c,
            self.c * o.b + self.d * o.d,
            self.e * o.a + self.f * o.c + o.e,
            self.e * o.b + self.f * o.d + o.f,
        )
    }

    pub fn transform_point(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// The matrix that undoes this one: `m.multiply(&m.inverse()?) == IDENTITY`.
    ///
    /// TASK 02 — step 1. Math (for `[a b c d e f]`):
    /// ```text
    /// det = a·d − b·c
    /// if |det| < 1e-12 → None   (the matrix squashes everything to a line/point)
    ///
    /// inverse = [  d/det,   −b/det,
    ///             −c/det,    a/det,
    ///             (c·f − d·e)/det,   (b·e − a·f)/det  ]
    /// ```
    /// Tests: `cargo test -p pdf-core inverse`
    pub fn inverse(&self) -> Option<Matrix> {
        let det: f64 = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-12 {
            return None;
        }

        Some(Matrix::new(
            self.d / det,
            -self.b / det,
            -self.c / det,
            self.a / det,
            (self.c * self.f - self.d * self.e) / det,
            (self.b * self.e - self.a * self.f) / det,
        ))
    }

    /// The six numbers as PDF operands, in `a b c d e f` order (for writing `cm`).
    pub fn to_operands(&self) -> Vec<lopdf::Object> {
        [self.a, self.b, self.c, self.d, self.e, self.f]
            .into_iter()
            .map(lopdf::Object::Real)
            .collect()
    }

    /// Bounding box of the unit square under this matrix (= where an image lands).
    pub fn unit_square_bbox(&self) -> Rect {
        let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
            .map(|(x, y)| self.transform_point(x, y));
        let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
        let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (x, y) in corners {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        Rect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }
}

impl Default for Matrix {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Graphics state relevant to us so far. Grows with the interpreter (clip, text state…).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GraphicsState {
    pub ctm: Matrix,
}

#[derive(Debug, Default)]
pub struct GraphicsStateStack {
    current: GraphicsState,
    saved: Vec<GraphicsState>,
}

impl GraphicsStateStack {
    /// `q`
    pub fn save(&mut self) {
        self.saved.push(self.current);
    }

    /// `Q` — an unbalanced `Q` is ignored (seen in real files).
    pub fn restore(&mut self) {
        if let Some(prev) = self.saved.pop() {
            self.current = prev;
        }
    }

    /// `cm`
    pub fn concat(&mut self, m: Matrix) {
        self.current.ctm = m.multiply(&self.current.ctm);
    }

    pub fn ctm(&self) -> Matrix {
        self.current.ctm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concat_composes_scale_then_translate() {
        let mut gs = GraphicsStateStack::default();
        gs.concat(Matrix::new(1.0, 0.0, 0.0, 1.0, 100.0, 50.0)); // translate
        gs.concat(Matrix::new(2.0, 0.0, 0.0, 2.0, 0.0, 0.0)); // then scale (inner)
        assert_eq!(gs.ctm().transform_point(10.0, 10.0), (120.0, 70.0));
    }

    fn assert_matrix_eq(m: Matrix, expected: Matrix) {
        let (got, want) = (m.to_operands(), expected.to_operands());
        for (g, w) in got.iter().zip(&want) {
            let (g, w) = (g.as_float_f64().unwrap(), w.as_float_f64().unwrap());
            assert!((g - w).abs() < 1e-9, "{m:?} != {expected:?}");
        }
    }

    #[test]
    fn inverse_of_identity_is_identity() {
        assert_eq!(Matrix::IDENTITY.inverse(), Some(Matrix::IDENTITY));
    }

    #[test]
    fn inverse_of_scale_and_translate() {
        // scale ×2, then move by (10, 20)  →  inverse: move by (-10, -20), then scale ×0.5
        let m = Matrix::new(2.0, 0.0, 0.0, 2.0, 10.0, 20.0);
        assert_matrix_eq(
            m.inverse().unwrap(),
            Matrix::new(0.5, 0.0, 0.0, 0.5, -5.0, -10.0),
        );
    }

    #[test]
    fn matrix_times_inverse_is_identity() {
        let m = Matrix::new(0.0, 150.0, -200.0, 0.0, 250.0, 400.0); // rotated image
        assert_matrix_eq(m.multiply(&m.inverse().unwrap()), Matrix::IDENTITY);
        assert_matrix_eq(m.inverse().unwrap().multiply(&m), Matrix::IDENTITY);
    }

    #[test]
    fn flat_matrix_has_no_inverse() {
        assert_eq!(Matrix::new(1.0, 2.0, 2.0, 4.0, 0.0, 0.0).inverse(), None);
        assert_eq!(Matrix::new(0.0, 0.0, 0.0, 0.0, 5.0, 5.0).inverse(), None);
    }

    #[test]
    fn unbalanced_restore_is_ignored() {
        let mut gs = GraphicsStateStack::default();
        gs.restore();
        assert_eq!(gs.ctm(), Matrix::IDENTITY);
    }

    #[test]
    fn unit_square_bbox_of_image_matrix() {
        let m = Matrix::new(200.0, 0.0, 0.0, 150.0, 50.0, 400.0);
        assert_eq!(
            m.unit_square_bbox(),
            Rect {
                x: 50.0,
                y: 400.0,
                width: 200.0,
                height: 150.0
            }
        );
    }
}
