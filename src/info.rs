//! Small, deterministic installation check. No file, network or process I/O.
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use theo_io::Format;
use theo_render::{CameraSpec, GameMaterials, LayoutGroup, LayoutNode, Library, Look, Pass};

fn confirm(ok: bool, step: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Diagnostic::new(
            "self_check",
            json!({"step":step}),
            "installation check failed",
        ))
    }
}
fn check() -> Result<Value> {
    let scene = crate::build_with_limit("b2;c.5 4;-", Some(5000), None)?
        .0
        .scene
        .ok_or(theo_io::ExportError::EmptyResult)?;
    confirm(
        scene.parts().len() == 1 && scene.parts()[0].solid.metrics().genus == 1,
        "boolean",
    )?;
    let mut buffer = vec![];
    scene.write(Format::Glb, &mut buffer)?;
    confirm(buffer.starts_with(b"glTF"), "glb")?;
    let fir = crate::generate::parse_job::<crate::generate::Recipe>(include_str!(
        "../examples/generate/pine.json"
    ))?
    .generate()?;
    let plant = fir.scene()?;
    let look = Look::parse(&fir.look)?;
    let packed = GameMaterials::new(&plant, &look, None, Some(64))?.join(&plant)?;
    let mut library = Library::default();
    library.insert("Fir".into(), packed);
    buffer.clear();
    library.write_prototypes(&mut buffer)?;
    confirm(
        plant.size().triangles == 1312 && buffer.starts_with(b"glTF"),
        "generator",
    )?;
    let cube = crate::build_with_limit("b", None, None)?
        .0
        .scene
        .ok_or(theo_io::ExportError::EmptyResult)?;
    let studio = Look {
        size: [64, 64],
        samples: 1,
        pass: Pass::Mask,
        camera: CameraSpec {
            height: Some(4.),
            ..CameraSpec::view("top")?
        },
        ..Default::default()
    };
    let image = theo_render::render(&cube, &studio)?;
    let covered = image.pixels().iter().filter(|&&c| c == 255).count();
    confirm(covered == 256, "mask")?;
    buffer.clear();
    image.write_png(&mut buffer)?;
    confirm(buffer.starts_with(b"\x89PNG\r\n\x1a\n"), "png")?;
    let mesh = GameMaterials::new(&cube, &studio, None, None)?.join(&cube)?;
    let index = library.insert("Block".into(), mesh);
    let groups = [LayoutGroup {
        name: "Pair".into(),
        nodes: [-1., 1.]
            .into_iter()
            .enumerate()
            .map(|(i, x)| LayoutNode {
                object_id: i as u16 + 1,
                name: format!("Box{i}"),
                position: [x, 0., 0.],
                scale: 1.,
                degrees: 0.,
                mesh: index,
            })
            .collect(),
    }];
    let mut b = cube.bounds();
    b.min.x -= 1.;
    b.max.x += 1.;
    let view = library.render(&groups, b, &studio)?;
    confirm(
        view.pixels().iter().filter(|&&x| x == 255).count() == 512,
        "instances",
    )?;
    confirm(crate::agent::check_install()?, "agent")?;
    Ok(
        json!({"ok":true,"genus":1,"glb":true,"generated_triangles":plant.size().triangles,
        "mask_pixels":covered,"instanced_mask_pixels":512,"png":true,"agent_solved":true}),
    )
}

pub(crate) fn run(self_check: bool) -> Result<(Value, u8)> {
    let mut out = json!({
        "v":1,"kind":"info","name":"Theo3D","theo":env!("CARGO_PKG_VERSION"),"ok":true,
        "platform":{"os":std::env::consts::OS,"arch":std::env::consts::ARCH},
        "commands":["info","spec","agent","game","generate","world"],
        "models":["compact","v3","json1","json3"],
        "contracts":{"info":1,"agent":1,"asset":1,"recipe":1,"world":1},
        "formats":["glb","gltf","obj","stl","png"],
        "passes":["beauty","normal","mask","depth","albedo","id"],
        "limits":{"input_bytes":crate::MAX_BYTES,"parts":theo_io::MAX_PARTS,"triangles":theo_geom::MAX_TRIANGLES,
            "vertices":theo_geom::MAX_VERTICES,"world":crate::world::limits(),"agent":crate::agent::limits(),
            "image":{"side":theo_render::MAX_SIDE,"pixels":theo_render::MAX_PIXELS,"samples":theo_render::MAX_SAMPLES,
                "primary_rays":theo_render::MAX_RAYS,"workers":theo_render::MAX_WORKERS}},
        "exit":{"success":0,"invalid":2,"io":3,"unmet":4}
    });
    if self_check {
        out["check"] = check()?;
    }
    Ok((out, 0))
}
