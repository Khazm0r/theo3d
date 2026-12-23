//! Grounds of several soils on the Vulkan renderer.
#![cfg(feature = "gpu")]
use super::*;
use crate::{GroundMap, GroundSpec, Soil};
use std::sync::Arc;

#[test]
#[ignore = "uses a physical Vulkan ray-query device"]
fn hardware_shows_the_same_soils_and_blades() {
    let block = |id: &str, size, at| part(id, Primitive::Cuboid { size }, at);
    let scene = Scene::new(vec![
        block("floor", Vec3::new(9., 9., 0.2), -Vec3::Z * 0.1),
        block("step", Vec3::new(2., 2., 1.), Vec3::new(-1.5, 1., 0.5)),
    ])
    .unwrap();
    // Every soil has its place on the map, with soft borders.
    let weights = (0..144)
        .map(|i| std::array::from_fn(|k| if (i / 5 + i % 7) % 5 == k { 230 } else { 12 }))
        .collect();
    let map = Arc::new(GroundMap {
        origin: [-4.5, -4.5],
        texel: 0.75,
        size: [12, 12],
        weights,
        heights: (0..144).map(|i| 0.004 * i as f32).collect(),
    });
    for cover in crate::COVERS {
        for kind in 0..3 {
            let mut look = Look::parse(&format!(
                r#"{{"size":[96,72],"samples":8,"materials":[{{"ground":{{"cover":"{cover}"}}}}],
                  "camera":{{"eye":[3,-7,5],"target":[0,0,0],"fov":50}}}}"#
            ))
            .unwrap();
            let spec: &mut GroundSpec = look.materials[0].ground.as_mut().unwrap();
            if kind > 0 {
                spec.map = Some(map.clone());
                spec.paths = vec![Soil::Gravel, Soil::Slabs];
            }
            if kind == 2 {
                spec.blade = Some(0.8);
            }
            let cpu = render(&scene, &look).unwrap();
            look.device = Device::Gpu;
            let gpu = render(&scene, &look).unwrap();
            assert_eq!(gpu.renderer()["device"], "gpu");
            super::studio12::compare_images(&cpu, &gpu, 1.);
        }
    }
}
