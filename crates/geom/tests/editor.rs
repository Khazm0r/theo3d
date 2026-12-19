use std::collections::{BTreeMap, BTreeSet};
use theo_geom::{
    EdgeId, EdgeKind, EdgeOrigin, EditMesh, GeometryError, Mesh, Primitive, Transform, Vec3,
};

fn cube() -> Mesh {
    Primitive::Cuboid {
        size: Vec3::splat(2.),
    }
    .mesh()
    .unwrap()
}

/// Compare the editor's redundancy against the actual triangle storage.
/// Explicit upper bounds also detect cycles which fail to return to the start.
fn connectivity(edit: &EditMesh) -> BTreeMap<[u32; 2], EdgeId> {
    let mesh = edit.mesh();
    let mut keys = BTreeMap::new();
    let mut ids = BTreeSet::new();
    let mut degrees = vec![0; mesh.vertices.len()];
    for h in edit.edges() {
        let [a, b] = [h.origin(), h.destination()];
        assert!(a < b);
        assert!(keys.insert([a, b], h.id()).is_none());
        assert!(ids.insert(h.id()));
        let t = h.twin();
        assert_eq!([t.origin(), t.destination()], [b, a]);
        assert_eq!(h.id(), t.id());
        assert_ne!(h.face(), t.face());
        assert_eq!(t.twin().face(), h.face());
        assert_eq!(t.kind(), h.kind());
        assert_eq!(edit.edge(h.id()).unwrap().origin(), a);
        assert_eq!(edit.between(b, a).unwrap().id(), h.id());
        assert!(edit.edge_origin(h.id()).is_some());
        degrees[a as usize] += 1;
        degrees[b as usize] += 1;
    }
    assert_eq!(2 * ids.len(), 3 * mesh.triangles.len());
    for (i, &tri) in mesh.triangles.iter().enumerate() {
        let mut h = edit.face(i as u32).unwrap();
        for j in 0..3 {
            assert_eq!(h.face(), i as u32);
            assert_eq!(h.origin(), tri[j]);
            assert_eq!(h.destination(), tri[(j + 1) % 3]);
            assert_eq!(h.prev().origin(), tri[(j + 2) % 3]);
            assert_eq!(h.prev().next().id(), h.id());
            h = h.next();
        }
        assert_eq!(h.origin(), tri[0]);
    }
    for (v, degree) in degrees.into_iter().enumerate() {
        let mut seen = BTreeSet::new();
        for h in edit.fan(v as u32).take(degree + 1) {
            assert_eq!(h.origin(), v as u32);
            assert!(seen.insert(h.id()));
        }
        assert_eq!(degree, seen.len());
    }
    keys
}

#[test]
fn round_trip_preserves_every_vertex_index_and_face_on_all_families() {
    use Primitive::*;
    for shape in [
        Cuboid { size: Vec3::ONE },
        Cylinder {
            radius: 1.,
            height: 2.,
            segments: 7,
        },
        Cone {
            radius: 1.,
            top: 0.,
            height: 2.,
            segments: 6,
        },
        Cone {
            radius: 2.,
            top: 1.,
            height: 2.,
            segments: 8,
        },
        Sphere {
            radius: 1.,
            segments: 12,
            rings: 5,
        },
        Icosphere {
            radius: 1.,
            level: 1,
        },
        Capsule {
            radius: 1.,
            height: 3.,
            segments: 11,
            rings: 2,
        },
        Pipe {
            outer: 1.,
            inner: 0.75,
            height: 1.,
            segments: 12,
        },
        Torus {
            major: 2.,
            minor: 0.5,
            segments: 11,
            rings: 5,
        },
    ] {
        let original = shape.mesh().unwrap().validate().unwrap();
        let mut edit = original.edit();
        let keys = connectivity(&edit);
        assert_eq!(keys.len(), original.metrics().edges);
        assert_eq!(edit.clone().commit().unwrap(), original);
        for (i, (&key, &id)) in keys.iter().enumerate() {
            assert_eq!(id, EdgeId(i as u32));
            assert_eq!(edit.edge_origin(id), Some(EdgeOrigin::Input(key)));
        }
        // Split every original edge. Unrelated handles stay live even when
        // their half-edges move into newly appended triangles.
        for (&[a, b], &id) in &keys {
            let h = edit.edge(id).unwrap();
            assert_eq!([h.origin(), h.destination()], [a, b]);
            let split = edit.split(id).unwrap();
            assert!(edit.edge(id).is_none());
            assert_eq!(edit.edge_origin(id), Some(EdgeOrigin::Input([a, b])));
            for (s, v) in split.segments.into_iter().zip([a, b]) {
                let x = edit.edge(s).unwrap();
                assert_eq!([x.origin(), x.destination()], [v, split.vertex]);
                assert_eq!(edit.edge_origin(s), Some(EdgeOrigin::Segment(id)));
            }
        }
        connectivity(&edit);
        let revised = edit.commit().unwrap();
        let (r, o) = (revised.metrics(), original.metrics());
        assert_eq!(r.edges, o.edges * 4);
        assert_eq!(r.size.triangles, o.size.triangles * 4);
        assert_eq!(r.size.vertices, o.size.vertices + o.edges);
        assert_eq!(r.genus, o.genus);
        assert!((r.volume / o.volume - 1.).abs() < 1e-12);
        assert!((r.area / o.area - 1.).abs() < 1e-12);
    }
}

#[test]
fn deterministic_chained_edits_preserve_provenance_and_unaffected_handles() {
    let solid = cube().validate().unwrap();
    let mut edit = solid.edit();
    let before = connectivity(&edit);
    let id = before[&[0, 1]];
    let h = edit.edge(id).unwrap();
    let faces = [h.face(), h.twin().face()];
    let first = edit.split_between(1, 0).unwrap();
    assert_eq!(first.vertex, 8);
    assert_eq!(first.faces, [12, 13]);
    for (i, parent) in faces.into_iter().enumerate() {
        assert_eq!(edit.face_origin(first.faces[i]), Some(parent));
        assert_eq!(
            edit.edge_origin(first.spokes[i]),
            Some(EdgeOrigin::Face(parent))
        );
    }
    let old_child = first.segments[0];
    let child = edit.split(old_child).unwrap();
    assert_eq!(
        edit.edge_origin(child.segments[0]),
        Some(EdgeOrigin::Segment(old_child))
    );
    for f in child.faces {
        assert!(faces.contains(&edit.face_origin(f).unwrap()));
    }
    let after = connectivity(&edit);
    for (k, v) in before {
        if v != id {
            assert_eq!(after[&k], v);
        }
    }
    let mut forward = solid.edit();
    forward.split_between(0, 1).unwrap();
    forward.split_between(8, 0).unwrap();
    assert_eq!(edit, forward);
    let result = edit.commit().unwrap();
    assert_eq!(result.metrics().volume, 8.);
    assert_eq!(result.metrics().area, 24.);
    assert_eq!(result.metrics().size.triangles, 16);
    assert_eq!(solid.mesh(), &cube());
}

#[test]
fn planar_diagonals_and_inner_creases_are_distinct() {
    let cube = cube().validate().unwrap().into_edit();
    assert_eq!(
        cube.edges()
            .filter(|h| h.kind() == EdgeKind::Coplanar)
            .count(),
        6
    );
    assert_eq!(
        cube.edges()
            .filter(|h| h.kind() == EdgeKind::Convex)
            .count(),
        12
    );
    let pipe = Primitive::Pipe {
        outer: 1.,
        inner: 0.5,
        height: 2.,
        segments: 8,
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap()
    .into_edit();
    assert_eq!(
        pipe.edges()
            .filter(|h| h.kind() == EdgeKind::Concave)
            .count(),
        8
    );
    // One ULP off the upper cap is a real change in the represented surface.
    for dz in [0., f64::EPSILON, -f64::EPSILON] {
        let mut m = cube.mesh().clone();
        m.vertices[7].z += dz;
        let edit = m.validate().unwrap().into_edit();
        let k = edit.between(4, 6).unwrap().kind();
        assert_eq!(
            k,
            if dz == 0. {
                EdgeKind::Coplanar
            } else if dz > 0. {
                EdgeKind::Concave
            } else {
                EdgeKind::Convex
            }
        );
    }
}

#[test]
fn bad_identifiers_and_unrepresentable_splits_never_mutate_the_draft() {
    let mut e = cube().validate().unwrap().into_edit();
    let id = e.between(0, 1).unwrap().id();
    e.split(id).unwrap();
    let same = e.clone();
    for x in [id, EdgeId(u32::MAX)] {
        assert_eq!(e.split(x), Err(GeometryError::RetiredEdge { edge: x.0 }));
    }
    for [a, b] in [[0, 1], [0, 0], [0, 6], [u32::MAX, 0]] {
        assert_eq!(
            e.split_between(a, b),
            Err(GeometryError::MissingEdge { vertices: [a, b] })
        );
    }
    assert!(e.edge_origin(EdgeId(u32::MAX)).is_none());
    assert!(e.face_origin(u32::MAX).is_none());
    assert!(e.face(u32::MAX).is_none());
    assert_eq!(e, same);

    // Input corners are consecutive f64 values. The midpoint rounds to one.
    let mut mesh = cube();
    let at = (1_u64 << 53) as f64;
    for v in &mut mesh.vertices {
        v.x = if v.x < 0. { at } else { at + 2. };
    }
    let mut e = mesh.validate().unwrap().into_edit();
    let same = e.clone();
    assert_eq!(
        e.split_between(0, 1),
        Err(GeometryError::SplitPrecision { vertices: [0, 1] })
    );
    assert_eq!(e, same);
}

#[test]
fn seeded_mixed_subdivisions_match_reconstructed_adjacency() {
    let m = cube()
        .transformed(&[Transform::Scale(Vec3::new(-1., 2., 3.))])
        .unwrap();
    let mut edit = m.validate().unwrap().into_edit();
    let mut state = 0x9c41dbeau32;
    for i in 0..256 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = edit.edges().count();
        let id = edit.edges().nth(state as usize % n).unwrap().id();
        edit.split(id).unwrap();
        if i % 16 == 15 {
            let fresh = edit.clone().commit().unwrap().into_edit();
            assert_eq!(
                connectivity(&edit).keys().collect::<Vec<_>>(),
                connectivity(&fresh).keys().collect::<Vec<_>>()
            );
            for h in edit.edges() {
                let other = fresh.between(h.origin(), h.destination()).unwrap();
                assert_eq!(h.face(), other.face());
                assert_eq!(h.twin().face(), other.twin().face());
            }
        }
    }
    let m = edit.commit().unwrap();
    assert_eq!(m.metrics().volume, 48.);
    assert_eq!(m.metrics().area, 88.);
}
