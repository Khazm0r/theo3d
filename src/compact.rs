//! Small, bounded command grammar. No recursion, file access or dynamic execution.
use crate::diagnostic::{Diagnostic, Result};
use crate::model::{Bevel, Combine, MAX_OPS, Plan, Program, Source, real};
use serde_json::json;
use std::collections::BTreeMap;
use theo_geom::BooleanOp;
use theo_geom::{Assembly, GeometryError, Instance, Primitive, Transform, Vec3, rotated};
use theo_io::{MAX_PARTS, valid_id};

#[derive(Clone)]
struct Template {
    generator: Generator,
    splits: Vec<[u32; 2]>,
    bevel: Option<Bevel>,
    ops: Vec<Transform>,
}

#[derive(Clone, Copy)]
enum Generator {
    Single(Primitive),
    Group(Assembly),
}

impl Generator {
    fn expand(self) -> std::result::Result<Vec<Instance>, GeometryError> {
        match self {
            Self::Single(shape) => {
                shape.size()?;
                Ok(vec![Instance::new(shape)])
            }
            Self::Group(assembly) => assembly.expand(),
        }
    }
}

#[derive(Clone, Copy)]
enum Step {
    Translate(Vec3),
    Rotate(Vec3),
    Radial,
    Mirror(usize),
    /// Move copies around a circle and keep their orientation. The first
    /// copy sits at the offset, so unlike the others it is moved as well.
    Upright {
        turn: Vec3,
        offset: Vec3,
    },
}

impl Step {
    fn at(self, i: usize, count: usize) -> Transform {
        let f = i as f64;
        match self {
            Self::Translate(v) => Transform::Translate(v * f),
            Self::Rotate(v) => Transform::Rotate(v * f),
            Self::Radial => Transform::Rotate(Vec3::Z * (360.0 * f / count as f64)),
            Self::Mirror(axis) => {
                let mut factors = Vec3::ONE;
                factors[axis] = -1.;
                Transform::Scale(factors)
            }
            Self::Upright { turn, offset } => Transform::Translate(rotated(offset, turn * f)),
        }
    }
}

/// Cartesian product of bounded patterns. The first pattern varies fastest.
/// A suffix such as !3@x1!2@y2 copies the entire row, including its pose.
#[derive(Default)]
struct Patterns {
    steps: Vec<(usize, Step)>,
}

impl Patterns {
    fn count(&self) -> usize {
        self.steps.iter().map(|(n, _)| n).product()
    }

    fn push(&mut self, n: usize, step: Step) -> Result<()> {
        // Both operands are bounded by MAX_PARTS. Since every n is at
        // least two, a legal product also bounds the length of the list.
        if self.count() * n > MAX_PARTS {
            return Err(Diagnostic::limit("parts", MAX_PARTS));
        }
        self.steps.push((n, step));
        Ok(())
    }

    fn apply(&self, mut index: usize, ops: &mut Vec<Transform>) {
        for &(n, step) in &self.steps {
            let i = index % n;
            if i != 0 || matches!(step, Step::Upright { .. }) {
                ops.push(step.at(i, n));
            }
            index /= n;
        }
    }
}

struct Cursor<'a> {
    text: &'a str,
    base: usize,
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }
    fn skip(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }
    fn at(&self) -> usize {
        self.base + self.pos
    }
    fn take(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn name(&mut self) -> Result<&'a str> {
        self.skip();
        let start = self.pos;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            self.pos += 1;
        }
        let name = &self.text[start..self.pos];
        if !valid_id(name) {
            return Err(Diagnostic::syntax(self.base + start, "id"));
        }
        self.skip();
        Ok(name)
    }

    fn number(&mut self) -> Result<f64> {
        let start = self.pos;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.pos += 1;
        }
        self.digits();
        if self.take(b'.') {
            self.digits();
        }
        if self.take(b'e') || self.take(b'E') {
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            self.digits();
        }
        let raw = &self.text[start..self.pos];
        real(raw).ok_or_else(|| Diagnostic::syntax(self.base + start, "representable number"))
    }

    fn digits(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
    }

    fn args(&mut self) -> Result<(Vec<f64>, [bool; 8])> {
        let mut values = Vec::new();
        let mut integers = [false; 8];
        loop {
            let previous = self.pos;
            self.skip();
            if !matches!(self.peek(), Some(b'0'..=b'9' | b'+' | b'-' | b'.')) {
                break;
            }
            if self.pos == previous && !values.is_empty() {
                return Err(Diagnostic::syntax(self.at(), "space between numbers"));
            }
            if values.len() == 8 {
                return Err(Diagnostic::syntax(self.at(), "at most 8 arguments"));
            }
            let start = self.pos;
            let value = self.number()?;
            integers[values.len()] = self.text[start..self.pos]
                .bytes()
                .all(|b| b.is_ascii_digit());
            values.push(value);
        }
        Ok((values, integers))
    }

    fn generator(&mut self) -> Result<Generator> {
        let at = self.at();
        let group = ["deck", "rail", "wheel", "axle"]
            .into_iter()
            .find(|word| self.text[self.pos..].starts_with(word));
        let key = match (group, self.peek()) {
            (Some(word), _) => {
                self.pos += word.len();
                0
            }
            (None, Some(k @ (b'b' | b'c' | b'k' | b's' | b'i' | b'a' | b't' | b'p'))) => {
                self.pos += 1;
                k
            }
            _ => return Err(Diagnostic::syntax(at, "shape or $name")),
        };
        let (v, integers) = self.args()?;
        let get = |i: usize, default: f64| v.get(i).copied().unwrap_or(default);
        let count = |i: usize, default: u32| {
            let x = get(i, f64::from(default));
            if (i < v.len() && !integers[i]) || !(0.0..=u32::MAX as f64).contains(&x) {
                return Err(Diagnostic::syntax(at, "integer count"));
            }
            Ok(x as u32)
        };
        if let Some(word) = group {
            let group = match word {
                "deck" if v.len() <= 7 => Assembly::Deck {
                    width: get(0, 2.),
                    height: get(1, 1.),
                    thickness: get(2, 0.1),
                    radius: get(3, 0.05),
                    inset: get(4, 0.1),
                    depth: get(5, get(0, 2.)),
                    segments: count(6, 32)?,
                },
                "rail" => Assembly::Rail {
                    count: count(0, 4)?,
                    radius: get(1, 0.1),
                    height: get(2, 1.),
                    thickness: get(3, 0.1),
                    pitch: get(4, 1.),
                    depth: get(5, get(4, 1.)),
                    margin: get(6, get(4, 1.)),
                    segments: count(7, 32)?,
                },
                "wheel" => {
                    let outer = get(0, 1.);
                    let thickness = get(1, outer * 0.25);
                    Assembly::Wheel {
                        outer,
                        thickness,
                        width: get(2, thickness * 0.25),
                        spokes: count(3, 8)?,
                        hub: get(4, outer * 0.25),
                        inner: get(5, outer - thickness),
                        depth: get(6, thickness * 0.5),
                        segments: count(7, 32)?,
                    }
                }
                "axle" if v.len() <= 6 => Assembly::Axle {
                    radius: get(0, 0.5),
                    length: get(1, 4.),
                    outer: get(2, 1.),
                    thickness: get(3, 0.25),
                    inset: get(4, get(3, 0.25) * 0.5),
                    segments: count(5, 32)?,
                },
                _ => return Err(Diagnostic::syntax(at, "fewer arguments")),
            };
            return Ok(Generator::Group(group));
        }
        if v.len() > 4 {
            return Err(Diagnostic::syntax(at, "at most 4 arguments"));
        }
        use Primitive::*;
        let primitive = match key {
            b'b' => Cuboid {
                size: match v.as_slice() {
                    [] => Vec3::ONE,
                    [s] => Vec3::splat(*s),
                    [x, y, z] => Vec3::new(*x, *y, *z),
                    _ => return Err(Diagnostic::syntax(at, "b [side] or b X Y Z")),
                },
            },
            b'c' if v.len() <= 3 => Cylinder {
                radius: get(0, 1.),
                height: get(1, 2.),
                segments: count(2, 32)?,
            },
            b'k' => Cone {
                radius: get(0, 1.),
                height: get(1, 2.),
                top: get(2, 0.),
                segments: count(3, 32)?,
            },
            b's' if v.len() <= 3 => Sphere {
                radius: get(0, 1.),
                segments: count(1, 32)?,
                rings: count(2, 16)?,
            },
            b'i' if v.len() <= 2 => Icosphere {
                radius: get(0, 1.),
                level: count(1, 2)?,
            },
            b'a' => Capsule {
                radius: get(0, 1.),
                height: get(1, 4.),
                segments: count(2, 32)?,
                rings: count(3, 8)?,
            },
            b't' => Torus {
                major: get(0, 1.),
                minor: get(1, 0.25),
                segments: count(2, 48)?,
                rings: count(3, 12)?,
            },
            b'p' => Pipe {
                outer: get(0, 1.),
                inner: get(1, 0.75),
                height: get(2, 2.),
                segments: count(3, 32)?,
            },
            _ => return Err(Diagnostic::syntax(at, "fewer arguments")),
        };
        Ok(Generator::Single(primitive))
    }

    fn split(&mut self) -> Result<[u32; 2]> {
        let at = self.at();
        let (values, integers) = self.args()?;
        if values.len() != 2 || (0..2).any(|i| !integers[i] || values[i] > u32::MAX as f64) {
            return Err(Diagnostic::syntax(at, "two vertex indices"));
        }
        Ok([values[0] as u32, values[1] as u32])
    }

    fn bevel(&mut self) -> Result<Bevel> {
        let at = self.at();
        let (values, integers) = self.args()?;
        if values.len() != 3 || (0..2).any(|i| !integers[i] || values[i] > u32::MAX as f64) {
            return Err(Diagnostic::syntax(at, "two vertex indices and bevel width"));
        }
        Ok(Bevel(values[0] as u32, values[1] as u32, values[2]))
    }

    fn transform(&mut self) -> Result<Transform> {
        let at = self.at();
        let Some(key @ (b'@' | b'r' | b'*')) = self.peek() else {
            return Err(Diagnostic::syntax(at, "@ r * ! ~ ;"));
        };
        self.pos += 1;
        self.skip();
        let axis = match self.peek() {
            Some(c @ b'x'..=b'z') => {
                self.pos += 1;
                Some(usize::from(c - b'x'))
            }
            _ => None,
        };
        let v = match (axis, self.args()?.0.as_slice()) {
            (Some(i), [x]) => {
                let mut v = if key == b'*' { Vec3::ONE } else { Vec3::ZERO };
                v[i] = *x;
                v
            }
            (None, [x, y, z]) => Vec3::new(*x, *y, *z),
            (None, [x]) if key == b'*' => Vec3::splat(*x),
            (None, [x]) if key == b'r' => Vec3::Z * *x,
            _ => return Err(Diagnostic::syntax(at, "3 numbers or axis and number")),
        };
        match key {
            b'@' => Ok(Transform::Translate(v)),
            b'r' => Ok(Transform::Rotate(v)),
            _ if v.x == 0. || v.y == 0. || v.z == 0. => {
                Err(Diagnostic::syntax(at, "nonzero scale"))
            }
            _ => Ok(Transform::Scale(v)),
        }
    }

    fn repetition(&mut self) -> Result<(usize, Step)> {
        self.skip();
        let start = self.pos;
        self.digits();
        let count = self.text[start..self.pos]
            .parse::<usize>()
            .ok()
            .filter(|n| (2..=MAX_PARTS).contains(n))
            .ok_or_else(|| Diagnostic::syntax(self.base + start, "count 2..256"))?;
        self.skip();
        if self.take(b'^') {
            return Ok((count, self.upright(count)?));
        }
        let step = if matches!(self.peek(), Some(b'@' | b'r' | b'*')) {
            match self.transform()? {
                Transform::Translate(v) => Step::Translate(v),
                Transform::Rotate(v) => Step::Rotate(v),
                _ => {
                    return Err(Diagnostic::syntax(
                        self.base + start,
                        "@ or r for repeat step",
                    ));
                }
            }
        } else {
            Step::Radial
        };
        Ok((count, step))
    }

    /// The rest of !N^ry30@z5. Without an angle the copies fill a circle around
    /// Z. The marker keeps !N ry30@z5 an error, since that usually means
    /// someone wants to move the finished pattern.
    fn upright(&mut self, count: usize) -> Result<Step> {
        self.skip();
        let mut turn = Vec3::Z * (360.0 / count as f64);
        if self.peek() == Some(b'r') {
            if let Transform::Rotate(v) = self.transform()? {
                turn = v;
            }
        }
        let at = self.at();
        if self.peek() == Some(b'@') {
            if let Transform::Translate(offset) = self.transform()? {
                return Ok(Step::Upright { turn, offset });
            }
        }
        Err(Diagnostic::syntax(at, "@ offset for upright copies"))
    }

    fn patterns(&mut self) -> Result<Patterns> {
        let mut patterns = Patterns::default();
        while self.peek().is_some() {
            if self.take(b'!') {
                let (n, step) = self.repetition()?;
                patterns.push(n, step)?;
            } else if self.take(b'~') {
                let start = self.pos;
                let mut axes = [false; 3];
                while let Some(c @ b'x'..=b'z') = self.peek() {
                    let axis = usize::from(c - b'x');
                    if axes[axis] {
                        return Err(Diagnostic::syntax(self.at(), "distinct mirror axes"));
                    }
                    axes[axis] = true;
                    self.pos += 1;
                    patterns.push(2, Step::Mirror(axis))?;
                }
                if self.pos == start {
                    return Err(Diagnostic::syntax(self.at(), "x y or z"));
                }
                self.skip();
            } else {
                return Err(Diagnostic::syntax(self.at(), "! ~ or end"));
            }
        }
        Ok(patterns)
    }
}

pub fn parse(input: &str) -> Result<Program> {
    let mut defs = BTreeMap::<&str, Template>::new();
    let mut plans = Vec::new();
    let mut line_start = 0;
    let mut unit = None;
    let mut combine = None;
    for raw in input.split_inclusive('\n') {
        let line = raw.split('#').next().unwrap_or_default();
        let mut base = line_start;
        line_start += raw.len();
        for text in line.split(';') {
            let mut cursor = Cursor { text, base, pos: 0 };
            base += text.len() + 1;
            cursor.skip();
            if cursor.peek().is_none() {
                continue;
            }
            if combine.is_some() {
                return Err(Diagnostic::syntax(cursor.at(), "end after boolean"));
            }
            if matches!(cursor.peek(), Some(b'+' | b'&' | b'-')) && !text.contains([':', '=']) {
                let op = match cursor.peek() {
                    Some(b'+') => BooleanOp::Union,
                    Some(b'&') => BooleanOp::Intersection,
                    _ => BooleanOp::Difference,
                };
                cursor.pos += 1;
                cursor.skip();
                let bevel = if cursor.take(b'%') {
                    Some(cursor.bevel()?)
                } else {
                    None
                };
                if cursor.peek().is_some() {
                    return Err(Diagnostic::syntax(cursor.at(), "end after boolean"));
                }
                combine = Some(Combine { op, bevel });
                continue;
            }
            // A single leading unit applies to all lengths, including
            // dimensions derived by generators. Angles and counts are unchanged.
            if let Some(scale) = match text.trim_ascii() {
                "mm" => Some(0.001),
                "cm" => Some(0.01),
                "m" => Some(1.0),
                _ => None,
            } {
                if unit.is_some() || !plans.is_empty() || !defs.is_empty() {
                    return Err(Diagnostic::syntax(cursor.at(), "unit only at start"));
                }
                unit = Some(scale);
                continue;
            }
            let (id, definition) = if text.contains([':', '=']) {
                let id = cursor.name()?;
                let definition = cursor.take(b'=');
                if !definition && !cursor.take(b':') {
                    return Err(Diagnostic::syntax(cursor.at(), ": or ="));
                }
                cursor.skip();
                (Some(id), definition)
            } else {
                (None, false)
            };
            let at = cursor.at();
            let mut value = if cursor.take(b'$') {
                let name = cursor.name()?;
                defs.get(name).cloned().ok_or_else(|| {
                    Diagnostic::new(
                        "undefined",
                        json!({"at":at,"name":name}),
                        "define the template before use",
                    )
                })?
            } else {
                Template {
                    generator: cursor.generator()?,
                    splits: vec![],
                    bevel: None,
                    ops: vec![],
                }
            };
            while cursor.take(b'/') {
                if !matches!(value.generator, Generator::Single(_))
                    || !value.ops.is_empty()
                    || value.bevel.is_some()
                {
                    return Err(Diagnostic::syntax(
                        cursor.at() - 1,
                        "split a single primitive before transforms",
                    ));
                }
                if value.splits.len() >= MAX_OPS {
                    return Err(Diagnostic::limit("ops", MAX_OPS));
                }
                value.splits.push(cursor.split()?);
            }
            if cursor.take(b'%') {
                if !matches!(value.generator, Generator::Single(_))
                    || !value.ops.is_empty()
                    || value.bevel.is_some()
                {
                    return Err(Diagnostic::syntax(
                        cursor.at() - 1,
                        "one bevel before transforms",
                    ));
                }
                if value.splits.len() >= MAX_OPS {
                    return Err(Diagnostic::limit("ops", MAX_OPS));
                }
                value.bevel = Some(cursor.bevel()?);
            }
            while !matches!(cursor.peek(), None | Some(b'!' | b'~')) {
                if value.ops.len() + value.splits.len() + usize::from(value.bevel.is_some())
                    >= MAX_OPS
                {
                    return Err(Diagnostic::limit("ops", MAX_OPS));
                }
                value.ops.push(cursor.transform()?);
            }
            if definition {
                if cursor.peek().is_some() {
                    return Err(Diagnostic::syntax(cursor.at(), "repeat at use site"));
                }
                if defs.len() >= MAX_PARTS {
                    return Err(Diagnostic::limit("definitions", MAX_PARTS));
                }
                value.generator.expand().map_err(|e| {
                    Diagnostic::new(
                        "param",
                        json!({"at":at,"need":e.to_string()}),
                        e.to_string(),
                    )
                })?;
                if defs.insert(id.unwrap(), value).is_some() {
                    return Err(Diagnostic::syntax(at, "unique definition"));
                }
                continue;
            }

            let patterns = cursor.patterns()?;
            let count = patterns.count();
            let parts = value
                .generator
                .expand()
                .map_err(|e| Diagnostic::geometry(plans.len(), e))?;
            if plans.len() + count * parts.len() > MAX_PARTS {
                return Err(Diagnostic::limit("parts", MAX_PARTS));
            }
            for i in 0..count {
                let id = match id {
                    Some(name) if count > 1 => format!("{name}_{i}"),
                    Some(name) => name.to_owned(),
                    None => format!("p{}", plans.len()),
                };
                for (j, p) in parts.iter().enumerate() {
                    let mut ops = p.ops.clone();
                    ops.extend_from_slice(&value.ops);
                    patterns.apply(i, &mut ops);
                    if let Some(factor) = unit.filter(|s| *s != 1.) {
                        ops.push(Transform::Scale(Vec3::splat(factor)));
                    }
                    let id = if parts.len() > 1 {
                        format!("{id}_{j}")
                    } else {
                        id.clone()
                    };
                    plans.push(Plan {
                        id,
                        source: Source::Builtin(p.shape),
                        sculpt: None,
                        splits: value.splits.clone(),
                        bevel: value.bevel,
                        ops,
                    });
                }
            }
        }
    }
    Ok(Program {
        parts: plans,
        combine,
        unit: unit.unwrap_or(1.),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_parser_sweep_cannot_panic_or_exceed_the_expansion_limit() {
        let alphabet = b"basitckp@$-#1 .f34+e:;\nxyzr*=!57?~m/%&^";
        let mut state = 0x92ac_8bd3_u32;
        for len in 0..96 {
            for _ in 0..100 {
                let mut input = String::new();
                for _ in 0..len {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    input.push(alphabet[(state >> 16) as usize % alphabet.len()] as char);
                }
                if let Ok(plans) = parse(&input) {
                    assert!(plans.parts.len() <= MAX_PARTS);
                }
            }
        }
    }
}
