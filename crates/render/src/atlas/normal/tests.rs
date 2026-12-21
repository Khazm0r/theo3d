use super::*;
use crate::{AtlasOptions, GameMaterials, Look, atlas};
use std::io::Cursor;
use theo_geom::Primitive;
use theo_io::Part;

fn slab(id: &str, x: f64, tilt: f64) -> Part {
    let mut m = Primitive::Cuboid {
        size: Vec3::new(1., 1., 0.6),
    }
    .mesh()
    .unwrap();
    for p in &mut m.vertices {
        p.z += tilt * (p.x - 1.5 * p.y);
        p.x += x;
    }
    Part {
        id: id.to_owned(),
        solid: m.validate().unwrap(),
    }
}
fn opts() -> AtlasOptions {
    AtlasOptions {
        size: 128,
        padding: 3,
    }
}
fn read(png: &[u8]) -> Vec<u8> {
    let mut decoder = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    assert!(decoder.info().srgb.is_none());
    assert_eq!(decoder.info().color_type, png::ColorType::Rgb);
    let mut values = vec![0; 128 * 128 * 3];
    decoder.next_frame(&mut values).unwrap();
    values
}

#[test]
fn tilted_faces_decode_in_both_handednesses_using_exported_tangents() {
    // Identical destination meshes with nearby but differently tilted
    // details. Match by id even if the source order is reversed.
    let low = Scene::new(vec![slab("a", 0., 0.), slab("b", 0.005, 0.)]).unwrap();
    let high = Scene::new(vec![slab("b", 0.005, -0.16), slab("a", 0., 0.12)]).unwrap();
    let look = Look::default();
    let space = Space::new(&low);
    let g = Geometry::new(&low, space).unwrap();
    let palette = Palette::new(&low, &look, true).unwrap();
    let mut surface = Surface::new(&g, &low, space, &palette, true);
    let proj = Projector::new(
        &high,
        &["a".into(), "b".into()],
        &palette,
        Some(0.25),
        3,
        0.,
    )
    .unwrap();
    let maps = atlas::build(
        &g,
        &mut surface,
        &palette,
        &[true, true],
        opts(),
        Some((&proj, space, false)),
    )
    .unwrap();
    let pixels = read(&maps.normal.unwrap().png);
    let mut signs = [false; 2];
    let mut count = 0;
    for (f, n) in g.normals.iter().enumerate() {
        if n.z.abs() < 0.9 {
            continue;
        }
        let tilt = if g.faces[f].part == 0 { 0.12 } else { -0.16 };
        let expected = Vec3::new(-tilt, 1.5 * tilt, 1.).normalize() * n.z;
        let [x, y] = std::array::from_fn(|k| {
            (surface.corners[f].iter().map(|a| a.uv[k]).sum::<f32>() * 128. / 3.) as usize
        });
        let i = (y * 128 + x) * 3;
        let rgb = Vec3::from_array(std::array::from_fn(|k| pixels[i + k] as f64 / 127.5 - 1.));
        let [tx, ty, tz, w] = maps.tangents[f][0].map(f64::from);
        let t = Vec3::new(tx, ty, tz);
        let b = n.cross(t) * w;
        let decoded = (t * rgb.x + b * rgb.y + *n * rgb.z).normalize();
        signs[usize::from(w > 0.)] = true;
        assert!(
            expected.distance(decoded) < 0.008,
            "{f} {expected} {decoded}"
        );
        count += 1;
    }
    assert_eq!(signs, [true, true]);
    assert_eq!(count, 8);
}

#[test]
fn self_projection_is_neutral_and_detail_is_linear_reproducible_and_padded() {
    let flat = Scene::new(vec![slab("plate", 0., 0.)]).unwrap();
    let bake = |look: &Look| {
        let materials = GameMaterials::new(&flat, look, Some(opts()), None)
            .unwrap()
            .with_normal_bake(&flat, None)
            .unwrap();
        let mut glb = vec![];
        let stats = materials.write(&flat, &mut glb).unwrap();
        assert_eq!(stats.images, 2);
        assert_eq!(stats.normal_map.unwrap()["missed"], 0);
        (read(&stats.normal_png.unwrap()), glb)
    };
    let (a, _) = bake(&Look::default());
    assert!(a.chunks_exact(3).all(|p| p == [128, 128, 255]));
    let mut look = Look::parse(
        r#"{"threads":1,"materials":[{"detail":{"pattern":"root","bump":0.17,"scale":5}}]}"#,
    )
    .unwrap();
    let pair = bake(&look);
    assert!(
        pair.0
            .chunks_exact(3)
            .filter(|p| *p != [128, 128, 255])
            .count()
            > 5000
    );
    assert!(pair.0.chunks_exact(3).all(|p| p[2] >= 128));
    look.threads = Some(4);
    assert_eq!(pair, bake(&look));
}

fn preview_rotations(device: crate::Device) {
    // At 90 degrees, the normal texture stays attached to the part. Put
    // another mesh before it to exercise non-zero BLAS and texture offsets.
    let low = Scene::new(vec![slab("plate", 0., 0.)]).unwrap();
    let high = Scene::new(vec![slab("plate", 0., 0.2)]).unwrap();
    let look = Look {
        device,
        pass: crate::Pass::Normal,
        samples: 1,
        size: [128, 64],
        camera: crate::CameraSpec {
            height: Some(2.),
            ..crate::CameraSpec::view("top").unwrap()
        },
        ..Default::default()
    };
    let mut lib = crate::Library::default();
    let mut nodes = vec![];
    for (i, source) in [&low, &high, &high].into_iter().enumerate() {
        let materials = GameMaterials::new(&low, &look, Some(opts()), None)
            .unwrap()
            .with_normal_bake(source, Some(0.35))
            .unwrap();
        let mesh = if i < 2 {
            lib.insert(format!("plate{i}"), materials.join(&low).unwrap())
        } else {
            1
        };
        nodes.push(crate::LayoutNode {
            mesh,
            name: format!("object{i}"),
            object_id: i as u16 + 1,
            position: [(i as f32 - 1.) * 1.25, 0., 0.],
            scale: 1.,
            degrees: if i == 2 { 90. } else { 0. },
        });
    }
    let mut bounds = low.bounds();
    bounds.min.x -= 1.25;
    bounds.max.x += 1.25;
    let image = lib
        .render(
            &[crate::LayoutGroup {
                name: "plates".into(),
                nodes,
            }],
            bounds,
            &look,
        )
        .unwrap();
    for (x, expected) in [
        (24, Vec3::Z),
        (64, Vec3::new(-0.2, 0.3, 1.)),
        (104, Vec3::new(-0.3, -0.2, 1.)),
    ] {
        let pixel = &image.pixels()[(32 * 128 + x) * 4..][..4];
        assert_eq!(pixel[3], 255);
        let got = Vec3::from_array(std::array::from_fn(|i| pixel[i] as f64 / 127.5 - 1.));
        assert!(
            got.distance(expected.normalize()) < 0.018,
            "{x} {expected} {got}"
        );
    }
}

#[test]
fn preview_decodes_linear_tangent_maps_in_each_placement() {
    preview_rotations(crate::Device::Cpu);
}

#[cfg(feature = "gpu")]
#[test]
#[ignore = "requires a Vulkan device with ray queries"]
fn hardware_baked_normals_rotate_with_shared_prototypes() {
    preview_rotations(crate::Device::Gpu);
}

#[test]
fn mismatched_names_missing_uvs_and_invalid_distances_fail() {
    let low = Scene::new(vec![slab("low", 0., 0.)]).unwrap();
    let other = Scene::new(vec![slab("other", 0., 0.)]).unwrap();
    let prepare = |o| GameMaterials::new(&low, &Look::default(), o, None).unwrap();
    assert!(prepare(None).with_normal_bake(&low, None).is_err());
    assert!(
        prepare(Some(opts()))
            .with_normal_bake(&other, None)
            .is_err()
    );
    assert!(
        prepare(Some(opts()))
            .with_normal_bake(&low, Some(f64::NAN))
            .is_err()
    );
}
