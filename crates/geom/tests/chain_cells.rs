//! Independent, integral cell oracle. All operation planes are distinct on
//! each axis. This eliminates accidental lower-dimensional contacts without
//! filtering any of the generated cases or using the kernel's predicates.
use theo_geom::{
    BooleanOp::{self, *},
    BooleanResult as Set, Primitive, Transform, Vec3,
};
type Box3 = [[i32; 3]; 2];

fn example(case: u64) -> ([Box3; 5], [BooleanOp; 4]) {
    let mut state = case ^ 0x1337_a79b_f664_37a1;
    let mut next = |n: i32| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 32) % n as u64) as i32
    };
    let mut boxes = [[[0; 3]; 2]; 5];
    let mut ops = [Difference; 4];
    let all = [Union, Intersection, Difference];
    for i in [0, 2] {
        let nested = next(4) != 0;
        for axis in 0..3 {
            let origin = 8 * (next(7) - 3) + i as i32;
            let radius = 8 * (next(4) + 3);
            boxes[i][0][axis] = origin - radius;
            boxes[i][1][axis] = origin + radius;
            let offset = if nested { 0 } else { 8 * (next(15) - 7) };
            let inner = 8 * (next(2) + 1);
            boxes[i + 1][0][axis] = origin + 1 + offset - inner;
            boxes[i + 1][1][axis] = origin + 1 + offset + inner;
        }
        if !nested {
            ops[i / 2] = all[next(3) as usize];
        }
    }
    for axis in 0..3 {
        let origin = 8 * (next(9) - 4) + 4;
        let radius = 8 * (next(5) + 1);
        boxes[4][0][axis] = origin - radius;
        boxes[4][1][axis] = origin + radius;
    }
    for op in &mut ops[2..] {
        *op = all[next(3) as usize];
    }
    (boxes, ops)
}
fn material(op: BooleanOp, a: bool, b: bool) -> bool {
    match op {
        Union => a || b,
        Intersection => a && b,
        Difference => a && !b,
    }
}

fn measure(boxes: [Box3; 5], ops: [BooleanOp; 4]) -> [(i64, i64); 2] {
    let axes: [Vec<i32>; 3] = std::array::from_fn(|d| {
        let mut v: Vec<_> = boxes.iter().flatten().map(|p| p[d]).collect();
        v.sort_unstable();
        v
    });
    let evaluate = |p: [i32; 3]| {
        let [a, b, c, d, e] = boxes.map(|[lo, hi]| (0..3).all(|k| lo[k] <= p[k] && p[k] < hi[k]));
        let first = material(ops[2], material(ops[0], a, b), material(ops[1], c, d));
        [first, material(ops[3], first, e)]
    };
    let mut result = [(0, 0); 2];
    for x in axes[0].windows(2) {
        for y in axes[1].windows(2) {
            for z in axes[2].windows(2) {
                let p = [x[0], y[0], z[0]];
                let d = [x, y, z].map(|w| w[1] - w[0]);
                let inside = evaluate(p);
                for i in 0..2 {
                    if !inside[i] {
                        continue;
                    }
                    result[i].0 += i64::from(d[0] * d[1] * d[2]);
                    for k in 0..3 {
                        for step in [-1, d[k]] {
                            let mut q = p;
                            q[k] += step;
                            if !evaluate(q)[i] {
                                result[i].1 += i64::from(d[(k + 1) % 3] * d[(k + 2) % 3]);
                            }
                        }
                    }
                }
            }
        }
    }
    result
}

fn trial(case: u64) {
    let (boxes, ops) = example(case);
    let [a, b, c, d, e] = boxes.map(|[lo, hi]| {
        let v = |p: [i32; 3]| Vec3::from_array(p.map(f64::from));
        let size = v(hi) - v(lo);
        Set::from(
            Primitive::Cuboid { size }
                .mesh()
                .unwrap()
                .transformed(&[Transform::Translate((v(lo) + v(hi)) * 0.5)])
                .unwrap()
                .validate()
                .unwrap(),
        )
    });
    let run = |x: &Set, y: &Set, i: usize| {
        x.boolean(ops[i], y)
            .unwrap_or_else(|e| panic!("case {case}, step {i}, {ops:?}, {boxes:?}: {e}"))
    };
    let first = run(&run(&a, &b, 0), &run(&c, &d, 1), 2);
    let second = run(&first, &e, 3);
    for (model, (v, s)) in [first, second].into_iter().zip(measure(boxes, ops)) {
        assert!(
            (model.volume() - v as f64).abs() < 1e-7 && (model.area() - s as f64).abs() < 1e-7,
            "case {case}, {ops:?}, {boxes:?}, got {} / {}, want {v} / {s}",
            model.volume(),
            model.area()
        );
        for (_, shell) in model.shells() {
            assert_eq!(
                shell.solid().metrics(),
                &shell.solid().mesh().inspect().unwrap()
            );
        }
    }
}
#[test]
fn five_solids_against_an_integer_oracle() {
    let number = |key, default| {
        std::env::var(key)
            .ok()
            .map_or(default, |s| s.parse::<u64>().unwrap())
    };
    let first = number("THEO_CHAIN_START", 0);
    let count = number("THEO_CHAIN_CASES", 16);
    assert!(count > 0);
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(32)
        .min(count as usize);
    std::thread::scope(|scope| {
        for i in 0..workers {
            scope.spawn(move || {
                for case in (first + i as u64..first + count).step_by(workers) {
                    trial(case);
                }
            });
        }
    });
}
