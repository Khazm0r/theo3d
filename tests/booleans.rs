//! Independent oracles for the frozen input pairs. Never infer expected
//! surface area or topology from the mesh returned by a boolean operation.
use serde::Deserialize;
use theo_geom::{
    BooleanOp::*, BooleanResult, Contact, FaceSource, Mesh, Operand, Primitive, ResultKind, Solid,
    Transform, Vec3,
};
const D: f64 = 1. / (1u64 << 30) as f64;

#[derive(Deserialize)]
struct Case {
    id: String,
    size: [f64; 3],
    center: [f64; 3],
    volumes: [f64; 3],
    contact: String,
    difference: String,
}

fn cases() -> Vec<Case> {
    serde_json::from_str(include_str!("fixtures/v02.json")).unwrap()
}
fn expected_area(name: &str) -> [f64; 3] {
    match name {
        "same" => [24., 24., 0.],
        "coplanar" => [32., 16., 16.],
        "face" => [40., 0., 24.],
        "gap" | "point" | "edge" => [48., 0., 24.],
        "thin_intersection" => [40. - 8. * D, 8. + 8. * D, 24. - 8. * D],
        "nested" => [24., 6., 30.],
        "thin_wall" => [24. + 8. * D, 24. - 8. * D, 8. + 8. * D],
        "partial_face" => [44., 0., 24.],
        "bisect" => [56., 16., 24.],
        "through" => [32., 10., 30.],
        _ => panic!("missing area oracle"),
    }
}

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() <= want.abs() * 1e-12,
        "got {got:e}, expected {want:e}"
    );
}

fn cube(size: Vec3, center: Vec3, ops: &[Transform], alternate: bool) -> Solid {
    let mut m = Primitive::Cuboid { size }.mesh().unwrap();
    if alternate {
        for pair in m.triangles.chunks_exact_mut(2) {
            let [a, b, c] = pair[0];
            let d = pair[1][2];
            pair[0] = [d, a, b];
            pair[1] = [b, c, d];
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

fn triangle(mesh: &Mesh, face: [u32; 3]) -> [Vec3; 3] {
    face.map(|i| mesh.vertices[i as usize])
}

fn check_boundary(r: &BooleanResult, a: &Solid, b: &Solid, index: usize) {
    // For every resulting triangle, its two open sides must have different
    // material occupancy. Test interval sides symbolically, without offsets.
    let occupied = |p: Vec3, dir: Vec3| {
        let [u, v] = [a, b].map(|s| {
            let bounds = s.metrics().bounds;
            (0..3).all(|k| {
                (p[k] > bounds.min[k] || p[k] == bounds.min[k] && dir[k] > 0.)
                    && (p[k] < bounds.max[k] || p[k] == bounds.max[k] && dir[k] < 0.)
            })
        });
        [u || v, u && v, u && !v][index]
    };
    for (inner, s) in r.shells() {
        let m = s.solid().mesh();
        assert_eq!(&m.inspect().unwrap(), s.solid().metrics());
        assert_eq!(m.triangles.len(), s.sources().len());
        for (&f, &src) in m.triangles.iter().zip(s.sources()) {
            let [x, y, z] = triangle(m, f);
            let normal = (y - x).cross(z - x) * if inner { -1. } else { 1. };
            let p = x + ((y - x) + (z - x)) / 3.;
            assert!(occupied(p, -normal), "{p:?} {normal:?}");
            assert!(!occupied(p, normal), "{p:?} {normal:?}");
            let (which, face) = match src {
                FaceSource::Plane(o, f) | FaceSource::Triangle(o, f) => (o, f),
            };
            let base = if which == Operand::A {
                a.mesh()
            } else {
                b.mesh()
            };
            let [u, v, w] = triangle(base, base.triangles[face as usize]);
            let orig = (v - u).cross(w - u);
            for p in [x, y, z] {
                assert_eq!(orig.dot(p - u), 0.);
            }
            assert_eq!(orig.dot(normal) < 0., index == 2 && which == Operand::B);
        }
    }
}

fn run(row: &Case, ops: &[Transform], scale: f64, alt: usize) {
    let a = cube(Vec3::splat(2.), Vec3::ZERO, ops, alt & 1 != 0);
    let b = cube(row.size.into(), row.center.into(), ops, alt & 2 != 0);
    let original = [a.clone(), b.clone()];
    let mut v = [0.; 3];
    for (i, op) in [Union, Intersection, Difference].into_iter().enumerate() {
        let result = a
            .boolean(op, &b)
            .unwrap_or_else(|e| panic!("{} {op:?} {ops:?}: {e}", row.id));
        assert_eq!(
            format!("{:?}", result.contact()).to_lowercase(),
            row.contact,
            "{}",
            row.id
        );
        let kind = match (i, row.id.as_str()) {
            (0, "gap") => ResultKind::Separate,
            (0, "point" | "edge") => ResultKind::Touching,
            (2, _) if row.difference == "cavity" => ResultKind::Cavity,
            (2, _) if row.difference == "separate" => ResultKind::Separate,
            _ if row.volumes[i] == 0. => ResultKind::Empty,
            _ => ResultKind::Single,
        };
        assert_eq!(result.kind(), kind, "{} {op:?}", row.id);
        let components = match kind {
            ResultKind::Empty => 0,
            ResultKind::Separate | ResultKind::Touching => 2,
            _ => 1,
        };
        assert_eq!(result.components().len(), components);
        assert_eq!(
            result.shells().count(),
            components + usize::from(kind == ResultKind::Cavity)
        );
        let genus = usize::from(i == 2 && row.difference == "tunnel");
        for (_, s) in result.shells() {
            assert_eq!(s.solid().metrics().genus, genus);
        }
        v[i] = result.volume();
        close(v[i], row.volumes[i] * scale.powi(3));
        close(result.area(), expected_area(&row.id)[i] * scale.powi(2));
        close(
            result.exterior_area(),
            if kind == ResultKind::Cavity {
                24. * scale.powi(2)
            } else {
                result.area()
            },
        );
        if matches!(
            (i, row.id.as_str()),
            (2, "thin_wall") | (1, "thin_intersection")
        ) {
            let bb = result.components()[0].outer().solid().metrics().bounds;
            assert_eq!((bb.max - bb.min).min_element(), D * scale);
        }
        check_boundary(&result, &a, &b, i);
        if i < 2 {
            let swapped = b.boolean(op, &a).unwrap();
            close(swapped.volume(), result.volume());
            close(swapped.area(), result.area());
            assert_eq!(swapped.kind(), kind);
            if row.contact == "inside" {
                assert_eq!(swapped.contact(), Contact::Around);
            }
        }
    }
    close(v[0] + v[1], a.metrics().volume + b.metrics().volume);
    close(v[1] + v[2], a.metrics().volume);
    assert_eq!([a, b], original);
}

#[test]
fn nested_wall_volume_survives_cancellation_down_to_one_ulp() {
    for scale in [1. / 1024., 1., 1024.] {
        let a = cube(Vec3::splat(2. * scale), Vec3::ZERO, &[], false);
        for power in [12, 26, 30, 40, 51, 52] {
            let d = 2.0_f64.powi(-power);
            let b = cube(Vec3::splat((2. - d) * scale), Vec3::ZERO, &[], true);
            let shell = a.boolean(Difference, &b).unwrap();
            assert_eq!(shell.kind(), ResultKind::Cavity);
            // Expanded independently. Subtracting the two rounded cubes
            // here would reproduce the exact error we want to detect.
            close(shell.volume(), d * (12. - 6. * d + d * d) * scale.powi(3));
        }
    }
}

#[test]
fn remove_only_material_neutral_partition_planes() {
    let a = cube(Vec3::splat(2.), Vec3::ZERO, &[], false);
    for distance in [1., 2. - D, 2. - f64::EPSILON, 2.] {
        let b = cube(Vec3::splat(2.), Vec3::X * distance, &[], true);
        let result = a.boolean(Union, &b).unwrap();
        let merged = result.components()[0].outer().solid();
        assert_eq!(merged.metrics().size.triangles, 12);
        assert_eq!(merged.bevel_edges().len(), 12);
        close(merged.metrics().volume, 4. * (2. + distance));
        check_boundary(&result, &a, &b, 0);
        if distance == 2. - f64::EPSILON {
            // This time the sliver *is* the result. The ordinary Solid
            // quality bound rejects it, but it must never become empty.
            assert!(a.boolean(Intersection, &b).is_err());
        }
    }
}

#[test]
fn original_operands_and_contact_contract() {
    let all = cases();
    assert_eq!(all.len(), 12);
    for row in &all {
        run(row, &[], 1., 0);
    }
}

#[test]
fn all_pairs_after_a_volume_preserving_shear() {
    let shear = |s: Solid| {
        let mut m = s.into_mesh();
        for p in &mut m.vertices {
            p.x += p.y * 0.25;
            p.y += p.z * 0.5;
        }
        m.validate().unwrap()
    };
    for row in cases() {
        let a = shear(cube(Vec3::splat(2.), Vec3::ZERO, &[], false));
        let b = shear(cube(row.size.into(), row.center.into(), &[], true));
        for (i, op) in [Union, Intersection, Difference].into_iter().enumerate() {
            let r = a
                .boolean(op, &b)
                .unwrap_or_else(|e| panic!("{} {op:?}: {e}", row.id));
            assert_eq!(
                format!("{:?}", r.contact()).to_lowercase(),
                row.contact,
                "{}",
                row.id
            );
            close(r.volume(), row.volumes[i]);
            for (_, shell) in r.shells() {
                for (&f, &src) in shell.solid().mesh().triangles.iter().zip(shell.sources()) {
                    let (op, id) = match src {
                        FaceSource::Triangle(o, j) | FaceSource::Plane(o, j) => (o, j),
                    };
                    let base = if op == Operand::A { a.mesh() } else { b.mesh() };
                    let [x, y, z] = triangle(base, base.triangles[id as usize]);
                    let normal = (y - x).cross(z - x);
                    for point in triangle(shell.solid().mesh(), f) {
                        assert!(normal.dot(point - x).abs() < 1e-14);
                    }
                }
            }
        }
    }
}

#[test]
fn rotations_reflections_rescaling_and_opposite_diagonals() {
    for scale in [1. / 1024., 1., 1024.] {
        for rotation in [Vec3::ZERO, Vec3::Y * 90., Vec3::Z * 90.] {
            for sign in [1., -1.] {
                let ops = [
                    Transform::Rotate(rotation),
                    Transform::Scale(Vec3::new(sign, 1., 1.) * scale),
                ];
                for row in cases() {
                    for alt in 0..4 {
                        run(&row, &ops, scale, alt);
                    }
                }
            }
        }
    }
}
