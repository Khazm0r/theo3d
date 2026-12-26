//! Lamps that reach the game. A `light` line is one lamp, a `glow` of a
//! model gives every placed copy its own. The sun and the sky of a preview
//! stay behind, a game has its own.
use super::{Instance, Job, Model, Result, fail, godot::studio};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use theo_geom::Vec3;
use theo_render::{Color, LightSpec, Look, MAX_LIGHTS};

/// Radiant intensity of the native renderer to the energy of a Godot lamp.
/// It is 1/pi on paper. Rough surfaces here keep a little less light.
const ENERGY: f64 = 0.3;
/// Godot squares the fade towards the end of the range. A little more reach
/// gives the same light at the walls.
const REACH: f64 = 1.1;

/// A light in the coordinates of its model.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Glow {
    at: [f64; 3],
    power: f64,
    range: f64,
    color: String,
    /// Size of the flame or glass. Nothing inside blocks the light.
    radius: f64,
    #[serde(default)]
    flicker: f64,
}

impl Glow {
    pub fn place(&self) -> Vec3 {
        Vec3::from_array(self.at)
    }
}

/// What a `light` line says about the game. The renderer ignores it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tag {
    pub game: bool,
    pub flicker: f64,
}
pub(crate) type Tags = BTreeMap<usize, Tag>;

/// A glow of one placed copy.
struct Flame {
    at: Vec3,
    power: f64,
    range: f64,
    radius: f64,
    flicker: f64,
    color: Color,
}

/// The strongest lamp of a room as Godot shows it, and the energy of all others.
pub(super) struct Shine {
    pub at: Vec3,
    pub energy: f64,
    pub range: f64,
    /// As in a file, not linear.
    pub color: [f64; 3],
    pub rest: f64,
}

/// Without a range a light ends where it is too weak to see.
fn range(power: f64) -> f64 {
    (power * 40.).sqrt().max(4.)
}

#[derive(Default)]
pub(super) struct Lamps {
    flames: Vec<Flame>,
    lights: Vec<(LightSpec, f64)>,
}

impl Lamps {
    pub fn new(job: &Job, instances: &[Instance]) -> Result<Self> {
        for (i, p) in job.prototypes.iter().enumerate() {
            for g in &p.glow {
                check(g).map_err(|e| e.detail("prototype", i))?;
            }
        }
        let mut flames = vec![];
        for g in &job.glow {
            check(g)?;
            flames.push(Flame {
                at: Vec3::from_array(g.at),
                power: g.power,
                range: g.range,
                radius: g.radius,
                flicker: g.flicker,
                color: Color::Hex(g.color.clone()),
            });
        }
        for inst in instances {
            let s = f64::from(inst.scale);
            for g in &job.prototypes[inst.model].glow {
                flames.push(Flame {
                    at: inst.transform(Vec3::from_array(g.at)),
                    // A larger copy looks the same from further away.
                    power: g.power * s * s,
                    range: g.range * s,
                    radius: g.radius * s,
                    flicker: g.flicker,
                    color: Color::Hex(g.color.clone()),
                });
            }
        }
        Ok(Self {
            flames,
            lights: vec![],
        })
    }
    /// Points and spots of the script, without those only for the preview.
    pub fn local(&mut self, look: &Look, tags: &Tags) {
        for (i, l) in look.lights.iter().enumerate() {
            let tag = tags.get(&i);
            if l.at.is_some() && l.power > 0. && tag.is_none_or(|t| t.game) {
                self.lights.push((l.clone(), tag.map_or(0., |t| t.flicker)));
            }
        }
    }
    pub fn glows(&self) -> usize {
        self.flames.len()
    }
    pub fn lights(&self) -> usize {
        self.lights.len()
    }
    /// Copies in the light of the native picture. The strongest seen from
    /// the camera come first where the renderer cannot take all of them.
    pub fn show(&self, look: &mut Look, eye: Vec3) -> usize {
        let mut order: Vec<_> = self.flames.iter().collect();
        let room = MAX_LIGHTS.saturating_sub(look.lights.len());
        if order.len() > room {
            let value = |f: &Flame| f.power / eye.distance_squared(f.at).max(1.);
            order.sort_by(|a, b| value(b).total_cmp(&value(a)));
            order.truncate(room);
        }
        look.lights.extend(order.iter().map(|f| LightSpec {
            at: Some(f.at.to_array()),
            color: f.color.clone(),
            power: f.power,
            range: Some(f.range),
            radius: 0.5 * f.radius,
            clear: f.radius,
            ..LightSpec::default()
        }));
        order.len()
    }

    /// Position and range of every glow.
    pub fn places(&self) -> impl Iterator<Item = (Vec3, f64)> {
        self.flames.iter().map(|f| (f.at, f.range))
    }

    /// What lights a room for someone far away.
    pub fn room(&self, inside: impl Fn(Vec3) -> bool) -> Option<Shine> {
        let flames = (self.flames.iter()).map(|f| (f.at, f.power, f.range, &f.color));
        let lights = (self.lights.iter()).filter_map(|(l, _)| {
            let range = l.range.unwrap_or(self::range(l.power) / REACH);
            Some((Vec3::from_array(l.at?), l.power, range, &l.color))
        });
        let mut best: Option<Shine> = None;
        let mut sum = 0.;
        for (at, power, range, color) in flames.chain(lights).filter(|l| inside(l.0)) {
            sum += power * ENERGY;
            if best.as_ref().is_none_or(|b| power * ENERGY > b.energy) {
                best = Some(Shine {
                    at,
                    energy: power * ENERGY,
                    range: range * REACH,
                    color: studio::srgb(color),
                    rest: 0.,
                });
            }
        }
        best.map(|b| Shine {
            rest: sum - b.energy,
            ..b
        })
    }

    /// Where every lamp is, those of `light` lines too.
    pub fn spots(&self) -> impl Iterator<Item = Vec3> {
        let lights = self.lights.iter().filter_map(|(l, _)| l.at);
        let flames = self.flames.iter().map(|f| f.at);
        flames.chain(lights.map(Vec3::from_array))
    }

    pub fn is_empty(&self) -> bool {
        self.flames.is_empty() && self.lights.is_empty()
    }
    pub fn resource(&self, scene: &mut String) {
        let code = include_str!("godot/lights.gd").replace("\r\n", "\n");
        writeln!(
            scene,
            "\n[sub_resource type=\"GDScript\" id=\"Lights\"]\nscript/source = {}",
            serde_json::json!(code)
        )
        .unwrap();
    }
    pub fn nodes(&self, scene: &mut String, job: &Job, models: &[Model]) {
        scene.push_str(
            "\n[node name=\"Lights\" type=\"Node3D\" parent=\".\"]\nscript = SubResource(\"Lights\")\n",
        );
        if !self.flames.is_empty() {
            scene.push_str("glows = PackedFloat32Array(");
            for (i, f) in self.flames.iter().enumerate() {
                let sep = if i == 0 { "" } else { ", " };
                let p = f.at.as_vec3();
                let [r, g, b] = studio::srgb(&f.color).map(|v| v as f32);
                let (e, range) = ((f.power * ENERGY) as f32, (f.range * REACH) as f32);
                write!(
                    scene,
                    "{sep}{}, {}, {}, {r}, {g}, {b}, {e}, {range}, {}",
                    p.x, p.z, -p.y, f.flicker
                )
                .unwrap();
            }
            scene.push_str(")\n");
            let list: Vec<_> = bearers(job, models).map(|i| i.to_string()).collect();
            writeln!(scene, "bearers = PackedInt32Array({})", list.join(", ")).unwrap();
        }
        for (i, (l, flicker)) in self.lights.iter().enumerate() {
            let at = Vec3::from_array(l.at.unwrap_or_default());
            let target = l.spot.as_ref().map(|s| s.target);
            let target = target.or(l.area.map(|a| a.target)).map(Vec3::from_array);
            let kind = if target.is_some() { "Spot" } else { "Omni" };
            let axis = target.map_or(Vec3::Y, |t| at - t);
            let range = l.range.map_or(self::range(l.power), |r| r * REACH);
            writeln!(
                scene,
                r#"
[node name="Lamp{i}" type="{kind}Light3D" parent="Lights"]
transform = {}
light_color = {}
light_energy = {}
light_specular = 0.5"#,
                studio::transform(at, axis, None),
                studio::color(&l.color),
                l.power * ENERGY
            )
            .unwrap();
            if target.is_some() {
                // An area lamp fades with the cosine of its angle.
                let (outer, edge) = l.spot.as_ref().map_or((89., 1.), |s| {
                    // The same angle has half of the light.
                    let [a, b] = [s.inner, s.outer].map(|v| 1. - libm::cos(v.to_radians()));
                    (
                        s.outer.min(89.),
                        libm::log(0.5) / libm::log(0.5 * (a + b) / b),
                    )
                });
                writeln!(
                    scene,
                    "spot_range = {range}\nspot_attenuation = 2.0\nspot_angle = {outer}\nspot_angle_attenuation = {edge}"
                )
                .unwrap();
            } else {
                writeln!(scene, "omni_range = {range}\nomni_attenuation = 2.0").unwrap();
            }
            // Softens the shadow and the reflection on polished floors.
            if l.radius > 0. {
                writeln!(scene, "light_size = {}", l.radius).unwrap();
            }
            if *flicker > 0. {
                writeln!(scene, "metadata/flicker = {flicker}").unwrap();
            }
        }
    }
}

fn check(g: &Glow) -> Result<()> {
    let near = |v: f64| v.abs() <= 1e5;
    if !g.at.into_iter().all(near)
        || !(0.0..=1e6).contains(&g.power)
        || !(0.001..=1e5).contains(&g.range)
        || !(0.0..=1e3).contains(&g.radius)
        || !(0.0..=1.).contains(&g.flicker)
        || g.color.len() != 6
        || !g.color.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(fail(
            "glow",
            "use at, power 0..1000000, range 0.001..100000, radius 0..1000, color RRGGBB and flicker 0..1",
        ));
    }
    Ok(())
}

/// Models with a glow. A large one is split, and its flame may be in any of
/// the pieces.
pub(super) fn bearers<'a>(job: &'a Job, models: &[Model]) -> impl Iterator<Item = usize> + 'a {
    let lamps: Vec<_> = job
        .prototypes
        .iter()
        .filter(|p| !p.glow.is_empty())
        .collect();
    (0..models.len()).filter(move |&i| {
        lamps.iter().any(|lamp| {
            (job.prototypes[i].id.strip_prefix(lamp.id.as_str()))
                .is_some_and(|s| s.is_empty() || s.starts_with("__"))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::point;

    #[test]
    fn a_larger_copy_keeps_its_light() {
        let text = r#"{"v":1,"seed":1,"chunk":32,"view":[0,-5,2],"far":100,
          "prototypes":[{"id":"Candle","program":"c.1 .2",
            "glow":[{"at":[0,0,0.5],"power":0.5,"range":3,"color":"ffc070","radius":0.05,"flicker":0.2}]}],
          "place":[{"id":"Candle","at":[1,2,3],"scale":2,"yaw":90}]}"#;
        let mut job: Job = crate::generate::parse_job(text).unwrap();
        let plan = job.plan().unwrap();
        let lamps = Lamps::new(&job, &plan.instances).unwrap();
        let mut look = Look::default();
        let suns = look.lights.len();
        assert_eq!(lamps.show(&mut look, point(job.view)), 1);
        let l = &look.lights[suns];
        assert_eq!(l.at, Some([1., 2., 4.]));
        assert_eq!((l.power, l.range), (2., Some(6.)));
    }
}
