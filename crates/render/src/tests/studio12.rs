//! Cross-backend controls and native material checks. Tests that need a
//! physical adapter are explicitly ignored on headless CI.
use super::*;
use sample::Samples;
use serde_json::json;

fn portrait() -> Look {
    Look::parse(r##"{
        "size":[83,59],"camera":{"eye":[2,-5,2],"target":[0,0,0],"fov":44,"lens":{"focus":5.3,"radius":0.052}},
        "materials":[{"color":"5b869f","roughness":0.47,"metal":0.25,
        "detail":{"pattern":"oxide","scale":2,"tint":"a9774d","seed":44,
            "deposit":{"color":"754c30","scale":2.21,"coverage":0.4,"slope":0.6,"roughness":0.75,"bump":0.13}},
        "coat":{"weight":0.79,"roughness":0.25}}],
        "lights":[{"at":[1,-2,4],"area":{"target":[0,0,0],"size":[3,1],"up":[0,1,0]},"power":48,"color":"ffcc98","volume":0.4},
        {"at":[-4,-3,2],"spot":{"target":[0,0,0],"outer":42,"inner":22,"breakup":0.4},"radius":0.5,"color":"aaddff","power":36}],
        "ground":"bba98b","bounces":3,"samples":9,"denoise":true,"direct_limit":3.8,"indirect_limit":1.4,
        "atmosphere":{"density":0.012,"steps":4},"bloom":{},"film":{"saturation":1.15},
        "threads":2,"seed":47291
    }"##).unwrap()
}

#[test]
fn thin_lens_focus_is_a_plane_and_control_rays_stay_pinhole() {
    let look = portrait();
    let cam = Camera::new(&cube(), &look.camera, look.size).unwrap();
    let path = Samples::new(32, 42);
    let [radius, focus] = cam.lens.unwrap();
    let (u, v) = (0.12, 0.68);
    let pin = cam.ray(u, v);
    let target = pin.origin + pin.dir * (focus / -cam.back.dot(pin.dir));
    let mut moment = 0.;
    for i in 0..32 {
        let mut r = path.stream(56, i);
        let ray = cam.path_ray(u, v, Pass::Beauty, &mut r);
        let at = ray.origin + ray.dir * (focus / -cam.back.dot(ray.dir));
        assert!(at.distance(target) < 1e-12);
        let d = ray.origin.distance(cam.eye) / radius;
        assert!(d <= 1.00000001);
        moment += d * d;
        let mask = cam.path_ray(u, v, Pass::Id, &mut r);
        assert_eq!((mask.origin, mask.dir), (pin.origin, pin.dir));
    }
    assert!((0.42..0.58).contains(&(moment / 32.)));
}

#[test]
fn rectangular_source_has_a_back_and_respects_power_and_area() {
    let scene = cube();
    let mut look = Look::parse(
        r#"{
        "camera":{"eye":[0,0,4],"height":4},"size":[12,12],"samples":64,"environment":0,
        "lights":[{"at":[0,0,3],"power":10,"area":{"target":[0,0,0],"size":[1,1]}}]
    }"#,
    )
    .unwrap();
    let energy = |l: &Look| -> usize {
        render(&scene, l)
            .unwrap()
            .pixels()
            .chunks_exact(4)
            .skip(64)
            .take(4)
            .map(|p| p[0] as usize)
            .sum()
    };
    let small = energy(&look);
    look.lights[0].area.as_mut().unwrap().size = [10., 10.];
    let broad = energy(&look);
    look.lights[0].power = 1.;
    let dim = energy(&look);
    look.lights[0].area.as_mut().unwrap().target = [0., 0., 5.];
    let back = energy(&look);
    assert!(
        small > broad && broad > dim && dim > back && back == 0,
        "{small} {broad} {dim} {back}"
    );
}
#[test]
fn film_is_neutral_at_mid_grey_and_rolls_off_monotonically() {
    for toe in [0., 0.012, 0.15] {
        let film = FilmSpec {
            toe,
            ..Default::default()
        };
        assert_eq!(film.map(Vec3::ZERO), Vec3::ZERO);
        assert!(film.map(Vec3::splat(0.18)).distance(Vec3::splat(0.18)) < 1e-12);
        let mut prev = 0.;
        for x in [0.001, 0.012, 0.11, 0.18, 0.34, 0.44, 0.9, 1., 2., 32., 1e8] {
            let v = film.map(Vec3::new(x, x * 0.43, x * 0.035));
            assert!(v.x > prev && v.x <= 1. && v.x >= v.y && v.y >= v.z && v.z >= 0.);
            prev = v.x;
        }
    }
}
#[test]
fn layer_has_deterministic_orientation_bias_and_endpoints() {
    let mut look = portrait();
    let detail = look.materials[0].detail.as_mut().unwrap();
    detail.axis = [0., 0., 1.];
    let base = Vec3::new(0.2, 0.4, 0.8);
    let apply = |ds: &DetailSpec, n: Vec3, i: u32| {
        let layer = crate::detail::Detail::new(ds, "detail").unwrap();
        let p = Vec3::new(i as f64 * 0.093, i as f64 * 0.037, -0.6);
        layer.apply(p, n, base, 0.321)
    };
    let mut bare = detail.clone();
    bare.deposit = None;
    let mut top = 0;
    let mut bottom = 0;
    for i in 0..160 {
        if apply(detail, Vec3::Z, i) != apply(&bare, Vec3::Z, i) {
            top += 1;
        }
        if apply(detail, -Vec3::Z, i) != apply(&bare, -Vec3::Z, i) {
            bottom += 1;
        }
    }
    assert!(top > bottom + 32, "{top} {bottom}");
    detail.deposit.as_mut().unwrap().coverage = 0.;
    assert_eq!(apply(detail, Vec3::Z, 6), apply(&bare, Vec3::Z, 6));
    detail.deposit.as_mut().unwrap().coverage = 1.;
    let (c, n, r, _) = apply(detail, -Vec3::Z, 6);
    assert!(c.is_finite() && n.is_normalized() && n.z < 0.);
    assert_eq!(r, 0.75);
}
#[test]
fn studio_and_coat_change_only_beauty_for_a_fixed_model() {
    let scene = cube();
    let mut look = portrait();
    for pass in [
        Pass::Mask,
        Pass::Depth,
        Pass::Normal,
        Pass::Id,
        Pass::Albedo,
        Pass::Beauty,
    ] {
        look.pass = pass;
        let mut other = look.clone();
        let a = render(&scene, &look).unwrap();
        other.camera.lens = None;
        other.direct_limit = 0.;
        other.film = None;
        other.materials[0].coat = None;
        let b = render(&scene, &other).unwrap();
        assert_eq!(a.pixels() == b.pixels(), pass != Pass::Beauty);
    }
    let mut alt = look.clone();
    alt.threads = Some(1);
    let reference = render(&scene, &look).unwrap();
    assert_eq!(reference.pixels(), render(&scene, &alt).unwrap().pixels());
    alt.materials[0].coat = None;
    assert_ne!(reference.pixels(), render(&scene, &alt).unwrap().pixels());
    alt.materials[0].coat = Some(CoatSpec {
        weight: 0.,
        roughness: 0.1,
    });
    let zero = render(&scene, &alt).unwrap();
    alt.materials[0].coat = None;
    assert_eq!(zero.pixels(), render(&scene, &alt).unwrap().pixels());
}
#[test]
fn invalid_controls_are_reported_before_any_gpu_access() {
    let scene = cube();
    for mut d in [
        json!({"camera":{"lens":{"radius":0.05,"focus":2.}}}),
        json!({"camera":{"fov":42,"lens":{"radius":1,"focus":0.5}}}),
        json!({"camera":{"fov":42,"lens":{"radius":-1,"focus":1}}}),
        json!({"lights":[{"from":[1,0,0],"area":{"target":[0,0,0],"size":[1,1]}}]}),
        json!({"lights":[{"at":[0,0,4],"radius":1,"area":{"target":[0,0,0],"size":[1,1]}}]}),
        json!({"lights":[{"at":[0,0,4],"area":{"target":[0,0,4],"size":[1,1]}}]}),
        json!({"lights":[{"at":[0,0,4],"area":{"target":[0,0,0],"size":[1,1],"up":[0,0,1]}}]}),
        json!({"lights":[{"at":[0,0,4],"area":{"target":[0,0,0],"size":[1,0]}}]}),
        json!({"lights":[{"at":[0,0,4],"spot":{"target":[0,0,0],"outer":30,"inner":20},"area":{"target":[0,0,0],"size":[1,2]}}]}),
        json!({"film":{"saturation":4}}),
        json!({"film":{"toe":-1}}),
        json!({"film":{"shoulder":1}}),
        json!({"film":{"bleach":1.1}}),
        json!({"direct_limit":-1}),
        json!({"materials":[{"coat":{"weight":-1,"roughness":0.2}}]}),
        json!({"materials":[{"detail":{"deposit":{"scale":1,"coverage":1.1,"roughness":0.8,"color":"304050"}}}]}),
    ] {
        d["size"] = json!([8, 8]);
        d["device"] = json!("gpu");
        let look = Look::parse(&d.to_string()).unwrap();
        match render(&scene, &look) {
            Err(Error::Invalid { path, .. }) if path != "device" => {}
            _ => panic!("expected a settings diagnostic before rendering {d}"),
        }
    }
    for d in [
        r#"{"device":"cuda"}"#,
        r#"{"film":{"gamma":2}}"#,
        r#"{"camera":{"lens":{"radius":1}}}"#,
    ] {
        assert!(Look::parse(d).is_err());
    }
}

#[test]
fn selection_defaults_to_cpu_and_auto_reports_failures() {
    let mut look = portrait();
    assert_eq!(look.device, Device::Cpu);
    let scene = cube();
    let cpu = || render(&scene, &look);
    let mut auto = look.clone();
    auto.device = Device::Auto;
    let image = backend::choose(
        &auto,
        #[cfg(feature = "gpu")]
        || Err(Error::invalid("device", "injected unavailable adapter")),
        cpu,
    )
    .unwrap();
    assert_eq!(image.pixels(), cpu().unwrap().pixels());
    assert_eq!(image.renderer()["requested"], "auto");
    assert_eq!(image.renderer()["device"], "cpu");
    assert!(image.renderer()["fallback"].is_string());
    look.device = Device::Gpu;
    let fail = backend::choose(
        &look,
        #[cfg(feature = "gpu")]
        || Err(Error::invalid("device", "injected unavailable adapter")),
        || panic!("gpu is strict"),
    );
    assert!(matches!(fail,Err(Error::Invalid{path,..}) if path=="device"));
}

#[test]
fn native_controls_never_change_the_exported_mesh_and_coat_survives_gltf() {
    let scene = cube();
    let mut look = portrait();
    let packed = GameMaterials::new(&scene, &look, None, None).unwrap();
    let mut lib = Library::default();
    lib.insert("source".into(), packed.join(&scene).unwrap());
    let mut glbs: [Vec<u8>; 3] = std::array::from_fn(|_| vec![]);
    write_gltf(&scene, &look, theo_io::Format::Glb, &mut glbs[0]).unwrap();
    write_game_glb(&scene, &look, &mut glbs[1]).unwrap();
    lib.write_prototypes(&mut glbs[2]).unwrap();
    for glb in &glbs {
        let (doc, _) = unpack(glb);
        let coat = &doc["materials"][0]["extensions"]["KHR_materials_clearcoat"];
        assert_eq!(coat["clearcoatFactor"], 0.79);
        assert_eq!(coat["clearcoatRoughnessFactor"], 0.25);
        assert_eq!(
            doc["extensionsUsed"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| *v == "KHR_materials_clearcoat")
                .count(),
            1
        );
    }
    look.materials[0].detail = None;
    look.camera.lens = None;
    look.direct_limit = 0.;
    look.film = None;
    look.device = Device::Gpu;
    let mut alt = vec![];
    write_gltf(&scene, &look, theo_io::Format::Glb, &mut alt).unwrap();
    assert_eq!(alt, glbs[0]);
}

#[cfg(feature = "gpu")]
pub(super) fn compare_images(a: &Image, b: &Image, tolerance: f64) {
    assert_eq!(a.pixels().len(), b.pixels().len());
    assert_eq!(a.renderer()["device"], "cpu");
    assert_eq!(b.renderer()["device"], "gpu");
    assert_eq!(b.renderer()["ray_query"], true);
    let error = if a.pass == Pass::Depth {
        let values = |x: &[u8]| u16::from_be_bytes([x[0], x[1]]);
        a.pixels()
            .chunks_exact(2)
            .zip(b.pixels().chunks_exact(2))
            .map(|(x, y)| f64::from(values(x).abs_diff(values(y))) / 257.)
            .sum::<f64>()
            * 2.
    } else {
        a.pixels()
            .iter()
            .zip(b.pixels())
            .map(|(x, y)| f64::from(x.abs_diff(*y)))
            .sum::<f64>()
    };
    let mae = error / a.pixels().len() as f64;
    println!(
        "{:?} on {}, mean absolute difference {mae:.5}",
        a.pass,
        b.renderer()["adapter"]
    );
    assert!(mae <= tolerance);
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_single_glass_floor_textures_and_all_passes() {
    let scene = cube();
    let mut look = portrait();
    look.materials[0].texture = Some(
        serde_json::from_value(json!({"pattern":"stone","other":"974116","scale":[3,4]})).unwrap(),
    );
    // Odd resolution, nonuniform lens jitter and multiple bounded dispatches.
    look.samples = 19;
    for pass in [
        Pass::Mask,
        Pass::Id,
        Pass::Depth,
        Pass::Normal,
        Pass::Albedo,
        Pass::Beauty,
    ] {
        look.pass = pass;
        let cpu = render(&scene, &look).unwrap();
        let other = Look {
            device: Device::Gpu,
            ..look.clone()
        };
        let gpu = render(&scene, &other).unwrap();
        compare_images(&cpu, &gpu, if pass == Pass::Beauty { 1.5 } else { 0.12 });
        if pass == Pass::Beauty {
            assert!(gpu.renderer()["dispatches"].as_u64().unwrap() > 1);
            let auto = render(
                &scene,
                &Look {
                    device: Device::Auto,
                    ..look.clone()
                },
            )
            .unwrap();
            assert_eq!(auto.renderer()["device"], "gpu");
            assert_eq!(gpu.pixels(), auto.pixels());
        }
    }
    look.materials[0].metal = 0.;
    look.materials[0].transmission = Some(
        serde_json::from_value(
            json!({"amount":0.76,"ior":1.33,"distance":2,"attenuation":"58c9ee"}),
        )
        .unwrap(),
    );
    for depth in [0, 1, 3] {
        look.bounces = depth;
        look.denoise = depth > 0;
        look.transparent = true;
        let cpu = render(&scene, &look).unwrap();
        let gpu = render(
            &scene,
            &Look {
                device: Device::Gpu,
                ..look.clone()
            },
        )
        .unwrap();
        compare_images(&cpu, &gpu, 1.5);
    }
}
#[cfg(feature = "gpu")]
#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_multi_mesh_reuse_and_transformed_ids() {
    let mut lib = Library::default();
    let scene = cube();
    let mut look = portrait();
    let mut b = scene.bounds();
    let mesh = GameMaterials::new(&scene, &look, None, None)
        .unwrap()
        .join(&scene)
        .unwrap();
    let first = lib.insert("a".into(), mesh);
    look.materials[0].color = serde_json::from_value(json!("70bf51")).unwrap();
    let other = GameMaterials::new(&scene, &look, None, None)
        .unwrap()
        .join(&scene)
        .unwrap();
    let second = lib.insert("b".into(), other);
    let mut nodes = vec![];
    for (i, x) in [-3., 0., 3.].into_iter().enumerate() {
        nodes.push(LayoutNode {
            name: format!("n{i}"),
            object_id: [21, 322, 60123][i],
            mesh: if i == 1 { second } else { first },
            position: [x, 0., 0.],
            scale: 0.72 + 0.07 * i as f32,
            degrees: i as f32 * 38.,
        });
    }
    let groups = [LayoutGroup {
        name: "all".into(),
        nodes,
    }];
    b.min = Vec3::new(-4.5, -1.5, -1.);
    b.max = Vec3::new(4.5, 1.5, 1.);
    look.materials.clear();
    look.camera = CameraSpec {
        height: Some(6.),
        ..CameraSpec::view("front").unwrap()
    };
    look.size = [697, 247];
    look.samples = 1;
    look.pass = Pass::Id;
    let a = lib.render(&groups, b, &look).unwrap();
    let c = lib
        .render(
            &groups,
            b,
            &Look {
                device: Device::Gpu,
                ..look.clone()
            },
        )
        .unwrap();
    assert_eq!(a.pixels(), c.pixels());
    assert_eq!(c.renderer()["unique_meshes"], 2);
    assert_eq!(c.renderer()["instances"], 3);
    assert_eq!(c.renderer()["stored_triangles"], 24);
    assert_eq!(c.renderer()["dispatches"], 2);
    for id in [21u16, 322, 60123] {
        assert!(c.pixels().chunks_exact(2).any(|p| p == id.to_be_bytes()));
    }
    look.size = [159, 81];
    look.samples = 11;
    for pass in [Pass::Albedo, Pass::Normal, Pass::Beauty] {
        look.pass = pass;
        let a = lib.render(&groups, b, &look).unwrap();
        let c = lib
            .render(
                &groups,
                b,
                &Look {
                    device: Device::Gpu,
                    ..look.clone()
                },
            )
            .unwrap();
        compare_images(&a, &c, if pass == Pass::Beauty { 1.5 } else { 0.3 });
    }
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_worked_surfaces_and_ageing_match() {
    let scene = cube();
    for pattern in [
        "wood", "planks", "tiles", "blocks", "hewn", "plaster", "marble", "granite", "concrete",
        "metal", "weave", "plain",
    ] {
        for age in [0., 0.8] {
            let look = Look::parse(
                &json!({"size":[97,71],"camera":{"eye":[2,-5,2],"target":[0,0,0],"fov":34},
                    "samples":4,"environment":1,
                    "materials":[{"color":"8f7a60","roughness":0.6,"metal":0.5,"detail":{
                        "pattern":pattern,"scale":2.3,"bump":0.6,"contrast":0.5,"seed":7,
                        "axis":[1,0,0],"age":{"edges":age,"dirt":age,"streaks":age,
                        "rust":age,"dust":age,"cracks":age}}}]})
                .to_string(),
            )
            .unwrap();
            for pass in [Pass::Albedo, Pass::Normal, Pass::Beauty] {
                let cpu = render(
                    &scene,
                    &Look {
                        pass,
                        ..look.clone()
                    },
                )
                .unwrap();
                let device = Device::Gpu;
                let gpu = render(
                    &scene,
                    &Look {
                        pass,
                        device,
                        ..look.clone()
                    },
                )
                .unwrap();
                compare_images(&cpu, &gpu, if pass == Pass::Beauty { 1.5 } else { 0.3 });
            }
        }
    }
}
