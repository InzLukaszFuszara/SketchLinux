// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selection queries (ROADMAP §3.4), e.g. `face.area < 1 mm² and material == "Red PLA"`.
//!
//! A small, safe language: comparisons of element properties with numbers (with units),
//! strings and booleans, combined with `and`, `or`, `not` and parentheses. The grammar is
//! documented in `docs/selection-queries.md`.

use std::collections::BTreeSet;

use glam::DVec3;
use sketch_core::Unit;

use crate::model::{DocumentState, ElementRef, Kind};
use crate::pick;
use crate::selection::Filter;

/// A query that could not be read.
#[derive(Debug, Clone, PartialEq)]
pub struct QueryError {
    /// English message (translation id).
    pub message: &'static str,
    /// Character column (0-based) where reading failed.
    pub column: usize,
}

impl QueryError {
    /// English message, also used as the translation message id.
    pub fn message_id(&self) -> &'static str {
        self.message
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Num(f64, Option<i32>),
    Str(String),
    Op(&'static str),
    LParen,
    RParen,
}

fn err(message: &'static str, column: usize) -> QueryError {
    QueryError { message, column }
}

/// Length unit symbols in queries and their size in mm.
fn unit_mm(sym: &str) -> Option<f64> {
    let u = match sym {
        "\"" | "″" => Unit::Inch,
        "'" | "′" => Unit::Foot,
        s => Unit::from_symbol(s)?,
    };
    Some(u.mm_per_unit())
}

fn lex(text: &str) -> Result<Vec<(Tok, usize)>, QueryError> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    // Every pass consumes at least one character. The bound and the index-only inner scans keep
    // a broken step (as a mutation test makes) from growing memory without end.
    for _ in 0..chars.len() {
        if i >= chars.len() {
            break;
        }
        let c = chars[i];
        let start = i;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // A minus right before a number, where no value precedes it, is the number's sign.
        let starts_value = !matches!(
            out.last(),
            Some((Tok::Num(..) | Tok::Ident(_) | Tok::Str(_) | Tok::RParen, _))
        );
        let negative = c == '-'
            && starts_value
            && chars
                .get(i + 1)
                .is_some_and(|d| d.is_ascii_digit() || *d == '.');
        if negative {
            i += 1;
        }
        let c = chars[i];
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let begin = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || ((chars[i] == '.' || chars[i] == ',')
                        && chars.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
            let digits = chars[begin..i]
                .iter()
                .map(|&d| if d == ',' { '.' } else { d });
            let s: String = negative.then_some('-').into_iter().chain(digits).collect();
            let mut value: f64 = s.parse().map_err(|_| err("Not a number", start))?;
            // Optional unit with a power: mm, cm², in^2, ".
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            let mut k = j;
            if k < chars.len() && matches!(chars[k], '"' | '\'' | '″' | '′') {
                k += 1;
            } else {
                while k < chars.len() && chars[k].is_ascii_alphabetic() {
                    k += 1;
                }
            }
            let sym: String = chars[j..k].iter().collect();
            let mut dim = None;
            if let Some(mm) = unit_mm(&sym) {
                let mut power = 1;
                if k < chars.len() && matches!(chars[k], '²' | '³') {
                    power = if chars[k] == '²' { 2 } else { 3 };
                    k += 1;
                } else if k + 1 < chars.len() && chars[k] == '^' && chars[k + 1].is_ascii_digit() {
                    power = chars[k + 1].to_digit(10).unwrap_or(1) as i32;
                    k += 2;
                }
                value *= mm.powi(power);
                dim = Some(power);
                i = k;
            }
            out.push((Tok::Num(value, dim), start));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            while i < chars.len()
                && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '.')
            {
                i += 1;
            }
            let lower = chars[start..i].iter().collect::<String>().to_lowercase();
            let tok = match lower.as_str() {
                "and" => Tok::Op("and"),
                "or" => Tok::Op("or"),
                "not" => Tok::Op("not"),
                _ => Tok::Ident(lower),
            };
            out.push((tok, start));
            continue;
        }
        if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                i += 1;
            }
            if i >= chars.len() {
                return Err(err("The text in quotes is not closed", start));
            }
            let s = chars[start + 1..i].iter().collect();
            i += 1;
            out.push((Tok::Str(s), start));
            continue;
        }
        let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
        let (tok, len) = match two.as_str() {
            "<=" => (Tok::Op("<="), 2),
            ">=" => (Tok::Op(">="), 2),
            "==" => (Tok::Op("=="), 2),
            "!=" => (Tok::Op("!="), 2),
            "&&" => (Tok::Op("and"), 2),
            "||" => (Tok::Op("or"), 2),
            _ => match c {
                '<' => (Tok::Op("<"), 1),
                '>' => (Tok::Op(">"), 1),
                '=' => (Tok::Op("=="), 1),
                '≤' => (Tok::Op("<="), 1),
                '≥' => (Tok::Op(">="), 1),
                '≠' => (Tok::Op("!="), 1),
                '!' => (Tok::Op("not"), 1),
                '(' => (Tok::LParen, 1),
                ')' => (Tok::RParen, 1),
                _ => return Err(err("Unexpected character in the query", start)),
            },
        };
        out.push((tok, start));
        i += len;
    }
    Ok(out)
}

/// Parsed query.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Both.
    And(Box<Expr>, Box<Expr>),
    /// Either.
    Or(Box<Expr>, Box<Expr>),
    /// Negation.
    Not(Box<Expr>),
    /// A comparison.
    Cmp(Operand, &'static str, Operand),
    /// A boolean property on its own (e.g. `visible`).
    Truthy(Operand),
}

/// One side of a comparison.
#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    /// A property path, e.g. `face.area`.
    Prop(String),
    /// A number in mm^dim (`None`: no unit given).
    Num(f64, Option<i32>),
    /// A string.
    Str(String),
}

struct Parser {
    toks: Vec<(Tok, usize)>,
    pos: usize,
    len: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.0)
    }
    fn col(&self) -> usize {
        self.toks.get(self.pos).map_or(self.len, |t| t.1)
    }
    fn or(&mut self) -> Result<Expr, QueryError> {
        let mut e = self.and()?;
        // Each pass takes a token, so there are never more passes than tokens.
        for _ in 0..self.toks.len() {
            if self.peek() != Some(&Tok::Op("or")) {
                break;
            }
            self.pos += 1;
            e = Expr::Or(Box::new(e), Box::new(self.and()?));
        }
        Ok(e)
    }
    fn and(&mut self) -> Result<Expr, QueryError> {
        let mut e = self.not()?;
        // Each pass takes a token, so there are never more passes than tokens.
        for _ in 0..self.toks.len() {
            if self.peek() != Some(&Tok::Op("and")) {
                break;
            }
            self.pos += 1;
            e = Expr::And(Box::new(e), Box::new(self.not()?));
        }
        Ok(e)
    }
    fn not(&mut self) -> Result<Expr, QueryError> {
        if self.peek() == Some(&Tok::Op("not")) {
            self.pos += 1;
            return Ok(Expr::Not(Box::new(self.not()?)));
        }
        if self.peek() == Some(&Tok::LParen) {
            self.pos += 1;
            let e = self.or()?;
            if self.peek() != Some(&Tok::RParen) {
                return Err(err("A closing parenthesis is missing", self.col()));
            }
            self.pos += 1;
            return Ok(e);
        }
        let left = self.operand()?;
        match self.peek() {
            Some(Tok::Op(op)) if !matches!(*op, "and" | "or" | "not") => {
                let op = *op;
                self.pos += 1;
                let right = self.operand()?;
                Ok(Expr::Cmp(left, op, right))
            }
            _ => match left {
                Operand::Prop(_) => Ok(Expr::Truthy(left)),
                _ => Err(err("A comparison is missing", self.col())),
            },
        }
    }
    fn operand(&mut self) -> Result<Operand, QueryError> {
        let col = self.col();
        let t = self
            .toks
            .get(self.pos)
            .map(|t| t.0.clone())
            .ok_or(err("The query ends too early", col))?;
        self.pos += 1;
        Ok(match t {
            Tok::Ident(s) => Operand::Prop(s),
            Tok::Num(v, d) => Operand::Num(v, d),
            Tok::Str(s) => Operand::Str(s),
            _ => return Err(err("A property or value is expected", col)),
        })
    }
}

/// Parses a query.
pub fn parse(text: &str) -> Result<Expr, QueryError> {
    let toks = lex(text)?;
    if toks.is_empty() {
        return Err(err("The query is empty", 0));
    }
    let mut p = Parser {
        toks,
        pos: 0,
        len: text.chars().count(),
    };
    let e = p.or()?;
    if p.pos < p.toks.len() {
        return Err(err("Unexpected text after the query", p.col()));
    }
    Ok(e)
}

/// Kinds named as prefixes (`face.area`) or compared with `kind == "edge"`.
fn kinds_in(e: &Expr, out: &mut BTreeSet<Kind>) {
    match e {
        Expr::And(a, b) | Expr::Or(a, b) => {
            kinds_in(a, out);
            kinds_in(b, out);
        }
        Expr::Not(a) => kinds_in(a, out),
        Expr::Cmp(l, op, r) => {
            for o in [l, r] {
                if let Operand::Prop(p) = o
                    && let Some(k) = p.split('.').next().and_then(Kind::parse)
                    && p.contains('.')
                {
                    out.insert(k);
                }
            }
            if *op == "=="
                && let (Operand::Prop(p), Operand::Str(s)) = (l, r)
                && p == "kind"
            {
                out.extend(Kind::parse(s));
            }
        }
        Expr::Truthy(_) => {}
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Num(f64, i32),
    Str(String),
    Strs(Vec<String>),
    Bool(bool),
}

struct Ctx<'a> {
    st: &'a DocumentState,
}

impl Ctx<'_> {
    fn points(&self, e: &ElementRef) -> Vec<DVec3> {
        let st = self.st;
        match *e {
            ElementRef::Vertex { body, v } => st
                .mesh(body)
                .and_then(|m| m.position(v))
                .map(|p| vec![st.world_transform(body).transform_point3(p)])
                .unwrap_or_default(),
            ElementRef::Edge { body, a, b } => {
                let t = st.world_transform(body);
                st.mesh(body)
                    .map(|m| {
                        [a, b]
                            .iter()
                            .filter_map(|v| m.position(*v))
                            .map(|p| t.transform_point3(p))
                            .collect()
                    })
                    .unwrap_or_default()
            }
            ElementRef::Face { body, f } => {
                let t = st.world_transform(body);
                st.mesh(body)
                    .and_then(|m| {
                        let idx = m.vertex_index();
                        m.face(f).map(|face| {
                            m.face_points(face, &idx)
                                .into_iter()
                                .map(|p| t.transform_point3(p))
                                .collect()
                        })
                    })
                    .unwrap_or_default()
            }
            ElementRef::Object(id) => pick::object_polygons(st, id)
                .into_iter()
                .flatten()
                .collect(),
            _ => Vec::new(),
        }
    }

    fn owner(e: &ElementRef) -> Option<crate::model::Id> {
        match e {
            ElementRef::Object(id) => Some(*id),
            other => other.body(),
        }
    }

    fn prop(&self, e: &ElementRef, path: &str) -> Option<Value> {
        let st = self.st;
        let kind = st.kind_of(e)?;
        let mut parts: Vec<&str> = path.split('.').collect();
        if parts.len() > 1
            && let Some(k) = Kind::parse(parts[0])
        {
            if k != kind {
                return None;
            }
            parts.remove(0);
        }
        let centre = || {
            let pts = self.points(e);
            (!pts.is_empty()).then(|| pts.iter().sum::<DVec3>() / pts.len() as f64)
        };
        Some(match parts.as_slice() {
            ["kind"] => Value::Str(kind.name().into()),
            ["area"] => Value::Num(
                match kind {
                    Kind::Face => pick::size_of(st, e)?,
                    _ => return None,
                },
                2,
            ),
            ["length"] => Value::Num(
                match kind {
                    Kind::Edge => pick::size_of(st, e)?,
                    _ => return None,
                },
                1,
            ),
            ["size"] => Value::Num(
                pick::size_of(st, e)?,
                if kind == Kind::Face { 2 } else { 1 },
            ),
            ["x"] => Value::Num(centre()?.x, 1),
            ["y"] => Value::Num(centre()?.y, 1),
            ["z"] => Value::Num(centre()?.z, 1),
            ["normal", axis] => {
                let ElementRef::Face { body, f } = *e else {
                    return None;
                };
                let m = st.mesh(body)?;
                let n = st.world_transform(body).matrix3.inverse().transpose()
                    * m.face_normal(m.face(f)?, &m.vertex_index());
                let n = n.normalize_or_zero();
                Value::Num(
                    match *axis {
                        "x" => n.x,
                        "y" => n.y,
                        "z" => n.z,
                        _ => return None,
                    },
                    0,
                )
            }
            ["vertices"] => Value::Num(
                match *e {
                    ElementRef::Face { body, f } => st.mesh(body)?.face(f)?.verts.len() as f64,
                    ElementRef::Object(id) => st.mesh(id)?.vertices.len() as f64,
                    _ => return None,
                },
                0,
            ),
            ["faces"] => Value::Num(
                st.mesh(Self::owner(e).filter(|_| kind == Kind::Body)?)?
                    .faces
                    .len() as f64,
                0,
            ),
            ["tag"] | ["tags"] => Value::Strs(
                Self::owner(e)
                    .map(|o| st.effective_tags(o))
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|t| st.tags.get(t).map(|t| t.name.clone()))
                    .collect(),
            ),
            ["material"] => Value::Str(String::new()),
            ["name"] => Value::Str(match *e {
                ElementRef::Object(id) => st.objects.get(&id)?.name.clone(),
                ElementRef::Tag(id) => st.tags.get(&id)?.name.clone(),
                ElementRef::Set(id) => st.sets.get(&id)?.name.clone(),
                ElementRef::Plane(id) => st.planes.get(&id)?.name.clone(),
                _ => return None,
            }),
            ["visible"] => Value::Bool(Self::owner(e).is_none_or(|o| st.is_visible(o))),
            ["locked"] => Value::Bool(Self::owner(e).is_some_and(|o| st.is_locked(o))),
            _ => return None,
        })
    }

    fn operand(&self, e: &ElementRef, o: &Operand) -> Option<Value> {
        match o {
            Operand::Prop(p) => match p.as_str() {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => self.prop(e, p),
            },
            Operand::Num(v, d) => Some(Value::Num(*v, d.unwrap_or(-1))),
            Operand::Str(s) => Some(Value::Str(s.clone())),
        }
    }

    fn eval(&self, e: &ElementRef, x: &Expr) -> bool {
        match x {
            Expr::And(a, b) => self.eval(e, a) && self.eval(e, b),
            Expr::Or(a, b) => self.eval(e, a) || self.eval(e, b),
            Expr::Not(a) => !self.eval(e, a),
            Expr::Truthy(o) => matches!(self.operand(e, o), Some(Value::Bool(true))),
            Expr::Cmp(l, op, r) => {
                let (Some(a), Some(b)) = (self.operand(e, l), self.operand(e, r)) else {
                    return false;
                };
                compare(a, op, b, self.st.unit)
            }
        }
    }
}

fn compare(a: Value, op: &str, b: Value, unit: Unit) -> bool {
    // A number without a unit is in the document's unit, raised to the property's power.
    let scale = |v: f64, d: i32, other: i32| {
        if d == -1 && other >= 1 {
            v * unit.mm_per_unit().powi(other)
        } else {
            v
        }
    };
    match (a, b) {
        (Value::Num(x, dx), Value::Num(y, dy)) => {
            let (x, y) = (scale(x, dx, dy), scale(y, dy, dx));
            let eps = 1e-9 * x.abs().max(y.abs()).max(1.0);
            match op {
                "<" => x < y - eps,
                "<=" => x <= y + eps,
                ">" => x > y + eps,
                ">=" => x >= y - eps,
                "==" => (x - y).abs() <= eps,
                "!=" => (x - y).abs() > eps,
                _ => false,
            }
        }
        (Value::Str(x), Value::Str(y)) => match op {
            "==" => x.eq_ignore_ascii_case(&y),
            "!=" => !x.eq_ignore_ascii_case(&y),
            _ => false,
        },
        (Value::Strs(xs), Value::Str(y)) | (Value::Str(y), Value::Strs(xs)) => {
            let has = xs.iter().any(|x| x.eq_ignore_ascii_case(&y));
            match op {
                "==" => has,
                "!=" => !has,
                _ => false,
            }
        }
        (Value::Bool(x), Value::Bool(y)) => match op {
            "==" => x == y,
            "!=" => x != y,
            _ => false,
        },
        _ => false,
    }
}

/// Elements matching a query among those the filter allows (kinds named in the query narrow
/// the search; without any, vertices, edges, faces and top-level objects are searched).
pub fn select(
    st: &DocumentState,
    text: &str,
    filter: &Filter,
) -> Result<BTreeSet<ElementRef>, QueryError> {
    let expr = parse(text)?;
    let mut kinds = BTreeSet::new();
    kinds_in(&expr, &mut kinds);
    if kinds.is_empty() {
        kinds = if filter.0.is_empty() {
            [
                Kind::Vertex,
                Kind::Edge,
                Kind::Face,
                Kind::Body,
                Kind::Group,
                Kind::Instance,
            ]
            .into_iter()
            .collect()
        } else {
            filter.0.clone()
        };
    }
    let kinds: Vec<Kind> = kinds.into_iter().filter(|k| filter.allows(*k)).collect();
    let candidates = pick::all(st, &Filter::of(kinds), &BTreeSet::new());
    let ctx = Ctx { st };
    Ok(candidates
        .into_iter()
        .filter(|e| ctx.eval(e, &expr))
        .collect())
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_units_powers_and_the_decimal_comma() {
        assert_eq!(
            parse("face.area < 1 cm²").unwrap(),
            Expr::Cmp(
                Operand::Prop("face.area".into()),
                "<",
                Operand::Num(100.0, Some(2))
            )
        );
        assert_eq!(
            parse("length >= 2,5 mm").unwrap(),
            Expr::Cmp(
                Operand::Prop("length".into()),
                ">=",
                Operand::Num(2.5, Some(1))
            )
        );
        assert_eq!(
            parse("edge.length > 1\"").unwrap(),
            Expr::Cmp(
                Operand::Prop("edge.length".into()),
                ">",
                Operand::Num(25.4, Some(1))
            )
        );
        assert!(matches!(
            parse("a < 1 and (b > 2 or not c == \"x\")"),
            Ok(Expr::And(..))
        ));
    }

    #[test]
    fn errors_point_at_the_column() {
        assert_eq!(parse("area < ").unwrap_err().column, 7);
        assert_eq!(
            parse("(area < 1").unwrap_err().message,
            "A closing parenthesis is missing"
        );
        assert_eq!(parse("area < 1 }").unwrap_err().column, 9);
        assert_eq!(parse("name == \"x").unwrap_err().column, 8);
    }
}
