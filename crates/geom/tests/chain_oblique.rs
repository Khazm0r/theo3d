//! Retessellated cuts become fresh inputs. Check both operand orders and
//! conservation, including results with disconnected or hollow components.
use theo_geom::{
    BooleanOp::{self, *},
    BooleanResult as Set, Primitive, Transform, Vec3,
};

fn exercise(case: u64) {
    let mut state = 0x9fe0_a14c_5ce8_6223 ^ case;
    let mut random = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 32) as f64) / (u32::MAX as f64) - 0.5
    };
    let mut vec = || Vec3::new(random(), random(), random());
    let place = |p: Primitive, ops: &[Transform]| {
        Set::from(
            p.mesh()
                .unwrap()
                .transformed(ops)
                .unwrap()
                .validate()
                .unwrap(),
        )
    };
    let mut shifted = |p: Primitive| {
        place(
            p,
            &[
                Transform::Rotate(vec() * 180.),
                Transform::Translate(vec() * 1.8),
            ],
        )
    };
    let shape = |i: u64| match i % 4 {
        0 => Primitive::Cuboid {
            size: Vec3::new(1.7, 1.3, 1.9),
        },
        1 => Primitive::Cylinder {
            radius: 0.72,
            height: 1.75,
            segments: 7,
        },
        2 => Primitive::Icosphere {
            radius: 1.15,
            level: 0,
        },
        _ => Primitive::Pipe {
            outer: 1.05,
            inner: 0.72,
            height: 1.4,
            segments: 8,
        },
    };
    let boolean = |a: &Set, kind: BooleanOp, b: &Set, phase: &str| {
        a.boolean(kind, b)
            .unwrap_or_else(|e| panic!("case {case}, {phase}, {kind:?}: {e}"))
    };
    let a = place(shape(case), &[]);
    let b = shifted(shape(case / 4));
    let c = shifted(shape(case / 16));
    let pair = boolean(
        &a,
        [Union, Difference, Intersection][(case / 64 % 3) as usize],
        &b,
        "first",
    );
    let union = boolean(&pair, Union, &c, "second");
    let inside = boolean(&pair, Intersection, &c, "second");
    let outside = boolean(&pair, Difference, &c, "second");
    let other = boolean(&c, Difference, &pair, "swapped");
    let reverse = boolean(&c, Intersection, &pair, "swapped");
    let near = |x: f64, y: f64| {
        assert!(
            (x - y).abs() <= 1e-10 * y.abs().max(1.),
            "case {case}: {x:e} vs {y:e}"
        )
    };
    near(union.volume() + inside.volume(), pair.volume() + c.volume());
    near(outside.volume() + inside.volume(), pair.volume());
    near(other.volume() + inside.volume(), c.volume());
    near(inside.volume(), reverse.volume());
    near(inside.area(), reverse.area());
    near(union.area() + inside.area(), pair.area() + c.area());
    assert_eq!(inside.kind(), reverse.kind(), "case {case}");
    assert_eq!(union.contact(), outside.contact(), "case {case}");
    for result in [&union, &inside, &outside, &other, &reverse] {
        for (_, s) in result.shells() {
            assert_eq!(s.solid().metrics(), &s.solid().mesh().inspect().unwrap());
        }
    }
}

#[test]
fn arbitrary_oblique_three_body_chains() {
    let number = |key, default| {
        std::env::var(key)
            .ok()
            .map_or(default, |s| s.parse::<u64>().unwrap())
    };
    let first = number("THEO_OBLIQUE_START", 0);
    let count = number("THEO_OBLIQUE_CASES", 8);
    assert!(count > 0);
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(32)
        .min(count as usize);
    std::thread::scope(|scope| {
        for i in 0..workers {
            scope.spawn(move || {
                for case in (first + i as u64..first + count).step_by(workers) {
                    exercise(case);
                }
            });
        }
    });
}
