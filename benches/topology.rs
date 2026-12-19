//! Portable CPU comparison. Timings deliberately exclude file I/O and GPU work.
//! Only the parallel benchmark runs independent validations concurrently.
mod common;

use common::sample;
use serde_json::{Value, json};
use std::hint::black_box;
use std::path::Path;
use std::thread;
use theo_geom::{Mesh, Primitive, RepairOptions, Vec3};

const JOBS: usize = 64;

fn serial(name: &str, shape: Primitive, batch: usize) -> Value {
    let source = shape.mesh().unwrap();
    let solid = source.clone().validate().unwrap();
    let edge = source.triangles[0];
    let mut broken = source.clone();
    for f in broken.triangles.iter_mut().step_by(7) {
        f.swap(1, 2);
    }
    let repair = RepairOptions {
        orient: true,
        ..Default::default()
    };
    assert_eq!(broken.clone().repair(repair).unwrap().0, solid);
    let revised = || {
        let mut edit = black_box(&solid).edit();
        edit.split_between(edge[0], edge[1]).unwrap();
        edit.commit().unwrap()
    };
    let check = revised();
    assert_eq!(
        check.metrics().size.triangles,
        solid.metrics().size.triangles + 2
    );
    assert_eq!(check.metrics().genus, solid.metrics().genus);
    assert!((check.metrics().volume / solid.metrics().volume - 1.).abs() < 1e-8);
    let phases = [
        sample("validate", batch, || black_box(&source).inspect().unwrap()),
        sample("open_editor", batch * 4, || black_box(&solid).edit()),
        sample("open_split_commit", batch, revised),
        sample("clone_orient_validate", batch, || {
            black_box(&broken).clone().repair(repair).unwrap()
        }),
    ];
    json!({"id":name,"triangles":source.triangles.len(),"phases":phases})
}

fn throughput(mesh: &Mesh, workers: usize) -> Value {
    let expected = mesh.inspect().unwrap();
    let result = sample("validate_64", 1, || {
        thread::scope(|scope| {
            for w in 0..workers {
                scope.spawn(move || {
                    for _ in (w..JOBS).step_by(workers) {
                        let metrics = black_box(mesh).inspect().unwrap();
                        assert_eq!(metrics, expected);
                    }
                });
            }
        });
    });
    let ns = result["median_ns"].as_u64().unwrap();
    json!({"workers":workers,"jobs":JOBS,"median_jobs_per_second":JOBS as u64*1_000_000_000/ns,"time":result})
}

fn main() {
    // cargo test --all-targets must not collect speed measurements.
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
    let cpus = thread::available_parallelism().map_or(1, usize::from);
    let serial = [
        serial(
            "box",
            Primitive::Cuboid {
                size: Vec3::splat(2.),
            },
            100,
        ),
        serial(
            "thin_plate",
            Primitive::Cuboid {
                size: Vec3::new(2., 2., 1. / (1_u64 << 30) as f64),
            },
            100,
        ),
        serial(
            "pipe_64",
            Primitive::Pipe {
                outer: 1.,
                inner: 0.75,
                height: 2.,
                segments: 64,
            },
            2,
        ),
        serial(
            "icosphere_3",
            Primitive::Icosphere {
                radius: 1.,
                level: 3,
            },
            1,
        ),
    ];
    let task = Primitive::Icosphere {
        radius: 1.,
        level: 2,
    }
    .mesh()
    .unwrap();
    let mut counts = vec![1, 4, 8, 16, 32, cpus.min(32)];
    counts.sort_unstable();
    counts.dedup();
    let parallel: Vec<_> = counts
        .into_iter()
        .filter(|&n| n <= cpus)
        .map(|w| throughput(&task, w))
        .collect();
    let data = json!({
        "version":env!("CARGO_PKG_VERSION"),"arch":std::env::consts::ARCH,
        "os":std::env::consts::OS,"available_parallelism":cpus,
        "method":"3 warmup batches, 31 timed batches, nanoseconds per operation including result drop, nearest-rank percentiles. Parallel batches include thread start and join.",
        "serial":serial,
        "parallel_workload":{"primitive":"icosphere_2","triangles":task.triangles.len(),"unit":"64 independent inspections"},
        "parallel":parallel
    });
    let text = serde_json::to_string_pretty(&data).unwrap();
    if let Some(path) = output {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, format!("{text}\n")).unwrap();
        for r in &parallel {
            eprintln!(
                "{} workers: {} checks/s",
                r["workers"], r["median_jobs_per_second"]
            );
        }
        eprintln!("Saved {}", path.display());
    } else {
        println!("{text}");
    }
}
