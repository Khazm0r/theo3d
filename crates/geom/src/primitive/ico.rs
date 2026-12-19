use std::collections::BTreeMap;

use crate::{Mesh, Vec3};

/// Construct the twelve vertices from three orthogonal golden rectangles.
/// Their nearest-neighbour triples define the twenty base faces.
pub(super) fn generate(mesh: &mut Mesh, radius: f64, level: u32) {
    let phi = (1.0 + 5.0_f64.sqrt()) * 0.5;
    for a in [-1.0, 1.0] {
        for b in [-phi, phi] {
            mesh.vertices.extend([
                Vec3::new(a, b, 0.),
                Vec3::new(0., a, b),
                Vec3::new(b, 0., a),
            ]);
        }
    }
    // Squared edge length is 4, with all other distances squared above 10.
    let connected = |i: u32, j: u32| {
        mesh.vertices[i as usize].distance_squared(mesh.vertices[j as usize]) < 5.0
    };
    for i in 0..12 {
        for j in i + 1..12 {
            for k in j + 1..12 {
                if connected(i, j) && connected(j, k) && connected(k, i) {
                    let [a, b, c] = [i, j, k].map(|n| mesh.vertices[n as usize]);
                    let outward = (b - a).cross(c - a).dot(a) > 0.0;
                    mesh.triangles
                        .push(if outward { [i, j, k] } else { [i, k, j] });
                }
            }
        }
    }
    for p in &mut mesh.vertices {
        *p = p.normalize();
    }
    for _ in 0..level {
        refine(mesh);
    }
    for p in &mut mesh.vertices {
        *p *= radius;
    }
}

fn refine(mesh: &mut Mesh) {
    let mut shared = BTreeMap::new();
    let mut midpoint = |i: u32, j: u32| {
        *shared.entry((i.min(j), i.max(j))).or_insert_with(|| {
            let p = mesh.vertices[i as usize] + mesh.vertices[j as usize];
            let index = mesh.vertices.len() as u32;
            mesh.vertices.push(p.normalize());
            index
        })
    };
    // Only the original faces of this level are replaced in place.
    for face in 0..mesh.triangles.len() {
        let [a, b, c] = mesh.triangles[face];
        let (d, e, f) = (midpoint(a, b), midpoint(b, c), midpoint(c, a));
        mesh.triangles[face] = [a, d, f];
        mesh.triangles.extend([[b, e, d], [c, f, e], [d, e, f]]);
    }
}
