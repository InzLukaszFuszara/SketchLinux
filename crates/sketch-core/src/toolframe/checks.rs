// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

use super::*;
use approx::assert_abs_diff_eq;
use proptest::prelude::*;

fn tilted() -> Frame {
    Frame::new(DVec3::new(5.0, -3.0, 2.0), Pov::new(10.0, 30.0, 60.0)).unwrap()
}

fn close(a: DVec3, b: DVec3) {
    assert_abs_diff_eq!(a.x, b.x, epsilon = 1e-9);
    assert_abs_diff_eq!(a.y, b.y, epsilon = 1e-9);
    assert_abs_diff_eq!(a.z, b.z, epsilon = 1e-9);
}

#[test]
fn axes_parse_and_name() {
    for a in [Axis::U, Axis::W, Axis::N] {
        assert_eq!(Axis::parse(a.name()), Some(a));
        assert_eq!(
            Axis::parse(&format!(" {} ", a.name().to_uppercase())),
            Some(a)
        );
    }
    assert_eq!(Axis::parse("x"), None);
    let f = tilted();
    assert_eq!(Axis::U.of(&f), f.u);
    assert_eq!(Axis::W.of(&f), f.w);
    assert_eq!(Axis::N.of(&f), f.n);
    assert_eq!(Axis::U.local(), DVec3::X);
    assert_eq!(Axis::W.local(), DVec3::Y);
    assert_eq!(Axis::N.local(), DVec3::Z);
}

#[test]
fn measurements_entries() {
    let mm = Unit::Millimetre;
    assert_eq!(
        FrameEntry::parse("50 %; 0; 25 %", mm, 200.0),
        Ok(FrameEntry::Coords(DVec3::new(100.0, 0.0, 50.0)))
    );
    assert_eq!(
        FrameEntry::parse("1 cm, -2, 3", mm, 100.0),
        Ok(FrameEntry::Coords(DVec3::new(10.0, -2.0, 3.0)))
    );
    assert_eq!(
        FrameEntry::parse("pov 0 0 100", mm, 100.0),
        Ok(FrameEntry::Pov(Pov::new(0.0, 0.0, 100.0)))
    );
    assert_eq!(
        FrameEntry::parse(" POV 0; 0; 50", mm, 100.0),
        Ok(FrameEntry::Pov(Pov::new(0.0, 0.0, 50.0)))
    );
    assert_eq!(
        FrameEntry::parse("100 % = 2 m", mm, 100.0),
        Ok(FrameEntry::Scale(2000.0))
    );
    assert_eq!(
        FrameEntry::parse("origin 0; 0; 3 m", mm, 100.0),
        Ok(FrameEntry::Origin(DVec3::new(0.0, 0.0, 3000.0)))
    );
    for bad in ["1; 2", "1; 2; 3; 4", "a; b; c", "", "pov 1 2"] {
        assert!(FrameEntry::parse(bad, mm, 100.0).is_err(), "{bad}");
    }
    assert_eq!(
        FrameEntry::parse("1; 2", mm, 100.0),
        Err(PovParseError::Coords)
    );
    assert_eq!(
        FrameEntry::parse("100 % = 0 m", mm, 100.0),
        Err(PovParseError::Coords)
    );
}

#[test]
fn move_is_along_the_frame_axes() {
    let f = tilted();
    let t = frame_move(&f, DVec3::new(1.0, 2.0, 3.0)).unwrap();
    let x = DVec3::new(7.0, 8.0, 9.0);
    close(t.transform_point3(x), x + f.u + 2.0 * f.w + 3.0 * f.n);
    assert_eq!(
        frame_move(&f, DVec3::new(f64::NAN, 0.0, 0.0)),
        Err(TransformError::NotFinite)
    );
}

#[test]
fn rotation_about_each_axis_keeps_that_axis_and_the_origin() {
    let f = Frame::floor_plan();
    let r = frame_rotate(&f, Axis::N, 90.0).unwrap();
    close(r.transform_point3(DVec3::X), DVec3::Y);
    let r = frame_rotate(&f, Axis::U, 90.0).unwrap();
    close(r.transform_point3(DVec3::Y), DVec3::Z);
    let r = frame_rotate(&f, Axis::W, 90.0).unwrap();
    close(r.transform_point3(DVec3::Z), DVec3::X);
    let f = tilted();
    for a in [Axis::U, Axis::W, Axis::N] {
        let r = frame_rotate(&f, a, 37.0).unwrap();
        close(r.transform_point3(f.origin), f.origin);
        close(
            r.transform_point3(f.origin + a.of(&f) * 4.0),
            f.origin + a.of(&f) * 4.0,
        );
    }
    assert!(frame_rotate(&f, Axis::U, f64::INFINITY).is_err());
}

#[test]
fn scale_and_mirror_about_the_origin() {
    let f = tilted();
    let s = frame_scale(&f, DVec3::new(2.0, 3.0, 4.0)).unwrap();
    let x = f.to_world(DVec3::new(1.0, 1.0, 1.0));
    close(s.transform_point3(x), f.to_world(DVec3::new(2.0, 3.0, 4.0)));
    for zero in [
        DVec3::new(0.0, 1.0, 1.0),
        DVec3::new(1.0, 0.0, 1.0),
        DVec3::new(1.0, 1.0, 0.0),
    ] {
        assert_eq!(frame_scale(&f, zero), Err(TransformError::ZeroScale));
    }
    assert_eq!(
        frame_scale(&f, DVec3::new(1.0, f64::NAN, 1.0)),
        Err(TransformError::NotFinite)
    );
    let m = frame_mirror(&f);
    close(
        m.transform_point3(f.to_world(DVec3::new(1.0, 2.0, 3.0))),
        f.to_world(DVec3::new(1.0, 2.0, -3.0)),
    );
    assert!(m.matrix3.determinant() < 0.0);
}

#[test]
fn arrays() {
    let f = tilted();
    let l = linear_array(&f, Axis::W, 4, 2.5).unwrap();
    assert_eq!(l.len(), 3);
    for (k, t) in l.iter().enumerate() {
        close(
            t.transform_point3(f.origin),
            f.origin + f.w * 2.5 * (k + 1) as f64,
        );
    }
    assert_eq!(
        linear_array(&f, Axis::U, 1, 1.0),
        Err(TransformError::TooFew)
    );
    let p = f.to_world(DVec3::X * 10.0);
    // A full turn spreads 6 items 60° apart; a part turn puts the last one at the end.
    let c = circular_array(&f, 6, 360.0).unwrap();
    assert_eq!(c.len(), 5);
    close(
        c[0].transform_point3(p),
        f.to_world(DVec3::new(5.0, 75f64.sqrt(), 0.0)),
    );
    let c = circular_array(&f, 3, -360.0).unwrap();
    close(
        c[0].transform_point3(p),
        f.to_world(DVec3::new(-5.0, -75f64.sqrt(), 0.0)),
    );
    let c = circular_array(&f, 3, 90.0).unwrap();
    close(c[1].transform_point3(p), f.to_world(DVec3::Y * 10.0));
    close(
        c[0].transform_point3(p),
        f.to_world(DVec3::new(50f64.sqrt(), 50f64.sqrt(), 0.0)),
    );
    assert_eq!(circular_array(&f, 0, 90.0), Err(TransformError::TooFew));
}

#[test]
fn error_messages_are_their_ids() {
    for e in [
        TransformError::NotFinite,
        TransformError::ZeroScale,
        TransformError::TooFew,
    ] {
        assert_eq!(e.message_id(), e.to_string());
    }
}

proptest! {
    /// Every frame transform equals the world transform conjugated by the frame.
    #[test]
    fn transforms_are_conjugated(
        o in prop::array::uniform3(-50.0..50.0f64),
        p in prop::array::uniform3(-150.0..150.0f64),
        x in prop::array::uniform3(-50.0..50.0f64),
        angle in -360.0..360.0f64,
        s in prop::array::uniform3(0.2..3.0f64),
    ) {
        let Ok(f) = Frame::new(DVec3::from(o), Pov::new(p[0], p[1], p[2])) else {
            return Ok(());
        };
        let x = DVec3::from(x);
        let local = f.to_local(x);
        let r = frame_rotate(&f, Axis::W, angle).unwrap();
        let expected = f.to_world(DQuat::from_rotation_y(angle.to_radians()) * local);
        prop_assert!((r.transform_point3(x) - expected).length() < 1e-9);
        let sc = frame_scale(&f, DVec3::from(s)).unwrap();
        prop_assert!((sc.transform_point3(x) - f.to_world(local * DVec3::from(s))).length() < 1e-9);
        let m = frame_mirror(&f);
        prop_assert!((m.transform_point3(m.transform_point3(x)) - x).length() < 1e-9);
    }
}

#[test]
fn angles_numbers_and_axis_prefixes() {
    assert_eq!(snap_angle(88.0, 15.0), 90.0);
    assert_eq!(snap_angle(-7.4, 15.0), -0.0);
    assert_eq!(snap_angle(37.0, 0.0), 37.0);
    assert_eq!(snap_angle(37.0, -5.0), 37.0);
    assert_eq!(snap_angle(37.0, f64::INFINITY), 37.0);
    assert_eq!(parse_number(" 2,5 "), Some(2.5));
    assert_eq!(parse_number("inf"), None);
    assert_eq!(parse_number("x"), None);
    assert_eq!(parse_angle("90°"), Some(90.0));
    assert_eq!(parse_angle("-30deg"), Some(-30.0));
    assert_eq!(parse_angle("12"), Some(12.0));
    assert_eq!(parse_angle("°"), None);
    assert_eq!(split_axis(" w  -90° "), (Some(Axis::W), "-90°"));
    assert_eq!(split_axis("x 45"), (None, "x 45"));
    assert_eq!(split_axis("45"), (None, "45"));
}

#[test]
fn the_smallest_arrays_have_one_copy() {
    let f = tilted();
    assert_eq!(linear_array(&f, Axis::U, 2, 5.0).unwrap().len(), 1);
    let half = circular_array(&f, 2, 360.0).unwrap();
    assert_eq!(half.len(), 1);
    // Two items in a full turn: the copy is opposite, 180° about N.
    close(
        half[0].transform_point3(f.origin + f.u * 10.0),
        f.origin - f.u * 10.0,
    );
    // Two items over 90°: the copy is at the end of the arc.
    let arc = circular_array(&f, 2, 90.0).unwrap();
    close(
        arc[0].transform_point3(f.origin + f.u * 10.0),
        f.origin + f.w * 10.0,
    );
}
