//! Shared fixtures for the 0.2a editor and the future 0.2b operator tests.
//! No boolean operator is exercised here. Pin the inputs independently.
use serde::Deserialize;
use std::collections::BTreeSet;
use theo_geom::{GeometryError, Mesh, Primitive, Transform, Vec3};
use theo_io::{ExportError, Format, Part, Scene};

const DELTA: f64 = 1.0 / (1_u64 << 30) as f64;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    size: [f64; 3],
    center: [f64; 3],
    contact: String,
    volumes: [f64; 3],
    difference: String,
}

fn cases() -> Vec<Case> {
    serde_json::from_str(include_str!("fixtures/v02.json")).unwrap()
}

fn cuboid(size: Vec3, center: Vec3) -> Mesh {
    Primitive::Cuboid { size }
        .mesh()
        .unwrap()
        .transformed(&[Transform::Translate(center)])
        .unwrap()
}

fn inputs(row: &Case) -> [Mesh; 2] {
    [
        cuboid(Vec3::splat(2.), Vec3::ZERO),
        cuboid(row.size.into(), row.center.into()),
    ]
}

#[test]
fn analytical_fixture_contract_does_not_depend_on_csg() {
    let mut ids = BTreeSet::new();
    for row in cases() {
        let [a, b] = inputs(&row).map(|m| m.inspect().unwrap());
        let overlap = a.bounds.max.min(b.bounds.max) - a.bounds.min.max(b.bounds.min);
        let i = overlap.max(Vec3::ZERO).element_product();
        let kind = if overlap.min_element() < 0. {
            "disjoint"
        } else if a.bounds == b.bounds {
            "identical"
        } else if b.bounds.min.cmpgt(a.bounds.min).all() && b.bounds.max.cmplt(a.bounds.max).all() {
            "inside"
        } else {
            ["overlap", "face", "edge", "point"]
                [overlap.cmpeq(Vec3::ZERO).bitmask().count_ones() as usize]
        };
        assert_eq!(row.contact, kind, "{}", row.id);
        assert_eq!(
            row.volumes,
            [a.volume + b.volume - i, i, a.volume - i],
            "{}",
            row.id
        );
        let expected = match row.id.as_str() {
            "same" => "empty",
            "nested" => "cavity",
            "bisect" => "separate",
            "through" => "tunnel",
            _ => "single",
        };
        assert_eq!(row.difference, expected, "{}", row.id);
        assert!(ids.insert(row.id));
    }
    assert_eq!(ids.len(), 12);
}

#[test]
fn thin_walls_are_preserved_or_explicitly_rejected_at_output_precision() {
    for center in [Vec3::ZERO, Vec3::Z] {
        let raw = cuboid(Vec3::new(2., 2., DELTA), center);
        let solid = raw.validate().unwrap();
        assert_eq!(solid.metrics().volume, 4. * DELTA);
        let scene = Scene::new(vec![Part {
            id: "plate".into(),
            solid,
        }])
        .unwrap();
        for format in [Format::Glb, Format::Gltf, Format::Stl, Format::Obj] {
            let mut out = vec![];
            let result = scene.write(format, &mut out);
            if format != Format::Obj && center != Vec3::ZERO {
                assert!(matches!(
                    result,
                    Err(ExportError::Precision { part: 0, .. })
                ));
                assert!(out.is_empty());
            } else {
                result.unwrap();
                assert!(!out.is_empty());
            }
        }
    }
    let too_thin = cuboid(Vec3::new(2., 2., f64::EPSILON * 4.), Vec3::ZERO);
    assert!(matches!(
        too_thin.inspect(),
        Err(GeometryError::Degenerate { .. })
    ));
}

fn assert_editor_invariants(mesh: Mesh) {
    use theo_geom::EdgeKind::{Convex, Coplanar};
    let original = mesh.validate().unwrap();
    let mut edit = original.edit();
    assert_eq!(edit.clone().commit().unwrap(), original);
    assert_eq!(edit.edges().filter(|h| h.kind() == Coplanar).count(), 6);
    assert_eq!(edit.edges().filter(|h| h.kind() == Convex).count(), 12);
    // Split a tessellation diagonal and a real edge of the same cuboid.
    for pair in [[0, 2], [0, 1]] {
        let side = edit.between(pair[0], pair[1]).unwrap();
        let kind = side.kind();
        let split = edit.split(side.id()).unwrap();
        for id in split.spokes {
            assert_eq!(edit.edge(id).unwrap().kind(), Coplanar);
        }
        for id in split.segments {
            assert_eq!(edit.edge(id).unwrap().kind(), kind);
        }
    }
    let revised = edit.commit().unwrap();
    let (a, b) = (original.metrics(), revised.metrics());
    assert_eq!(a.volume, b.volume);
    assert_eq!(a.area, b.area);
    assert_eq!(a.bounds, b.bounds);
    assert_eq!(a.genus, b.genus);
    assert_eq!((b.size.vertices, b.edges, b.size.triangles), (10, 24, 16));
}

#[test]
fn shared_operands_and_target_wall_survive_editing_at_three_scales() {
    for scale in [1. / 1024., 1., 1024.] {
        for pose in [Vec3::ZERO, Vec3::X * 90., Vec3::Y * 90.] {
            for sign in [1., -1.] {
                let ops = [
                    Transform::Rotate(pose),
                    Transform::Scale(Vec3::new(sign, 1., 1.) * scale),
                ];
                let check = |m: Mesh| assert_editor_invariants(m.transformed(&ops).unwrap());
                for row in cases() {
                    for mesh in inputs(&row) {
                        check(mesh);
                    }
                }
                check(cuboid(
                    Vec3::new(DELTA, 2., 2.),
                    Vec3::X * (1. - DELTA * 0.5),
                ));
            }
        }
    }
}
