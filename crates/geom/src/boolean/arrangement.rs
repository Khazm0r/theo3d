//! Corefine two triangle surfaces, classify open face fragments, then
//! select the regularized boundary and round its unique points once.
use super::{
    BooleanOp, BooleanResult, Budget, Contact, FaceSource, Operand, Result,
    boundary::Boundary,
    chain::Inputs,
    construction,
    cut::{Face, intersect},
    exact::{Plane, Point, Pool, Tri, sign},
};
use crate::{
    Bounds, GeometryError, MAX_TRIANGLES, Mesh, Solid, Vec3,
    spatial::{FaceIndex, face_bounds},
};
use std::cmp::Ordering;

const MAX_FACES: usize = 65_536;
const MAX_CONTACTS: usize = 262_144;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Location {
    Inside,
    Outside,
    Same,
    Opposite,
}

struct Surface {
    faces: Vec<Face>,
    index: FaceIndex,
}

impl Surface {
    fn new(mesh: &Mesh, pool: &mut Pool) -> Result<Self> {
        let indices: Vec<_> = mesh
            .vertices
            .iter()
            .map(|&v| pool.input(v))
            .collect::<Result<_>>()?;
        Ok(Self {
            faces: mesh
                .triangles
                .iter()
                .map(|f| Face::new(f.map(|i| indices[i as usize]), pool))
                .collect(),
            index: FaceIndex::new(mesh),
        })
    }

    /// The +X ray uses a half-open ownership rule on the YZ projection.
    /// Two adjacent triangles sharing a projected edge contribute exactly
    /// once on a crossing, or an even number of times at a tangency.
    fn locate(
        &self,
        p: &Point,
        plane: Option<&Plane>,
        pool: &Pool,
        work: &mut Budget,
    ) -> Result<Location> {
        let q = p.rounded()?;
        let ray = Bounds {
            min: q,
            max: Vec3::new(f64::INFINITY, q.y, q.z),
        };
        let mut candidates = vec![];
        self.index.query(ray, &mut candidates);
        work.charge(candidates.len())?;
        let mut inside = false;
        for i in candidates {
            let face = &self.faces[i];
            let side = sign(&face.plane.eval(p));
            if side == 0 {
                if face.contains(p, pool) {
                    let base = plane
                        .ok_or_else(|| construction("ambiguous point on material boundary"))?;
                    if !base.parallel(&face.plane) {
                        return Err(construction("interior of a patch crosses another face"));
                    }
                    return Ok(if face.plane.facing(base.axis) == base.facing(base.axis) {
                        Location::Same
                    } else {
                        Location::Opposite
                    });
                }
                continue;
            }
            let direction = face.plane.facing(0);
            if side * direction < 0 && ray_hit(pool, face.tri, p, direction) {
                inside = !inside;
            }
        }
        Ok(if inside {
            Location::Inside
        } else {
            Location::Outside
        })
    }
}

fn ray_hit(pool: &Pool, t: Tri, p: &Point, dir: i8) -> bool {
    (0..3).all(|i| {
        let (u, v) = (t[i], t[(i + 1) % 3]);
        let side = sign(&pool.line(u, v, 0).eval(p)) * dir;
        if side != 0 {
            return side > 0;
        }
        let (a, b) = (pool.get(u), pool.get(v));
        let order = a.cmp_axis(b, 1).then_with(|| a.cmp_axis(b, 2));
        (order == Ordering::Less) == (dir > 0)
    })
}

/// Used only after ruling out intersections between the shells.
pub(super) fn contains(s: &Solid, point: Vec3) -> Result<bool> {
    let mut pool = Pool::default();
    let surface = Surface::new(s.mesh(), &mut pool)?;
    Ok(
        surface.locate(&Point::from_vec(point), None, &pool, &mut Budget::default())?
            == Location::Inside,
    )
}

#[derive(Default)]
struct Selection {
    triangles: Vec<(Tri, FaceSource)>,
    // Material cells immediately on each side of an open patch. This also
    // distinguishes equal exteriors with different cavity boundaries.
    both: bool,
    only: [bool; 2],
}

impl Selection {
    fn visit(
        &mut self,
        source: &Surface,
        other: &Surface,
        pool: &Pool,
        operand: Operand,
        op: BooleanOp,
        work: &mut Budget,
    ) -> Result<()> {
        for (i, f) in source.faces.iter().enumerate() {
            let fragments = f.cuts.split(pool, f.plane.axis, f.tri, work)?;
            work.charge(fragments.len())?;
            for mut t in fragments {
                let center = Point::center(pool.tri(t));
                let at = other.locate(&center, Some(&f.plane), pool, work)?;
                let left = operand == Operand::A;
                use BooleanOp::*;
                use Location::*;
                let keep = match at {
                    Outside => {
                        self.only[usize::from(!left)] = true;
                        op != Intersection && (left || op == Union)
                    }
                    Inside => {
                        self.both = true;
                        self.only[usize::from(left)] = true;
                        op == Intersection || (!left && op == Difference)
                    }
                    Same => {
                        self.both = true;
                        left && op != Difference
                    }
                    Opposite => {
                        self.only = [true; 2];
                        left && op == Difference
                    }
                };
                if !keep {
                    continue;
                }
                if self.triangles.len() >= MAX_TRIANGLES {
                    return Err(GeometryError::Limit {
                        resource: "boolean triangles",
                        limit: MAX_TRIANGLES,
                    });
                }
                if op == Difference && !left {
                    t.swap(1, 2);
                }
                self.triangles
                    .push((t, FaceSource::Triangle(operand, i as u32)));
            }
        }
        Ok(())
    }

    fn boundary(self, pool: &Pool) -> Result<Boundary> {
        let mut vertices = Vec::new();
        let mut indices = vec![u32::MAX; pool.len()];
        let mut faces = Vec::with_capacity(self.triangles.len());
        for (t, source) in self.triangles {
            let mut ids = [0; 3];
            for i in 0..3 {
                let slot = &mut indices[t[i] as usize];
                if *slot == u32::MAX {
                    *slot = vertices.len() as u32;
                    vertices.push(pool.positions()[t[i] as usize]);
                }
                ids[i] = *slot;
            }
            let [a, b, c] = ids.map(|j| vertices[j as usize]);
            let normal = (b - a).cross(c - a);
            let k = normal.abs().max_position();
            let projected = pool.line(t[0], t[1], k);
            let dir = sign(&projected.eval(pool.get(t[2])));
            if normal[k] * f64::from(dir) <= 0. {
                return Err(construction(
                    "cut triangle collapsed or flipped when rounded to f64",
                ));
            }
            faces.push((ids, source));
        }
        Ok(Boundary { vertices, faces })
    }
}

pub(super) fn apply(
    a: &Mesh,
    b: &Mesh,
    op: BooleanOp,
    inputs: Inputs<'_>,
) -> Result<BooleanResult> {
    if a.triangles.len() + b.triangles.len() > MAX_FACES {
        return Err(GeometryError::Limit {
            resource: "boolean input triangles",
            limit: MAX_FACES,
        });
    }
    let mut pool = Pool::default();
    let mut work = Budget::default();
    let mut left = Surface::new(a, &mut pool)?;
    let mut right = Surface::new(b, &mut pool)?;
    let input_points = pool.len();
    let mut rank = 0;
    let mut hits = 0;
    let mut candidates = vec![];
    for (i, &tri) in a.triangles.iter().enumerate() {
        right.index.query(face_bounds(a, tri), &mut candidates);
        work.charge(candidates.len())?;
        for &j in &candidates {
            let kind = intersect(&mut left.faces[i], &mut right.faces[j], &mut pool)?;
            if kind != 0 {
                hits += 1;
                if hits > MAX_CONTACTS {
                    return Err(GeometryError::Limit {
                        resource: "boolean triangle contacts",
                        limit: MAX_CONTACTS,
                    });
                }
            }
            rank = rank.max(kind);
        }
    }
    if rank == 0 && matches!(inputs, Inputs::Singles(..)) {
        // Closed connected surfaces with no common point cannot switch sides.
        let contact = if left.locate(pool.get(right.faces[0].tri[0]), None, &pool, &mut work)?
            == Location::Inside
        {
            Contact::Inside
        } else if right.locate(pool.get(left.faces[0].tri[0]), None, &pool, &mut work)?
            == Location::Inside
        {
            Contact::Around
        } else {
            Contact::Disjoint
        };
        return Ok(inputs.shortcut(op, contact).unwrap());
    }
    let mut selection = Selection::default();
    selection.visit(&left, &right, &pool, Operand::A, op, &mut work)?;
    selection.visit(&right, &left, &pool, Operand::B, op, &mut work)?;
    let contact = if !selection.both {
        match rank {
            3 => Contact::Face,
            2 => Contact::Edge,
            1 => Contact::Point,
            _ => Contact::Disjoint,
        }
    } else if selection.only == [false; 2] {
        Contact::Identical
    } else if rank == 0 && !selection.only[1] {
        Contact::Inside
    } else if rank == 0 && !selection.only[0] {
        Contact::Around
    } else {
        Contact::Overlap
    };
    if let Some(result) = inputs.shortcut(op, contact) {
        return Ok(result);
    }
    let expected = match op {
        BooleanOp::Union => true,
        BooleanOp::Difference => selection.only[0],
        BooleanOp::Intersection => selection.both,
    };
    if expected == selection.triangles.is_empty() {
        return Err(construction("missing material boundary"));
    }
    super::simplify::remove_redundant(&pool, input_points, &mut selection.triangles, &mut work)?;
    selection.boundary(&pool)?.finish(contact)
}
