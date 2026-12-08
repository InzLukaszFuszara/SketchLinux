// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Cubic Bézier segments in plane coordinates (ROADMAP §3.5, §3.6).

use glam::DVec2;
use serde::{Deserialize, Serialize};

/// A cubic Bézier segment with control points `P₀…P₃` in plane coordinates `(s, t)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CubicBezier {
    /// Control points `P₀, P₁, P₂, P₃`.
    pub p: [DVec2; 4],
}

impl CubicBezier {
    /// Creates a segment.
    pub fn new(p0: DVec2, p1: DVec2, p2: DVec2, p3: DVec2) -> Self {
        Self {
            p: [p0, p1, p2, p3],
        }
    }

    /// Point at parameter `t ∈ [0, 1]` (de Casteljau, numerically stable).
    pub fn eval(&self, t: f64) -> DVec2 {
        let [a, b, c, d] = self.p;
        let ab = a.lerp(b, t);
        let bc = b.lerp(c, t);
        let cd = c.lerp(d, t);
        ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
    }

    /// Shape-preserving split at `t` by de Casteljau subdivision — `[MATH-5.1]`.
    pub fn split(&self, t: f64) -> (Self, Self) {
        let [a, b, c, d] = self.p;
        let ab = a.lerp(b, t);
        let bc = b.lerp(c, t);
        let cd = c.lerp(d, t);
        let abc = ab.lerp(bc, t);
        let bcd = bc.lerp(cd, t);
        let m = abc.lerp(bcd, t);
        (Self::new(a, ab, abc, m), Self::new(m, bcd, cd, d))
    }

    /// Number of equal parameter steps guaranteeing a chordal deviation ≤ `eps` — `[MATH-6.3]`.
    ///
    /// `n = ceil(√(M / (8·eps)))`, `M = 6·max(|P₀−2P₁+P₂|, |P₁−2P₂+P₃|)`; at least 1.
    pub fn chordal_segments(&self, eps: f64) -> usize {
        let [a, b, c, d] = self.p;
        let m = 6.0 * (a - 2.0 * b + c).length().max((b - 2.0 * c + d).length());
        if m == 0.0 || eps <= 0.0 {
            return 1;
        }
        ((m / (8.0 * eps)).sqrt().ceil() as usize).max(1)
    }

    /// Samples `n + 1` points at equal parameter steps.
    pub fn sample(&self, n: usize) -> Vec<DVec2> {
        let n = n.max(1);
        (0..=n).map(|i| self.eval(i as f64 / n as f64)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn no_tolerance_means_one_segment() {
        let c = CubicBezier::new(
            DVec2::ZERO,
            DVec2::new(0.0, 10.0),
            DVec2::new(10.0, 10.0),
            DVec2::new(10.0, 0.0),
        );
        assert_eq!(c.chordal_segments(0.0), 1);
        assert_eq!(c.chordal_segments(-1.0), 1);
        assert!(c.chordal_segments(0.01) > 1);
    }

    fn pt() -> impl Strategy<Value = DVec2> {
        (-100.0..100.0f64, -100.0..100.0f64).prop_map(|(x, y)| DVec2::new(x, y))
    }

    proptest! {
        #[test]
        fn split_reproduces_the_curve(a in pt(), b in pt(), c in pt(), d in pt(), t in 0.05..0.95f64, s in 0.0..1.0f64) {
            let curve = CubicBezier::new(a, b, c, d);
            let (left, right) = curve.split(t);
            prop_assert!((left.eval(s) - curve.eval(s * t)).length() < 1e-9);
            prop_assert!((right.eval(s) - curve.eval(t + s * (1.0 - t))).length() < 1e-9);
        }

        #[test]
        fn chordal_bound_holds(a in pt(), b in pt(), c in pt(), d in pt()) {
            let curve = CubicBezier::new(a, b, c, d);
            let eps = 0.05;
            let n = curve.chordal_segments(eps);
            for i in 0..n {
                let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
                let (p0, p1) = (curve.eval(t0), curve.eval(t1));
                for k in 1..8 {
                    let t = t0 + (t1 - t0) * k as f64 / 8.0;
                    let q = curve.eval(t);
                    let chord = p1 - p0;
                    let dist = if chord.length() < 1e-12 { (q - p0).length() }
                        else { (q - p0).perp_dot(chord).abs() / chord.length() };
                    prop_assert!(dist <= eps * (1.0 + 1e-9));
                }
            }
        }
    }
}
