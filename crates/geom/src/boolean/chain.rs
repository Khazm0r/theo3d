//! Coherent boundaries in a chain. A cavity contributes its *inward*
//! winding to the arrangement. It never becomes an extra filled operand.
use super::{
    BooleanOp, BooleanResult, Bounds, Budget, Component, Contact, FaceSource, Mesh, Operand,
    Result, ResultKind, Shell, Size, Solid, Transform, arrangement, check_shell_separation,
    construction, simple,
};

pub(super) enum Inputs<'a> {
    Singles(&'a Solid, &'a Solid),
    Sets(&'a BooleanResult, &'a BooleanResult),
}

impl Inputs<'_> {
    pub fn shortcut(&self, op: BooleanOp, contact: Contact) -> Option<BooleanResult> {
        match *self {
            Self::Singles(a, b) => simple(a, b, op, contact),
            Self::Sets(a, b) => a.shortcut(op, b, contact),
        }
    }
}

fn surrounds(outer: Bounds, inner: Bounds) -> bool {
    outer.min.cmplt(inner.min).all() && outer.max.cmpgt(inner.max).all()
}

/// Find immediate parents after checking separation. Two disjoint closed
/// surfaces that enclose the same point must be nested. Strict containment
/// implies strict nesting of their bounds, even if volume rounds to a tie.
///
/// Pass the same order used for the material boundary, with true for
/// cavities. The returned indices point to the nearest enclosing shell.
/// Outer surfaces inside a void have the void as their direct parent.
/// The caller must first rule out contacts with
/// [check_shell_separation](crate::check_shell_separation).
pub fn parents<'a>(shells: impl Iterator<Item = (bool, &'a Solid)>) -> Result<Vec<Option<usize>>> {
    let shells: Vec<_> = shells.collect();
    let mut budget = Budget::default();
    let mut result = Vec::with_capacity(shells.len());
    for &(inner, s) in &shells {
        let mut owner: Option<usize> = None;
        budget.charge(shells.len())?;
        for (i, &(_, candidate)) in shells.iter().enumerate() {
            let outer = candidate.metrics().bounds;
            if !surrounds(outer, s.metrics().bounds) {
                continue;
            }
            if let Some(prev) = owner {
                if surrounds(outer, shells[prev].1.metrics().bounds) {
                    continue;
                }
            }
            budget.charge(candidate.metrics().size.triangles)?;
            if arrangement::contains(candidate, s.mesh().vertices[0])? {
                if let Some(prev) = owner {
                    if !surrounds(shells[prev].1.metrics().bounds, outer) {
                        return Err(construction("ambiguous shell containment"));
                    }
                }
                owner = Some(i);
            }
        }
        if owner.map_or(inner, |p| shells[p].0 == inner) {
            return Err(construction("invalid material nesting"));
        }
        result.push(owner);
    }
    Ok(result)
}

impl From<Solid> for BooleanResult {
    fn from(solid: Solid) -> Self {
        let origins = (0..solid.metrics().size.triangles as u32)
            .map(|i| FaceSource::Triangle(Operand::A, i))
            .collect();
        Self {
            contact: Contact::Identical,
            components: vec![Component::new(Shell { solid, origins })],
            touching: false,
        }
    }
}

impl BooleanResult {
    pub fn size(&self) -> Size {
        self.shells().fold(Size::default(), |mut total, (_, s)| {
            let part = s.solid.metrics().size;
            total.vertices += part.vertices;
            total.triangles += part.triangles;
            total
        })
    }

    pub fn single(&self) -> Option<&Solid> {
        (self.kind() == ResultKind::Single).then(|| &self.components[0].outer.solid)
    }

    fn bounds(&self) -> Option<Bounds> {
        self.components
            .iter()
            .map(|c| c.outer.solid.metrics().bounds)
            .reduce(Bounds::union)
    }

    /// Input face indices run over the shells in shells() order.
    fn oriented_mesh(&self) -> Mesh {
        let size = self.size();
        let mut mesh = Mesh {
            vertices: Vec::with_capacity(size.vertices),
            triangles: Vec::with_capacity(size.triangles),
        };
        for (inner, s) in self.shells() {
            let start = mesh.vertices.len() as u32;
            let surface = s.solid.mesh();
            mesh.vertices.extend_from_slice(&surface.vertices);
            mesh.triangles.extend(surface.triangles.iter().map(|t| {
                let mut tri = t.map(|i| start + i);
                if inner {
                    tri.swap(1, 2);
                }
                tri
            }));
        }
        mesh
    }

    fn original(&self, origin: Operand) -> Vec<Component> {
        let mut id = 0;
        let mut result = self.components.clone();
        for c in &mut result {
            for s in std::iter::once(&mut c.outer).chain(&mut c.cavities) {
                for f in &mut s.origins {
                    *f = FaceSource::Triangle(origin, id);
                    id += 1;
                }
            }
        }
        result
    }

    fn shortcut(&self, op: BooleanOp, other: &Self, contact: Contact) -> Option<Self> {
        use BooleanOp::*;
        use Contact::*;
        let a = || self.original(Operand::A);
        let b = || other.original(Operand::B);
        let components = match (contact, op) {
            (Identical | Around, Difference) | (Disjoint | Edge | Point | Face, Intersection) => {
                vec![]
            }
            (Identical, _)
            | (Inside, Union)
            | (Around, Intersection)
            | (Disjoint | Edge | Point | Face, Difference) => a(),
            (Around, Union) | (Inside, Intersection) => b(),
            (Disjoint | Edge | Point, Union) => {
                let mut result = a();
                result.extend(b());
                result
            }
            (Face, Union) | (Inside, Difference) | (Overlap, _) => return None,
        };
        Some(Self {
            contact,
            components,
            touching: op == Union && matches!(contact, Point | Edge),
        })
    }

    fn require_regular(&self) -> Result<()> {
        if self.touching {
            return Err(construction("point or edge union is inspectable only"));
        }
        Ok(())
    }

    /// Use a validated material boundary again, including empty sets, disjoint
    /// components, nested islands and cavities. Pure point/edge unions cannot
    /// be used as operands. They are diagnostic results only.
    pub fn boolean(&self, op: BooleanOp, other: &Self) -> Result<Self> {
        self.require_regular()?;
        other.require_regular()?;
        if let (Some(a), Some(b)) = (self.single(), other.single()) {
            return a.boolean(op, b);
        }
        let result = match (self.bounds(), other.bounds()) {
            (Some(a), Some(b)) if a.overlaps(b) => {
                let left = self.oriented_mesh();
                let right = other.oriented_mesh();
                if left == right {
                    self.shortcut(op, other, Contact::Identical).unwrap()
                } else {
                    arrangement::apply(&left, &right, op, Inputs::Sets(self, other))?
                }
            }
            (None, None) => self.shortcut(op, other, Contact::Identical).unwrap(),
            _ => self.shortcut(op, other, Contact::Disjoint).unwrap(),
        };
        result.checked()
    }

    /// Transform all shells together, preserving component membership.
    /// Reflections reverse faces on both outer and inner shells.
    pub fn transformed(mut self, ops: &[Transform]) -> Result<Self> {
        self.require_regular()?;
        if ops.is_empty() {
            return Ok(self);
        }
        let tree = |r: &Self| parents(r.shells().map(|(h, s)| (h, &s.solid)));
        let before = tree(&self)?;
        let mut components = Vec::with_capacity(self.components.len());
        let apply = |s: Shell| -> Result<Shell> {
            Ok(Shell {
                solid: s.solid.into_mesh().transformed(ops)?.validate()?,
                origins: s.origins,
            })
        };
        for c in self.components {
            components.push(Component {
                outer: apply(c.outer)?,
                cavities: c.cavities.into_iter().map(apply).collect::<Result<_>>()?,
            });
        }
        self.components = components;
        if before.len() > 1 {
            check_shell_separation(self.shells().map(|(_, s)| &s.solid))?;
            if before != tree(&self)? {
                return Err(construction("shell containment changed during transform"));
            }
        }
        self.checked()
    }
}
