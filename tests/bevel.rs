use serde::Deserialize;
use theo_geom::{BooleanOp, EdgeKind, GeometryError, Primitive, Solid, Transform, Vec3};

const DELTA: f64 = 1. / (1u64 << 30) as f64;

#[derive(Deserialize)]
struct Case {
    size: [f64; 3],
    center: [f64; 3],
    id: String,
}

fn cuboid(size: Vec3, center: Vec3, alternate: bool, ops: &[Transform]) -> Solid {
    let mut m = Primitive::Cuboid { size }.mesh().unwrap();
    if alternate {
        for faces in m.triangles.chunks_exact_mut(2) {
            let [a, b, c] = faces[0];
            let d = faces[1][2];
            faces[0] = [b, c, d];
            faces[1] = [d, a, b];
        }
        m.triangles.reverse();
    }
    m.transformed(&[Transform::Translate(center)])
        .unwrap()
        .transformed(ops)
        .unwrap()
        .validate()
        .unwrap()
}

fn width_error(e: GeometryError, edge: [u32; 2], limit: f64) {
    assert_eq!(
        e,
        GeometryError::Bevel {
            vertices: edge,
            reason: "width",
            max_exclusive: Some(limit)
        }
    );
}
fn verify(s: &Solid, edge: [u32; 2], w: f64) {
    let [a, b] = edge;
    let length = s.mesh().vertices[a as usize].distance(s.mesh().vertices[b as usize]);
    let cut = s
        .bevel(a, b, w)
        .unwrap_or_else(|e| panic!("{edge:?}, {w}: {e}"));
    assert_eq!(cut, s.bevel(b, a, w).unwrap());
    assert_eq!(&cut.mesh().inspect().unwrap(), cut.metrics());
    let before = s.metrics();
    let after = cut.metrics();
    assert_eq!(after.genus, before.genus);
    assert_eq!(after.size.vertices, before.size.vertices + 2);
    assert_eq!(after.size.triangles, before.size.triangles + 4);
    let loss = length * w * w / 2.;
    assert!(((before.volume - after.volume) - loss).abs() <= before.volume * 2e-15);
    let area = before.area - (2. - 2f64.sqrt()) * length * w - w * w;
    assert!((after.area - area).abs() <= area * 2e-15);
}

#[test]
fn all_real_edges_on_both_operands_at_multiple_scales() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("fixtures/v02.json")).unwrap();
    assert_eq!(cases.len(), 12);
    for row in cases {
        for (size, center) in [
            (Vec3::splat(2.), Vec3::ZERO),
            (row.size.into(), row.center.into()),
        ] {
            for (scale, angle, mirror, alternate) in [
                (1., Vec3::ZERO, 1., false),
                (1024., Vec3::Y * 90., -1., true),
                (1. / 1024., Vec3::Z * 90., 1., true),
            ] {
                let ops = [
                    Transform::Rotate(angle),
                    Transform::Scale(Vec3::new(mirror, 1., 1.) * scale),
                ];
                let s = cuboid(size, center, alternate, &ops);
                assert_eq!(s.bevel_edges().len(), 12, "{}", row.id);
                for edge in s.bevel_edges() {
                    verify(&s, edge, scale * size.min_element() * 0.25);
                }
                for h in s.edit().edges().filter(|h| h.kind() == EdgeKind::Coplanar) {
                    assert!(matches!(
                        s.bevel(h.origin(), h.destination(), scale * 0.1),
                        Err(GeometryError::Bevel {
                            reason: "coplanar",
                            ..
                        })
                    ));
                }
            }
        }
    }
}

#[test]
fn actual_thin_difference_enforces_strict_width_and_keeps_material() {
    let a = cuboid(Vec3::splat(2.), Vec3::ZERO, false, &[]);
    let b = cuboid(Vec3::splat(2.), Vec3::X * DELTA, false, &[]);
    let result = a.boolean(BooleanOp::Difference, &b).unwrap();
    let wall = result.components()[0].outer().solid();
    assert_eq!(wall.metrics().volume, 4. * DELTA);
    let mut count = 0;
    for [u, v] in wall.bevel_edges() {
        let d = wall.mesh().vertices[u as usize] - wall.mesh().vertices[v as usize];
        if d.x != 0. {
            continue;
        }
        count += 1;
        let w = DELTA * 0.25;
        verify(wall, [u, v], w);
        let clipped = wall.bevel(u, v, w).unwrap();
        assert_eq!(clipped.metrics().volume, 4. * DELTA - w * w);
        for bad in [DELTA, 2. * DELTA, 0., -w, f64::INFINITY, f64::NAN] {
            width_error(wall.bevel(u, v, bad).unwrap_err(), [u, v], DELTA);
        }
    }
    assert_eq!(count, 8);
    assert_eq!(wall.metrics().volume, 4. * DELTA);
}

#[test]
fn rotated_box_and_invalid_selections() {
    let s = cuboid(
        Vec3::new(1.5, 2., 4.),
        Vec3::ZERO,
        false,
        &[Transform::Rotate(Vec3::new(28., 71., 19.))],
    );
    assert_eq!(s.bevel_edges().len(), 12);
    for e in s.bevel_edges() {
        verify(&s, e, 0.125);
    }
    assert!(matches!(
        s.bevel(0, 200, 0.1),
        Err(GeometryError::MissingEdge { .. })
    ));
    let shifted = cuboid(Vec3::splat(2.), Vec3::splat(1e14), false, &[]);
    assert!(matches!(
        shifted.bevel(0, 1, 1e-4),
        Err(GeometryError::Bevel {
            reason: "precision",
            ..
        })
    ));
    let c = Primitive::Cylinder {
        radius: 1.,
        height: 2.,
        segments: 7,
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap();
    let e = c
        .edit()
        .edges()
        .find(|h| {
            h.kind() == EdgeKind::Convex
                && !c.bevel_edges().contains(&[h.origin(), h.destination()])
        })
        .map(|h| [h.origin(), h.destination()])
        .unwrap();
    assert!(matches!(
        c.bevel(e[0], e[1], 0.1),
        Err(GeometryError::Bevel {
            reason: "not_90",
            ..
        })
    ));
}
