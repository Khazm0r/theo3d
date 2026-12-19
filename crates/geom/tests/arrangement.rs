use theo_geom::{
    BooleanOp::{self, *},
    Contact, FaceSource, Mesh, Primitive, ResultKind, Solid, Transform, Vec3,
};

fn cube(size: Vec3) -> Mesh {
    Primitive::Cuboid { size }.mesh().unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-10 * b.abs(), "{a:e} expected {b:e}");
}
fn all(a: &Solid, b: &Solid, expected: [f64; 3], contact: Contact) {
    for (i, op) in [Union, Intersection, Difference].into_iter().enumerate() {
        let r = a
            .boolean(op, b)
            .unwrap_or_else(|e| panic!("{op:?} {contact:?}: {e}"));
        assert_eq!(r.contact(), contact);
        close(r.volume(), expected[i]);
        for (_, s) in r.shells() {
            assert_eq!(s.solid().metrics(), &s.solid().mesh().inspect().unwrap());
            for (&f, &src) in s.solid().mesh().triangles.iter().zip(s.sources()) {
                let (op, id) = match src {
                    FaceSource::Triangle(o, j) | FaceSource::Plane(o, j) => (o, j),
                };
                let input = if op == theo_geom::Operand::A {
                    a.mesh()
                } else {
                    b.mesh()
                };
                let [x, y, z] = input.triangles[id as usize].map(|i| input.vertices[i as usize]);
                let normal = (y - x).cross(z - x);
                for point in f.map(|i| s.solid().mesh().vertices[i as usize]) {
                    assert!(normal.dot(point - x).abs() < 1e-14);
                }
            }
        }
    }
}

fn tetra() -> Mesh {
    Mesh {
        vertices: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
        triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    }
}
#[test]
fn tetrahedra_with_coincident_and_transverse_faces() {
    let a = tetra().validate().unwrap();
    let b = tetra()
        .transformed(&[Transform::Translate(Vec3::X * 0.5)])
        .unwrap()
        .validate()
        .unwrap();
    all(&a, &b, [15. / 48., 1. / 48., 7. / 48.], Contact::Overlap);
    let mut m = tetra();
    m.triangles.rotate_right(1);
    all(
        &a,
        &m.validate().unwrap(),
        [1. / 6., 1. / 6., 0.],
        Contact::Identical,
    );
}
#[test]
fn oblique_cutter_and_plane_ownership() {
    let a = cube(Vec3::splat(2.)).validate().unwrap();
    let mut b = tetra();
    for p in &mut b.vertices {
        *p = Vec3::splat(1.) - *p;
    }
    for f in &mut b.triangles {
        f.swap(0, 1);
    }
    let b = b.validate().unwrap();
    all(&a, &b, [8., 1. / 6., 8. - 1. / 6.], Contact::Overlap);
    all(&b, &a, [8., 1. / 6., 0.], Contact::Overlap);
}
#[test]
fn ray_uses_one_owner_on_shared_diagonals_and_rejects_empty_bounding_space() {
    let a = cube(Vec3::splat(4.)).validate().unwrap();
    let b = tetra().validate().unwrap();
    all(&a, &b, [64., 1. / 6., 64. - 1. / 6.], Contact::Inside);
    all(&b, &a, [64., 1. / 6., 0.], Contact::Around);
    let c = cube(Vec3::splat(0.125))
        .transformed(&[Transform::Translate(Vec3::splat(0.75))])
        .unwrap()
        .validate()
        .unwrap();
    let v = c.metrics().volume;
    all(&b, &c, [1. / 6. + v, 0., 1. / 6.], Contact::Disjoint);
}
#[test]
fn two_transversely_rotated_cubes() {
    let a = cube(Vec3::splat(2.)).validate().unwrap();
    let b = a
        .mesh()
        .clone()
        .transformed(&[Transform::Rotate(Vec3::Z * 45.)])
        .unwrap()
        .validate()
        .unwrap();
    let overlap = 16. * (2.0_f64.sqrt() - 1.);
    all(
        &a,
        &b,
        [16. - overlap, overlap, 8. - overlap],
        Contact::Overlap,
    );
    assert_eq!(a.boolean(Difference, &b).unwrap().components().len(), 4);
}
#[test]
fn polygonal_bore_makes_one_tunnel() {
    let a = cube(Vec3::splat(2.)).validate().unwrap();
    for n in [7, 12, 16, 32] {
        let b = Primitive::Cylinder {
            radius: 0.5,
            height: 4.,
            segments: n,
        }
        .mesh()
        .unwrap()
        .validate()
        .unwrap();
        let v = b.metrics().volume * 0.5;
        all(&a, &b, [8. + v, v, 8. - v], Contact::Overlap);
        let result = a.boolean(BooleanOp::Difference, &b).unwrap();
        assert_eq!(result.kind(), ResultKind::Single);
        assert_eq!(result.components()[0].outer().solid().metrics().genus, 1);
    }
}
