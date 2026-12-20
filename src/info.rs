//! In-memory installation check. Driver access is opt-in via --devices.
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
fn check(probe: bool) -> Result<Value> {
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
    let shaped = crate::build_with_limit(r#"{"v":1,"parts":[{"id":"handle","shape":{"sweep":{"path":[[0,0,0,0.2],[0,0.1,1,0.18],[0,0,2,0.141]],"segments":8,"steps":2,"twist":17,"phase":0.7,"fluting":0.08,"limit_bends":true}},"ops":[{"move":[2,0,0]}]},{"id":"base","shape":{"loft":{"rings":[[[-1,-1,0],[1,-1,0],[1,1,0],[-1,1,0]],[[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]]],"caps":"strip"}}},{"id":"rim","shape":{"lathe":{"section":[[0.55,1],[0.75,1],[0.75,1.3],[0.55,1.3]],"segments":8}}}]}"#,Some(152),None)?.0.scene.ok_or(theo_io::ExportError::EmptyResult)?;
    confirm(
        shaped.size().triangles == 152
            && shaped.parts().len() == 3
            && shaped.parts()[2].solid.metrics().genus == 1,
        "profiles",
    )?;
    let optics = Look::parse(
        r#"{"size":[24,24],"threads":1,"samples":2,"bounces":2,"lights":[{"at":[1,1,4],"power":5,"volume":1,"spot":{"inner":6,"outer":40,"target":[0,0,0]}}],"materials":[{"detail":{"pattern":"oxide"},"emission":[1,0.4,0.1],"transmission":{"ior":1.33}}],"atmosphere":{},"bloom":{},"transparent":true}"#,
    )?;
    let lit = theo_render::render(&shaped, &optics)?;
    confirm(
        lit.pixels()
            .chunks_exact(4)
            .any(|p| p[3] > 0 && p[0] > p[2]),
        "optics",
    )?;
    let mut brook = Look::parse(
        r#"{
            "size":[24,24],"threads":1,"samples":4,"sampling":"stratified","bounces":2,
            "indirect":{"paths":2},"sky":{"zenith":"98cadd","horizon":"fcebc8","ground":"382212"},
            "materials":[{"detail":{"pattern":"current","flow":{"velocity":[0,-1,0],"foam":0.7}},
                "transmission":{"ior":1.33,"scatter":"224455"}}],
            "lights":[{"at":[0,-1,4],"power":12,"volume":1,
                "spot":{"inner":6,"outer":35,"target":[0,0,0],"breakup":0.5,"gobo":{"scale":[2,0.5]}}}],
            "atmosphere":{"mist":{"strength":0.5,"drift":[0.3,0,0]}}
        }"#,
    )?;
    let first = theo_render::render(&shaped, &brook)?;
    brook.time = 0.5;
    let next = theo_render::render(&shaped, &brook)?;
    confirm(first.pixels() != next.pixels(), "flow")?;
    confirm(crate::agent::check_install()?, "agent")?;
    let mut report = json!({"ok":true,"genus":1,"glb":true,"generated_triangles":plant.size().triangles,
        "mask_pixels":covered,"instanced_mask_pixels":512,"png":true,"agent_solved":true,"profile_triangles":152,"optics":true,"flow":true});
    if probe {
        let run = library.render(
            &groups,
            b,
            &Look {
                device: theo_render::Device::Auto,
                ..studio
            },
        )?;
        confirm(run.pixels() == view.pixels(), "auto_instances")?;
        report["renderer"] = run.renderer().clone();
        report["matched_cpu_mask"] = json!(true);
    }
    Ok(report)
}

pub(crate) fn run(self_check: bool, devices: bool) -> Result<(Value, u8)> {
    let mut out = json!({
        "v":1,"kind":"info","name":"Theo3D","theo":env!("CARGO_PKG_VERSION"),"ok":true,
        "platform":{"os":std::env::consts::OS,"arch":std::env::consts::ARCH},
        "commands":["info","spec","agent","game","generate","world"],
        "models":["compact","v3","json1","json3"],
        "profiles":["sweep","loft","lathe"],
        "detail":["stone","bark","oxide","ripples","fabric","current","root","moss","foliage"],
        "sampling":["halton","stratified"],"transport":["sky","indirect","guide","mist","gobo","sheen","scatter"],
        "contracts":{"info":1,"agent":1,"asset":1,"recipe":1,"world":1},
        "formats":["glb","gltf","obj","stl","png"],
        "passes":["beauty","normal","mask","depth","albedo","id"],
        "limits":{"input_bytes":crate::MAX_BYTES,"parts":theo_io::MAX_PARTS,"triangles":theo_geom::MAX_TRIANGLES,
            "vertices":theo_geom::MAX_VERTICES,"world":crate::world::limits(),"agent":crate::agent::limits(),
            "image":{"side":theo_render::MAX_SIDE,"pixels":theo_render::MAX_PIXELS,"samples":theo_render::MAX_SAMPLES,
                "primary_rays":theo_render::MAX_RAYS,"workers":theo_render::MAX_WORKERS}},
        "exit":{"success":0,"invalid":2,"io":3,"unmet":4}
    });
    if devices {
        out["devices"] = theo_render::devices();
    }
    if self_check {
        out["check"] = check(devices)?;
    }
    Ok((out, 0))
}
