use super::{camera::*, mesh::*, *};
use theo_geom::{Primitive, Transform};
use theo_io::{Part, Scene};

fn part(id: &str, primitive: Primitive, center: Vec3) -> Part {
    let mesh = primitive
        .mesh()
        .unwrap()
        .transformed(&[Transform::Translate(center)])
        .unwrap();
    Part {
        id: id.into(),
        solid: mesh.validate().unwrap(),
    }
}
fn cube() -> Scene {
    Scene::new(vec![part(
        "box",
        Primitive::Cuboid {
            size: Vec3::splat(2.),
        },
        Vec3::ZERO,
    )])
    .unwrap()
}

fn camera_scene(scene: &Scene, spec: CameraSpec) -> (Camera, Geometry) {
    let cam = Camera::new(scene, &spec, [128, 128]).unwrap();
    let data = Geometry::new(scene, cam.space).unwrap();
    (cam, data)
}

#[test]
fn exact_box_projections_without_edge_cracks() {
    for (name, axis) in [
        ("front", -Vec3::Y),
        ("back", Vec3::Y),
        ("top", Vec3::Z),
        ("bottom", -Vec3::Z),
        ("left", -Vec3::X),
        ("right", Vec3::X),
    ] {
        let mut spec = CameraSpec::view(name).unwrap();
        spec.height = Some(4.);
        let (cam, g) = camera_scene(&cube(), spec);
        let direct = Direct(&g);
        assert_eq!(cam.back, axis);
        assert_eq!(cam.up, if axis.z == 0. { Vec3::Z } else { Vec3::Y });
        let mut count = 0;
        for y in 0..128 {
            for x in 0..128 {
                let ray = cam.ray((x as f64 + 0.5) / 128., (y as f64 + 0.5) / 128.);
                let hit = direct.nearest(ray, f64::INFINITY);
                let inside = (32..96).contains(&x) && (32..96).contains(&y);
                assert_eq!(hit.is_some(), inside, "{name} / {x}, {y}");
                if let Some(h) = hit {
                    count += 1;
                    assert_eq!(g.normals[h.face as usize], axis);
                    assert_eq!(g.faces[h.face as usize].part, 0);
                    let world = cam.space.world(g.point(h));
                    assert_eq!(world.dot(axis), 1.);
                    assert_eq!(cam.depth(g.point(h)), 4.);
                }
            }
        }
        assert_eq!(count, 4096);
    }
}

#[test]
fn independent_depth_and_occlusion_in_both_orders() {
    for reverse in [false, true] {
        let mut parts = vec![
            part(
                "near",
                Primitive::Cuboid {
                    size: Vec3::new(1., 1., 0.5),
                },
                Vec3::new(0., 0., 0.75),
            ),
            part(
                "far",
                Primitive::Cuboid {
                    size: Vec3::new(3., 3., 1.),
                },
                Vec3::new(0., 0., -0.5),
            ),
        ];
        if reverse {
            parts.reverse()
        }
        let s = Scene::new(parts).unwrap();
        let spec = CameraSpec {
            eye: Some([0., 0., 5.]),
            height: Some(4.),
            ..CameraSpec::default()
        };
        let (cam, g) = camera_scene(&s, spec);
        for (u, z, id) in [(0.5, 4., "near"), (0.75, 5., "far")] {
            let ray = cam.ray(u, 0.5);
            let d = Direct(&g);
            let h = d.nearest(ray, f64::INFINITY).unwrap();
            assert!((cam.depth(g.point(h)) - z).abs() < 1e-12);
            assert_eq!(s.parts()[g.faces[h.face as usize].part as usize].id, id);
            assert!(!d.blocked(ray, (z - 0.05) / cam.space.unit));
            assert!(d.blocked(ray, (z + 0.05) / cam.space.unit));
        }
    }
}

#[test]
fn perspective_projection_shrinks_with_depth() {
    for (distance, width) in [(4., 32), (8., 16)] {
        let spec = CameraSpec {
            eye: Some([0., 0., distance + 1.]),
            fov: Some(90.),
            ..CameraSpec::default()
        };
        let (cam, g) = camera_scene(&cube(), spec);
        let n = (0..128)
            .filter(|x| {
                let ray = cam.ray((*x as f64 + 0.5) / 128., 0.5);
                Direct(&g).nearest(ray, f64::INFINITY).is_some()
            })
            .count();
        assert_eq!(n, width);
        assert_eq!(cam.height(), None);
    }
}

#[test]
fn invalid_axes_planes_and_scale_are_rejected() {
    let s = cube();
    let parse = |text| serde_json::from_str::<CameraSpec>(text).unwrap();
    for spec in [
        r#"{"from":[0,0,0]}"#,
        r#"{"eye":[0,0,0]}"#,
        r#"{"eye":[0,0,1]}"#,
        r#"{"from":[0,-1,0],"up":[0,2,0]}"#,
        r#"{"height":0}"#,
        r#"{"height":1,"fov":55}"#,
        r#"{"margin":0.5}"#,
        r#"{"fov":180}"#,
        r#"{"eye":[0,0,5],"from":[3,4,0]}"#,
    ] {
        assert!(Camera::new(&s, &parse(spec), [30, 60]).is_err(), "{spec}");
    }
}

#[test]
fn same_rays_at_small_and_large_scales() {
    let mut reference = None;
    for scale in [1., 1e-22, 1e15] {
        let s = Scene::new(vec![part(
            "ball",
            Primitive::Sphere {
                radius: scale,
                segments: 24,
                rings: 12,
            },
            Vec3::ZERO,
        )])
        .unwrap();
        let (cam, g) = camera_scene(&s, CameraSpec::default());
        let v: Vec<_> = (0..48)
            .map(|i| {
                Direct(&g)
                    .nearest(cam.ray((i as f64 + 0.5) / 48., 0.47), f64::INFINITY)
                    .is_some()
            })
            .collect();
        if let Some(old) = reference {
            assert_eq!(v, old)
        }
        reference = Some(v);
    }
}

#[test]
fn reference_rays_on_curved_and_planar_faces() {
    use std::time::Instant;
    let profile = std::env::var_os("THEO_TRACE_PROFILE").is_some();
    let n = if profile { 128 } else { 12 };
    let scene = Scene::new(vec![
        part(
            "sphere",
            Primitive::Sphere {
                radius: 1.,
                segments: 48,
                rings: 24,
            },
            Vec3::new(-1., 0., 0.),
        ),
        part(
            "box",
            Primitive::Cuboid {
                size: Vec3::new(1.6, 1.3, 1.9),
            },
            Vec3::new(1., 0., 0.),
        ),
    ])
    .unwrap();
    let (cam, g) = camera_scene(&scene, CameraSpec::default());
    let mut rays = vec![];
    for y in 0..n {
        for x in 0..n {
            rays.push(cam.ray((x as f64 + 0.5) / n as f64, (y as f64 + 0.5) / n as f64));
        }
    }
    let start = Instant::now();
    let reference: Vec<_> = rays
        .iter()
        .map(|&ray| Direct(&g).nearest(ray, f64::INFINITY))
        .collect();
    let brute_ms = start.elapsed().as_secs_f64() * 1000.;
    let start = Instant::now();
    let index = super::bvh::Index::new(&g);
    let build_ms = start.elapsed().as_secs_f64() * 1000.;
    let accel = index.trace(&g);
    let start = Instant::now();
    let actual: Vec<_> = rays
        .iter()
        .map(|&ray| accel.nearest(ray, f64::INFINITY))
        .collect();
    let trace_ms = start.elapsed().as_secs_f64() * 1000.;
    assert_eq!(actual, reference);
    for (r, hit) in rays.iter().zip(&actual) {
        assert_eq!(accel.blocked(*r, f64::INFINITY), hit.is_some());
        if let Some(h) = hit {
            assert!(!accel.blocked(*r, h.t * 0.99999));
            assert!(accel.blocked(*r, h.t * 1.00001));
        }
    }
    let hits = reference.iter().flatten().count();
    assert!(hits > rays.len() / 5 && hits < rays.len() * 4 / 5);
    if profile {
        println!(
            "{} rays on {} faces, {} hits, direct {:.4} ms, build {build_ms:.4} ms, trace {trace_ms:.4} ms",
            rays.len(),
            g.faces.len(),
            hits,
            brute_ms
        );
    }
}

fn encode_and_check(image: &Image) -> Vec<u8> {
    let mut bytes = Vec::new();
    image.write_png(&mut bytes).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(&bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!([info.width, info.height], image.size());
    assert_eq!(&pixels[..info.buffer_size()], image.pixels());
    reader.finish().unwrap();
    bytes
}

#[test]
fn png_channels_and_depth_in_metres() {
    let look = Look::parse(
        r#"{"size":[128,128],"camera":{"eye":[0,0,5],"height":4},"samples":1,"threads":1}"#,
    )
    .unwrap();
    for pass in [
        Pass::Mask,
        Pass::Depth,
        Pass::Id,
        Pass::Normal,
        Pass::Albedo,
    ] {
        let im = render(
            &cube(),
            &Look {
                pass,
                ..look.clone()
            },
        )
        .unwrap();
        encode_and_check(&im);
        let bpp = im.pixels().len() / 16384;
        let cam = im.camera();
        let delta = (cam.far - cam.near) / 65535.;
        for (i, p) in im.pixels().chunks_exact(bpp).enumerate() {
            if !(32..96).contains(&(i % 128)) || !(32..96).contains(&(i / 128)) {
                assert!(p.iter().all(|v| *v == 0));
                continue;
            }
            match pass {
                Pass::Mask => assert_eq!(p, [255]),
                Pass::Albedo => assert_eq!(p, [184, 197, 208, 255]),
                Pass::Beauty => unreachable!(),
                Pass::Id => assert_eq!(p, [0, 1]),
                Pass::Normal => assert_eq!(p, [128, 128, 255, 255]),
                Pass::Depth => {
                    let depth = cam.far - delta * u16::from_be_bytes([p[0], p[1]]) as f64;
                    assert!((depth - 4.).abs() <= delta * 0.5);
                    assert_eq!(&p[2..], [255; 2]);
                }
            }
        }
    }
}

#[test]
fn repeated_pngs_and_worker_counts() {
    let scene = cube();
    for pass in [
        Pass::Beauty,
        Pass::Mask,
        Pass::Depth,
        Pass::Id,
        Pass::Normal,
        Pass::Albedo,
    ] {
        let mut reference = None;
        for threads in [1, 4, 32] {
            let im = render(
                &scene,
                &Look {
                    size: [97, 63],
                    threads: Some(threads),
                    pass,
                    ..Look::default()
                },
            )
            .unwrap();
            assert_eq!(threads, im.workers());
            assert_eq!(im.samples(), if pass == Pass::Id { 1 } else { 4 });
            let png = encode_and_check(&im);
            if let Some(first) = reference {
                assert_eq!(first, png)
            }
            reference = Some(png);
        }
    }
}

#[test]
fn look_errors_and_allocation_limits() {
    for s in [
        r#"{"unknown":1}"#,
        r#"{"camera":{"foo":true}}"#,
        r#"{"pass":"unknown"}"#,
        r#"{"samples":1,"samples":1}"#,
        "{} {}",
        "[1]",
        "[]",
        r#"{"materials":[[]]}"#,
        r#"{"camera":[]}"#,
        r#"{"materials":[{"texture":[]}]}"#,
        "false",
    ] {
        assert!(Look::parse(s).is_err(), "{s}");
    }
    for s in [
        r#"{"size":[0,1]}"#,
        r#"{"size":[8193,1]}"#,
        r#"{"size":[4097,4096]}"#,
        r#"{"size":[4096,4096],"samples":17}"#,
        r#"{"samples":0}"#,
        r#"{"samples":513}"#,
        r#"{"threads":0}"#,
        r#"{"threads":65}"#,
    ] {
        assert!(render(&cube(), &Look::parse(s).unwrap()).is_err(), "{s}");
    }
}

fn attributed(s: &Scene, look: &Look) -> (Geometry, surface::Surface) {
    let (cam, g) = camera_scene(s, look.camera.clone());
    let p = material::Palette::new(s, look, true).unwrap();
    let surface = surface::Surface::new(&g, s, cam.space, &p, true);
    (g, surface)
}

#[test]
fn cube_has_exactly_24_box_corners_and_sharp_normals() {
    let s = cube();
    let look = Look::parse(r#"{"materials":[{"texture":{"size":32}}]}"#).unwrap();
    let (g, surface) = attributed(&s, &look);
    let mut keys = std::collections::BTreeSet::new();
    for (f, corners) in surface.corners.iter().enumerate() {
        for (i, c) in corners.iter().enumerate() {
            let n = Vec3::from_array(c.normal.map(f64::from));
            assert_eq!(n, g.normals[f]);
            assert!(c.uv.iter().all(|v| *v == 0. || *v == 1.));
            keys.insert((
                g.faces[f].indices[i],
                c.normal.map(|x| x as i32),
                c.uv.map(|x| x as i32),
            ));
        }
    }
    assert_eq!(keys.len(), 24);
    assert_eq!(s.size().vertices, 8);
    assert_eq!(s.size().triangles, 12);
}

#[test]
fn cylinder_side_normals_are_radial_across_the_uv_seam_and_caps_are_flat() {
    let s = Scene::new(vec![part(
        "can",
        Primitive::Cylinder {
            radius: 1.,
            height: 2.,
            segments: 24,
        },
        Vec3::ZERO,
    )])
    .unwrap();
    let look =
        Look::parse(r#"{"materials":[{"projection":"cylinder","texture":{"size":32}}]}"#).unwrap();
    let (g, surface) = attributed(&s, &look);
    for (f, corners) in surface.corners.iter().enumerate() {
        let cap = g.normals[f].z.abs() > 0.5;
        let mut u = [0.; 3];
        for (i, c) in corners.iter().enumerate() {
            let v = g.triangle(f as u32)[i];
            let normal = Vec3::from_array(c.normal.map(f64::from));
            let expected = if cap {
                Vec3::Z * v.z.signum()
            } else {
                Vec3::new(v.x, v.y, 0.).normalize()
            };
            assert!((normal - expected).length() < 1e-6);
            u[i] = c.uv[0];
        }
        if !cap {
            assert!((u[0] - u[1]).abs().max((u[0] - u[2]).abs()) <= 1. / 24. + 1e-6);
        }
    }
}

#[test]
fn whole_bricks_of_the_same_size_run_around_every_cylinder() {
    let look = r#"{"materials":[{"projection":"cylinder","texture":{"pattern":"brick","size":32,"scale":[0.75,0.75]}}]}"#;
    let look = Look::parse(look).unwrap();
    for radius in [0.4, 1., 3.] {
        let shape = Primitive::Cylinder {
            radius,
            height: 2.,
            segments: 24,
        };
        let s = Scene::new(vec![part("can", shape, Vec3::new(5., -2., 1.))]).unwrap();
        let (g, surface) = attributed(&s, &look);
        for (f, corners) in surface.corners.iter().enumerate() {
            if g.normals[f].z.abs() > 0.5 {
                continue;
            }
            let u = corners.map(|c| f64::from(c.uv[0]));
            let wide = u.iter().fold(f64::MIN, |a, v| a.max(*v))
                - u.iter().fold(f64::MAX, |a, v| a.min(*v));
            // A brick is a third of a metre long at this scale.
            let bricks = 24. * wide * 8.;
            assert!((bricks - bricks.round()).abs() < 1e-3, "{radius}: {bricks}");
            let around = std::f64::consts::TAU * radius;
            assert!((bricks / 3. - around).abs() < 0.17, "{radius}: {bricks}");
        }
    }
}

#[test]
fn per_part_colors_do_not_leak_across_shared_materials() {
    let make = |id, x| part(id, Primitive::Cuboid { size: Vec3::ONE }, Vec3::X * x);
    let scene = Scene::new(vec![
        make("block_1", -1.),
        make("knob", 0.),
        make("block_2", 1.),
    ])
    .unwrap();
    let mut look=Look::parse(r#"{"camera":{"from":[0,0,1],"height":2},"size":[96,48],"pass":"albedo","samples":1,"threads":1}"#).unwrap();
    look.materials
        .push(MaterialSpec::paint("block_*=a63b45").unwrap());
    look.materials.push(MaterialSpec::paint("04fca0").unwrap());
    let im = render(&scene, &look).unwrap();
    let pixel = |x: usize| &im.pixels()[4 * (24 * 96 + x)..4 * (24 * 96 + x + 1)];
    assert_eq!(pixel(24), [0xa6, 0x3b, 0x45, 255]);
    assert_eq!(pixel(48), [0x04, 0xfc, 0xa0, 255]);
    assert_eq!(pixel(72), pixel(24));
    let bytes = encode_and_check(&im);
    assert!(bytes.windows(4).any(|s| s == b"sRGB"));
}

#[test]
fn texture_repeatability_seed_separation_and_coverage() {
    let mut look=Look::parse(r#"{"size":[77,49],"samples":4,"pass":"albedo","materials":[{"texture":{"pattern":"grain","size":64}}]}"#).unwrap();
    let mut reference = None;
    let s = cube();
    for threads in [1, 4, 32] {
        look.threads = Some(threads);
        let im = render(&s, &look).unwrap();
        let data = encode_and_check(&im);
        if let Some((_, prev)) = reference {
            assert_eq!(data, prev);
        }
        reference = Some((im, data));
    }
    let (im, bytes) = reference.unwrap();
    look.seed = 99;
    let changed = render(&s, &look).unwrap();
    assert_ne!(bytes, encode_and_check(&changed));
    let alpha = |p: &Image| {
        p.pixels()
            .iter()
            .skip(3)
            .step_by(4)
            .copied()
            .collect::<Vec<_>>()
    };
    assert_eq!(alpha(&im), alpha(&changed));
    look.pass = Pass::Mask;
    assert_eq!(alpha(&changed), render(&s, &look).unwrap().pixels());
}

#[test]
fn material_typos_conflicts_and_budgets_are_errors_even_on_control_passes() {
    let s = cube();
    for json in [
        r#"{"materials":[{"parts":["BOX"]}]}"#,
        r#"{"materials":[{"parts":[]}]}"#,
        r#"{"materials":[{"parts":["box","b*"]}]}"#,
        r#"{"materials":[{},{}]}"#,
        r#"{"materials":[{"parts":["*"]}]}"#,
        r#"{"materials":[{"metal":-1}]}"#,
        r#"{"materials":[{"roughness":2}]}"#,
        r#"{"materials":[{"smooth":181}]}"#,
        r#"{"materials":[{"color":[0.1,0,1.1]}]}"#,
        r#"{"materials":[{"texture":{"size":2048}}]}"#,
        r#"{"materials":[{"texture":{"scale":[0,1]}}]}"#,
        r#"{"materials":[{"texture":{"other":"xx"}}]}"#,
    ] {
        let mut look = Look::parse(json).unwrap();
        look.pass = Pass::Mask;
        assert!(render(&s, &look).is_err(), "{json}");
    }
    for text in [
        "",
        "part=red",
        "fff",
        "aa1122,NaN",
        "steel,1,1,1",
        "000111,0,-0.3",
    ] {
        assert!(MaterialSpec::paint(text).is_err(), "{text}");
    }
}

#[test]
fn directional_light_shadow_and_finite_point_light_range() {
    let base = part(
        "table",
        Primitive::Cuboid {
            size: Vec3::new(4., 4., 0.2),
        },
        Vec3::new(0., 0., -0.1),
    );
    let block = part(
        "block",
        Primitive::Cuboid {
            size: Vec3::splat(0.4),
        },
        Vec3::new(-0.8, 0., 0.8),
    );
    let s = Scene::new(vec![base, block]).unwrap();
    let mut look=Look::parse(r#"{"size":[101,101],"samples":1,"threads":1,"camera":{"eye":[0,0,5],"target":[0,0,0],"height":4},"lights":[{"from":[-1,0,1]}],"environment":0}"#).unwrap();
    let pixel = |look: &Look, x: usize| render(&s, look).unwrap().pixels()[4 * (50 * 101 + x)];
    assert_eq!(pixel(&look, 50), 0);
    assert!(pixel(&look, 72) > 50);
    look.lights[0] = LightSpec {
        at: Some([-0.4, 0., 0.4]),
        power: 0.1,
        ..LightSpec::default()
    };
    assert!(pixel(&look, 50) > 20, "point source in front of blocker");
    look.lights[0].at = Some([-1.6, 0., 1.6]);
    assert_eq!(pixel(&look, 50), 0, "point source behind blocker");
}

#[test]
fn point_lights_obey_inverse_square_in_metres() {
    let s = cube();
    let look = Look::parse(r#"{"lights":[{"at":[0,0,4],"power":8}]}"#).unwrap();
    let cam = Camera::new(&s, &look.camera, look.size).unwrap();
    let world = world::World::new(&s, cam.space, &look).unwrap();
    let samples = sample::Samples::new(1, 0);
    let mut r = samples.stream(0, 0);
    for z in [0., 1., 2., 3.] {
        let p = cam.space.local(Vec3::Z * z);
        let (dir, i, t) = world.lights[0].sample(p, cam.space.unit, &mut r).unwrap();
        assert_eq!(dir, Vec3::Z);
        assert_eq!(t * world.unit, 4. - z);
        assert!((i.x * (4. - z) * (4. - z) - 8.).abs() < 1e-12);
    }
}

#[test]
fn transparent_ground_sky_and_data_are_independent() {
    let s = cube();
    let mut look=Look::parse(r#"{"size":[67,47],"samples":4,"threads":1,"lights":[],"environment":0,"background":"ffffff"}"#).unwrap();
    let dark = render(&s, &look).unwrap();
    assert_eq!(&dark.pixels()[..4], [255; 4]);
    assert_eq!(
        &dark.pixels()[4 * (23 * 67 + 33)..4 * (23 * 67 + 34)],
        [0, 0, 0, 255]
    );
    look.ground = Some(Color::Hex("bcbcba".to_owned()));
    look.lights = world::studio();
    look.environment = 0.8;
    look.bounces = 2;
    let lit = render(&s, &look).unwrap();
    assert!(lit.pixels().iter().skip(3).step_by(4).all(|a| *a == 255));
    assert_ne!(&lit.pixels()[..3], [255; 3]);
    look.transparent = true;
    let alpha = render(&s, &look).unwrap();
    look.pass = Pass::Mask;
    let mask = render(&s, &look).unwrap();
    assert_eq!(
        alpha
            .pixels()
            .iter()
            .skip(3)
            .step_by(4)
            .copied()
            .collect::<Vec<_>>(),
        mask.pixels()
    );
    let control = Look {
        size: look.size,
        threads: look.threads,
        pass: Pass::Mask,
        ..Look::default()
    };
    assert_eq!(render(&s, &control).unwrap().pixels(), mask.pixels());
}

#[test]
fn paths_distinguish_seeds_and_not_threads() {
    let s = cube();
    let mut look=Look::parse(r#"{"size":[51,36],"samples":9,"threads":1,"ground":"29384f","bounces":3,"lights":[{"from":[1,-2,3],"angle":12,"power":3}]}"#).unwrap();
    let first = encode_and_check(&render(&s, &look).unwrap());
    for threads in [4, 32] {
        look.threads = Some(threads);
        assert_eq!(first, encode_and_check(&render(&s, &look).unwrap()));
    }
    look.seed = 42;
    assert_ne!(first, encode_and_check(&render(&s, &look).unwrap()));
}

#[test]
fn explicit_invalid_lighting_inputs_fail_before_tracing() {
    for s in [
        r#"{"lights":[{}]}"#,
        r#"{"lights":[{"from":[0,0,0]}]}"#,
        r#"{"lights":[{"from":[1,2,3],"at":[1,2,3]}]}"#,
        r#"{"lights":[{"at":[1,2,3],"angle":2}]}"#,
        r#"{"lights":[{"from":[0,0,1],"power":-1}]}"#,
        r#"{"lights":[{"from":[0,0,1],"color":"bad"}]}"#,
        r#"{"exposure":25}"#,
        r#"{"bounces":7}"#,
        r#"{"environment":-1}"#,
        r#"{"occlusion":1.1}"#,
        r#"{"ground":[0,-1,0]}"#,
        r#"{"background":"oops"}"#,
        r#"{"size":[4096,4096],"samples":16,"bounces":6}"#,
    ] {
        assert!(render(&cube(), &Look::parse(s).unwrap()).is_err(), "{s}");
    }
}

#[test]
fn filter_respects_coverage_threads_and_nonbeauty_data() {
    let s = cube();
    let mut look =
        Look::parse(r#"{"size":[70,43],"threads":1,"bounces":2,"samples":7,"transparent":true}"#)
            .unwrap();
    let raw = render(&s, &look).unwrap();
    look.denoise = true;
    let filtered = render(&s, &look).unwrap();
    assert_ne!(raw.pixels(), filtered.pixels());
    for (a, b) in raw
        .pixels()
        .chunks_exact(4)
        .zip(filtered.pixels().chunks_exact(4))
    {
        assert_eq!(a[3], b[3]);
        if a[3] != 255 {
            assert!(a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 1))
        };
    }
    for n in [4, 32] {
        look.threads = Some(n);
        assert_eq!(
            encode_and_check(&filtered),
            encode_and_check(&render(&s, &look).unwrap())
        );
    }
    look.threads = Some(1);
    for pass in [
        Pass::Albedo,
        Pass::Id,
        Pass::Normal,
        Pass::Depth,
        Pass::Mask,
    ] {
        look.pass = pass;
        look.denoise = true;
        let a = render(&s, &look).unwrap();
        look.denoise = false;
        assert_eq!(a.pixels(), render(&s, &look).unwrap().pixels());
    }
}

#[test]
fn filter_also_preserves_black_and_purely_lit_solids() {
    let s = cube();
    let mut look=Look::parse(r#"{"size":[13,9],"samples":4,"environment":0,"lights":[],"transparent":true,"denoise":true,"threads":1}"#).unwrap();
    let dark = render(&s, &look).unwrap();
    assert!(dark.pixels().chunks_exact(4).all(|p| p[..3] == [0; 3]));
    look.lights = vec![LightSpec {
        from: Some([0., 0., 1.]),
        ..LightSpec::default()
    }];
    look.camera = CameraSpec::view("top").unwrap();
    let lit = render(&s, &look).unwrap();
    look.denoise = false;
    assert_eq!(lit.pixels(), render(&s, &look).unwrap().pixels());
    look.denoise = true;
    look.size = [4097, 2048];
    assert!(matches!(
        render(&s, &look),
        Err(Error::Limit {
            resource: "denoised pixels",
            ..
        })
    ));
}

fn unpack(bytes: &[u8]) -> (serde_json::Value, &[u8]) {
    let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!(word(4), 2);
    assert_eq!(word(8), bytes.len());
    let json_end = 20 + word(12);
    assert_eq!(&bytes[16..20], b"JSON");
    assert_eq!(&bytes[json_end + 4..json_end + 8], b"BIN\0");
    assert_eq!(word(json_end), bytes.len() - json_end - 8);
    (
        serde_json::from_slice(&bytes[20..json_end]).unwrap(),
        &bytes[json_end + 8..],
    )
}

#[test]
fn styled_cube_embeds_shared_surface_and_camera_without_adding_triangles() {
    let s = cube();
    let look=Look::parse(r#"{"size":[160,80],"camera":{"eye":[0,0,5],"height":4},"lights":[{"from":[0,0,1],"power":5},{"at":[1,2,3]}],"materials":[{"name":"Grid","metal":0.8,"roughness":0.35,"texture":{"size":32}}],"ground":"c8c0ab"}"#).unwrap();
    let mut bytes = vec![];
    write_gltf(&s, &look, theo_io::Format::Glb, &mut bytes).unwrap();
    let mut again = vec![];
    write_gltf(&s, &look, theo_io::Format::Glb, &mut again).unwrap();
    assert_eq!(bytes, again);
    let (doc, bin) = unpack(&bytes);
    assert_eq!(doc["meshes"].as_array().unwrap().len(), 1);
    let primitive = &doc["meshes"][0]["primitives"][0];
    let attributes = &primitive["attributes"];
    let acc = |idx: &serde_json::Value| &doc["accessors"][idx.as_u64().unwrap() as usize];
    for key in ["POSITION", "NORMAL", "TEXCOORD_0"] {
        assert_eq!(acc(&attributes[key])["count"], 24);
    }
    assert_eq!(acc(&primitive["indices"])["count"], 36);
    assert_eq!(doc["bufferViews"][0]["byteStride"], 32);
    assert_eq!(doc["nodes"].as_array().unwrap().len(), 4);
    assert_eq!(doc["nodes"][1]["matrix"][13], 5.);
    assert_eq!(doc["nodes"][1]["matrix"][10], 0.);
    assert_eq!(doc["cameras"][0]["orthographic"]["xmag"], 4.);
    assert_eq!(doc["cameras"][0]["orthographic"]["ymag"], 2.);
    assert_eq!(doc["nodes"][2]["matrix"][9], 1.);
    assert_eq!(
        doc["nodes"][3]["translation"],
        serde_json::json!([1., 3., -2.])
    );
    assert_eq!(
        doc["extensions"]["KHR_lights_punctual"]["lights"][0]["intensity"],
        5.
    );
    let view = &doc["bufferViews"][doc["images"][0]["bufferView"].as_u64().unwrap() as usize];
    let start = view["byteOffset"].as_u64().unwrap() as usize;
    let len = view["byteLength"].as_u64().unwrap() as usize;
    let mut reader = png::Decoder::new(std::io::Cursor::new(&bin[start..start + len]))
        .read_info()
        .unwrap();
    assert!(reader.info().srgb.is_some());
    let mut texels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut texels).unwrap();
    let palette = material::Palette::new(&s, &look, true).unwrap();
    assert_eq!(&texels, &palette.get(0).texture.as_ref().unwrap().pixels);
    let pbr = &doc["materials"][0]["pbrMetallicRoughness"];
    assert_eq!(pbr["metallicFactor"], 0.8);
    assert_eq!(pbr["roughnessFactor"], 0.35);
    assert_eq!(pbr["baseColorTexture"]["index"], 0);
    assert_eq!(s.size().vertices, 8);
}

#[test]
fn no_unused_textures_lamps_or_unbound_materials() {
    let look=Look::parse(r#"{"lights":[],"camera":{"fov":60},"materials":[{"texture":{}},{"parts":["box"],"color":"0080ff"}]}"#).unwrap();
    let s = cube();
    let mut bytes = vec![];
    write_gltf(&s, &look, theo_io::Format::Gltf, &mut bytes).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    for key in [
        "extensions",
        "extensionsUsed",
        "images",
        "samplers",
        "textures",
    ] {
        assert!(doc.get(key).is_none());
    }
    assert_eq!(doc["materials"].as_array().unwrap().len(), 1);
    let rgb = &doc["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"];
    assert_eq!(rgb[0], 0.);
    assert!((rgb[1].as_f64().unwrap() - 0.2158605001).abs() < 1e-8);
    assert_eq!(rgb[2], 1.);
    assert_eq!(doc["cameras"][0]["type"], "perspective");
    assert!(
        doc["buffers"][0]["uri"]
            .as_str()
            .unwrap()
            .starts_with("data:application/octet-stream;base64,")
    );
    assert!(write_gltf(&s, &look, theo_io::Format::Obj, std::io::sink()).is_err());
}

#[test]
fn spherical_uvs_interpolate_locally_at_seam_and_poles() {
    let scene = Scene::new(vec![part(
        "orb",
        Primitive::Sphere {
            radius: 1.,
            segments: 32,
            rings: 16,
        },
        Vec3::ZERO,
    )])
    .unwrap();
    let look =
        Look::parse(r#"{"materials":[{"projection":"sphere","texture":{"size":32}}]}"#).unwrap();
    let (_, surface) = attributed(&scene, &look);
    let mut poles = 0;
    for corners in surface.corners {
        for (i, c) in corners.iter().enumerate() {
            let other = corners[(i + 1) % 3].uv;
            assert!((c.uv[0] - other[0]).abs() < 1. / 32. + 1e-6);
            assert!((c.uv[1] - other[1]).abs() < 1. / 16. + 1e-6);
            if c.uv[1] == 0. || c.uv[1] == 1. {
                poles += 1;
                let midpoint = 0.5 * (other[0] + corners[(i + 2) % 3].uv[0]);
                assert!((c.uv[0] - midpoint).abs() < 1e-6);
            }
        }
    }
    assert_eq!(poles, 64);
}

#[test]
fn deterministic_uv_shift_follows_name_across_reordering() {
    let a = part("oak", Primitive::Cuboid { size: Vec3::ONE }, -Vec3::X);
    let b = part("ash", Primitive::Cuboid { size: Vec3::ONE }, Vec3::X);
    let left = Scene::new(vec![a.clone(), b.clone()]).unwrap();
    let right = Scene::new(vec![b, a]).unwrap();
    let look=Look::parse(r#"{"pass":"albedo","size":[80,64],"samples":4,"threads":1,"materials":[{"texture":{"pattern":"grain","size":32,"seed":45,"vary":true}}]}"#).unwrap();
    let (_, s) = attributed(&left, &look);
    assert_ne!(s.corners[0][0].uv, s.corners[12][0].uv);
    assert_eq!(
        render(&left, &look).unwrap().pixels(),
        render(&right, &look).unwrap().pixels()
    );
}

#[test]
fn look_arrays_are_bounded_during_reading() {
    let list = |n: usize, what: &str| vec![what; n].join(",");
    for (field, maximum) in [("lights", 256), ("materials", 257)] {
        let text = |n| format!("{{\"{field}\":[{}]}}", list(n, "{}"));
        assert!(Look::parse(&text(maximum)).is_ok());
        let err = Look::parse(&text(maximum + 1)).unwrap_err();
        assert!(err.to_string().contains(field), "{err}");
    }
    let ids = list(257, r#""block""#);
    let s = format!("{{\"materials\":[{{\"parts\":[{ids}]}}]}}");
    let err = Look::parse(&s).unwrap_err();
    assert!(err.to_string().contains("materials[0].parts"), "{err}");
}

#[test]
fn accelerated_shadow_ranges_coincident_faces_and_edge_rays_match_reference() {
    let box_at = |id| {
        part(
            id,
            Primitive::Cuboid {
                size: Vec3::new(1.3, 1.4, 1.5),
            },
            Vec3::new(0.9, 0., 0.),
        )
    };
    let scene = Scene::new(vec![
        box_at("first"),
        box_at("same"),
        part(
            "ball",
            Primitive::Sphere {
                radius: 0.82,
                segments: 16,
                rings: 8,
            },
            Vec3::new(-1., 0.2, 0.),
        ),
        part(
            "sheet",
            Primitive::Cuboid {
                size: Vec3::new(2., 2., 1e-8),
            },
            Vec3::new(0., 0., -1.),
        ),
    ])
    .unwrap();
    let (cam, g) = camera_scene(&scene, CameraSpec::default());
    let index = super::bvh::Index::new(&g);
    let fast = index.trace(&g);
    let slow = Direct(&g);
    let profile = std::env::var_os("THEO_TRACE_PROFILE").is_some();
    let count = if profile { 131072u32 } else { 256 };
    let mut hits = 0;
    // At 31197, cancellation on a 1e-8 m edge used to put the reported
    // distance just in front of the box and lose a shadow endpoint.
    for i in (0..count).chain((!profile).then_some(31197)) {
        let v = |index: u32| sample::uniform(i * 16 + index) - 0.5;
        let p = Vec3::new(v(1), v(2), v(3));
        let q = Vec3::new(v(4), v(5), v(6));
        let vertex = g.vertices[i as usize % g.vertices.len()];
        let tri = g.triangle(i % g.faces.len() as u32);
        let ray = match i % 8 {
            0 => Ray {
                origin: p * 6.,
                dir: (q - p * 6.).normalize(),
            },
            1 => Ray {
                origin: cam.eye,
                dir: (vertex - cam.eye).normalize(),
            },
            2 => Ray {
                origin: p * 3.,
                dir: Vec3::new(1e-14, -1., 1e-32).normalize(),
            },
            3 => Ray {
                origin: p * 2.,
                dir: Vec3::new(-0., 0., 1.),
            },
            4 => Ray {
                origin: vertex,
                dir: q.normalize(),
            },
            5 => Ray {
                origin: p,
                dir: ((tri[0] + tri[1]) * 0.5 - p).normalize(),
            },
            6 => Ray {
                origin: p * 2.,
                dir: Vec3::X,
            },
            _ => cam.ray(v(10) + 0.5, v(11) + 0.5),
        };
        let maximum = if i % 3 == 0 {
            v(14) + 0.51
        } else {
            f64::INFINITY
        };
        let expected = slow.nearest(ray, maximum);
        assert_eq!(fast.nearest(ray, maximum), expected, "ray {i}");
        assert_eq!(fast.blocked(ray, maximum), expected.is_some(), "shadow {i}");
        if let Some(h) = expected {
            hits += 1;
            assert_ne!(
                g.faces[h.face as usize].part, 1,
                "equal depths keep the first part"
            );
            let delta = g.point(h) - (ray.origin + ray.dir * h.t);
            assert!(delta.abs().max_element() < 1e-10, "ray {i} {delta:?}");
            assert!(
                fast.blocked(ray, h.t),
                "ray {i} {ray:?} hit {h:?} triangle {:?} point {:?} by ray {:?} slow block={} fast nearest {:?}",
                g.triangle(h.face),
                g.point(h),
                ray.origin + ray.dir * h.t,
                slow.blocked(ray, h.t),
                fast.nearest(ray, h.t)
            );
        }
    }
    assert!(hits > count / 10);
    if profile {
        println!(
            "{count} mixed rays, {hits} hits, matching distances, faces, barycentrics and visibility"
        );
    }
}

#[test]
fn encoding_write_errors_propagate_instead_of_succeeding() {
    struct Short;
    impl std::io::Write for Short {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let look = Look {
        size: [4, 4],
        threads: Some(1),
        ..Look::default()
    };
    let image = render(&cube(), &look).unwrap();
    assert!(
        matches!(image.write_png(Short),Err(Error::Io(e)) if e.kind()==std::io::ErrorKind::BrokenPipe)
    );
    assert!(
        matches!(write_gltf(&cube(),&look,theo_io::Format::Glb,Short),Err(Error::Io(e)) if e.kind()==std::io::ErrorKind::BrokenPipe)
    );
}

mod caustic_paths;
mod many_lamps;
mod optics_and_light;
mod soils;
mod studio12;
mod studio13;
