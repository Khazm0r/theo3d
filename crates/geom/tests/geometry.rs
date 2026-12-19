use std::f64::consts::{PI, TAU};
use theo_geom::{Primitive, Primitive::*, Transform, Vec3};

fn close(actual: f64, expected: f64, rel: f64) {
    assert!(
        (actual - expected).abs() <= rel * expected.abs(),
        "expected {expected}, got {actual}, tolerance {rel}"
    );
}

fn polygon_area(n: u32) -> f64 {
    let n = f64::from(n);
    n * 0.5 * (TAU / n).sin()
}

#[test]
fn analytical_polygonal_volume_and_area() {
    for n in [3, 4, 5, 11, 32, 63] {
        let a = polygon_area(n);
        let half_angle = PI / f64::from(n);
        let p = 2. * f64::from(n) * half_angle.sin();
        let h = 3.5;
        let r = 2.0;
        for t in [0., 0.625, 2., 4.] {
            let shape = if r == t {
                Cylinder {
                    radius: r,
                    height: h,
                    segments: n,
                }
            } else {
                Cone {
                    radius: r,
                    top: t,
                    height: h,
                    segments: n,
                }
            };
            let m = shape.mesh().unwrap().inspect().unwrap();
            let slant = h.hypot((t - r) * half_angle.cos());
            close(m.volume, a * h * (r * r + t * r + t * t) / 3., 2e-14);
            close(
                m.area,
                a * (r * r + t * t) + p * (r + t) * slant / 2.,
                2e-14,
            );
            assert_eq!(m.genus, 0);
        }
        let pipe = Pipe {
            inner: 1.,
            outer: r,
            height: h,
            segments: n,
        }
        .mesh()
        .unwrap()
        .inspect()
        .unwrap();
        close(pipe.volume, a * (r * r - 1.) * h, 2e-14);
        close(pipe.area, 2. * a * (r * r - 1.) + p * (r + 1.) * h, 2e-14);
        assert_eq!(pipe.genus, 1);
        let torus = Torus {
            major: r,
            minor: 0.5,
            segments: n,
            rings: 7,
        }
        .mesh()
        .unwrap()
        .inspect()
        .unwrap();
        close(torus.volume, 2. * a * r * polygon_area(7) * 0.25, 2e-14);
        assert_eq!(torus.genus, 1);
    }
}

#[test]
fn increasing_resolution_converges_to_ideal_surfaces() {
    for (family, ideal_area, ideal_volume) in [
        (0, 4. * PI, 4. * PI / 3.),
        (1, 4. * PI, 4. * PI / 3.),
        (2, 4. * PI + 4. * PI, 4. * PI / 3. + 2. * PI),
        (3, 4. * PI * PI * 2., 2. * PI * PI * 2.),
    ] {
        let (mut prev_area, mut prev_volume) = (0., 0.);
        for k in 0..4 {
            let segments = 6 << k;
            let rings = segments / 2;
            let shape = match family {
                0 => Sphere {
                    radius: 1.,
                    segments,
                    rings,
                },
                1 => Icosphere {
                    radius: 1.,
                    level: k,
                },
                2 => Capsule {
                    radius: 1.,
                    height: 4.,
                    segments,
                    rings,
                },
                _ => Torus {
                    major: 2.,
                    minor: 1.,
                    segments,
                    rings,
                },
            };
            let m = shape.mesh().unwrap().inspect().unwrap();
            assert!(m.area < ideal_area && m.area > prev_area);
            assert!(m.volume < ideal_volume && m.volume > prev_volume);
            (prev_area, prev_volume) = (m.area, m.volume);
        }
        close(prev_volume, ideal_volume, 0.02);
        close(prev_area, ideal_area, 0.02);
    }
}

#[test]
fn volume_tracks_the_absolute_determinant_over_many_orders_of_magnitude() {
    use Transform::*;
    let shapes: [Primitive; 8] = [
        Cuboid {
            size: Vec3::new(1., 2., 3.),
        },
        Cylinder {
            radius: 3.,
            height: 1.,
            segments: 7,
        },
        Cone {
            radius: 3.,
            top: 0.,
            height: 1.,
            segments: 5,
        },
        Sphere {
            radius: 2.,
            segments: 5,
            rings: 4,
        },
        Capsule {
            radius: 1.,
            height: 5.,
            segments: 5,
            rings: 3,
        },
        Icosphere {
            radius: 2.,
            level: 1,
        },
        Pipe {
            outer: 2.,
            inner: 1.,
            height: 0.3,
            segments: 5,
        },
        Torus {
            major: 1.,
            minor: 0.25,
            segments: 6,
            rings: 4,
        },
    ];
    for shape in shapes {
        let mesh = shape.mesh().unwrap();
        let initial = mesh.inspect().unwrap();
        for magnitude in [1e-45, 1e-12, 1., 1e12, 1e25] {
            let ops = [
                Rotate(Vec3::new(17., -11., 21.)),
                Scale(Vec3::new(2., -3., 0.125) * magnitude),
                Rotate(Vec3::new(12., 165., -351.)),
                Translate(Vec3::new(2., 3., 5.) * magnitude),
            ];
            let result = mesh.clone().transformed(&ops).unwrap().inspect().unwrap();
            assert_eq!(initial.genus, result.genus);
            close(
                result.volume,
                initial.volume * 0.75 * magnitude.powi(3),
                1e-12,
            );
        }
    }
}

#[test]
fn scalings_and_rigid_transforms_preserve_expected_areas() {
    let mesh = Cuboid {
        size: Vec3::new(1., 2., 3.),
    }
    .mesh()
    .unwrap();
    let result = mesh
        .transformed(&[
            Transform::Scale(Vec3::new(-2., -1., -2.)),
            Transform::Rotate(Vec3::new(123., 231., 76.)),
            Transform::Translate(Vec3::new(3., 5., 8.)),
        ])
        .unwrap()
        .inspect()
        .unwrap();
    close(result.area, 56., 1e-14);
    close(result.volume, 24., 1e-14);
}
