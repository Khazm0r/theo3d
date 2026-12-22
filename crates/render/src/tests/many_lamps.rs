//! More lamps than shadow rays per point.
use super::*;

fn hall(lamps: &[usize]) -> Look {
    let list: Vec<_> = lamps
        .iter()
        .map(|&i| {
            let (x, y) = ((i % 6) as f64 - 2.5, (i / 6) as f64 - 2.);
            let spot = if i % 3 == 0 {
                format!(r#","spot":{{"target":[{x},{y},0],"inner":20,"outer":60}}"#)
            } else {
                String::new()
            };
            format!(
                r#"{{"at":[{x},{y},1.2],"power":{},"range":{},"radius":0.03{spot}}}"#,
                0.5 + 0.2 * (i % 5) as f64,
                2 + i % 3
            )
        })
        .collect();
    Look::parse(&format!(
        r#"{{"size":[48,40],"samples":64,"environment":0,"background":"000000","occlusion":0,
          "camera":{{"eye":[0,0,8],"target":[0,0,0],"up":[0,1,0],"height":6}},"materials":[{{"color":"808080"}}],
          "lights":[{}]}}"#,
        list.join(",")
    ))
    .unwrap()
}
fn room() -> Scene {
    let block = |id: &str, size, at| part(id, Primitive::Cuboid { size }, at);
    Scene::new(vec![
        block("floor", Vec3::new(7., 7., 0.2), -Vec3::Z * 0.1),
        block("pillar", Vec3::new(0.5, 0.5, 1.), Vec3::new(0.2, 0.4, 0.5)),
    ])
    .unwrap()
}
fn light(look: &Look) -> f64 {
    let image = render(&room(), look).unwrap();
    let rgb = image.pixels().chunks_exact(4);
    let count = rgb.len() as f64;
    rgb.map(|p| crate::color::linear(f64::from(p[0]) / 255.))
        .sum::<f64>()
        / count
}

#[test]
fn a_choice_of_lamps_gives_the_light_of_all() {
    let all: Vec<usize> = (0..30).collect();
    let sum: f64 = all.chunks(8).map(|part| light(&hall(part))).sum();
    let picked = light(&hall(&all));
    assert!(sum > 0.02 && picked < 0.6, "{sum} {picked}");
    assert!((picked / sum - 1.).abs() < 0.02, "{picked} {sum}");
}

#[test]
fn the_body_of_a_lamp_can_let_its_light_through() {
    let scene = Scene::new(vec![
        part(
            "floor",
            Primitive::Cuboid {
                size: Vec3::new(4., 4., 0.2),
            },
            -Vec3::Z * 0.1,
        ),
        part(
            "flame",
            Primitive::Cuboid {
                size: Vec3::splat(0.1),
            },
            Vec3::Z,
        ),
    ])
    .unwrap();
    let mut look = Look::parse(
        r#"{"size":[9,9],"samples":4,"environment":0,"background":"000000","occlusion":0,
          "camera":{"eye":[0,-2,0.6],"target":[0,-0.6,0],"height":0.3},
          "lights":[{"at":[0,0,1],"power":1}]}"#,
    )
    .unwrap();
    let level = |look: &Look| render(&scene, look).unwrap().pixels()[4 * 40];
    assert_eq!(level(&look), 0);
    look.lights[0].clear = 0.1;
    assert!(level(&look) > 40);
    look.lights[0].clear = -1.;
    assert!(render(&scene, &look).is_err());
}

#[test]
fn too_many_lights_say_what_to_do() {
    let text = |n: usize| {
        format!(
            r#"{{"lights":[{}]}}"#,
            vec![r#"{"at":[0,0,1]}"#; n].join(",")
        )
    };
    assert!(Look::parse(&text(crate::MAX_LIGHTS)).is_ok());
    let error = Look::parse(&text(crate::MAX_LIGHTS + 1))
        .unwrap_err()
        .to_string();
    assert!(error.contains("at most 256 lights"), "{error}");
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_picks_the_same_lamps() {
    let all: Vec<usize> = (0..30).collect();
    for lamps in [&all[..8], &all[..]] {
        let mut look = hall(lamps);
        let cpu = render(&room(), &look).unwrap();
        look.device = Device::Gpu;
        super::studio12::compare_images(&cpu, &render(&room(), &look).unwrap(), 1.);
    }
}
