//! Serial 0.2b CPU work on pre-validated inputs, including result checks.
mod common;

use common::sample;
use serde_json::{Value, json};
use std::hint::black_box;
use std::path::Path;
use theo_geom::{BooleanOp, Primitive, Solid, Transform, Vec3};

fn cube(size: Vec3, ops: &[Transform]) -> Solid {
    Primitive::Cuboid { size }
        .mesh()
        .unwrap()
        .transformed(ops)
        .unwrap()
        .validate()
        .unwrap()
}

fn bench(name: &str, a: &Solid, op: BooleanOp, b: &Solid, volume: f64, batch: usize) -> Value {
    let run = || black_box(a).boolean(op, black_box(b)).unwrap();
    let result = run();
    assert!((result.volume() - volume).abs() <= 1e-12 * volume.abs());
    let triangles: usize = result
        .shells()
        .map(|(_, s)| s.solid().metrics().size.triangles)
        .sum();
    let mut time = sample(name, batch, run);
    time["input_triangles"] = json!(a.metrics().size.triangles + b.metrics().size.triangles);
    time["output_triangles"] = json!(triangles);
    time
}

fn main() {
    if !std::env::args().any(|a| a == "--bench") {
        return;
    }
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .filter(|s| s != "--bench")
        .collect();
    let output = match args.as_slice() {
        [] => None,
        [opt, path] if opt == "--save" => Some(Path::new(path)),
        _ => panic!("expected --save output.json"),
    };
    use BooleanOp::*;
    let a = cube(Vec3::splat(2.), &[]);
    let shifted = cube(Vec3::splat(2.), &[Transform::Translate(Vec3::X)]);
    let small = cube(Vec3::ONE, &[]);
    let turn = cube(Vec3::splat(2.), &[Transform::Rotate(Vec3::Z * 45.)]);
    let square = cube(Vec3::new(1., 1., 4.), &[]);
    let bore = Primitive::Cylinder {
        radius: 0.5,
        height: 4.,
        segments: 32,
    }
    .mesh()
    .unwrap()
    .validate()
    .unwrap();
    let bevel = || black_box(&a).bevel(0, 1, 0.25).unwrap();
    assert_eq!(bevel().metrics().volume, 7.9375);
    let mut chamfer = sample("bevel", 100, bevel);
    chamfer["input_triangles"] = json!(12);
    chamfer["output_triangles"] = json!(16);
    let phases = [
        bench("union", &a, Union, &shifted, 12., 100),
        bench("cavity", &a, Difference, &small, 7., 200),
        bench("tunnel", &a, Difference, &square, 6., 20),
        bench(
            "intersection_45",
            &a,
            Intersection,
            &turn,
            16. * (2.0_f64.sqrt() - 1.),
            1,
        ),
        bench(
            "bore_32",
            &a,
            Difference,
            &bore,
            8. - 8. * (std::f64::consts::PI / 16.).sin(),
            1,
        ),
        chamfer,
    ];
    let data = json!({
        "version":env!("CARGO_PKG_VERSION"),"arch":std::env::consts::ARCH,
        "os":std::env::consts::OS,
        "method":"One thread, validated operands prepared outside timing, 3 warmup + 31 timed batches. Nanoseconds per operation including result drop, nearest-rank percentiles. No CLI, export or GPU.",
        "phases":phases
    });
    let text = serde_json::to_string_pretty(&data).unwrap();
    if let Some(path) = output {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, format!("{text}\n")).unwrap();
        for row in phases {
            eprintln!("{}: {} ns", row["phase"], row["median_ns"]);
        }
    } else {
        println!("{text}");
    }
}
