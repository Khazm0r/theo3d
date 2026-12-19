//! Independent setbacks on a straight convex edge with perpendicular ends.
//! Trim just the two vertex fans. An infinite clipping plane would also cut
//! unrelated geometry of a concave body located beyond the selected edge.
use crate::{EdgeKind, EditMesh, GeometryError, HalfEdge, Mesh, Size, Solid, Vec3};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, GeometryError>;
const ANGLE_ROUNDOFF: f64 = 128. * f64::EPSILON;

fn normal(m: &Mesh, face: u32) -> Vec3 {
    let [a, b, c] = m.triangles[face as usize].map(|i| m.vertices[i as usize]);
    (b - a).cross(c - a).normalize()
}

fn aligned(a: Vec3, b: Vec3) -> bool {
    a.dot(b) > 0. && a.cross(b).length() <= ANGLE_ROUNDOFF
}

fn fail(vertices: [u32; 2], reason: &'static str) -> GeometryError {
    GeometryError::Bevel {
        vertices,
        reason,
        max_exclusive: None,
    }
}

fn normals(m: &Mesh, h: HalfEdge<'_>, right_angle: bool) -> Result<[Vec3; 2]> {
    let edge = [h.origin(), h.destination()];
    match h.kind() {
        EdgeKind::Coplanar => return Err(fail(edge, "coplanar")),
        EdgeKind::Concave => return Err(fail(edge, "concave")),
        EdgeKind::Convex => {}
    }
    let n = [normal(m, h.face()), normal(m, h.twin().face())];
    if right_angle && n[0].dot(n[1]).abs() > ANGLE_ROUNDOFF {
        return Err(fail(edge, "not_90"));
    }
    Ok(n)
}

struct End {
    // The oriented outside chain of the cap triangles incident to this end.
    rim: Vec<u32>,
    // Index of the adjacent side meeting the first radial edge.
    first: usize,
    distances: [f64; 2],
    cap_faces: Vec<u32>,
}

fn end(
    edit: &EditMesh,
    edge: [u32; 2],
    id: u32,
    sides: [Vec3; 2],
    dirs: [Vec3; 2],
    cap: Vec3,
) -> Result<End> {
    let m = edit.mesh();
    let mut next = BTreeMap::new();
    let mut incoming = BTreeSet::new();
    let mut cap_faces = vec![];
    let invalid = || fail(edge, "end_cap");
    for h in edit.fan(id) {
        let n = normal(m, h.face());
        if sides.iter().any(|&s| aligned(n, s)) {
            continue;
        }
        if !aligned(n, cap) {
            return Err(invalid());
        }
        next.insert(h.destination(), h.prev().origin());
        incoming.insert(h.prev().origin());
        cap_faces.push(h.face());
    }
    let start = *next
        .keys()
        .find(|p| !incoming.contains(p))
        .ok_or_else(invalid)?;
    let mut rim = vec![start];
    while let Some(v) = next.remove(rim.last().unwrap()) {
        rim.push(v);
    }
    if !next.is_empty() {
        return Err(invalid());
    }
    let radial =
        [start, *rim.last().unwrap()].map(|i| m.vertices[i as usize] - m.vertices[id as usize]);
    let first = (0..2)
        .find(|&side| aligned(radial[0].normalize(), dirs[side]))
        .ok_or_else(invalid)?;
    if !aligned(radial[1].normalize(), dirs[1 - first]) {
        return Err(invalid());
    }
    Ok(End {
        rim,
        first,
        distances: radial.map(Vec3::length),
        cap_faces,
    })
}

/// A convex edge with supported end fans. Limits refer to the first
/// adjacent vertices. Other geometry may impose stricter restrictions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamferEdge {
    pub vertices: [u32; 2],
    pub max_exclusive: [f64; 2],
    pub interior_degrees: f64,
}

struct Profile {
    info: ChamferEdge,
    sides: [Vec3; 2],
    dirs: [Vec3; 2],
    length: f64,
    ends: [End; 2],
}

fn profile(edit: &EditMesh, edge: [u32; 2], right_angle: bool) -> Result<Profile> {
    let [a, b] = edge;
    let h = edit
        .between(a, b)
        .ok_or(GeometryError::MissingEdge { vertices: edge })?;
    let original = edit.mesh();
    let sides = normals(original, h, right_angle)?;
    let axis = original.vertices[b as usize] - original.vertices[a as usize];
    let length = axis.length();
    let tangent = axis / length;
    // The first adjacent face is the one containing the directed half-edge
    // from the lower to the higher index. Both vectors point into the face.
    let dirs = [
        sides[0].cross(tangent).normalize(),
        tangent.cross(sides[1]).normalize(),
    ];
    let sin = dirs[0].cross(dirs[1]).length();
    if sin <= ANGLE_ROUNDOFF {
        return Err(fail(edge, "angle_precision"));
    }
    let ends = [
        end(edit, edge, a, sides, dirs, -tangent)?,
        end(edit, edge, b, sides, dirs, tangent)?,
    ];
    if ends[0].first == ends[1].first {
        return Err(fail(edge, "end_cap"));
    }
    let mut max_exclusive = [f64::INFINITY; 2];
    for e in &ends {
        for (i, &distance) in e.distances.iter().enumerate() {
            let k = e.first ^ i;
            max_exclusive[k] = max_exclusive[k].min(distance);
        }
    }
    let interior_degrees = libm::atan2(sin, dirs[0].dot(dirs[1])).to_degrees();
    Ok(Profile {
        info: ChamferEdge {
            vertices: edge,
            max_exclusive,
            interior_degrees,
        },
        sides,
        dirs,
        length,
        ends,
    })
}

impl Solid {
    /// Candidate creases. Excludes planar tessellation diagonals and concave
    /// edges. Use `bevel` to check end conditions and the requested width.
    pub fn bevel_edges(&self) -> Vec<[u32; 2]> {
        let edit = self.edit();
        edit.edges()
            .filter(|&h| normals(edit.mesh(), h, true).is_ok())
            .map(|h| [h.origin(), h.destination()])
            .collect()
    }

    /// Equal setbacks on two faces meeting at a straight convex right angle.
    /// The original remains intact. Width is a distance on each face in metres.
    ///
    /// ```
    /// use theo_geom::{Primitive,Vec3};
    /// let original=Primitive::Cuboid{size:Vec3::splat(2.)}.mesh()?.validate()?;
    /// let cut=original.bevel(0,1,0.25)?;
    /// assert_eq!(cut.metrics().volume, 8. - 0.25*0.25);
    /// assert_eq!(original.bevel_edges().len(),12);
    /// # Ok::<(),theo_geom::GeometryError>(())
    /// ```
    pub fn bevel(&self, a: u32, b: u32, width: f64) -> Result<Solid> {
        self.cut_chamfer(a, b, [width; 2], true)
    }

    /// Candidates with supported end conditions, sorted by vertex indices.
    pub fn chamfer_edges(&self) -> Vec<ChamferEdge> {
        let edit = self.edit();
        let mut edges: Vec<_> = edit
            .edges()
            .filter_map(|h| {
                let (a, b) = (h.origin(), h.destination());
                profile(&edit, [a.min(b), a.max(b)], false)
                    .ok()
                    .map(|p| p.info)
            })
            .collect();
        edges.sort_unstable_by_key(|e| e.vertices);
        edges
    }

    /// Trim a convex linear edge. The first setback belongs to the face
    /// containing the half-edge min(a,b) -> max(a,b), the second to its twin.
    /// Each setback is measured in metres along its face, normal to the edge.
    pub fn chamfer(&self, a: u32, b: u32, first: f64, second: f64) -> Result<Solid> {
        self.cut_chamfer(a, b, [first, second], false)
    }

    fn cut_chamfer(&self, a: u32, b: u32, widths: [f64; 2], legacy: bool) -> Result<Solid> {
        let edge = [a.min(b), a.max(b)];
        let [a, b] = edge;
        let edit = self.edit();
        let original = self.mesh();
        let Profile {
            info,
            sides,
            dirs,
            length,
            ends,
        } = profile(&edit, edge, legacy)?;
        for (k, &width) in widths.iter().enumerate() {
            let max = if legacy {
                info.max_exclusive[0].min(info.max_exclusive[1])
            } else {
                info.max_exclusive[k]
            };
            if !(0. < width && width < max) {
                return Err(GeometryError::Bevel {
                    vertices: edge,
                    reason: if legacy {
                        "width"
                    } else {
                        ["first", "second"][k]
                    },
                    max_exclusive: Some(max),
                });
            }
        }
        let size = self.metrics().size;
        let target = Size {
            vertices: size.vertices + 2,
            triangles: size.triangles + 4,
        }
        .check()?;
        let mut mesh = Mesh {
            vertices: original.vertices.clone(),
            triangles: Vec::with_capacity(target.triangles),
        };
        let mut trimmed = [[0; 2]; 2];
        let mut caps = BTreeSet::new();
        for (i, e) in ends.iter().enumerate() {
            let x = edge[i];
            let y = mesh.vertices.len() as u32;
            let base = original.vertices[x as usize];
            let mut offsets = [Vec3::ZERO; 2];
            for (j, v) in [e.rim[0], *e.rim.last().unwrap()].into_iter().enumerate() {
                let width = widths[e.first ^ j];
                offsets[j] = base + (original.vertices[v as usize] - base).normalize() * width;
                if ((offsets[j] - base).length() - width).abs() > 1e-6 * width {
                    return Err(fail(edge, "precision"));
                }
            }
            mesh.vertices[x as usize] = offsets[0];
            mesh.vertices.push(offsets[1]);
            trimmed[i][e.first] = x;
            trimmed[i][1 - e.first] = y;
            caps.extend(e.cap_faces.iter().copied());
            // Preserve all surviving rim vertices and replace a corner by
            // two ordered points. The end now closes along the edge y -> x.
            for pair in e.rim.windows(2) {
                mesh.triangles.push([x, pair[0], pair[1]]);
            }
            mesh.triangles.push([x, *e.rim.last().unwrap(), y]);
        }
        for (face, &tri) in original.triangles.iter().enumerate() {
            if caps.contains(&(face as u32)) {
                continue;
            }
            if !tri.contains(&a) && !tri.contains(&b) {
                mesh.triangles.push(tri);
                continue;
            }
            let n = normal(original, face as u32);
            let side = sides
                .iter()
                .position(|&s| aligned(n, s))
                .ok_or_else(|| fail(edge, "end_cap"))?;
            let revised = tri.map(|v| {
                if v == a {
                    trimmed[0][side]
                } else if v == b {
                    trimmed[1][side]
                } else {
                    v
                }
            });
            let [u, v, w] = revised.map(|j| mesh.vertices[j as usize]);
            if (v - u).cross(w - u).dot(n) <= 0. {
                return Err(fail(edge, "neighbor"));
            }
            mesh.triangles.push(revised);
        }
        let [u, v] = [size.vertices as u32, size.vertices as u32 + 1];
        mesh.triangles.extend([[a, u, b], [a, b, v]]);
        if mesh.size() != target {
            return Err(fail(edge, "end_cap"));
        }
        let candidate = mesh.validate().map_err(|why| match why {
            GeometryError::Limit { .. } => why,
            GeometryError::Degenerate { .. } | GeometryError::Coordinate { .. } => {
                fail(edge, "precision")
            }
            _ => fail(edge, "neighbor"),
        })?;
        let before = self.metrics();
        let after = candidate.metrics();
        let removes = |old: f64, new: f64, amount: f64| {
            ((old - new) - amount).abs() <= 128. * f64::EPSILON * old + 1e-6 * amount
        };
        let [u, v] = widths;
        let twice_area = u * v * dirs[0].cross(dirs[1]).length();
        let diagonal = (dirs[0] * u - dirs[1] * v).length();
        if before.genus != after.genus
            || !removes(before.volume, after.volume, length * twice_area * 0.5)
            || !removes(
                before.area,
                after.area,
                (u + v - diagonal).max(0.) * length + twice_area,
            )
        {
            return Err(fail(edge, "neighbor"));
        }
        Ok(candidate)
    }
}
