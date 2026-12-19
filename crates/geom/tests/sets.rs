use theo_geom::{
    BooleanOp::*, Contact, GeometryError, Primitive, ResultKind, Solid, Transform, Vec3,
};

fn shape(p: Primitive, ops: &[Transform]) -> Solid {
    p.mesh()
        .unwrap()
        .transformed(ops)
        .unwrap()
        .validate()
        .unwrap()
}

fn compare(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-10 * b.abs(), "{a:e} expected {b:e}");
}

fn validate_pair(index: u64, a: &Solid, b: &Solid) {
    let run = |x: &Solid, y: &Solid, op| {
        let r = x
            .boolean(op, y)
            .unwrap_or_else(|e| panic!("case {index} {op:?}: {e}"));
        for (_, s) in r.shells() {
            assert_eq!(s.solid().metrics(), &s.solid().mesh().inspect().unwrap());
        }
        r
    };
    let u = run(a, b, Union);
    let i = run(a, b, Intersection);
    let d = run(a, b, Difference);
    let v = run(b, a, Union);
    let j = run(b, a, Intersection);
    let e = run(b, a, Difference);
    compare(
        u.volume() + i.volume(),
        a.metrics().volume + b.metrics().volume,
    );
    compare(i.volume() + d.volume(), a.metrics().volume);
    compare(i.volume() + e.volume(), b.metrics().volume);
    compare(u.volume(), v.volume());
    compare(u.area(), v.area());
    compare(i.volume(), j.volume());
    compare(i.area(), j.area());
    assert_eq!(u.kind(), v.kind());
    assert_eq!(i.kind(), j.kind());
    assert_eq!(u.contact(), d.contact());
    assert_eq!(i.contact(), u.contact());
}

#[test]
fn the_hole_of_a_pipe_is_outside_even_when_bounds_are_nested() {
    let pipe = shape(
        Primitive::Pipe {
            outer: 1.,
            inner: 0.5,
            height: 2.,
            segments: 16,
        },
        &[],
    );
    let rod = shape(
        Primitive::Cylinder {
            radius: 0.25,
            height: 1.,
            segments: 12,
        },
        &[],
    );
    let u = pipe.boolean(Union, &rod).unwrap();
    assert_eq!(u.contact(), Contact::Disjoint);
    assert_eq!(u.kind(), ResultKind::Separate);
    validate_pair(999_999, &pipe, &rod);
}

#[test]
fn mirrored_meridians_meet_at_exactly_shared_coordinates() {
    let sphere = Primitive::Sphere {
        radius: 1.,
        segments: 16,
        rings: 8,
    };
    let a = shape(sphere, &[]);
    let b = shape(sphere, &[Transform::Translate(Vec3::X)]);
    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            for z in [
                -std::f64::consts::FRAC_1_SQRT_2,
                std::f64::consts::FRAC_1_SQRT_2,
            ] {
                assert!(a.mesh().vertices.contains(&Vec3::new(x, y, z)));
            }
        }
    }
    validate_pair(999_998, &a, &b);
    let ring = Primitive::Torus {
        major: 1.,
        minor: 0.25,
        segments: 24,
        rings: 8,
    };
    let a = shape(ring, &[]);
    let b = shape(ring, &[Transform::Translate(Vec3::X)]);
    let u = a.boolean(Union, &b).unwrap();
    let i = a.boolean(Intersection, &b).unwrap();
    compare(u.volume() + i.volume(), 2. * a.metrics().volume);
    assert_eq!(i.components().len(), 2);
}

#[test]
fn deliberate_work_bound_is_a_diagnostic() {
    let a = shape(
        Primitive::Icosphere {
            radius: 1.,
            level: 6,
        },
        &[],
    );
    let b = shape(Primitive::Cuboid { size: Vec3::ONE }, &[]);
    assert!(matches!(
        a.boolean(Difference, &b),
        Err(GeometryError::Limit {
            resource: "boolean input triangles",
            ..
        })
    ));
}

// Increase THEO_SET_CASES to extend the same deterministic sequence. Each
// numbered case uses its own seed, so a failed run can be replayed directly.
#[test]
fn oblique_closed_meshes_obey_both_directions_of_set_identities() {
    let n = std::env::var("THEO_SET_CASES")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(8);
    let first = std::env::var("THEO_SET_START")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0u64);
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(32)
        .min(n as usize);
    std::thread::scope(|scope| {
        for worker in 0..workers {
            scope.spawn(move || {
                for idx in (first + worker as u64..first + n).step_by(workers) {
                    exercise(idx);
                }
            });
        }
    });
}

#[test]
fn narrow_ears_can_require_neighboring_diagonals_to_change_first() {
    // Two consecutive almost-collinear ears in the x = -0.65 plane.
    exercise(56);
}

fn exercise(i: u64) {
    let mut state = i ^ 0x297a_392c_b3ea_c451;
    let mut draw = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 32) as f64) / (u32::MAX as f64) - 0.5
    };
    let p = match i % 4 {
        0 => Primitive::Cuboid {
            size: Vec3::new(1.3, 1.9, 2.4),
        },
        1 => Primitive::Icosphere {
            radius: 1.,
            level: 0,
        },
        2 => Primitive::Pipe {
            outer: 1.,
            inner: 0.62,
            height: 1.75,
            segments: 9,
        },
        _ => Primitive::Cylinder {
            radius: 0.88,
            height: 1.6,
            segments: 11,
        },
    };
    let q = match (i / 4) % 3 {
        0 => Primitive::Cuboid {
            size: Vec3::new(1.7, 1.1, 1.85),
        },
        1 => Primitive::Icosphere {
            radius: 1.2,
            level: 0,
        },
        _ => Primitive::Cylinder {
            radius: 0.7,
            height: 2.,
            segments: 7,
        },
    };
    let a = shape(p, &[]);
    let b = shape(
        q,
        &[
            Transform::Rotate(Vec3::new(draw(), draw(), draw()) * 180.),
            Transform::Translate(Vec3::new(draw(), draw(), draw()) * 1.9),
        ],
    );
    validate_pair(i, &a, &b);
}
