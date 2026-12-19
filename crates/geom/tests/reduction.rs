use theo_geom::{GeometryError, Mesh, Primitive, Vec3};

#[test]
fn every_prefix_is_a_proposal_and_only_valid_results_are_returned() {
    let cases = [
        Primitive::Cylinder {
            radius: 1.,
            height: 2.,
            segments: 48,
        },
        Primitive::Pipe {
            outer: 1.,
            inner: 0.91,
            height: 0.17,
            segments: 60,
        },
        Primitive::Torus {
            major: 0.08,
            minor: 0.018,
            segments: 48,
            rings: 12,
        },
        Primitive::Sphere {
            radius: 1.,
            segments: 32,
            rings: 16,
        },
        Primitive::Icosphere {
            radius: 1.,
            level: 2,
        },
        Primitive::Capsule {
            radius: 0.3,
            height: 2.,
            segments: 16,
            rings: 8,
        },
    ];
    for case in cases {
        let full = case.mesh().unwrap().validate().unwrap();
        let before = full.metrics();
        let plan = full.reduction(usize::MAX, false);
        let costs = plan.costs().collect::<Vec<_>>();
        assert_eq!(plan.original(), &full);
        assert!(costs.iter().all(|v| v.is_finite() && *v >= 0.));
        assert!(costs.windows(2).all(|a| a[0] <= a[1]));
        assert!(matches!(
            plan.at(costs.len() + 1),
            Err(GeometryError::Parameter { .. })
        ));
        let tris = before.size.triangles;
        assert!(2 * costs.len() > tris / 2);
        for keep in [80, 55, 33, 20, 10] {
            let removed = (tris * (100 - keep) / 200).min(costs.len());
            match plan.at(removed) {
                Ok(lod) => {
                    let after = lod.metrics();
                    eprintln!(
                        "{:?} {}/{} volume={:.4}",
                        case,
                        after.size.triangles,
                        tris,
                        after.volume / before.volume
                    );
                    assert_eq!(after.size.triangles, tris - 2 * removed);
                    assert_eq!(after.size.vertices, before.size.vertices - removed);
                    assert_eq!(after.genus, before.genus);
                    assert_eq!(after.bounds, before.bounds);
                    if keep >= 55 {
                        assert!((0.93..1.07).contains(&(after.volume / before.volume)));
                    }
                }
                Err(e) => {
                    eprintln!("{case:?}, keep={keep}: {e}");
                    assert!(keep < 55);
                }
            }
        }
        let early = full.reduction(7, false);
        assert_eq!(early.at(7).unwrap(), plan.at(7).unwrap());
    }
}

#[test]
fn exact_box_and_boundary_lock() {
    let cube = Primitive::Cuboid { size: Vec3::ONE }
        .mesh()
        .unwrap()
        .validate()
        .unwrap();
    let r = cube.reduction(25, false);
    assert_eq!(r.at(0).unwrap(), cube);
    assert_eq!(r.costs().len(), 0);
    let mesh = Mesh {
        vertices: cube.mesh().vertices.clone(),
        triangles: cube.mesh().triangles.clone(),
    };
    assert_eq!(
        mesh.validate().unwrap().reduction(36, true).costs().len(),
        0
    );
}
#[test]
fn sweep_fit_is_bounded_and_never_uses_an_unchecked_surface() {
    let pipe = Primitive::Pipe {
        outer: 1.,
        inner: 0.9,
        height: 0.2,
        segments: 64,
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap();
    let plan = pipe.reduction(210, false);
    assert_eq!(plan.column_width(), 4);
    let (result, motion) = plan.fitted(176).unwrap();
    assert_eq!(result.metrics().size.triangles, 160);
    assert!(motion > 0. && motion < 0.09);
    assert_eq!(result.metrics().genus, 1);
    assert_eq!(result.metrics().bounds, pipe.metrics().bounds);
    assert!((result.metrics().volume / pipe.metrics().volume - 1.).abs() < 0.005);
    assert_eq!(result.mesh().clone().validate().unwrap(), result);
    assert_eq!(plan.fitted(176).unwrap().0, result);
    assert!(plan.fitted(usize::MAX).is_err());
}
