//! Fixed workloads with no disk access or third-party benchmark framework.
use serde_json::json;
use std::hint::black_box;
mod common;
use common::sample;
use theo_geom::{Primitive, Transform, Vec3};
use theo_io::{Format, Part, Scene};

fn main() {
    // cargo test --all-targets builds/runs this binary without --bench.
    if !std::env::args().any(|a| a == "--bench") {
        return;
    }
    let ops = [
        Transform::Rotate(Vec3::new(33., 14., 21.)),
        Transform::Scale(Vec3::new(2., -0.5, 1.25)),
        Transform::Translate(Vec3::new(3., 4., 5.)),
    ];
    let fixtures = [
        (
            "box",
            Primitive::Cuboid {
                size: Vec3::new(1., 2., 3.),
            },
            100,
        ),
        (
            "cylinder_64",
            Primitive::Cylinder {
                radius: 1.,
                height: 2.,
                segments: 64,
            },
            1,
        ),
        (
            "sphere_32x16",
            Primitive::Sphere {
                radius: 1.,
                segments: 32,
                rings: 16,
            },
            1,
        ),
        (
            "torus_64x24",
            Primitive::Torus {
                major: 1.,
                minor: 0.25,
                segments: 64,
                rings: 24,
            },
            1,
        ),
        (
            "icosphere_4",
            Primitive::Icosphere {
                radius: 1.,
                level: 4,
            },
            1,
        ),
    ];
    let mut rows = vec![];
    for (name, shape, batch) in fixtures {
        let mesh = shape.mesh().unwrap();
        let solid = mesh.clone().validate().unwrap();
        let scene = Scene::new(vec![Part {
            id: "subject".into(),
            solid,
        }])
        .unwrap();
        let phases = [
            sample("generate", batch * 4, || black_box(shape).mesh().unwrap()),
            sample("clone_transform", batch * 4, || {
                black_box(&mesh)
                    .clone()
                    .transformed(black_box(&ops))
                    .unwrap()
            }),
            sample("validate", batch, || black_box(&mesh).inspect().unwrap()),
            sample("glb_with_f32_check", batch, || {
                let mut out = vec![];
                black_box(&scene).write(Format::Glb, &mut out).unwrap();
                out
            }),
        ];
        rows.push(json!({"case":name,"vertices":mesh.vertices.len(),"triangles":mesh.triangles.len(),"phases":phases}));
    }
    println!("{}",serde_json::to_string_pretty(&json!({
        "method":"3 warmup batches, 31 timed batches, nanoseconds per operation including result drop, nearest-rank percentiles",
        "cases":rows
    })).unwrap());
}
