use theo_geom::{GeometryError, Primitive, Transform, Vec3};

fn near(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 2e-12 * want.abs().max(1.),
        "got {got}, want {want}"
    );
}

#[test]
fn separate_limits_and_canonical_side_order() {
    let a = Primitive::Cuboid {
        size: Vec3::new(1., 2., 4.),
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap();
    let edges = a.chamfer_edges();
    assert_eq!(edges.len(), 12);
    for e in edges {
        let [i, j] = e.vertices;
        assert!(i < j);
        near(e.interior_degrees, 90.);
        let [x, y] = e.max_exclusive;
        assert_ne!(x, y);
        for (u, v, why, m) in [
            (x, 0.1, "first", x),
            (0.1, y, "second", y),
            (0.1, f64::NAN, "second", y),
        ] {
            assert_eq!(
                a.chamfer(i, j, u, v).unwrap_err(),
                GeometryError::Bevel {
                    vertices: [i, j],
                    reason: why,
                    max_exclusive: Some(m)
                }
            );
        }
        let (u, v) = (x * 0.75, y * 0.4);
        let b = a.chamfer(i, j, u, v).unwrap();
        assert_eq!(b, a.chamfer(j, i, u, v).unwrap());
        assert_ne!(b, a.chamfer(i, j, u * 0.5, v).unwrap());
        let length = a.mesh().vertices[i as usize].distance(a.mesh().vertices[j as usize]);
        near(b.metrics().volume, 8. - length * u * v / 2.);
        near(
            b.metrics().area,
            28. - length * (u + v - u.hypot(v)) - u * v,
        );
        assert_eq!(
            a.bevel(i, j, 0.125).unwrap(),
            a.chamfer(i, j, 0.125, 0.125).unwrap()
        );
    }
}

#[test]
fn hexagon_and_other_prisms_at_multiple_orientations() {
    for n in [3, 4, 5, 6, 7, 12, 16, 32] {
        let shape = Primitive::Cylinder {
            radius: 1.,
            height: 2.,
            segments: n,
        };
        for ops in [
            vec![],
            vec![
                Transform::Rotate(Vec3::new(17., 29., 37.)),
                Transform::Scale(Vec3::new(-1., 1., 1.)),
            ],
        ] {
            let prism = shape
                .mesh()
                .unwrap()
                .transformed(&ops)
                .unwrap()
                .validate()
                .unwrap();
            let edges: Vec<_> = prism
                .chamfer_edges()
                .into_iter()
                .filter(|e| {
                    // A square prism also has eight valid perpendicular rim edges.
                    let [a, b] = e.vertices.map(|i| prism.mesh().vertices[i as usize]);
                    (a.distance(b) - 2.).abs() < 1e-12
                })
                .collect();
            assert_eq!(edges.len(), n as usize, "n={n} {ops:?}");
            let angle = std::f64::consts::TAU / f64::from(n);
            let side = 2. * (angle / 2.).sin();
            let (u, v) = if n == 6 {
                (0.25, 0.5)
            } else {
                (0.2 * side, 0.35 * side)
            };
            for e in edges {
                let [a, b] = e.vertices;
                near(e.interior_degrees, 180. - angle.to_degrees());
                near(e.max_exclusive[0], side);
                near(e.max_exclusive[1], side);
                let result = prism
                    .chamfer(a, b, u, v)
                    .unwrap_or_else(|err| panic!("{n} {e:?} {ops:?}: {err}"));
                let change = u * v * angle.sin();
                let diagonal = (u * u + v * v + 2. * u * v * angle.cos()).sqrt();
                near(result.metrics().volume, prism.metrics().volume - change);
                near(
                    result.metrics().area,
                    prism.metrics().area - 2. * (u + v - diagonal) - change,
                );
                if n == 6 {
                    near(
                        result.metrics().volume,
                        3. * 3f64.sqrt() - 3f64.sqrt() / 16.,
                    );
                }
                assert_eq!(&result.mesh().inspect().unwrap(), result.metrics());
            }
        }
    }
}

#[test]
fn successive_cuts_recompute_the_remaining_neighbor_distance() {
    let start = Primitive::Cuboid {
        size: Vec3::splat(2.),
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap();
    let first = start.chamfer(0, 1, 0.25, 0.5).unwrap();
    near(first.metrics().volume, 7.875);
    near(
        first.metrics().area,
        24. - 2. * (0.75 - 0.3125f64.sqrt()) - 0.125,
    );
    let new_edge = first
        .chamfer_edges()
        .into_iter()
        .find(|e| e.interior_degrees > 90. && e.max_exclusive.iter().any(|&v| v < 0.6))
        .unwrap();
    let [a, b] = new_edge.vertices;
    assert!(matches!(
        first.chamfer(a, b, 0.75, 0.75),
        Err(GeometryError::Bevel {
            max_exclusive: Some(_),
            ..
        })
    ));
    let second = first.chamfer(a, b, 0.1, 0.15).unwrap();
    near(
        second.metrics().volume,
        7.875 - 0.1 * 0.15 * new_edge.interior_degrees.to_radians().sin(),
    );
    assert_eq!(second.metrics().size.triangles, 20);
    assert_eq!(first.metrics().size.triangles, 16);
    assert_eq!(start.metrics().size.triangles, 12);
}
