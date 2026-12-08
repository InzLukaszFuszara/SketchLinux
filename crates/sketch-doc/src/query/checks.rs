// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the query language: tokens, grammar, properties and comparisons (ROADMAP
//! §6.2: the nightly mutation run must find these functions covered).

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::{DAffine3, DQuat, DVec3};

use super::*;
use crate::model::{FLOOR_PLAN, Id, Object, ObjectKind, SelectionSet, Tag};
use crate::polymesh::PolyMesh;
use crate::selection::SetRecipe;

fn toks(text: &str) -> Vec<Tok> {
    lex(text).unwrap().into_iter().map(|(t, _)| t).collect()
}

fn num(v: f64, d: Option<i32>) -> Tok {
    Tok::Num(v, d)
}

fn op(o: &'static str) -> Tok {
    Tok::Op(o)
}

fn id(s: &str) -> Tok {
    Tok::Ident(s.into())
}

#[test]
fn error_messages_are_their_ids() {
    let e = parse("").unwrap_err();
    assert_eq!(e.message_id(), "The query is empty");
    assert_eq!(e.message_id(), e.message);
}

#[test]
fn signs_belong_to_numbers_only_where_a_value_starts() {
    assert_eq!(toks("-5"), vec![num(-5.0, None)]);
    assert_eq!(toks("x<-5"), vec![id("x"), op("<"), num(-5.0, None)]);
    assert_eq!(toks("x < -.5"), vec![id("x"), op("<"), num(-0.5, None)]);
    assert_eq!(
        toks("(-3)"),
        vec![Tok::LParen, num(-3.0, None), Tok::RParen]
    );
    assert_eq!(
        toks("x>-2 and y<-1.5"),
        vec![
            id("x"),
            op(">"),
            num(-2.0, None),
            op("and"),
            id("y"),
            op("<"),
            num(-1.5, None)
        ]
    );
    // After a value a minus is no sign, and the language has no subtraction.
    for text in ["3 -2", "x -2", "\"a\" -2", "(x) -2", "x < -y", "- 5", "-"] {
        assert!(lex(text).is_err(), "{text}");
    }
}

#[test]
fn numbers_with_decimals_units_and_powers() {
    assert_eq!(toks(".5"), vec![num(0.5, None)]);
    assert_eq!(toks("12.75"), vec![num(12.75, None)]);
    assert_eq!(toks("1,25"), vec![num(1.25, None)]);
    assert_eq!(toks("2 cm"), vec![num(20.0, Some(1))]);
    assert_eq!(toks("2cm²"), vec![num(200.0, Some(2))]);
    assert_eq!(toks("2 cm³"), vec![num(2000.0, Some(3))]);
    assert_eq!(toks("3 cm^2"), vec![num(300.0, Some(2))]);
    assert_eq!(toks("1 m^3"), vec![num(1e9, Some(3))]);
    // The power takes exactly its two characters, so the next token follows.
    assert_eq!(
        toks("1 cm^2 < x"),
        vec![num(100.0, Some(2)), op("<"), Tok::Ident("x".into())]
    );
    assert_eq!(toks("2'"), vec![num(609.6, Some(1))]);
    assert_eq!(toks("1″"), vec![num(25.4, Some(1))]);
    // Not a unit: the word stays.
    assert_eq!(toks("2 and"), vec![num(2.0, None), op("and")]);
    // A dangling power sign or decimal point is not part of the number.
    assert!(lex("2 cm^").is_err());
    assert!(lex("2 cm^x").is_err());
    assert!(lex("3.").is_err());
    assert_eq!(lex("3.").unwrap_err().column, 1);
}

#[test]
fn every_operator_spelling() {
    let cases = [
        ("a<=1", "<="),
        ("a>=1", ">="),
        ("a==1", "=="),
        ("a!=1", "!="),
        ("a<1", "<"),
        ("a>1", ">"),
        ("a=1", "=="),
        ("a≤1", "<="),
        ("a≥1", ">="),
        ("a≠1", "!="),
    ];
    for (text, o) in cases {
        assert_eq!(toks(text), vec![id("a"), op(o), num(1.0, None)], "{text}");
    }
    assert_eq!(toks("a&&b"), vec![id("a"), op("and"), id("b")]);
    assert_eq!(toks("a||b"), vec![id("a"), op("or"), id("b")]);
    assert_eq!(toks("!a"), vec![op("not"), id("a")]);
    assert_eq!(toks("NOT a"), vec![op("not"), id("a")]);
    assert_eq!(toks("Face.Area_2"), vec![id("face.area_2")]);
    assert_eq!(toks("\"Red PLA\""), vec![Tok::Str("Red PLA".into())]);
    assert_eq!(lex("a # b").unwrap_err().column, 2);
}

#[test]
fn grammar_of_and_or_not_and_lone_properties() {
    let t = |p: &str| Expr::Truthy(Operand::Prop(p.into()));
    assert_eq!(parse("visible").unwrap(), t("visible"));
    assert_eq!(
        parse("visible and locked").unwrap(),
        Expr::And(Box::new(t("visible")), Box::new(t("locked")))
    );
    assert_eq!(
        parse("a or b and c").unwrap(),
        Expr::Or(
            Box::new(t("a")),
            Box::new(Expr::And(Box::new(t("b")), Box::new(t("c"))))
        )
    );
    assert_eq!(
        parse("not not a").unwrap(),
        Expr::Not(Box::new(Expr::Not(Box::new(t("a")))))
    );
    assert_eq!(parse("(a)").unwrap(), t("a"));
    assert_eq!(parse("1").unwrap_err().message, "A comparison is missing");
    assert_eq!(
        parse("a < <").unwrap_err().message,
        "A property or value is expected"
    );
    assert_eq!(
        parse("area < 1 )").unwrap_err().message,
        "Unexpected text after the query"
    );
    assert_eq!(parse("area < 1 )").unwrap_err().column, 9);
}

// ---------------------------------------------------------------------------------------------
// Properties on a document

const A: Id = Id(200);
const B: Id = Id(201);

fn doc() -> DocumentState {
    let mut st = DocumentState::default();
    let body = |mesh: PolyMesh, name: &str| Object {
        name: name.into(),
        kind: ObjectKind::Body(Arc::new(mesh)),
        parent: None,
        transform: DAffine3::IDENTITY,
        tags: BTreeSet::new(),
        mjcf: None,
    };
    st.objects.insert(
        A,
        body(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0)), "Box"),
    );
    // B: a 10 × 20 × 30 box, turned 90° about Z and moved by (100, 0, 0).
    st.objects.insert(
        B,
        body(
            PolyMesh::cuboid(DVec3::ZERO, DVec3::new(10.0, 20.0, 30.0)),
            "Tall",
        ),
    );
    st.objects.get_mut(&B).unwrap().transform = DAffine3::from_rotation_translation(
        DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2),
        DVec3::new(100.0, 0.0, 0.0),
    );
    st.tags.insert(
        Id(500),
        Tag {
            name: "Red".into(),
            visible: true,
            locked: true,
        },
    );
    st.tags.insert(
        Id(501),
        Tag {
            name: "Hidden".into(),
            visible: false,
            locked: false,
        },
    );
    st.objects.get_mut(&B).unwrap().tags = [Id(500), Id(501)].into_iter().collect();
    st.sets.insert(
        Id(600),
        SelectionSet {
            name: "Picks".into(),
            recipe: SetRecipe::Static {
                elements: Vec::new(),
            },
        },
    );
    st
}

fn value(st: &DocumentState, e: ElementRef, path: &str) -> Option<Value> {
    Ctx { st }.prop(&e, path)
}

fn n(v: f64, d: i32) -> Option<Value> {
    Some(Value::Num(v, d))
}

fn near(v: Option<Value>, x: f64, d: i32) -> bool {
    matches!(v, Some(Value::Num(y, e)) if (y - x).abs() < 1e-9 && e == d)
}

#[test]
fn geometric_properties() {
    let st = doc();
    let face = |body, f| ElementRef::Face { body, f };
    let edge = ElementRef::Edge {
        body: A,
        a: 0,
        b: 1,
    };
    let vertex = ElementRef::Vertex { body: B, v: 6 };
    assert_eq!(
        value(&st, face(A, 0), "kind"),
        Some(Value::Str("face".into()))
    );
    assert_eq!(value(&st, edge, "kind"), Some(Value::Str("edge".into())));
    assert_eq!(value(&st, face(A, 0), "area"), n(100.0, 2));
    assert_eq!(value(&st, face(A, 0), "face.area"), n(100.0, 2));
    assert_eq!(value(&st, face(A, 0), "edge.length"), None);
    assert_eq!(value(&st, edge, "area"), None);
    assert_eq!(value(&st, edge, "length"), n(10.0, 1));
    assert_eq!(value(&st, edge, "edge.length"), n(10.0, 1));
    assert_eq!(value(&st, face(A, 0), "length"), None);
    assert_eq!(value(&st, face(A, 0), "size"), n(100.0, 2));
    assert_eq!(value(&st, edge, "size"), n(10.0, 1));
    assert!(near(
        value(&st, ElementRef::Object(A), "size"),
        300f64.sqrt(),
        1
    ));
    // Centres in world coordinates: B's corner (10, 20, 30) turned onto (-20, 10, 30) + 100 x.
    assert!(near(value(&st, vertex, "x"), 80.0, 1));
    assert!(near(value(&st, vertex, "y"), 10.0, 1));
    assert!(near(value(&st, vertex, "z"), 30.0, 1));
    let b_edge = ElementRef::Edge {
        body: B,
        a: 5,
        b: 6,
    };
    assert!(near(value(&st, b_edge, "x"), 90.0, 1));
    assert!(near(value(&st, b_edge, "y"), 10.0, 1));
    // B's top face: centre (5, 10, 30) → (90, 5, 30).
    assert!(near(value(&st, face(B, 1), "x"), 90.0, 1));
    assert!(near(value(&st, face(B, 1), "y"), 5.0, 1));
    assert!(near(value(&st, face(B, 1), "z"), 30.0, 1));
    assert!(near(value(&st, ElementRef::Object(B), "x"), 90.0, 1));
    assert_eq!(value(&st, ElementRef::Plane(FLOOR_PLAN), "x"), None);
    // Normals in world coordinates: B's right face (+X) turned onto +Y.
    assert!(near(value(&st, face(B, 5), "normal.x"), 0.0, 0));
    assert!(near(value(&st, face(B, 5), "normal.y"), 1.0, 0));
    assert!(near(value(&st, face(B, 1), "normal.z"), 1.0, 0));
    assert!(near(value(&st, face(B, 2), "normal.x"), 1.0, 0));
    assert_eq!(value(&st, face(B, 5), "normal.w"), None);
    assert_eq!(value(&st, edge, "normal.x"), None);
    // Counts.
    assert_eq!(value(&st, face(A, 0), "vertices"), n(4.0, 0));
    assert_eq!(value(&st, ElementRef::Object(A), "vertices"), n(8.0, 0));
    assert_eq!(value(&st, edge, "vertices"), None);
    assert_eq!(value(&st, ElementRef::Object(A), "faces"), n(6.0, 0));
    assert_eq!(value(&st, face(A, 0), "faces"), None);
    assert_eq!(value(&st, face(A, 0), "colour"), None);
    // A missing element has no properties.
    assert_eq!(
        value(&st, face(A, 99), "kind"),
        Some(Value::Str("face".into()))
    );
    assert_eq!(value(&st, face(A, 99), "area"), None);
    assert_eq!(value(&st, ElementRef::Object(Id(999)), "kind"), None);
}

#[test]
fn descriptive_properties() {
    let st = doc();
    let tags = |e| match value(&st, e, "tags") {
        Some(Value::Strs(mut v)) => {
            v.sort();
            v
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(tags(ElementRef::Object(B)), vec!["Hidden", "Red"]);
    assert_eq!(
        tags(ElementRef::Face { body: B, f: 0 }),
        vec!["Hidden", "Red"]
    );
    assert!(tags(ElementRef::Object(A)).is_empty());
    assert_eq!(
        value(&st, ElementRef::Object(B), "tag"),
        value(&st, ElementRef::Object(B), "tags")
    );
    assert_eq!(
        value(&st, ElementRef::Object(A), "material"),
        Some(Value::Str(String::new()))
    );
    let name = |e| value(&st, e, "name");
    assert_eq!(name(ElementRef::Object(B)), Some(Value::Str("Tall".into())));
    assert_eq!(
        name(ElementRef::Tag(Id(500))),
        Some(Value::Str("Red".into()))
    );
    assert_eq!(
        name(ElementRef::Set(Id(600))),
        Some(Value::Str("Picks".into()))
    );
    assert_eq!(
        name(ElementRef::Plane(FLOOR_PLAN)),
        Some(Value::Str("Floor plan".into()))
    );
    assert_eq!(name(ElementRef::Face { body: A, f: 0 }), None);
    let flag = |e, p| value(&st, e, p);
    assert_eq!(
        flag(ElementRef::Object(A), "visible"),
        Some(Value::Bool(true))
    );
    assert_eq!(
        flag(ElementRef::Object(B), "visible"),
        Some(Value::Bool(false))
    );
    assert_eq!(
        flag(ElementRef::Vertex { body: B, v: 0 }, "visible"),
        Some(Value::Bool(false))
    );
    assert_eq!(
        flag(ElementRef::Tag(Id(501)), "visible"),
        Some(Value::Bool(true))
    );
    assert_eq!(
        flag(ElementRef::Object(A), "locked"),
        Some(Value::Bool(false))
    );
    assert_eq!(
        flag(ElementRef::Object(B), "locked"),
        Some(Value::Bool(true))
    );
    assert_eq!(
        flag(ElementRef::Tag(Id(500)), "locked"),
        Some(Value::Bool(false))
    );
    // `tags` names the tag kind too: as a prefix it would need more parts.
    assert_eq!(value(&st, ElementRef::Object(B), "tag.name"), None);
    assert_eq!(
        value(&st, ElementRef::Tag(Id(500)), "tag.name"),
        Some(Value::Str("Red".into()))
    );
}

#[test]
fn operands_of_comparisons() {
    let st = doc();
    let ctx = Ctx { st: &st };
    let e = ElementRef::Object(A);
    let o = |x: Operand| ctx.operand(&e, &x);
    assert_eq!(o(Operand::Prop("true".into())), Some(Value::Bool(true)));
    assert_eq!(o(Operand::Prop("false".into())), Some(Value::Bool(false)));
    assert_eq!(o(Operand::Prop("faces".into())), n(6.0, 0));
    assert_eq!(o(Operand::Num(2.0, None)), n(2.0, -1));
    assert_eq!(o(Operand::Num(2.0, Some(2))), n(2.0, 2));
    assert_eq!(o(Operand::Str("x".into())), Some(Value::Str("x".into())));
}

fn eval(st: &DocumentState, e: ElementRef, text: &str) -> bool {
    Ctx { st }.eval(&e, &parse(text).unwrap())
}

#[test]
fn evaluation_of_logic() {
    let st = doc();
    let a = ElementRef::Object(A);
    assert!(eval(&st, a, "visible"));
    assert!(!eval(&st, a, "locked"));
    assert!(!eval(&st, a, "faces"));
    assert!(!eval(&st, a, "nothing"));
    assert!(eval(&st, a, "not locked"));
    assert!(!eval(&st, a, "not visible"));
    assert!(eval(&st, a, "visible and not locked"));
    assert!(!eval(&st, a, "visible and locked"));
    assert!(!eval(&st, a, "locked and visible"));
    assert!(eval(&st, a, "locked or visible"));
    assert!(eval(&st, a, "visible or locked"));
    assert!(!eval(&st, a, "locked or not visible"));
    assert!(eval(&st, a, "visible == true"));
    assert!(eval(&st, a, "locked == false"));
    assert!(eval(&st, a, "visible != false"));
    assert!(!eval(&st, a, "nothing == 1"));
    assert!(!eval(&st, a, "1 == nothing"));
}

#[test]
fn numbers_compare_within_a_relative_tolerance() {
    let mm = Unit::Millimetre;
    let c = |x: f64, o: &str, y: f64| compare(Value::Num(x, 1), o, Value::Num(y, 1), mm);
    for (x, y, lt, le, gt, ge, eq) in [
        // Clearly apart.
        (1.0, 2.0, true, true, false, false, false),
        (2.0, 1.0, false, false, true, true, false),
        // Within 1e-9 (absolute below 1, relative above).
        (1.0, 1.0 + 5e-10, false, true, false, true, true),
        (1.0 + 5e-10, 1.0, false, true, false, true, true),
        (1000.0, 1000.0 + 5e-7, false, true, false, true, true),
        (1000.0 + 5e-7, 1000.0, false, true, false, true, true),
        // Just outside.
        (1000.0, 1000.0 + 2e-6, true, true, false, false, false),
        (1000.0 + 2e-6, 1000.0, false, false, true, true, false),
        (-1000.0, -1000.0 + 2e-6, true, true, false, false, false),
        (1.0, 1.5, true, true, false, false, false),
        (1.5, 1.0, false, false, true, true, false),
    ] {
        assert_eq!(c(x, "<", y), lt, "{x} < {y}");
        assert_eq!(c(x, "<=", y), le, "{x} <= {y}");
        assert_eq!(c(x, ">", y), gt, "{x} > {y}");
        assert_eq!(c(x, ">=", y), ge, "{x} >= {y}");
        assert_eq!(c(x, "==", y), eq, "{x} == {y}");
        assert_eq!(c(x, "!=", y), !eq, "{x} != {y}");
    }
    assert!(!c(1.0, "and", 1.0));
    // Exactly the tolerance apart (1e-9 below 1): still equal, so neither smaller nor larger.
    assert!(!c(0.0, "<", 1e-9));
    assert!(!c(1e-9, ">", 0.0));
    assert!(!c(1e-9, "!=", 0.0));
    assert!(c(1e-9, "==", 0.0));
}

#[test]
fn numbers_without_a_unit_are_in_the_document_unit() {
    let cm = Unit::Centimetre;
    let c = |a: Value, o: &str, b: Value| compare(a, o, b, cm);
    let lone = |v| Value::Num(v, -1);
    // 20 mm against "3" (cm): 20 < 30.
    assert!(c(Value::Num(20.0, 1), "<", lone(3.0)));
    assert!(c(lone(3.0), ">", Value::Num(20.0, 1)));
    // An area of 200 mm² against "3" (cm²): 200 < 300, while 3 cm would be 30 mm.
    assert!(c(Value::Num(200.0, 2), "<", lone(3.0)));
    assert!(c(lone(3.0), ">", Value::Num(200.0, 2)));
    // Numbers with a unit are already in mm.
    assert!(c(Value::Num(20.0, 1), ">", Value::Num(3.0, 1)));
    // Only a bare number takes the document unit: a length against a count stays in mm.
    assert!(c(Value::Num(20.0, 1), ">", Value::Num(3.0, 0)));
    assert!(c(Value::Num(3.0, 0), "<", Value::Num(20.0, 1)));
    // Counts have no unit.
    assert!(c(Value::Num(6.0, 0), "==", lone(6.0)));
    assert!(c(lone(6.0), "==", Value::Num(6.0, 0)));
    // Two bare numbers stay as they are.
    assert!(c(lone(6.0), "==", lone(6.0)));
    assert!(c(lone(2.0), "<", lone(3.0)));
}

#[test]
fn texts_lists_and_flags_compare_by_equality() {
    let mm = Unit::Millimetre;
    let s = |v: &str| Value::Str(v.into());
    let l = |v: &[&str]| Value::Strs(v.iter().map(|x| x.to_string()).collect());
    assert!(compare(s("Red"), "==", s("red"), mm));
    assert!(!compare(s("Red"), "!=", s("RED"), mm));
    assert!(compare(s("Red"), "!=", s("Blue"), mm));
    assert!(!compare(s("Red"), "==", s("Blue"), mm));
    assert!(!compare(s("a"), "<", s("b"), mm));
    assert!(compare(l(&["Red", "Blue"]), "==", s("blue"), mm));
    assert!(compare(s("blue"), "==", l(&["Red", "Blue"]), mm));
    assert!(!compare(l(&["Red"]), "==", s("blue"), mm));
    assert!(compare(l(&["Red"]), "!=", s("blue"), mm));
    assert!(!compare(l(&["Blue"]), "!=", s("blue"), mm));
    assert!(!compare(l(&["Blue"]), "<", s("blue"), mm));
    let b = Value::Bool;
    assert!(compare(b(true), "==", b(true), mm));
    assert!(!compare(b(true), "==", b(false), mm));
    assert!(compare(b(true), "!=", b(false), mm));
    assert!(!compare(b(false), "!=", b(false), mm));
    assert!(!compare(b(true), "<", b(true), mm));
    // Different types never match.
    assert!(!compare(b(true), "==", s("true"), mm));
    assert!(!compare(Value::Num(1.0, 0), "==", s("1"), mm));
    assert!(!compare(Value::Num(1.0, 0), "!=", b(true), mm));
}

#[test]
fn queries_search_the_kinds_they_name() {
    let st = doc();
    let any = Filter::default();
    let q = |text: &str| select(&st, text, &any).unwrap();
    // A kind prefix narrows the search to that kind.
    let small = q("face.area < 150");
    assert_eq!(small.len(), 6);
    assert!(
        small
            .iter()
            .all(|e| matches!(e, ElementRef::Face { body, .. } if *body == A))
    );
    // B's faces: 200, 300 and 600 mm².
    assert_eq!(q("face.area == 300").len(), 2);
    assert_eq!(q("face.area >= 300 and face.area <= 600").len(), 4);
    // `kind == "edge"` narrows it too; other comparisons with `kind` do not.
    assert_eq!(q("kind == \"edge\"").len(), 24);
    assert_eq!(q("kind != \"edge\"").len(), 16 + 12 + 2);
    // Nothing named: vertices, edges, faces and top-level objects.
    assert_eq!(q("visible").len(), 8 + 12 + 6 + 1);
    assert_eq!(
        q("name == \"Tall\""),
        [ElementRef::Object(B)].into_iter().collect()
    );
    // A filter narrows it further.
    assert_eq!(
        select(&st, "visible", &Filter::of([Kind::Body])).unwrap(),
        [ElementRef::Object(A)].into_iter().collect()
    );
    assert!(
        select(&st, "face.area < 150", &Filter::of([Kind::Edge]))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        select(&st, "tags == \"Red\"", &Filter::of([Kind::Vertex]))
            .unwrap()
            .len(),
        8
    );
    assert!(select(&st, "(", &any).is_err());
}

#[test]
fn kinds_named_in_a_query() {
    let kinds = |text: &str| {
        let mut out = BTreeSet::new();
        kinds_in(&parse(text).unwrap(), &mut out);
        out
    };
    assert_eq!(kinds("face.area < 1"), [Kind::Face].into_iter().collect());
    assert_eq!(kinds("1 < edge.length"), [Kind::Edge].into_iter().collect());
    assert_eq!(
        kinds("not (face.area < 1 or vertex.x > 2) and kind == \"body\""),
        [Kind::Vertex, Kind::Face, Kind::Body].into_iter().collect()
    );
    assert!(kinds("kind != \"body\"").is_empty());
    assert!(kinds("name == \"body\"").is_empty());
    assert!(kinds("face == 1").is_empty());
    assert!(kinds("visible").is_empty());
    assert!(kinds("colour.x < 1").is_empty());
}
