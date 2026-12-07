// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Heat map of soft-selection weights (ROADMAP §3.8): a sequential ramp from dark blue (no
//! effect) to yellow (full strength) whose lightness rises steadily, so that it reads the same
//! with every kind of colour blindness and in greyscale (the cividis ramp).

/// Stops of the ramp at weights 0, ¼, ½, ¾ and 1 (sRGB, 0–1).
pub const HEAT_STOPS: [[f32; 3]; 5] = [
    [0.000, 0.125, 0.298],
    [0.255, 0.302, 0.420],
    [0.486, 0.482, 0.471],
    [0.737, 0.686, 0.435],
    [1.000, 0.914, 0.271],
];

/// Number of colour bands the viewport draws (weights are rounded to the nearest band).
pub const HEAT_BANDS: usize = 8;

/// Colour of a weight in `[0, 1]` (values outside are clamped, NaN counts as 0).
pub fn heat_colour(w: f64) -> [f32; 3] {
    let w = if w.is_nan() { 0.0 } else { w.clamp(0.0, 1.0) };
    let x = w * (HEAT_STOPS.len() - 1) as f64;
    let i = (x.floor() as usize).min(HEAT_STOPS.len() - 2);
    let t = (x - i as f64) as f32;
    let (a, b) = (HEAT_STOPS[i], HEAT_STOPS[i + 1]);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The band of a weight: `0` for no effect up to `HEAT_BANDS` for full strength; `None` for
/// weights that are not positive (not drawn).
pub fn heat_band(w: f64) -> Option<usize> {
    (w > 0.0).then(|| ((w.min(1.0) * HEAT_BANDS as f64).round() as usize).max(1))
}

/// Relative luminance (WCAG) of an sRGB colour.
pub fn luminance(c: [f32; 3]) -> f64 {
    let lin = |v: f32| {
        let v = f64::from(v);
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_and_stops() {
        assert_eq!(heat_colour(0.0), HEAT_STOPS[0]);
        assert_eq!(heat_colour(1.0), HEAT_STOPS[4]);
        assert_eq!(heat_colour(0.5), HEAT_STOPS[2]);
        assert_eq!(heat_colour(0.25), HEAT_STOPS[1]);
        assert_eq!(heat_colour(-3.0), HEAT_STOPS[0]);
        assert_eq!(heat_colour(7.0), HEAT_STOPS[4]);
        assert_eq!(heat_colour(f64::NAN), HEAT_STOPS[0]);
        let mid = heat_colour(0.125);
        for k in 0..3 {
            let want = (HEAT_STOPS[0][k] + HEAT_STOPS[1][k]) / 2.0;
            assert!((mid[k] - want).abs() < 1e-6);
        }
    }

    #[test]
    fn lightness_rises_with_the_weight() {
        // Monotone luminance: the ramp reads in greyscale and with any colour blindness.
        let mut last = -1.0;
        for i in 0..=100 {
            let l = luminance(heat_colour(f64::from(i) / 100.0));
            assert!(l > last, "{i}");
            last = l;
        }
        // Full strength stands out from no effect (contrast ratio above 3:1).
        let (lo, hi) = (luminance(heat_colour(0.0)), luminance(heat_colour(1.0)));
        assert!((hi + 0.05) / (lo + 0.05) > 3.0);
    }

    #[test]
    fn bands() {
        assert_eq!(heat_band(0.0), None);
        assert_eq!(heat_band(-1.0), None);
        assert_eq!(heat_band(f64::NAN), None);
        assert_eq!(heat_band(0.01), Some(1));
        assert_eq!(heat_band(0.5), Some(4));
        assert_eq!(heat_band(1.0), Some(HEAT_BANDS));
        assert_eq!(heat_band(2.0), Some(HEAT_BANDS));
    }

    #[test]
    fn luminance_of_black_and_white() {
        assert_eq!(luminance([0.0; 3]), 0.0);
        assert!((luminance([1.0; 3]) - 1.0).abs() < 1e-12);
        assert!((luminance([0.04, 0.04, 0.04]) - 0.04 / 12.92).abs() < 1e-8);
        assert!((luminance([0.5, 0.5, 0.5]) - 0.214_041).abs() < 1e-6);
    }
}
