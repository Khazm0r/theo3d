//! Regularized set operations. Solid stays a single, outward-oriented shell.
//! Only the role of a shell in a component changes the material orientation.
use crate::{Bounds, GeometryError, Mesh, Size, Solid, Transform, spatial};

mod arrangement;
mod boundary;
mod boxes;
mod chain;
mod cut;
mod exact;
mod filter;
mod simplify;
mod triangulate;
pub use chain::parents as material_parents;

type Result<T> = std::result::Result<T, GeometryError>;

const WORK_LIMIT: usize = 8_000_000;

#[derive(Default)]
struct Budget(usize);
impl Budget {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.0 += n;
        if self.0 > WORK_LIMIT {
            return Err(GeometryError::Limit {
                resource: "boolean work",
                limit: WORK_LIMIT,
            });
        }
        Ok(())
    }
}

fn construction(reason: &'static str) -> GeometryError {
    GeometryError::Construction { reason }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Intersection,
    /// Material in the left operand but not the right.
    Difference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    Identical,
    Disjoint,
    /// B strictly inside A.
    Inside,
    /// B strictly around A.
    Around,
    Point,
    Edge,
    Face,
    Overlap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultKind {
    Empty,
    Single,
    Separate,
    Cavity,
    /// Point/edge contact. No claim that these shells form one manifold.
    Touching,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operand {
    A,
    B,
}

/// Source of one boundary triangle. A planar reconstruction may span several
/// old triangles. In that case the index identifies the supporting plane only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceSource {
    Triangle(Operand, u32),
    Plane(Operand, u32),
}

/// Normals on the Solid point out of its own enclosed region. For a cavity,
/// reverse each triangle when writing the boundary of the material.
#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    solid: Solid,
    origins: Vec<FaceSource>,
}

impl Shell {
    pub fn solid(&self) -> &Solid {
        &self.solid
    }
    pub fn sources(&self) -> &[FaceSource] {
        &self.origins
    }
    pub fn into_solid(self) -> Solid {
        self.solid
    }

    fn original(s: &Solid, operand: Operand) -> Self {
        Self {
            solid: s.clone(),
            origins: (0..s.metrics().size.triangles as u32)
                .map(|face| FaceSource::Triangle(operand, face))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    outer: Shell,
    cavities: Vec<Shell>,
}

impl Component {
    fn new(outer: Shell) -> Self {
        Self {
            outer,
            cavities: vec![],
        }
    }
    pub fn outer(&self) -> &Shell {
        &self.outer
    }
    pub fn cavities(&self) -> &[Shell] {
        &self.cavities
    }
    pub fn into_shells(self) -> (Shell, Vec<Shell>) {
        (self.outer, self.cavities)
    }
}

/// The empty set is a valid result, never an empty Solid.
#[derive(Debug, Clone, PartialEq)]
pub struct BooleanResult {
    contact: Contact,
    components: Vec<Component>,
    touching: bool,
}

impl BooleanResult {
    pub fn contact(&self) -> Contact {
        self.contact
    }
    pub fn components(&self) -> &[Component] {
        &self.components
    }
    pub fn into_components(self) -> Vec<Component> {
        self.components
    }
    pub fn kind(&self) -> ResultKind {
        if self.components.is_empty() {
            ResultKind::Empty
        } else if self.touching {
            ResultKind::Touching
        } else if self.components.iter().any(|c| !c.cavities.is_empty()) {
            ResultKind::Cavity
        } else if self.components.len() == 1 {
            ResultKind::Single
        } else {
            ResultKind::Separate
        }
    }

    /// The boolean indicates a cavity. Each returned Solid is checked independently.
    pub fn shells(&self) -> impl Iterator<Item = (bool, &Shell)> + Clone {
        self.components.iter().flat_map(|c| {
            std::iter::once((false, &c.outer)).chain(c.cavities.iter().map(|s| (true, s)))
        })
    }

    pub fn volume(&self) -> f64 {
        material_volume(self.shells().map(|(inner, s)| (inner, &s.solid)))
    }
    /// Total material boundary, including the walls of cavities.
    pub fn area(&self) -> f64 {
        self.shells()
            .fold(0., |sum, (_, s)| sum + s.solid.metrics().area)
    }
    pub fn exterior_area(&self) -> f64 {
        self.components
            .iter()
            .map(|c| c.outer.solid.metrics().area)
            .fold(0., |sum, v| sum + v)
    }
    fn checked(self) -> Result<Self> {
        let mut size = Size::default();
        for (_, s) in self.shells() {
            let n = s.solid.metrics().size;
            size.vertices += n.vertices;
            size.triangles += n.triangles;
            size.check()?;
        }
        if !self.components.is_empty() && self.volume() <= 0. {
            return Err(construction("material volume cannot be resolved in f64"));
        }
        Ok(self)
    }
}

/// Net volume of a material boundary. A true flag marks a cavity. The
/// caller supplies the roles of the shells after checking containment.
/// Use exact determinants if subtracting voids risks losing six or more
/// significant bits in the final subtraction.
pub fn material_volume<'a>(shells: impl Iterator<Item = (bool, &'a Solid)> + Clone) -> f64 {
    let (mut outside, mut voids) = (0., 0.);
    for (inner, s) in shells.clone() {
        if inner {
            voids += s.metrics().volume;
        } else {
            outside += s.metrics().volume;
        }
    }
    let volume = outside - voids;
    if voids > 0. && volume <= outside / 64. {
        exact::net_volume(shells)
    } else {
        volume
    }
}

/// Check for any geometric contacts between separately validated shells.
/// This does not decide which shells are inside others.
pub fn check_shell_separation<'a>(shells: impl IntoIterator<Item = &'a Solid>) -> Result<()> {
    let mut mesh = Mesh::default();
    let mut count = 0;
    for s in shells {
        let m = s.mesh();
        let start = mesh.vertices.len() as u32;
        Size {
            vertices: mesh.vertices.len() + m.vertices.len(),
            triangles: mesh.triangles.len() + m.triangles.len(),
        }
        .check()?;
        mesh.vertices.extend_from_slice(&m.vertices);
        mesh.triangles
            .extend(m.triangles.iter().map(|f| f.map(|i| i + start)));
        count += 1;
    }
    if count > 1 {
        spatial::check(&mesh, crate::MAX_CANDIDATES)?;
    }
    Ok(())
}

// The common cases preserve the input mesh and avoid constructing new points.
fn simple(a: &Solid, b: &Solid, op: BooleanOp, contact: Contact) -> Option<BooleanResult> {
    use BooleanOp::*;
    use Contact::*;
    let left = || Component::new(Shell::original(a, Operand::A));
    let right = || Component::new(Shell::original(b, Operand::B));
    let components = match (contact, op) {
        (Identical, Difference)
        | (Around, Difference)
        | (Disjoint | Edge | Point | Face, Intersection) => vec![],
        (Identical, _)
        | (Inside, Union)
        | (Around, Intersection)
        | (Disjoint | Edge | Point | Face, Difference) => vec![left()],
        (Around, Union) | (Inside, Intersection) => vec![right()],
        (Inside, Difference) => vec![Component {
            outer: Shell::original(a, Operand::A),
            cavities: vec![Shell::original(b, Operand::B)],
        }],
        (Disjoint | Edge | Point, Union) => vec![left(), right()],
        (Face, Union) | (Overlap, _) => return None,
    };
    Some(BooleanResult {
        contact,
        components,
        touching: op == Union && matches!(contact, Point | Edge),
    })
}

impl Solid {
    /// Compute the closure of the interior of a set operation.
    ///
    /// ```
    /// use theo_geom::{Primitive, Vec3, BooleanOp, ResultKind};
    /// let a = Primitive::Cuboid { size: Vec3::splat(2.) }.mesh()?.validate()?;
    /// let b = Primitive::Cuboid { size: Vec3::ONE }.mesh()?.validate()?;
    /// let result = a.boolean(BooleanOp::Difference, &b)?;
    /// assert_eq!(result.kind(), ResultKind::Cavity);
    /// assert_eq!(result.volume(), 7.);
    /// # Ok::<(), theo_geom::GeometryError>(())
    /// ```
    pub fn boolean(&self, op: BooleanOp, b: &Solid) -> Result<BooleanResult> {
        let a = self;
        let result = if !a.metrics().bounds.overlaps(b.metrics().bounds) {
            simple(a, b, op, Contact::Disjoint).unwrap()
        } else if a.mesh() == b.mesh() {
            simple(a, b, op, Contact::Identical).unwrap()
        } else if let (Some(pa), Some(pb)) = (boxes::planes(a), boxes::planes(b)) {
            boxes::apply(a, b, op, [pa, pb])?
        } else {
            arrangement::apply(a.mesh(), b.mesh(), op, chain::Inputs::Singles(a, b))?
        };
        result.checked()
    }
}
