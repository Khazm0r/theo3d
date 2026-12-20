//! Integrated opt-in material, light, atmosphere and control-pass checks.
use super::*;

pub(super) fn packed(s: &Scene, look: &Look) -> (Library, Vec<LayoutGroup>, Look) {
    let source = GameMaterials::new(s, look, None, None).unwrap();
    let mut lib = Library::default();
    let mesh = lib.insert("source".into(), source.join(s).unwrap());
    let groups = vec![LayoutGroup {
        name: "scene".into(),
        nodes: vec![LayoutNode {
            name: "shape".into(),
            object_id: 1,
            mesh,
            position: [0.; 3],
            scale: 1.,
            degrees: 0.,
        }],
    }];
    let mut view = look.clone();
    view.materials.clear();
    (lib, groups, view)
}

pub(super) fn centre(s: &Scene, look: &Look) -> [u8; 3] {
    let (lib, groups, view) = packed(s, look);
    let primary = render(s, look).unwrap();
    let instance = lib.render(&groups, s.bounds(), &view).unwrap();
    let i = (look.size[0] * look.size[1] / 2 * 4) as usize;
    for k in i..i + 4 {
        assert!(
            primary.pixels()[k].abs_diff(instance.pixels()[k]) <= 1,
            "pixel {k}: {} vs {}",
            primary.pixels()[k],
            instance.pixels()[k]
        );
    }
    primary.pixels()[i..i + 3].try_into().unwrap()
}

fn block(id: &str, p: [f64; 3], d: [f64; 3]) -> Part {
    part(
        id,
        Primitive::Cuboid {
            size: Vec3::from_array(d),
        },
        Vec3::from_array(p),
    )
}

#[test]
fn camera_crosses_both_interfaces_and_uses_actual_thickness() {
    let s = Scene::new(vec![
        block("slab", [0.; 3], [2.; 3]),
        block("panel", [0., 0., -2.], [3., 3., 0.1]),
    ])
    .unwrap();
    let mut look = Look::parse(r#"{
        "size":[9,9],"samples":4,"threads":1,"camera":{"eye":[0,0,5],"height":2,"target":[0,0,0]},
        "materials":[
        {"parts":["slab"],"color":"ffffff","transmission":{"ior":1,"attenuation":[0.25,0.5,1],"distance":2,"thickness":0.001}},
        {"parts":["panel"],"emission":[0.5,0.5,0.5]}],
        "environment":0,"bounces":1,"lights":[]
    }"#).unwrap();
    assert_eq!(centre(&s, &look), [0; 3]);
    look.bounces = 2;
    let expected = color::encode(Vec3::new(0.125, 0.25, 0.5));
    assert_eq!(centre(&s, &look), expected);
    look.materials[0].transmission.as_mut().unwrap().thickness = 100.;
    assert_eq!(centre(&s, &look), expected);
    look.indirect_limit = 0.25;
    assert_eq!(
        centre(&s, &look),
        color::encode(Vec3::new(0.0625, 0.125, 0.25))
    );
}

#[test]
fn transmitted_shadow_is_coloured_and_never_ignores_a_second_opaque_blocker() {
    let make = |extra| {
        let mut parts = vec![
            block("table", [0., 0., -0.1], [4., 4., 0.2]),
            block("pane", [-0.8, 0., 0.8], [0.45; 3]),
        ];
        if extra {
            parts.push(block("wall", [-1.45, 0., 1.45], [0.3; 3]));
        }
        Scene::new(parts).unwrap()
    };
    let mut look=Look::parse(r#"{
        "size":[15,15],"samples":1,"threads":1,"camera":{"eye":[0,0,5],"target":[0,0,0],"height":4},
        "materials":[{"parts":["pane"],"color":"ffffff","transmission":{"ior":1.1,"attenuation":[0.02,0.3,1],"distance":0.45}},{"color":"ffffff"}],
        "lights":[{"from":[-1,0,1]}],"environment":0
    }"#).unwrap();
    let [r, g, b] = centre(&make(false), &look);
    assert!(r < g && g < b && b > 65, "{r} {g} {b}");
    assert_eq!(centre(&make(true), &look), [0; 3]);
    look.materials[0].transmission = None;
    assert_eq!(centre(&make(false), &look), [0; 3]);
}

#[test]
fn cone_scatter_is_shadowed_and_stops_at_the_first_surface() {
    let build = |closed| {
        let mut parts = vec![block("back", [0., 0., -0.1], [4., 4., 0.2])];
        if closed {
            parts.push(block("wall", [-1., 0., 2.], [0.2, 1.9, 1.9]));
        }
        Scene::new(parts).unwrap()
    };
    let mut look=Look::parse(r#"{
        "size":[15,15],"samples":6,"threads":1,"camera":{"eye":[0,0,5],"target":[0,0,0],"height":3},
        "environment":0,"atmosphere":{"density":0.1,"color":"000000","steps":6},
        "lights":[{"at":[-2,0,2],"power":20,"spot":{"target":[0,0,2],"inner":5,"outer":12},"volume":8}]
    }"#).unwrap();
    assert!(centre(&build(false), &look)[0] > 50);
    assert_eq!(centre(&build(true), &look), [0; 3]);
    look.lights[0].range = Some(1.);
    assert_eq!(centre(&build(false), &look), [0; 3]);
    look.lights[0].range = Some(4.);
    assert!(centre(&build(false), &look)[0] > 50);
    look.atmosphere.as_mut().unwrap().distance = 1.;
    assert_eq!(centre(&build(false), &look), [0; 3]);
}

#[test]
fn all_face_details_keep_geometry_and_parallel_output_stable() {
    let s = cube();
    let mut look = Look::parse(
        r#"{
        "size":[41,39],"samples":5,"threads":1,"bounces":2,"denoise":true,"seed":9191,
        "transparent":true,"atmosphere":{"density":0.016,"steps":2},
        "lights":[{"at":[0,-4,4],"power":20,"radius":0.5,"volume":0.8,
          "spot":{"target":[0,0,0],"inner":8,"outer":34,"breakup":0.65}}],
        "bloom":{"threshold":0.2,"radius":0.04},"materials":[{"color":"d0aa81"}]
    }"#,
    )
    .unwrap();
    let refpass = |pass| {
        let mut r = look.clone();
        r.pass = pass;
        render(&s, &r).unwrap().pixels
    };
    let controls = [
        Pass::Mask,
        Pass::Depth,
        Pass::Id,
        Pass::Albedo,
        Pass::Normal,
    ];
    let baseline = controls.map(refpass);
    for kind in [
        "bark", "stone", "fabric", "ripples", "oxide", "current", "root", "moss", "foliage",
    ] {
        let d = serde_json::json!({"pattern":kind,"scale":3,"bump":0.35,"contrast":0.8,"seed":53});
        look.materials[0].detail = Some(serde_json::from_value(d).unwrap());
        for (i, p) in controls.iter().enumerate() {
            look.pass = *p;
            let data = render(&s, &look).unwrap();
            assert_eq!(data.pixels() == baseline[i], i < 3, "{p:?} / {kind}");
        }
        look.pass = Pass::Beauty;
        look.threads = Some(1);
        let one = render(&s, &look).unwrap();
        look.threads = Some(32);
        let many = render(&s, &look).unwrap();
        assert_eq!(one.pixels(), many.pixels());
        for (i, px) in one.pixels().chunks_exact(4).enumerate() {
            assert_eq!(px[3], baseline[0][i]);
        }
        let (lib, groups, mut view) = packed(&s, &look);
        let a = lib.render(&groups, s.bounds(), &view).unwrap();
        view.threads = Some(1);
        let b = lib.render(&groups, s.bounds(), &view).unwrap();
        assert_eq!(a.pixels(), b.pixels());
    }
}

#[test]
fn glb_extensions_match_direct_game_and_layout_outputs() {
    let s = cube();
    let look=Look::parse(r#"{
      "lights":[{"at":[0,0,4],"range":7.5,"spot":{"target":[0,0,0],"inner":10,"outer":20}}],
      "materials":[{"emission":[8,4,0],"transmission":{"ior":1.33,"amount":0.65,"thickness":0.125,"distance":2,"attenuation":[0.5,0.75,1]}}]
    }"#).unwrap();
    let (lib, groups, _) = packed(&s, &look);
    let mut out: [Vec<u8>; 4] = std::array::from_fn(|_| vec![]);
    write_gltf(&s, &look, theo_io::Format::Glb, &mut out[0]).unwrap();
    write_game_glb(&s, &look, &mut out[1]).unwrap();
    lib.write(&groups, &mut out[2]).unwrap();
    lib.write_prototypes(&mut out[3]).unwrap();
    for (i, bytes) in out.iter().enumerate() {
        let (doc, _) = unpack(bytes);
        let m = &doc["materials"][0];
        let e = &m["extensions"];
        assert_eq!(m["emissiveFactor"], serde_json::json!([1., 0.5, 0.]));
        assert_eq!(e["KHR_materials_emissive_strength"]["emissiveStrength"], 8.);
        assert_eq!(e["KHR_materials_ior"]["ior"], 1.33);
        assert_eq!(e["KHR_materials_transmission"]["transmissionFactor"], 0.65);
        let volume = &e["KHR_materials_volume"];
        assert_eq!(volume["attenuationDistance"], 2.);
        assert_eq!(volume["thicknessFactor"], 0.125);
        assert_eq!(
            volume["attenuationColor"],
            serde_json::json!([0.5, 0.75, 1.])
        );
        let used = doc["extensionsUsed"].as_array().unwrap();
        for k in e.as_object().unwrap().keys() {
            assert_eq!(used.iter().filter(|v| *v == k).count(), 1, "{k}");
        }
        let light = &doc["extensions"]["KHR_lights_punctual"]["lights"][0];
        if i == 0 {
            assert_eq!(light["type"], "spot");
            assert_eq!(light["range"], 7.5);
            for (p, a) in [("innerConeAngle", 10_f64), ("outerConeAngle", 20.)] {
                assert!((light["spot"][p].as_f64().unwrap() - a.to_radians()).abs() < 1e-6);
            }
        } else {
            assert!(light.is_null());
        }
    }
}

#[test]
fn optical_settings_are_validated_before_work_and_volume_rays_are_counted() {
    let s = cube();
    for invalid in [
        r#"{"materials":[{"detail":{"pattern":"stone","axis":[0,0,0]}}]}"#,
        r#"{"materials":[{"detail":{"pattern":"stone","seed":-1}}]}"#,
        r#"{"materials":[{"detail":{"pattern":"rust"}}]}"#,
        r#"{"materials":[{"detail":{"pattern":"stone","scale":0}}]}"#,
        r#"{"materials":[{"detail":{"pattern":"stone","bump":2.1}}]}"#,
        r#"{"materials":[{"detail":{"pattern":"stone","fake":true}}]}"#,
        r#"{"materials":[{"emission":[1,-0.01,2]}]}"#,
        r#"{"materials":[{"metal":0.1,"transmission":{}}]}"#,
        r#"{"materials":[{"transmission":{"distance":0}}]}"#,
        r#"{"materials":[{"transmission":{"amount":0}}]}"#,
        r#"{"materials":[{"transmission":{"ior":0.9}}]}"#,
        r#"{"lights":[{"from":[0,0,1],"radius":1}]}"#,
        r#"{"lights":[{"from":[0,0,1],"volume":101}]}"#,
        r#"{"lights":[{"from":[0,0,1],"spot":{"target":[0,1,1],"inner":0,"outer":2}}]}"#,
        r#"{"lights":[{"at":[0,0,1],"spot":{"target":[0,0,1],"inner":0,"outer":2}}]}"#,
        r#"{"lights":[{"at":[0,0,1],"spot":{"target":[0,0,0],"inner":30,"outer":20}}]}"#,
        r#"{"atmosphere":{"density":-1}}"#,
        r#"{"atmosphere":{"start":4,"distance":4}}"#,
        r#"{"atmosphere":{"steps":25}}"#,
        r#"{"bloom":{"threshold":-1}}"#,
        r#"{"bloom":{"radius":0}}"#,
        r#"{"indirect_limit":-1}"#,
        r#"{"contrast":0}"#,
        r#"{"lights":[{"from":[0,0,1],"range":8}]}"#,
        r#"{"lights":[{"at":[0,0,1],"range":0}]}"#,
    ] {
        if let Ok(mut look) = Look::parse(invalid) {
            look.size = [4, 4];
            assert!(render(&s, &look).is_err(), "accepted {invalid}");
        }
    }
    let mut look = Look::parse(r#"{"size":[2000,2000],"samples":40,"lights":[{"from":[1,2,3],"volume":1}],"atmosphere":{"steps":24}}"#).unwrap();
    assert!(matches!(
        image::limits(&look),
        Err(Error::Limit {
            resource: "ray queries",
            ..
        })
    ));
    look.lights[0].volume = 0.;
    image::limits(&look).unwrap();
}

#[test]
fn range_fades_direct_and_volume_light_and_contrast_keeps_middle_grey() {
    let s = cube();
    let mut look = Look::parse(
        r#"{"size":[5,5],"samples":1,"camera":{"eye":[0,0,4],"height":2},
        "environment":0,"lights":[{"at":[0,0,3],"power":5,"range":2}],"contrast":1.5}"#,
    )
    .unwrap();
    assert_eq!(centre(&s, &look), [0; 3]);
    look.lights[0].range = Some(2.5);
    let half = centre(&s, &look)[0];
    look.lights[0].range = None;
    assert!(half > 0 && half < centre(&s, &look)[0]);
    let w = world::World::new(&s, Space::new(&s), &look).unwrap();
    let grey = Vec3::splat(0.18);
    assert!(w.display(grey).distance(grey) < 1e-12);
    assert!(w.display(grey * 0.5).x < 0.09);
    assert!(w.display(grey * 2.).x > 0.36);
}
