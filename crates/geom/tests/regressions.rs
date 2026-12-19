use theo_geom::{GeometryError as E, Mesh, Primitive, Transform, Vec3};

fn cube() -> Mesh {
    Primitive::Cuboid { size: Vec3::ONE }.mesh().unwrap()
}

#[test]
fn structural_errors_precede_topological_queries() {
    assert_eq!(Mesh::default().inspect(), Err(E::Empty));
    let mut m = cube();
    m.triangles[3][2] = u32::MAX;
    assert_eq!(
        m.inspect(),
        Err(E::Index {
            face: 3,
            index: u32::MAX
        })
    );
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e31, -1e-100] {
        m.vertices[7].y = bad;
        assert_eq!(m.inspect(), Err(E::Coordinate { vertex: 7 }));
    }
    let mut m = cube();
    m.triangles[2] = [4, 5, 4];
    assert_eq!(m.inspect(), Err(E::Degenerate { face: 2 }));
    let mut m = cube();
    m.triangles[3] = [6, 5, 4];
    assert_eq!(m.inspect(), Err(E::Duplicate { faces: [2, 3] }));
}

#[test]
fn a_closed_oriented_edge_set_can_still_cross_itself() {
    for z in [-0.5, -0.500000000001, -2.0] {
        let mut m = cube();
        m.vertices[6] = Vec3::new(0.1, 0., z);
        assert!(matches!(m.inspect(), Err(E::Intersection { .. })));
    }
    let mut m = cube();
    m.vertices[6] = Vec3::new(0.1, 0., -0.49999999999);
    assert!(m.validate().is_ok());
}

#[test]
fn collinear_and_badly_conditioned_faces_are_rejected_at_all_scales() {
    for z in [0., 1e-18] {
        for s in [1e-22, 1., 1e22] {
            let mesh = Mesh {
                vertices: vec![Vec3::ZERO, Vec3::X * s, Vec3::new(0.5, 0., z) * s],
                triangles: vec![[0, 1, 2]],
            };
            assert_eq!(mesh.inspect(), Err(E::Degenerate { face: 0 }));
        }
    }
}

#[test]
fn floating_point_collapse_is_a_validation_failure() {
    let m = cube()
        .transformed(&[Transform::Translate(Vec3::splat(1e20))])
        .unwrap();
    assert!(matches!(m.validate(), Err(E::Degenerate { .. })));
}
