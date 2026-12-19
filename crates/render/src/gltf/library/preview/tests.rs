use super::*;
use crate::{GameMaterials, Look, render};
use theo_geom::Primitive;
use theo_io::{Part, Scene};

fn part(id: &str, size: Vec3, center: Vec3) -> Part {
    let mesh = Primitive::Cuboid { size }
        .mesh()
        .unwrap()
        .transformed(&[theo_geom::Transform::Translate(center)])
        .unwrap();
    Part {
        id: id.into(),
        solid: mesh.validate().unwrap(),
    }
}
fn fixture() -> (Library, Vec<LayoutGroup>, Scene) {
    let size = Vec3::new(1.75, 1., 2.);
    let source = Scene::new(vec![part("source", size, Vec3::ZERO)]).unwrap();
    let enc = GameMaterials::new(&source, &Look::default(), None, None).unwrap();
    let mut lib = Library::default();
    lib.insert("Bar".into(), enc.join(&source).unwrap());
    let mut parts = vec![];
    let mut nodes = vec![];
    for i in 0..24 {
        let at = Vec3::new(
            ((i % 6) as f64 - 2.5) * 1.98,
            ((i / 6) as f64 - 1.5) * 2.3,
            (i % 3) as f64 * 0.13,
        )
        .as_vec3();
        let k = [0.6f32, 1., 0.8, 0.93][i % 4];
        let dimensions = if i % 2 == 0 {
            size
        } else {
            Vec3::new(size.y, size.x, size.z)
        };
        let name = format!("n{i}");
        parts.push(part(&name, dimensions * k as f64, at.as_dvec3()));
        nodes.push(LayoutNode {
            name,
            object_id: i as u16 + 1,
            mesh: 0,
            position: at.to_array(),
            scale: k,
            degrees: 90. * (i as f32 % 4.),
        });
    }
    (
        lib,
        vec![LayoutGroup {
            name: "blocks".into(),
            nodes,
        }],
        Scene::new(parts).unwrap(),
    )
}
#[test]
fn shared_ray_index_agrees_with_individually_transformed_boxes() {
    let (library, groups, scene) = fixture();
    let space = Space::new(&scene);
    let trace = Layout::build(&library, &groups, space).unwrap();
    assert_eq!(trace.objects.len(), 1);
    let flat = Geometry::new(&scene, space).unwrap();
    let direct = crate::mesh::Direct(&flat);
    use crate::mesh::Trace;
    let mut hits = 0;
    for i in 0..750 {
        let val = |a: f64| libm::sin((i as f64 + 0.69) * a);
        let origin = Vec3::new(val(41.), val(17.), val(57.) * 0.7);
        let target = Vec3::new(val(2.) * 0.53, val(13.) * 0.39, val(3.) * 0.08);
        let ray = Ray {
            origin,
            dir: (target - origin).normalize(),
        };
        let actual = trace.hit::<false>(ray, f64::INFINITY);
        let expected = direct.nearest(ray, f64::INFINITY);
        assert_eq!(actual.is_some(), expected.is_some());
        if let Some(h) = actual {
            let original = expected.unwrap();
            assert!((h.t - original.t).abs() < 2e-12);
            assert_eq!(h.instance, flat.faces[original.face as usize].part);
            assert!(trace.point(h, ray).p.distance(flat.point(original)) < 2e-12);
            assert!(
                trace
                    .point(h, ray)
                    .ng
                    .dot(flat.normals[original.face as usize])
                    > 0.99999
            );
            assert!(!trace.blocked(ray, original.t * 0.99999));
            assert!(trace.blocked(ray, original.t * 1.00001));
            hits += 1;
        }
    }
    assert!(hits > 480);
}
#[test]
fn stable_instance_id_mask_and_colours_agree_with_full_geometry() {
    let (library, groups, scene) = fixture();
    for pass in [Pass::Id, Pass::Mask, Pass::Albedo] {
        let look = Look {
            pass,
            samples: 1,
            size: [127, 79],
            camera: crate::CameraSpec {
                eye: Some([10., -13., 15.]),
                target: Some([0., 0., 0.]),
                fov: Some(36.),
                ..Default::default()
            },
            ..Default::default()
        };
        let a = library.render(&groups, scene.bounds(), &look).unwrap();
        let b = render(&scene, &look).unwrap();
        assert_eq!(a.pixels(), b.pixels());
    }
}
#[test]
fn inside_camera_and_out_of_range_ids_are_separate_from_single_model_framing() {
    let (lib, mut groups, scene) = fixture();
    let look = Look {
        pass: Pass::Mask,
        size: [48, 32],
        samples: 1,
        camera: crate::CameraSpec {
            eye: Some([0., -0.8, 0.]),
            target: Some([1., 0., 0.]),
            fov: Some(62.),
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(render(&scene, &look).is_err());
    let img = lib.render(&groups, scene.bounds(), &look).unwrap();
    assert!(img.pixels().iter().any(|&v| v > 0));
    groups[0].nodes[0].mesh = 1;
    assert!(lib.render(&groups, scene.bounds(), &look).is_err());
    assert!(lib.write(&groups, std::io::sink()).is_err());
}
