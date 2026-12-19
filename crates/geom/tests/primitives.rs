use std::collections::BTreeSet;
use theo_geom::{GeometryError, Primitive::*, Vec3};

#[test]
fn topology_counts_and_directed_edges_for_minimum_resolution() {
    for (shape, v, f) in [
        (Cuboid { size: Vec3::ONE }, 8, 12),
        (
            Cylinder {
                radius: 1.,
                height: 2.,
                segments: 3,
            },
            8,
            12,
        ),
        (
            Cone {
                radius: 1.,
                top: 0.,
                height: 1.,
                segments: 3,
            },
            5,
            6,
        ),
        (
            Cone {
                radius: 1.,
                top: 2.,
                height: 1.,
                segments: 3,
            },
            8,
            12,
        ),
        (
            Sphere {
                radius: 1.,
                segments: 3,
                rings: 2,
            },
            5,
            6,
        ),
        (
            Icosphere {
                radius: 1.,
                level: 0,
            },
            12,
            20,
        ),
        (
            Icosphere {
                radius: 1.,
                level: 2,
            },
            162,
            320,
        ),
        (
            Capsule {
                radius: 1.,
                height: 3.,
                segments: 3,
                rings: 1,
            },
            8,
            12,
        ),
        (
            Torus {
                major: 2.,
                minor: 1.,
                segments: 3,
                rings: 3,
            },
            9,
            18,
        ),
        (
            Pipe {
                outer: 1.,
                inner: 0.5,
                height: 1.,
                segments: 3,
            },
            12,
            24,
        ),
    ] {
        let mesh = shape.mesh().unwrap();
        assert_eq!(mesh.vertices.len(), v);
        assert_eq!(mesh.triangles.len(), f);
        assert_eq!(mesh.size(), shape.size().unwrap());
        assert_eq!(mesh, shape.mesh().unwrap());
        let mut edges = BTreeSet::new();
        let mut volume6 = 0.0;
        for [a, b, c] in mesh.triangles {
            for edge in [(a, b), (b, c), (c, a)] {
                assert!(edges.insert(edge), "{shape:?}");
            }
            let [x, y, z] = [a, b, c].map(|i| mesh.vertices[i as usize]);
            volume6 += x.dot(y.cross(z));
        }
        assert!(volume6 > 0.0, "{shape:?}");
        assert!(
            edges
                .iter()
                .all(|&(i, j)| i != j && edges.contains(&(j, i)))
        );
    }
}

#[test]
fn radii_and_centres() {
    for shape in [
        Icosphere {
            radius: 3.,
            level: 3,
        },
        Sphere {
            radius: 3.,
            segments: 13,
            rings: 9,
        },
    ] {
        for p in shape.mesh().unwrap().vertices {
            assert!((p.length() - 3.).abs() < 1e-14);
        }
    }
    for p in (Capsule {
        radius: 2.,
        height: 10.,
        segments: 25,
        rings: 6,
    })
    .mesh()
    .unwrap()
    .vertices
    {
        let centre = Vec3::Z * p.z.clamp(-3., 3.);
        assert!((p.distance(centre) - 2.).abs() < 1e-14);
    }
    for p in (Torus {
        major: 3.,
        minor: 0.25,
        segments: 11,
        rings: 7,
    })
    .mesh()
    .unwrap()
    .vertices
    {
        let tube = Vec3::new(p.x, p.y, 0.).normalize() * 3.;
        assert!((tube.distance(p) - 0.25).abs() < 1e-14);
    }
}

#[test]
fn invalid_inputs_are_rejected_before_tessellation() {
    for shape in [
        Cuboid {
            size: Vec3::new(1., 0., 1.),
        },
        Cylinder {
            radius: -1.,
            height: 2.,
            segments: 3,
        },
        Cylinder {
            radius: 1.,
            height: f64::INFINITY,
            segments: 3,
        },
        Cone {
            radius: 1.,
            top: f64::NAN,
            height: 1.,
            segments: 3,
        },
        Cone {
            radius: 1.,
            top: -1.,
            height: 1.,
            segments: 3,
        },
        Sphere {
            radius: 1.,
            segments: 2,
            rings: 2,
        },
        Sphere {
            radius: 1.,
            segments: u32::MAX,
            rings: 2,
        },
        Sphere {
            radius: 1.,
            segments: 3,
            rings: 1,
        },
        Icosphere {
            radius: 1.,
            level: u32::MAX,
        },
        Capsule {
            radius: 1.,
            height: 2.,
            segments: 3,
            rings: 1,
        },
        Capsule {
            radius: 1.,
            height: 3.,
            segments: 3,
            rings: 0,
        },
        Torus {
            major: 1.,
            minor: 1.,
            segments: 3,
            rings: 3,
        },
        Torus {
            major: 2.,
            minor: 1.,
            segments: 3,
            rings: 2,
        },
        Pipe {
            outer: 1.,
            inner: 1.5,
            height: 1.,
            segments: 3,
        },
    ] {
        assert!(
            matches!(shape.size(), Err(GeometryError::Parameter { .. })),
            "{shape:?}"
        );
        assert!(shape.mesh().is_err());
    }
    assert!(matches!(
        (Torus {
            major: 3.,
            minor: 1.,
            segments: 2048,
            rings: 2048
        })
        .mesh(),
        Err(GeometryError::Limit { .. })
    ));
    assert!(
        (Sphere {
            radius: f64::from_bits(1),
            segments: 4,
            rings: 12
        })
        .mesh()
        .is_err()
    );
}
