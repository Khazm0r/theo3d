//! Optional inspection stage for engines. It approximates the lighting in a
//! validated Look. Only typed numbers and fixed node names enter the TSCN.
use super::{Bounds, Job, point};
use std::fmt::Write as _;
use theo_geom::Vec3;
use theo_render::{Color, Look};

pub(super) fn water(job: &Job) -> bool {
    job.prototypes
        .iter()
        .filter_map(|p| p.look.as_ref())
        .any(|l| {
            l.materials
                .iter()
                .any(|m| m.name.as_deref() == Some("ThWater") && m.transmission.is_some())
        })
}

pub(crate) fn srgb(v: &Color) -> [f64; 3] {
    match v {
        Color::Linear(c) => c.map(|x| {
            if x <= 0.0031308 {
                12.92 * x
            } else {
                1.055 * libm::pow(x, 1. / 2.4) - 0.055
            }
        }),
        Color::Hex(s) => {
            let hex = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xffffff);
            [16, 8, 0].map(|shift| f64::from((hex >> shift) & 255u32) / 255.)
        }
    }
}
pub(crate) fn color(v: &Color) -> String {
    let [r, g, b] = srgb(v);
    format!("Color({r}, {g}, {b}, 1)")
}

pub(crate) fn transform(at: Vec3, axis: Vec3, up: Option<[f64; 3]>) -> String {
    let back = axis.normalize();
    let up = up
        .map(Vec3::from_array)
        .unwrap_or(if back.z.abs() > 0.999999 {
            Vec3::Y
        } else {
            Vec3::Z
        });
    let right = up
        .cross(back)
        .try_normalize()
        .unwrap_or_else(|| back.any_orthonormal_vector());
    // TSCN lists basis rows, while right, up and back are columns.
    // Axis conversion (x,z,-y) also applies to the camera and every emitter.
    let up = back.cross(right);
    format!(
        "Transform3D({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {})",
        right.x, up.x, back.x, right.z, up.z, back.z, -right.y, -up.y, -back.y, at.x, at.z, -at.y
    )
}

pub(super) fn resources(scene: &mut String, look: &Look, water: bool) {
    let sky = look.sky.as_ref().map(|s| &s.horizon);
    writeln!(
        scene,
        r#"
[sub_resource type="Environment" id="Studio"]
background_mode = 1
background_color = {}
ambient_light_source = 2
ambient_light_color = {}
ambient_light_energy = {}
reflected_light_source = 1
tonemap_mode = 2
tonemap_exposure = {}"#,
        color(&look.background),
        sky.map(color)
            .unwrap_or_else(|| "Color(0.94, 0.96, 1, 1)".to_owned()),
        (look.environment * 0.07).min(3.),
        libm::exp2(look.exposure).clamp(0.01, 8.)
    )
    .unwrap();
    if let Some(air) = &look.atmosphere {
        writeln!(
            scene,
            "fog_enabled = true\nfog_density = {}\nfog_light_color = {}",
            (0.38 * air.density).min(0.1),
            color(&air.color)
        )
        .unwrap();
    }
    if water {
        writeln!(
            scene,
            r#"
[sub_resource type="Shader" id="Current"]
code = {}

[sub_resource type="ShaderMaterial" id="Water"]
shader = SubResource("Current")"#,
            serde_json::json!(include_str!("river.gdshader"))
        )
        .unwrap();
    }
}

pub(super) fn nodes(scene: &mut String, job: &Job, look: &Look, bounds: Bounds, water: bool) {
    scene.push_str("full_detail = true\nautomatic = false\n");
    if water {
        scene.push_str("river_preview = SubResource(\"Water\")\n");
    }
    let eye = point(job.view);
    let target = look
        .camera
        .target
        .map(Vec3::from_array)
        .unwrap_or((bounds.min + bounds.max) * 0.5);
    let far =
        (eye.distance(target) + target.distance(bounds.min).max(target.distance(bounds.max)) + 10.)
            .max(200.);
    writeln!(
        scene,
        r#"
[node name="TheoSky" type="WorldEnvironment" parent="."]
environment = SubResource("Studio")

[node name="TheoCamera" type="Camera3D" parent="."]
transform = {}
current = true
near = 0.025
far = {far}"#,
        transform(eye, eye - target, look.camera.up)
    )
    .unwrap();
    if let Some(height) = look.camera.height {
        writeln!(scene, "projection = 1\nsize = {height}").unwrap();
    } else {
        writeln!(scene, "fov = {}", look.camera.fov.unwrap_or(42.)).unwrap();
    }
    let mut shadows = 0;
    for (i, l) in look.lights.iter().enumerate() {
        let at = l.at.map(Vec3::from_array).unwrap_or_default();
        let kind = if l.from.is_some() {
            "DirectionalLight3D"
        } else if l.spot.is_some() || l.area.is_some() {
            "SpotLight3D"
        } else {
            "OmniLight3D"
        };
        let axis = if let Some(d) = l.from {
            Vec3::from_array(d)
        } else if let Some(t) = l
            .spot
            .as_ref()
            .map(|s| s.target)
            .or(l.area.map(|a| a.target))
        {
            at - Vec3::from_array(t)
        } else {
            Vec3::Y
        };
        let energy = if l.from.is_some() {
            l.power * 0.163
        } else if l.spot.is_some() || l.area.is_some() {
            l.power * 0.007
        } else {
            l.power * 0.031
        };
        let shadow = l.power > 0. && shadows < 4;
        shadows += usize::from(shadow);
        writeln!(
            scene,
            r#"
[node name="TheoLight{i}" type="{kind}" parent="."]
transform = {}
light_color = {}
light_energy = {}
shadow_enabled = {shadow}"#,
            transform(at, axis, None),
            color(&l.color),
            energy.min(360.)
        )
        .unwrap();
        // Compatibility uses a different response for direct lights.
        let compat = match kind {
            "DirectionalLight3D" => 0.46,
            "SpotLight3D" => 0.41,
            _ => 0.62,
        };
        writeln!(
            scene,
            "metadata/theo_compat_energy = {}",
            energy.min(360.) * compat
        )
        .unwrap();
        let distance = l.range.unwrap_or((l.power.sqrt() * 2.2).max(4.));
        if l.from.is_some() {
            writeln!(
                scene,
                "directional_shadow_max_distance = {}\nlight_angular_distance = {}",
                far.min(240.),
                l.angle.min(2.1)
            )
            .unwrap();
        } else if kind == "SpotLight3D" {
            let outer = l.spot.as_ref().map_or(76., |s| s.outer);
            writeln!(scene, "spot_range = {distance}\nspot_angle = {outer}").unwrap();
        } else {
            writeln!(scene, "omni_range = {distance}").unwrap();
        }
    }
}
