use theo_geom::{Brush, Falloff, GeometryError, Mirror, Primitive, Sculpt, Solid, Stroke, Vec3};
fn sphere() -> Solid {
    Primitive::Icosphere {
        radius: 1.,
        level: 3,
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap()
}
fn mark(brush: Brush) -> Stroke {
    Stroke {
        brush,
        path: vec![Vec3::Z],
        radius: 0.45,
        strength: 0.15,
        normal: Some(Vec3::Z),
        delta: None,
        falloff: Falloff::Smooth,
        mirror: None,
    }
}
fn apply(strokes: Vec<Stroke>) -> Solid {
    Sculpt {
        strokes,
        ..Default::default()
    }
    .apply(sphere())
    .unwrap()
}
fn pole(s: &Solid) -> Vec3 {
    s.mesh()
        .vertices
        .iter()
        .copied()
        .max_by(|a, b| a.z.total_cmp(&b.z))
        .unwrap()
}

#[test]
fn shared_midpoints_conserve_volume_and_handles() {
    let source = Primitive::Torus {
        major: 0.8,
        minor: 0.2,
        segments: 18,
        rings: 8,
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap();
    let refine = Sculpt {
        subdivide: 2,
        ..Default::default()
    };
    let result = refine.apply(source.clone()).unwrap();
    assert_eq!(
        result.metrics().size,
        refine.budget(source.metrics().size).unwrap().0
    );
    assert_eq!(
        result.metrics().size.triangles,
        source.metrics().size.triangles * 16
    );
    assert_eq!(result.metrics().genus, 1);
    assert!((result.metrics().volume - source.metrics().volume).abs() < 1e-10);
    let soft = Sculpt {
        relax: 1.,
        ..refine
    }
    .apply(source.clone())
    .unwrap();
    assert!(soft.metrics().volume < source.metrics().volume);
    assert_eq!(soft.metrics().genus, 1);
}

#[test]
fn every_brush_reaches_the_surface_and_honors_the_back_face() {
    let source = sphere();
    for brush in [
        Brush::Inflate,
        Brush::Smooth,
        Brush::Draw,
        Brush::Grab,
        Brush::Crease,
        Brush::Pinch,
        Brush::Flatten,
    ] {
        let mut stroke = mark(brush);
        if brush == Brush::Grab {
            stroke.delta = Some(Vec3::X * 0.2);
        }
        let edited = apply(vec![stroke.clone()]);
        assert_ne!(source.mesh(), edited.mesh(), "{brush:?}");
        assert_eq!(source.mesh().triangles, edited.mesh().triangles);
        assert_eq!(edited, apply(vec![stroke]));
    }
    let mut stamp = mark(Brush::Draw);
    stamp.radius = 3.;
    stamp.strength = 0.01;
    let result = apply(vec![stamp]);
    for (&a, &b) in source.mesh().vertices.iter().zip(&result.mesh().vertices) {
        if a.z < -0.01 {
            assert_eq!(a, b);
        }
    }
    assert!(pole(&result).z > 1.02);
}

#[test]
fn mask_is_persistent_until_removed_and_a_dense_path_does_not_stack() {
    let mut mask = mark(Brush::Mask);
    mask.strength = 1.;
    let mut free = mask.clone();
    free.strength = -1.;
    let draw = mark(Brush::Draw);
    let raised = apply(vec![draw.clone()]);
    assert!((pole(&raised).z - 1.0675).abs() < 1e-10);
    let masked = apply(vec![mask.clone(), draw.clone()]);
    let center = sphere()
        .mesh()
        .vertices
        .iter()
        .position(|v| *v == Vec3::Z)
        .unwrap();
    assert_eq!(masked.mesh().vertices[center], Vec3::Z);
    assert!(pole(&masked).z < pole(&raised).z);
    assert_ne!(masked, sphere());
    assert_eq!(apply(vec![mask, free, draw.clone()]), raised);
    let mut s = draw;
    s.path = vec![Vec3::new(-0.25, 0., 1.), Vec3::new(0.25, 0., 1.)];
    let sparse = apply(vec![s.clone()]);
    s.path.splice(1..1, [Vec3::Z, Vec3::Z]);
    let dense = apply(vec![s]);
    for (a, b) in dense.mesh().vertices.iter().zip(&sparse.mesh().vertices) {
        assert!(a.distance(*b) < 1e-12);
    }
}

#[test]
fn signed_inflate_mirror_and_seam_are_local() {
    let mut s = mark(Brush::Inflate);
    s.mirror = Some(Mirror::X);
    s.strength = -0.16;
    s.path = vec![Vec3::new(0.35, 0., 0.94)];
    let result = apply(vec![s]);
    assert!(result.metrics().volume < sphere().metrics().volume);
    let ps = &result.mesh().vertices;
    for p in ps {
        let other = Vec3::new(-p.x, p.y, p.z);
        assert!(ps.iter().any(|q| q.distance(other) < 1e-12));
    }
}

#[test]
fn limits_and_invalid_edits_are_rejected_before_publication() {
    let source = sphere();
    let mut s = Sculpt {
        subdivide: 8,
        ..Default::default()
    };
    assert!(matches!(
        s.budget(source.metrics().size),
        Err(GeometryError::Limit { .. })
    ));
    s.subdivide = 0;
    let mut miss = mark(Brush::Draw);
    miss.path[0] *= 10.;
    s.strokes = vec![mark(Brush::Draw), miss];
    assert!(matches!(
        s.apply(source.clone()),
        Err(GeometryError::SculptMiss { stroke: 1 })
    ));
    let mut bad = mark(Brush::Grab);
    assert!(bad.check().is_err());
    bad.delta = Some(Vec3::NEG_Z * 30.);
    s.strokes = vec![bad];
    assert!(s.apply(source).is_err());
    let mut invalid = mark(Brush::Flatten);
    invalid.normal = Some(Vec3::ZERO);
    assert!(invalid.check().is_err());
    invalid.normal = Some(Vec3::X);
    invalid.strength = f64::NAN;
    assert!(invalid.check().is_err());
}
