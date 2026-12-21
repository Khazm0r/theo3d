//! An independent ruler for the displacement of light, not of the camera.
//! View an opaque bed from the gap below a plate, so view rays cannot bend.
use super::{optics_and_light::packed, *};
use serde_json::json;

fn bench() -> (Scene, Look) {
    let block = |id, size, z| part(id, Primitive::Cuboid { size }, Vec3::Z * z);
    let s = Scene::new(vec![
        block("bed", Vec3::new(4., 4., 0.1), -0.05),
        block("glass", Vec3::new(3., 3., 0.4), 0.3),
        block("bar", Vec3::new(0.08, 2., 0.002), 0.6),
    ])
    .unwrap();
    let look = Look::parse(r#"{
        "size":[288,48],"camera":{"eye":[-0.5,0,0.05],"target":[-0.5,0,0],"height":0.125,"up":[0,1,0]},
        "samples":1,"threads":4,"environment":0,"occlusion":0,
        "materials":[{"parts":["bed"],"color":"d0d0d0","roughness":0.84},
            {"parts":["glass"],"color":"ffffff","roughness":0,"transmission":{"ior":1.5}}],
        "lights":[{"from":[1,0,1],"power":2}],
        "caustics":{"center":[-0.5,0,0],"size":1.5,"resolution":128,"samples":4}
    }"#).unwrap();
    (s, look)
}

fn shadow_x(image: &Image) -> f64 {
    let row = &image.pixels()[24 * 288 * 4..25 * 288 * 4];
    let mut x = 0.;
    let mut n = 0;
    for (i, p) in row.chunks_exact(4).enumerate() {
        if p[0] < 60 {
            x += -0.875 + (i as f64 + 0.5) / 384.;
            n += 1;
        }
    }
    assert!(
        (19..=38).contains(&n),
        "expected a single 8.2 cm shadow, got {n} pixels"
    );
    x / n as f64
}

#[test]
fn snell_offsets_a_cast_shadow_and_keeps_parallel_plate_irradiance() {
    let (scene, look) = bench();
    let (lib, groups, mut view) = packed(&scene, &look);
    let render_bed = |v: &Look| lib.render(&groups, scene.bounds(), v).unwrap();
    let new = render_bed(&view);
    let meta = &new.renderer()["caustics"];
    assert_eq!(meta["emitted"], 65536);
    assert!(meta["deposited"].as_u64().unwrap() > 20000);
    assert_eq!(meta["overflow_cells"], 0);
    view.threads = Some(1);
    assert_eq!(new.pixels(), render_bed(&view).pixels());
    view.caustics = None;
    let old = render_bed(&view);
    // 20 cm in air at 45 degrees, 40 cm in glass. For n=1.5,
    // tan(theta_glass) = sin(45) / sqrt(n² - sin²(45)) = 1/sqrt(3.5).
    let expected = -0.2 - 0.4 / 3.5_f64.sqrt();
    let a = shadow_x(&old);
    let b = shadow_x(&new);
    eprintln!("straight {a:.6} m, bent {b:.6} m, expected {expected:.6} m");
    assert!((a + 0.6).abs() < 0.002);
    assert!((b - expected).abs() < 0.005);
    // Both interfaces cost Fresnel energy. Uniform illumination away from
    // the occluder is unchanged, and the old shadow must actually fill in.
    for i in [20, 45, 98, 252] {
        let v = new.pixels()[4 * (24 * 288 + i)];
        assert!(
            v > 100 && v.abs_diff(old.pixels()[4 * (24 * 288 + 20)]) <= 1,
            "{i}: {v}"
        );
    }
}

#[test]
fn neutral_ior_opaque_controls_and_other_lights_are_unchanged() {
    let (s, mut look) = bench();
    look.camera.eye = Some([-0.5, 0., 1.]);
    look.size = [64, 16];
    look.bounces = 3;
    look.samples = 4;
    let config = look.caustics;
    let mut off = look.clone();
    off.caustics = None;
    for pass in [
        Pass::Normal,
        Pass::Depth,
        Pass::Mask,
        Pass::Albedo,
        Pass::Id,
    ] {
        look.pass = pass;
        off.pass = pass;
        let a = render(&s, &look).unwrap();
        assert!(a.renderer().get("caustics").is_none());
        assert_eq!(a.pixels(), render(&s, &off).unwrap().pixels());
    }
    look.pass = Pass::Beauty;
    let assert_same = |v: &Look| {
        let mut off = v.clone();
        off.caustics = None;
        assert_eq!(
            render(&s, v).unwrap().pixels(),
            render(&s, &off).unwrap().pixels()
        );
    };
    look.caustics.as_mut().unwrap().center = [8., 0., 0.];
    assert_same(&look);
    look.caustics = config;
    look.lights.push(LightSpec {
        from: Some([0., 0., 1.]),
        power: 0.,
        ..Default::default()
    });
    look.caustics.as_mut().unwrap().light = 1;
    assert_same(&look);
    look.caustics = config;
    look.materials[1].transmission.as_mut().unwrap().ior = 1.;
    assert_same(&look);
    look.materials[1].transmission = None;
    assert_same(&look);
}

#[test]
fn strict_patch_and_work_budget_precede_adapter_selection() {
    let (s, mut l) = bench();
    l.camera.eye = Some([-0.5, 0., 1.]);
    l.device = Device::Gpu;
    for bad in [
        json!({"size":1}),
        json!({"center":[0,0,0],"size":2,"typo":1}),
        json!([[0, 0, 0], 2, 0, 16, 1]),
        json!({"center":[0,0],"size":1}),
    ] {
        assert!(Look::parse(&json!({"caustics":bad}).to_string()).is_err());
    }
    for (field, value) in [
        ("light", 8.),
        ("size", 0.),
        ("size", 1.01e6),
        ("resolution", 15.),
        ("resolution", 1025.),
        ("samples", 0.),
        ("samples", 65.),
    ] {
        let mut trial = l.clone();
        let m = trial.caustics.as_mut().unwrap();
        match field {
            "light" => m.light = value as usize,
            "size" => m.size = value,
            "resolution" => m.resolution = value as u32,
            _ => m.samples = value as u32,
        }
        assert!(
            matches!(render(&s,&trial),Err(Error::Invalid{path,..}) if path==format!("caustics.{field}"))
        );
    }
    l.lights[0].from = None;
    l.lights[0].at = Some([0., 0., 2.]);
    assert!(matches!(render(&s,&l),Err(Error::Invalid{path,..}) if path=="caustics.light"));
    let c = l.caustics.as_mut().unwrap();
    c.resolution = 1024;
    c.samples = 17;
    assert!(matches!(
        image::limits(&l),
        Err(Error::Limit {
            resource: "caustic photons",
            ..
        })
    ));
}

fn receiver(glass: Primitive, height: f64) -> (Scene, Look) {
    let bed = Primitive::Cuboid {
        size: Vec3::new(1.5, 1.5, 0.1),
    };
    let scene = Scene::new(vec![
        part("bed", bed, -0.05 * Vec3::Z),
        part("glass", glass, height * Vec3::Z),
    ])
    .unwrap();
    let look = Look::parse(r#"{
        "size":[81,81],"camera":{"eye":[0,0,0.05],"target":[0,0,0],"height":0.48,"up":[0,1,0]},
        "samples":1,"threads":3,"environment":0,"occlusion":0,
        "materials":[{"parts":["bed"],"color":"ffffff","roughness":1},
            {"parts":["glass"],"color":"ffffff","roughness":0,"smooth":60,"transmission":{"ior":1.5}}],
        "lights":[{"from":[0,0,1],"power":1}],
        "caustics":{"center":[0,0,0],"size":0.9,"resolution":96,"samples":4}
    }"#).unwrap();
    (scene, look)
}

#[test]
fn submerged_receiver_sees_one_fresnel_loss_and_the_measured_depth() {
    // The top is at +0.4 m. The floor is inside the medium. No exit has
    // occurred, so the lens loss at normal incidence is exactly four percent.
    let (scene, mut look) = receiver(
        Primitive::Cuboid {
            size: Vec3::new(1.1, 1.1, 0.45),
        },
        0.175,
    );
    let transmission = look.materials[1].transmission.as_mut().unwrap();
    transmission.amount = 0.8;
    transmission.distance = 0.4;
    transmission.attenuation = Color::Linear([0.25, 0.5, 1.]);
    let (lib, groups, view) = packed(&scene, &look);
    let image = lib.render(&groups, scene.bounds(), &view).unwrap();
    let bed = crate::brdf::Brdf::new(Vec3::ONE, 0., 1., Vec3::Z, Vec3::Z);
    let expected =
        crate::color::encode(bed.eval(Vec3::Z) * (0.96 * 0.8) * Vec3::new(0.25, 0.5, 1.));
    for pixel in image.pixels().chunks_exact(4) {
        for i in 0..3 {
            assert!(
                pixel[i].abs_diff(expected[i]) <= 1,
                "{pixel:?} vs {expected:?}"
            );
        }
    }
}

#[test]
fn curved_glass_focus_is_brighter_than_the_open_bed() {
    // A ball lens of radius 0.2 m and index 1.5 has a paraxial focus
    // n*R/(2*(n-1)) = 0.30 m from its centre, at the bed.
    let (s, mut look) = receiver(
        Primitive::Icosphere {
            radius: 0.2,
            level: 3,
        },
        0.3,
    );
    look.lights[0].power = 0.15;
    let (lib, groups, mut view) = packed(&s, &look);
    let new = lib.render(&groups, s.bounds(), &view).unwrap();
    view.caustics = None;
    let old = lib.render(&groups, s.bounds(), &view).unwrap();
    let at = |img: &Image, x: usize| img.pixels()[4 * (40 * 81 + x)];
    eprintln!(
        "ball focus {} -> {}, surround {} -> {}, open {} -> {}",
        at(&old, 40),
        at(&new, 40),
        at(&old, 56),
        at(&new, 56),
        at(&old, 80),
        at(&new, 80)
    );
    assert!(at(&new, 40) > 210 && at(&old, 40) < 90);
    assert!(at(&new, 56) < at(&old, 56));
    assert_eq!(at(&new, 80), at(&old, 80));
}

#[test]
fn wave_phase_moves_the_caustic_below_a_flat_silhouette() {
    let (scene, mut look) = receiver(
        Primitive::Cuboid {
            size: Vec3::new(1.1, 1.1, 0.35),
        },
        0.225,
    );
    look.materials[1].detail = Some(
        serde_json::from_str(
            r#"{
        "pattern":"current","scale":2.5,"bump":0.14,"contrast":0,"variation":0,
        "flow":{"velocity":[0.05,-0.1,0]}
    }"#,
        )
        .unwrap(),
    );
    look.materials[1].transmission.as_mut().unwrap().ior = 1.333;
    let (lib, groups, mut view) = packed(&scene, &look);
    let render_bed = |v: &Look| lib.render(&groups, scene.bounds(), v).unwrap();
    let a = render_bed(&view);
    view.time = 0.73;
    let b = render_bed(&view);
    let changed = a
        .pixels()
        .chunks_exact(4)
        .zip(b.pixels().chunks_exact(4))
        .filter(|(a, b)| a[0].abs_diff(b[0]) > 12)
        .count();
    assert!(changed > 81 * 81 / 3, "{changed}");
    view.caustics = None;
    let ordinary = render_bed(&view);
    view.time = 0.;
    assert_eq!(ordinary.pixels(), render_bed(&view).pixels());
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_light_map_on_packed_and_single_geometry() {
    use super::studio12::compare_images;
    let (s, mut look) = bench();
    let (lib, groups, view) = packed(&s, &look);
    let cpu = lib.render(&groups, s.bounds(), &view).unwrap();
    let gpu = lib
        .render(
            &groups,
            s.bounds(),
            &Look {
                device: Device::Gpu,
                ..view
            },
        )
        .unwrap();
    assert!((shadow_x(&gpu) - shadow_x(&cpu)).abs() < 0.003);
    compare_images(&cpu, &gpu, 0.25);
    look.camera.eye = Some([-0.5, 0., 1.]);
    look.bounces = 3;
    look.samples = 16;
    let cpu = render(&s, &look).unwrap();
    let gpu = render(
        &s,
        &Look {
            device: Device::Gpu,
            ..look
        },
    )
    .unwrap();
    compare_images(&cpu, &gpu, 1.3);
}
