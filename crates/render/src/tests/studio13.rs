//! Water, appearance, aperture sampling and heterogeneous air controls.
use super::{
    optics_and_light::{centre, packed},
    *,
};
use serde_json::json;

fn brook() -> Look {
    Look::parse(r#"{
        "size":[73,55],"camera":{"eye":[2,-5,2],"target":[0,0,0],"fov":42},
        "time":2.37, "bounces":3, "samples":11, "sampling":"stratified", "threads":3, "ground":"a37257",
        "environment":0.31, "indirect":{"paths":3,"guide":{"target":[-1,-3,3],"radius":1.5,"weight":0.36}},
        "sky":{"zenith":"66aaff","horizon":"fdeee1","ground":"45170e"},
        "materials":[{"color":"daffff","roughness":0.13,
             "transmission":{"amount":0.83,"ior":1.33,"distance":1.1,"attenuation":"329aa8","scatter":"65c8c0"},
             "detail":{"pattern":"current","scale":1.7,"seed":137,"bump":0.12,"contrast":0.2,"variation":0.05,
                 "flow":{"velocity":[0.2,-0.41,0.07],"streaks":0.64,"foam":0.45,"color":"deecea"}}}],
        "lights":[{"from":[-1,0,2],"angle":4,"power":3,"volume":0.21},
            {"at":[1,-2,4],"radius":0.3,"power":45,"color":"ffd19a","volume":1.3,
             "spot":{"target":[0,0,0],"inner":11,"outer":33,"breakup":0.45,
              "gobo":{"scale":[0.37,2.1],"rotate":43,"cutoff":0.3,"softness":0.6}}}],
        "atmosphere":{"density":0.063,"steps":6,"distance":18,
            "mist":{"height":0.61,"falloff":1.3,"halo":0.17,"scale":1.13,"strength":0.8,
                "drift":[0.35,-0.07,0.16],"seed":881}}
    }"#).unwrap()
}

#[test]
fn stratification_is_opt_in_and_does_not_change_data_passes() {
    assert_eq!(Look::default().sampling, Sampling::Halton);
    let s = cube();
    let mut look = brook();
    look.size = [24, 18];
    look.denoise = true;
    look.samples = 12;
    let mut old = look.clone();
    old.sampling = Sampling::Halton;
    for pass in [
        Pass::Mask,
        Pass::Depth,
        Pass::Normal,
        Pass::Albedo,
        Pass::Id,
        Pass::Beauty,
    ] {
        look.pass = pass;
        old.pass = pass;
        let a = render(&s, &look).unwrap();
        let b = render(&s, &old).unwrap();
        assert_eq!(a.pixels() == b.pixels(), pass != Pass::Beauty);
    }
    let a = render(&s, &look).unwrap();
    look.threads = Some(1);
    let b = render(&s, &look).unwrap();
    assert_eq!(a.pixels(), b.pixels());
}

#[test]
fn profile_matches_quadrature_on_level_clipped_and_sloping_rays() {
    let mist = MistSpec {
        height: 0.31,
        falloff: 1.75,
        strength: 1.,
        drift: [0.5, -0.25, 0.],
        ..Default::default()
    };
    let m = mist.checked(0.).unwrap();
    for (a, b) in [
        (-3., 8.),
        (-4., -2.),
        (0.31, 0.31),
        (1., 1.),
        (1., 1.00001),
        (3., 1.),
        (5., 0.31),
    ] {
        let n = 8192;
        let numeric = (0..n)
            .map(|i| m.profile(a + (b - a) * ((i as f64 + 0.5) / n as f64)))
            .sum::<f64>()
            / n as f64;
        assert!((m.average(a, b) - numeric).abs() < 2e-7);
        assert_eq!(m.average(a, b), m.average(b, a));
        assert!((0.0..=1.).contains(&m.average(a, b)));
    }
    let p = Vec3::new(1.5, -0.75, 2.);
    let later = mist.checked(2.).unwrap();
    assert_eq!(m.albedo(p), later.albedo(p + later.offset));
    assert_ne!(m.albedo(p), later.albedo(p));
}

#[test]
fn aperture_has_no_energy_of_its_own() {
    // The camera is inside a fully closed box. The guide points straight
    // through the lid. Removing the lid must expose a lit sky.
    let room = |lid: bool| {
        let mut walls = vec![];
        for (i, d) in [
            Vec3::NEG_Z,
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
        ]
        .into_iter()
        .enumerate()
        {
            if !lid && i == 5 {
                break;
            }
            walls.push(part(
                &format!("wall{i}"),
                Primitive::Cuboid {
                    size: Vec3::splat(5.) - d.abs() * 4.8,
                },
                d * 2.,
            ));
        }
        Scene::new(walls).unwrap()
    };
    let look = Look::parse(
        r#"{
        "size":[9,9],"samples":19,"camera":{"eye":[0,0,0],"target":[0,0,-1],"height":0.8},
        "bounces":3,"lights":[],"environment":1,"indirect":{"paths":4,
        "guide":{"target":[0,0,3],"radius":1,"weight":0.81}}}"#,
    )
    .unwrap();
    // World cameras are permitted inside the scene bounds.
    let sample = |s: &Scene| {
        let (lib, groups, view) = packed(s, &look);
        let image = lib.render(&groups, s.bounds(), &view).unwrap();
        image.pixels()[40 * 4..40 * 4 + 3].to_vec()
    };
    assert_eq!(sample(&room(true)), [0; 3]);
    assert!(sample(&room(false))[1] > 20);
}

#[test]
fn guided_mixture_preserves_the_mean_and_lowers_small_aperture_variance() {
    let surface = brdf::Brdf::new(Vec3::splat(0.7), 0., 0.76, Vec3::Z, Vec3::Z);
    let g = indirect::Guide {
        target: Vec3::Z * 5.,
        radius: 0.9,
        weight: 0.65,
    };
    assert!(g.cone(Vec3::Z * 5., Vec3::Z).is_none());
    assert!(g.cone(Vec3::ZERO, Vec3::NEG_Z).is_none());
    assert!(g.cone(Vec3::NEG_Z * 200., Vec3::Z).is_none());
    let cone = g.cone(Vec3::ZERO, Vec3::Z).unwrap();
    let stats = |guided: bool| {
        let mut total = 0.;
        let mut aperture = 0.;
        let mut second = 0.;
        // Stratified 2-D integration suffices by axial symmetry.
        let (choices, pitch) = (512, 512);
        for i in 0..choices {
            for j in 0..pitch {
                let u = (i as f64 + 0.5) / choices as f64;
                let v = (j as f64 + 0.5) / pitch as f64;
                if let Some((l, w)) = surface.sample(u, [v, 0.22], guided.then_some(cone)) {
                    total += w.x;
                    if l.z >= cone.cosine {
                        aperture += w.x;
                        second += w.x * w.x;
                    }
                }
            }
        }
        let count = (choices * pitch) as f64;
        (
            total / count,
            aperture / count,
            second / count - (aperture / count).powi(2),
        )
    };
    let (a, b, c) = stats(false);
    let (x, y, z) = stats(true);
    assert!(
        (a - x).abs() < 0.003 && (b - y).abs() < 0.001,
        "{a} {x} / {b} {y}"
    );
    assert!(z * 12. < c, "{z} {c}");
}

#[test]
fn depth_scattering_depends_on_entry_light_and_absorption() {
    let slab = |depth: f64| {
        Scene::new(vec![part(
            "surface",
            Primitive::Cuboid {
                size: Vec3::new(3., 3., depth),
            },
            Vec3::Z * (-depth * 0.5),
        )])
        .unwrap()
    };
    let mut look = Look::parse(
        r#"{
        "size":[9,9],"samples":4,"camera":{"eye":[0,0,3],"target":[0,0,0],"height":1},
        "environment":0,"bounces":1,"lights":[{"from":[0,0,1],"power":3}],
        "materials":[{"color":"ffffff","roughness":0,"transmission":{"ior":1,
        "attenuation":[0.5,0.5,0.5],"scatter":"00ffff"}}]}"#,
    )
    .unwrap();
    let thin = centre(&slab(0.05), &look);
    let deep = centre(&slab(1.), &look);
    assert_eq!(deep[0], 0);
    assert!(
        deep[1] > thin[1] + 50 && deep[1] == deep[2],
        "{thin:?} {deep:?}"
    );
    look.lights[0].from = Some([0., 0., -1.]);
    assert_eq!(centre(&slab(1.), &look), [0; 3]);
    look.lights[0].from = Some([0., 0., 1.]);
    look.materials[0].transmission.as_mut().unwrap().attenuation = Color::Linear([1.; 3]);
    assert_eq!(centre(&slab(1.), &look), [0; 3]);
}

#[test]
fn foam_controls_pigment_roughness_and_shadow_coverage() {
    let mut look = brook();
    let s = &mut look.materials[0];
    let detail = s.detail.as_mut().unwrap();
    detail.flow.as_mut().unwrap().foam = 0.73;
    let effects = optics::Effects::new(s, "water").unwrap();
    let d = effects.detail.unwrap();
    let mut opaque = 0;
    let mut clear = 0;
    for i in 0..320 {
        let p = Vec3::X * (i as f64 * 0.083);
        let (color, _, roughness, f) = d.apply(p, Vec3::Z, Vec3::ZERO, 0.);
        let shadow = effects.shadow_glass(p);
        if f == 1. {
            opaque += 1;
            assert_eq!(roughness, 0.79);
            assert!(color.min_element() > 0.6 && shadow.is_none());
        } else {
            if f == 0. {
                clear += 1;
            }
            assert!((shadow.unwrap().amount - 0.83 * (1. - f)).abs() < 1e-12);
        }
    }
    assert!(opaque > 5 && clear > 5);
}

#[test]
fn time_is_absolute_and_does_not_modify_geometry_or_glb() {
    let s = cube();
    let look = brook();
    let (lib, groups, mut view) = packed(&s, &look);
    let initial = lib.render(&groups, s.bounds(), &view).unwrap();
    let glb = |v: &Look| {
        let mut data = vec![];
        write_game_glb(&s, v, &mut data).unwrap();
        data
    };
    let mut alt = look.clone();
    alt.threads = Some(1);
    assert_eq!(
        render(&s, &look).unwrap().pixels(),
        render(&s, &alt).unwrap().pixels()
    );
    alt.time += 0.7;
    view.time = alt.time;
    let other = lib.render(&groups, s.bounds(), &view).unwrap();
    assert_ne!(initial.pixels(), other.pixels());
    view.time = look.time;
    assert_eq!(
        initial.pixels(),
        lib.render(&groups, s.bounds(), &view).unwrap().pixels()
    );
    assert_eq!(glb(&look), glb(&alt));
    for pass in [
        Pass::Mask,
        Pass::Depth,
        Pass::Id,
        Pass::Albedo,
        Pass::Normal,
    ] {
        let mut a = look.clone();
        a.pass = pass;
        alt.pass = pass;
        assert_eq!(
            render(&s, &a).unwrap().pixels() == render(&s, &alt).unwrap().pixels(),
            matches!(pass, Pass::Mask | Pass::Depth | Pass::Id)
        );
    }
}

#[test]
fn sheen_survives_all_three_glb_writers() {
    let s = cube();
    let look =
        Look::parse(r#"{"materials":[{"sheen":[0.28,0.1,0.05],"detail":{"pattern":"moss"}}]}"#)
            .unwrap();
    let (lib, _, _) = packed(&s, &look);
    let mut glbs: [Vec<u8>; 3] = std::array::from_fn(|_| vec![]);
    write_gltf(&s, &look, theo_io::Format::Glb, &mut glbs[0]).unwrap();
    write_game_glb(&s, &look, &mut glbs[1]).unwrap();
    lib.write_prototypes(&mut glbs[2]).unwrap();
    for data in glbs {
        let (doc, _) = unpack(&data);
        let key = "KHR_materials_sheen";
        let ext = &doc["materials"][0]["extensions"][key];
        assert_eq!(ext["sheenColorFactor"], json!([0.28, 0.1, 0.05]));
        assert!(
            (ext["sheenRoughnessFactor"].as_f64().unwrap() - std::f64::consts::FRAC_1_SQRT_2).abs()
                < 1e-10
        );
        assert_eq!(
            doc["extensionsUsed"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| *v == key)
                .count(),
            1
        );
    }
}

#[test]
fn invalid_transport_is_rejected_before_backend_selection() {
    for d in [
        json!({"lights":[{"at":[0,0,3],"spot":{"target":[0,0,0],"inner":7,"outer":20,"gobo":{"rotate":361}}}]}),
        json!({"materials":[{"detail":{"grain":1.1}}]}),
        json!({"materials":[{"detail":{"pattern":"current","flow":{"streaks":-0.1}}}]}),
        json!({"indirect":{"paths":0}}),
        json!({"indirect":{"paths":5}}),
        json!({"indirect":{"paths":2}}),
        json!({"bounces":1,"indirect":{"guide":{"target":[0,1,2],"weight":0.9,"radius":1}}}),
        json!({"bounces":1,"indirect":{"guide":{"target":[0,1,2],"weight":0.2,"radius":0}}}),
        json!({"time":86401}),
        json!({"atmosphere":{"mist":{"strength":1.01}}}),
        json!({"atmosphere":{"mist":{"drift":[200,0,0]}}}),
        json!({"atmosphere":{"mist":{"falloff":-1}}}),
        json!({"materials":[{"detail":{"pattern":"root","flow":{}}}]}),
        json!({"materials":[{"detail":{"pattern":"current","flow":{"foam":1.1}}}]}),
        json!({"materials":[{"detail":{"pattern":"current","flow":{"velocity":[0,-101,0]}}}]}),
        json!({"materials":[{"sheen":[0,1,2]}]}),
        json!({"materials":[{"transmission":{"scatter":"xxx"}}]}),
        json!({"sky":{"ground":"000000","zenith":"ccaabb","horizon":[-1,0,0]}}),
    ] {
        let mut look = Look::parse(&d.to_string()).unwrap();
        look.size = [9, 9];
        look.device = Device::Gpu;
        assert!(
            matches!(render(&cube(),&look), Err(Error::Invalid{path,..}) if path!="device"),
            "{d}"
        );
    }
    for d in [
        json!({"sampling":"random"}),
        json!({"sky":[]}),
        json!({"indirect":[]}),
        json!({"indirect":{"guide":[[0,0,1],1,0.5]}}),
        json!({"indirect":{"samples":1}}),
        json!({"atmosphere":{"mist":[]}}),
        json!({"materials":[{"detail":{"flow":[]}}]}),
        json!({"time":"infinite"}),
        json!({"sky":{"zenith":"123123","horizon":"123123"}}),
    ] {
        assert!(Look::parse(&d.to_string()).is_err(), "{d}");
    }
    let mut look = Look::parse(r#"{"size":[1920,1080],"samples":32,"bounces":3}"#).unwrap();
    image::limits(&look).unwrap();
    look.indirect.paths = 4;
    assert!(matches!(
        image::limits(&look),
        Err(Error::Limit {
            resource: "ray queries",
            ..
        })
    ));
    look.device = Device::Gpu;
    image::limits(&look).unwrap();
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_water_wisps_sky_guidance_and_fibres() {
    use super::studio12::compare_images;
    let scene = cube();
    let mut look = brook();
    let (lib, groups, view) = packed(&scene, &look);
    let cpu = lib.render(&groups, scene.bounds(), &view).unwrap();
    let gpu = lib
        .render(
            &groups,
            scene.bounds(),
            &Look {
                device: Device::Gpu,
                ..view
            },
        )
        .unwrap();
    compare_images(&cpu, &gpu, 1.3);
    for kind in [
        FinishPattern::Current,
        FinishPattern::Foliage,
        FinishPattern::Moss,
        FinishPattern::Root,
    ] {
        if kind != FinishPattern::Current {
            let m = &mut look.materials[0];
            m.transmission = None;
            m.sheen = Color::Linear([0.4, 0.16, 0.09]);
            let d = m.detail.as_mut().unwrap();
            d.flow = None;
            d.pattern = kind;
            d.grain = 0.82;
            d.axis = [1., -1., 0.3];
        }
        for pass in [Pass::Albedo, Pass::Normal, Pass::Beauty] {
            look.pass = pass;
            let cpu = render(&scene, &look).unwrap();
            let gpu = render(
                &scene,
                &Look {
                    device: Device::Gpu,
                    ..look.clone()
                },
            )
            .unwrap();
            compare_images(&cpu, &gpu, if pass == Pass::Beauty { 1.3 } else { 0.25 });
        }
    }
}

fn weathered() -> Look {
    Look::parse(r#"{
        "size":[68,46],"camera":{"eye":[2,-4,2],"target":[0,0,0],"fov":43},
        "samples":16,"bounces":2,"threads":3,"ground":"635440","environment":0.83,
        "sky":{"zenith":"8cb1cc","horizon":"fcdea1","ground":"521812"},
        "indirect":{"sky_exit":true,"guides":[{"target":[-2,0,4],"radius":1,"weight":0.3},{"target":[1,-2,0],"radius":1.2,"weight":0.34}]},
        "materials":[{"color":"b79c72","detail":{"pattern":"stone","bump":0.23,"weather":{"wetness":0.82,"waterline":0,"fade":0.24,"wear":0.54}}}]
    }"#).unwrap()
}
#[test]
fn humidity_and_terminal_sky_have_bounded_local_effects() {
    let mut look = weathered();
    let solid = cube();
    let sky = render(&solid, &look).unwrap();
    look.indirect.sky_exit = false;
    let base = render(&solid, &look).unwrap();
    assert_ne!(sky.pixels(), base.pixels());
    let layer = look.materials[0].detail.as_mut().unwrap();
    let wet = crate::detail::Detail::new(layer, "weather").unwrap();
    layer.weather = None;
    let dry = crate::detail::Detail::new(layer, "weather").unwrap();
    let sample =
        |m: crate::detail::Detail, z| m.apply(Vec3::Z * z, Vec3::Y, Vec3::splat(0.5), 0.84);
    assert_eq!(sample(wet, 1.), sample(dry, 1.));
    assert!(sample(wet, -1.).0.x < sample(dry, -1.).0.x);
    assert!(sample(wet, -1.).2 < sample(dry, -1.).2);
    for s in [
        json!({"indirect":{"guides":vec![json!({"target":[0,1,2],"radius":1,"weight":0.5});5]}}),
        json!({"indirect":{"sky_exit":true},"bounces":0}),
        json!({"materials":[{"detail":{"weather":{"fade":0}}}]}),
        json!({"materials":[{"detail":{"weather":{"wetness":1.1}}}]}),
    ] {
        let mut look = Look::parse(&s.to_string()).unwrap();
        look.size = [4, 4];
        assert!(render(&solid, &look).is_err());
    }
}
#[cfg(feature = "gpu")]
#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_weather_and_multiple_apertures() {
    let scene = cube();
    let mut look = weathered();
    for pass in [Pass::Normal, Pass::Albedo, Pass::Beauty] {
        look.pass = pass;
        let cpu = render(&scene, &look).unwrap();
        let gpu = render(
            &scene,
            &Look {
                device: Device::Gpu,
                ..look.clone()
            },
        )
        .unwrap();
        super::studio12::compare_images(&cpu, &gpu, 1.4);
    }
}
