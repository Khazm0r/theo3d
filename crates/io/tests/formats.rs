use base64::prelude::{BASE64_STANDARD, Engine};
use serde_json::{Value, json};
use std::io::{self, Write};
use theo_geom::{Primitive, Transform, Vec3};
use theo_io::{ExportError, Format, Part, Scene, valid_id};

fn part(id: &str, centre: Vec3) -> Part {
    let mesh = Primitive::Cuboid {
        size: Vec3::new(1., 2., 3.),
    }
    .mesh()
    .unwrap()
    .transformed(&[Transform::Translate(centre)])
    .unwrap();
    Part {
        id: id.to_string(),
        solid: mesh.validate().unwrap(),
    }
}

fn scene() -> Scene {
    Scene::new(vec![
        part("a", Vec3::ZERO),
        part("b", Vec3::new(2., -3., 5.)),
    ])
    .unwrap()
}

fn bytes(scene: &Scene, f: Format) -> Vec<u8> {
    let mut buffer = vec![];
    scene.write(f, &mut buffer).unwrap();
    buffer
}

fn word(buf: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
}

fn point(buf: &[u8], offset: usize) -> Vec3 {
    Vec3::from_array([0, 4, 8].map(|i| f32::from_bits(word(buf, offset + i)) as f64))
}

#[test]
fn names_and_formats() {
    assert!(!valid_id(""));
    assert!(!valid_id("x\no injected"));
    assert!(!valid_id("one two"));
    assert!(!valid_id(&"a".repeat(65)));
    assert!(valid_id("Front_Bumper-007"));
    assert!(matches!(Scene::new(vec![]), Err(ExportError::PartCount)));
    assert!(matches!(
        Scene::new(vec![part("#", Vec3::ZERO)]),
        Err(ExportError::InvalidName { part: 0 })
    ));
    let a = part("a", Vec3::ZERO);
    assert!(matches!(
        Scene::new(vec![a.clone(), a]),
        Err(ExportError::DuplicateName { part: 1 })
    ));
    assert_eq!(Format::from_extension("blend"), None);
    for f in [Format::Glb, Format::Gltf, Format::Obj, Format::Stl] {
        assert_eq!(Format::from_extension(&format!("{f:?}")), Some(f));
        assert_eq!(bytes(&scene(), f), bytes(&scene(), f));
    }
}

#[test]
fn obj_preserves_f64_and_global_one_based_indices() {
    let scene = Scene::new(vec![
        part("first", Vec3::splat(1. / 3.)),
        part("second", Vec3::new(1e11, 0., 0.)),
    ])
    .unwrap();
    let data = String::from_utf8(bytes(&scene, Format::Obj)).unwrap();
    let mut names = vec![];
    let mut points = vec![];
    let mut faces = vec![];
    for line in data.lines() {
        let w: Vec<_> = line.split_whitespace().collect();
        match w[0] {
            "o" => names.push(w[1]),
            "v" => points.push(Vec3::from_array([1, 2, 3].map(|k| w[k].parse().unwrap()))),
            "f" => faces.push([1, 2, 3].map(|k| w[k].parse::<u32>().unwrap() - 1)),
            "#" | "s" => (),
            _ => panic!("unexpected OBJ statement"),
        }
    }
    assert_eq!(names, ["first", "second"]);
    for (i, p) in scene.parts().iter().enumerate() {
        let mesh = p.solid.mesh();
        assert_eq!(&points[i * 8..(i + 1) * 8], mesh.vertices);
        for (f, t) in mesh.triangles.iter().enumerate() {
            assert_eq!(faces[i * 12 + f], t.map(|idx| idx + i as u32 * 8));
        }
    }
}

#[test]
fn binary_stl_normals_orientation_and_record_size() {
    let scene = scene();
    let data = bytes(&scene, Format::Stl);
    assert_eq!(data.len(), 84 + 24 * 50);
    assert_eq!(word(&data, 80), 24);
    let mut volume = 0.;
    let mut triangles = scene.parts().iter().flat_map(|p| {
        let mesh = p.solid.mesh();
        mesh.triangles
            .iter()
            .map(|t| t.map(|i| mesh.vertices[i as usize]))
    });
    for record in data[84..].chunks_exact(50) {
        let [normal, a, b, c] = [0, 12, 24, 36].map(|k| point(record, k));
        assert_eq!([a, b, c], triangles.next().unwrap());
        assert_eq!(normal, (b - a).cross(c - a).normalize());
        assert_eq!(record[48..], [0, 0]);
        volume += a.dot(b.cross(c)) / 6.;
    }
    assert!((volume - 12.).abs() < 1e-12);
}

fn glb_chunks(data: &[u8]) -> (Value, &[u8]) {
    assert_eq!(&data[0..4], b"glTF");
    assert_eq!(word(data, 4), 2);
    assert_eq!(word(data, 8) as usize, data.len());
    assert_eq!(&data[16..20], b"JSON");
    let end = 20 + word(data, 12) as usize;
    assert_eq!(end % 4, 0);
    let json: Value = serde_json::from_slice(&data[20..end]).unwrap();
    let bin = &data[end + 8..];
    assert_eq!(&data[end + 4..end + 8], b"BIN\0");
    assert_eq!(word(data, end) as usize, bin.len());
    assert_eq!(bin.len() % 4, 0);
    assert_eq!(json["buffers"][0]["byteLength"], bin.len());
    (json, bin)
}

#[test]
fn gltf_and_glb_agree_on_y_up_layout_and_draw_indices() {
    let scene = scene();
    let glb = bytes(&scene, Format::Glb);
    let (doc, bin) = glb_chunks(&glb);
    let mut text: Value = serde_json::from_slice(&bytes(&scene, Format::Gltf)).unwrap();
    let uri = text["buffers"][0]
        .as_object_mut()
        .unwrap()
        .remove("uri")
        .unwrap();
    let encoded = uri
        .as_str()
        .unwrap()
        .strip_prefix("data:application/octet-stream;base64,")
        .unwrap();
    assert_eq!(BASE64_STANDARD.decode(encoded).unwrap(), bin);
    assert_eq!(text, doc);
    assert_eq!(doc["asset"]["version"], "2.0");
    assert_eq!(doc["scenes"][0]["nodes"], json!([0, 1]));
    for (i, p) in scene.parts().iter().enumerate() {
        let mesh = p.solid.mesh();
        assert_eq!(doc["nodes"][i]["name"], p.id);
        assert_eq!(doc["nodes"][i]["mesh"], i);
        let primitive = &doc["meshes"][i]["primitives"][0];
        let pos = &doc["accessors"][primitive["attributes"]["POSITION"].as_u64().unwrap() as usize];
        let idx = &doc["accessors"][primitive["indices"].as_u64().unwrap() as usize];
        assert_eq!(pos["count"], mesh.vertices.len());
        assert_eq!(pos["componentType"], 5126);
        assert_eq!(idx["count"], mesh.triangles.len() * 3);
        assert_eq!(idx["componentType"], 5123);
        let view = |a: &Value| &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        assert_eq!(view(pos)["byteLength"], mesh.vertices.len() * 12);
        assert_eq!(view(idx)["byteLength"], mesh.triangles.len() * 6);
        let start = |a: &Value| view(a)["byteOffset"].as_u64().unwrap() as usize;
        assert_eq!(start(pos) % 4, 0);
        assert_eq!(start(idx) % 4, 0);
        let (mut min, mut max) = (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY));
        for (k, v) in mesh.vertices.iter().enumerate() {
            let q = point(bin, start(pos) + k * 12);
            assert_eq!(q, Vec3::new(v.x, v.z, -v.y));
            min = min.min(q);
            max = max.max(q);
        }
        assert_eq!(pos["min"], json!(min.to_array()));
        assert_eq!(pos["max"], json!(max.to_array()));
        for (k, &expected) in mesh.triangles.iter().flatten().enumerate() {
            let offset = start(idx) + 2 * k;
            let index = u16::from_le_bytes(bin[offset..offset + 2].try_into().unwrap());
            assert_eq!(u32::from(index), expected);
        }
    }
}

#[test]
fn quantization_errors_are_reported_before_any_output() {
    for size in [1.0, 12.0] {
        let mesh = Primitive::Cuboid {
            size: Vec3::splat(size),
        }
        .mesh()
        .unwrap()
        .transformed(&[Transform::Translate(Vec3::splat(1e8))])
        .unwrap();
        let scene = Scene::new(vec![
            part("ok", Vec3::ZERO),
            Part {
                id: "far".into(),
                solid: mesh.validate().unwrap(),
            },
        ])
        .unwrap();
        for f in [Format::Glb, Format::Gltf, Format::Stl] {
            let mut out = vec![];
            let error = scene.write(f, &mut out).unwrap_err();
            assert!(matches!(error, ExportError::Precision { part: 1, .. }));
            assert!(out.is_empty());
            if size > 1. {
                assert!(error.to_string().contains("0.1%"));
            }
        }
        assert!(!bytes(&scene, Format::Obj).is_empty());
    }
}

#[test]
fn nonsymmetric_mesh_survives_f32_rounding() {
    let solid = Primitive::Cone {
        radius: 0.3,
        top: 0.1,
        height: 2.,
        segments: 19,
    }
    .mesh()
    .unwrap()
    .transformed(&[Transform::Rotate(Vec3::new(4., -7., 11.))])
    .unwrap()
    .validate()
    .unwrap();
    let scene = Scene::new(vec![Part {
        id: "cone".into(),
        solid,
    }])
    .unwrap();
    for f in [Format::Stl, Format::Glb, Format::Gltf] {
        assert!(!bytes(&scene, f).is_empty());
    }
}

#[test]
fn errors_from_writers_are_not_silently_discarded() {
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("full"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    for f in [Format::Obj, Format::Stl, Format::Glb, Format::Gltf] {
        assert!(matches!(scene().write(f, Broken), Err(ExportError::Io(_))));
    }
}

fn cube(n: f64, v: Vec3) -> theo_geom::Solid {
    Primitive::Cuboid {
        size: Vec3::splat(n),
    }
    .mesh()
    .unwrap()
    .transformed(&[Transform::Translate(v)])
    .unwrap()
    .validate()
    .unwrap()
}

#[test]
fn cavity_exports_have_positive_outer_and_negative_inner_volume() {
    use theo_geom::BooleanOp::Difference;
    let a = cube(2., Vec3::ZERO);
    let b = cube(1., Vec3::ZERO);
    let result = a.boolean(Difference, &b).unwrap();
    let scene = Scene::from_boolean(result).unwrap();
    assert!(scene.role(1).unwrap().cavity);
    // Inspect the actual bytes rather than reusing the export orientation helper.
    let check = |tri: &[[Vec3; 3]]| {
        assert_eq!(tri.len(), 24);
        for (i, shell) in tri.chunks_exact(12).enumerate() {
            let v6: f64 = shell.iter().map(|&[a, b, c]| a.dot(b.cross(c))).sum();
            assert_eq!(v6, [48., -6.][i]);
        }
    };
    let mut triangles = vec![];
    let mut points = vec![];
    for line in String::from_utf8(bytes(&scene, Format::Obj))
        .unwrap()
        .lines()
    {
        let w: Vec<_> = line.split_ascii_whitespace().collect();
        match w[0] {
            "v" => points.push(Vec3::from_array([1, 2, 3].map(|i| w[i].parse().unwrap()))),
            "f" => triangles.push([1, 2, 3].map(|i| points[w[i].parse::<usize>().unwrap() - 1])),
            _ => {}
        }
    }
    check(&triangles);
    let stl = bytes(&scene, Format::Stl);
    let triangles: Vec<_> = stl[84..]
        .chunks_exact(50)
        .map(|row| {
            let [n, a, b, c] = [0, 12, 24, 36].map(|k| point(row, k));
            assert_eq!(n, (b - a).cross(c - a).normalize());
            [a, b, c]
        })
        .collect();
    check(&triangles);
    let glb = bytes(&scene, Format::Glb);
    let (doc, bin) = glb_chunks(&glb);
    let gltf: Value = serde_json::from_slice(&bytes(&scene, Format::Gltf)).unwrap();
    let uri = gltf["buffers"][0]["uri"].as_str().unwrap();
    assert_eq!(
        bin,
        BASE64_STANDARD
            .decode(uri.split_once(',').unwrap().1)
            .unwrap()
    );
    assert_eq!(doc["meshes"], gltf["meshes"]);
    let mut tris = vec![];
    for j in 0..2 {
        assert_eq!(
            doc["nodes"][j]["extras"],
            json!({"component":0,"cavity":j==1})
        );
        let start = |i: usize| doc["bufferViews"][i]["byteOffset"].as_u64().unwrap() as usize;
        let offset = start(2 * j + 1);
        for block in bin[offset..offset + 72].chunks_exact(6) {
            tris.push([0, 2, 4].map(|k| {
                let index = u16::from_le_bytes([block[k], block[k + 1]]);
                point(bin, start(2 * j) + usize::from(index) * 12)
            }));
        }
    }
    check(&tris);
}

#[test]
fn rounding_must_not_close_a_gap_or_fill_a_cavity() {
    use theo_geom::BooleanOp::*;
    let d = 1. / (1u64 << 30) as f64;
    let a = cube(2., Vec3::ZERO);
    for result in [
        a.boolean(Union, &cube(2., Vec3::X * (2. + d))).unwrap(),
        a.boolean(Difference, &cube(2. - d, Vec3::ZERO)).unwrap(),
        a.boolean(Intersection, &cube(2., Vec3::X * (2. - d)))
            .unwrap(),
        a.boolean(Difference, &cube(2., Vec3::X * d)).unwrap(),
    ] {
        let scene = Scene::from_boolean(result).unwrap();
        assert!(!bytes(&scene, Format::Obj).is_empty());
        for format in [Format::Glb, Format::Gltf, Format::Stl] {
            let mut out = vec![];
            assert!(matches!(
                scene.write(format, &mut out),
                Err(ExportError::Precision { .. })
            ));
            assert!(out.is_empty());
        }
    }
}

#[test]
fn reject_material_drift_even_when_rounded_shells_remain_separate() {
    use theo_geom::BooleanOp::Difference;
    let a = cube(2., Vec3::ZERO);
    let b = cube(2. - 1e-6, Vec3::ZERO);
    let scene = Scene::from_boolean(a.boolean(Difference, &b).unwrap()).unwrap();
    let mut out = vec![];
    let error = scene.write(Format::Glb, &mut out).unwrap_err();
    assert!(matches!(error, ExportError::Precision { reason, .. }
        if reason.contains("material volume")));
    assert!(out.is_empty());
}

#[test]
fn non_exportable_set_results_never_write_bytes() {
    use theo_geom::BooleanOp::*;
    let a = cube(2., Vec3::ZERO);
    assert!(matches!(
        Scene::from_boolean(a.boolean(Difference, &a).unwrap()),
        Err(ExportError::EmptyResult)
    ));
    for v in [Vec3::splat(2.), Vec3::new(2., 2., 0.)] {
        let scene = Scene::from_boolean(a.boolean(Union, &cube(2., v)).unwrap()).unwrap();
        for f in [Format::Obj, Format::Glb, Format::Gltf, Format::Stl] {
            let mut out = vec![];
            assert!(matches!(
                scene.write(f, &mut out),
                Err(ExportError::Touching)
            ));
            assert!(out.is_empty());
        }
    }
}
