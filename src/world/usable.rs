//! Things to use: doors, gates, lids, lamps, fires, seats and beds. A model
//! says with `usable` lines what moves, burns or carries somebody. The game
//! gets a node of its own for each such copy.
use super::{Batch, Instance, Job, Model, Vec3, far::Far, lamps::Lamps};
use crate::game::collision::godot_vec;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Write as _;

/// One usable part or point of a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Usage {
    /// Name of the model. A large or movable one has several pieces.
    pub of: String,
    /// What a game calls it, such as gate.
    #[serde(default)]
    pub kind: String,
    #[serde(flatten)]
    pub way: Way,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "way", rename_all = "lowercase")]
pub(crate) enum Way {
    /// Around a line through `at`, by degrees until it is open.
    Turn {
        at: [f64; 3],
        axis: [f64; 3],
        angle: f64,
        time: f64,
    },
    Slide {
        by: [f64; 3],
        time: f64,
    },
    /// Loses its glow when it is off, a flame disappears.
    Lamp,
    Flame,
    Sit {
        at: [f64; 3],
        yaw: f64,
    },
    Lie {
        at: [f64; 3],
        yaw: f64,
    },
}

impl Way {
    pub fn moves(&self) -> bool {
        matches!(self, Self::Turn { .. } | Self::Slide { .. })
    }
    /// Whether these parts need a node of their own.
    fn apart(&self) -> bool {
        !matches!(self, Self::Sit { .. } | Self::Lie { .. })
    }
    fn name(&self) -> &'static str {
        match self {
            Self::Turn { .. } if !self.upright() => "lid",
            Self::Turn { .. } | Self::Slide { .. } => "door",
            Self::Lamp => "lamp",
            Self::Flame => "fire",
            Self::Sit { .. } => "seat",
            Self::Lie { .. } => "bed",
        }
    }
    /// Whether it stands beside the way when it is open.
    pub fn stands(&self) -> bool {
        self.upright() || matches!(self, Self::Slide { .. })
    }
    /// Whether it swings like a door, around an upright line.
    pub fn upright(&self) -> bool {
        matches!(self, Self::Turn { axis, .. } if axis[2].abs() > 0.99)
    }
    /// The copy as it stands with this part `share` open. Only a door or a
    /// slide keeps standing upright, a lid stays as it is.
    pub(super) fn pose(&self, i: &Instance, share: f64) -> Option<Instance> {
        let mut to = *i;
        match self {
            Self::Turn {
                at, axis, angle, ..
            } if self.upright() => {
                let turn = angle * share * axis[2].signum();
                let pin = i.transform(Vec3::from_array(*at));
                to.yaw = (f64::from(i.yaw) + turn) as f32;
                let moved = to.transform(Vec3::from_array(*at));
                to.at = (Vec3::from_array(i.at.map(f64::from)) + pin - moved)
                    .as_vec3()
                    .to_array();
            }
            Self::Slide { by, .. } => {
                to.at = i
                    .transform(Vec3::from_array(*by) * share)
                    .as_vec3()
                    .to_array();
            }
            _ => return None,
        }
        Some(to)
    }
}

/// A copy with something to use.
#[derive(Clone)]
pub(super) struct Thing {
    /// Number of the building in `Far`.
    pub home: Option<usize>,
    place: Instance,
    /// Its parts that move or burn.
    pieces: Vec<Instance>,
    points: Vec<Usage>,
    glows: Vec<Vec3>,
}
impl Thing {
    pub fn at(&self) -> Vec3 {
        super::point(self.place.at)
    }
    /// Models that it draws by itself.
    pub fn models(&self) -> impl Iterator<Item = usize> + '_ {
        self.pieces.iter().map(|p| p.model)
    }
}

/// Whether the copies of this model are nodes of their own in a game.
pub(super) fn moving(job: &Job, model: usize) -> bool {
    job.prototypes[model].usable.iter().any(|u| u.way.apart())
}

/// Whether a model is a door, or a part of one.
pub(super) fn door(job: &Job, model: usize) -> bool {
    let mut ways = job.prototypes[model].usable.iter().map(|u| &u.way);
    ways.any(|w| w.name() == "door")
}

/// Take the parts that move or burn out of the batches of a game.
pub(super) fn apart(
    job: &Job,
    batches: &[Batch],
    far: &Far,
    lamps: &Lamps,
) -> Option<(Vec<Batch>, Far, Vec<Thing>)> {
    if job.prototypes.iter().all(|p| p.usable.is_empty()) {
        return None;
    }
    let mut rest = vec![];
    let mut homes = Far {
        homes: far.homes.clone(),
        casts: far.casts.clone(),
        ..Far::default()
    };
    let mut things: Vec<Thing> = vec![];
    let mut known = HashMap::new();
    let mut first = 0;
    for (i, b) in batches.iter().enumerate() {
        let home = far.of.get(i).copied().flatten();
        let proto = &job.prototypes[b.model];
        let own = moving(job, b.model);
        if let Some(usage) = proto.usable.first() {
            for p in &b.items {
                let [x, y, z] = p.at;
                let key = [x, y, z, p.yaw, p.scale].map(f32::to_bits);
                let k = *known.entry((usage.of.as_str(), key)).or_insert_with(|| {
                    things.push(Thing {
                        home,
                        place: *p,
                        pieces: vec![],
                        points: vec![],
                        glows: vec![],
                    });
                    things.len() - 1
                });
                let points = proto.usable.iter().filter(|u| !u.way.apart());
                things[k].points.extend(points.cloned());
                if own {
                    things[k].pieces.push(*p);
                }
            }
        }
        if own {
            continue;
        }
        let batch = Batch { first, ..b.clone() };
        first += batch.items.len();
        rest.push(batch);
        homes.of.push(home);
    }
    // The first piece of a model carries its lights.
    let lights: HashMap<_, _> = (job.prototypes.iter())
        .filter(|p| !p.glow.is_empty())
        .map(|p| (p.id.as_str(), &p.glow))
        .collect();
    for t in &mut things {
        // Batches come in the order of the models, a chunk may not.
        t.pieces.sort_by_key(|p| p.model);
        let burns = t.models().any(|m| {
            let all = &job.prototypes[m].usable;
            all.iter().any(|u| matches!(u.way, Way::Lamp | Way::Flame))
        });
        let of = (t.pieces.first()).map(|p| job.prototypes[p.model].usable[0].of.as_str());
        if let Some(list) = of.filter(|_| burns).and_then(|of| lights.get(of)) {
            t.glows = list.iter().map(|g| g.place()).collect();
        } else if burns {
            // A lamp of a room hangs from the roof, its light has a line of
            // its own on the same axis.
            let (at, size) = (t.at(), f64::from(t.place.scale));
            let above = lamps.spots().map(|p| p - at);
            let above = above.filter(|d| d.z > 0. && d.x.hypot(d.y) < 0.05);
            let light = above.min_by(|a, b| a.z.total_cmp(&b.z));
            t.glows = light.map(|d| Vec3::Z * (d.z / size)).into_iter().collect();
        }
    }
    Some((rest, homes, things))
}

fn title(kind: &str) -> String {
    let mut all = kind.chars();
    let first = all.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(all).collect()
}

/// The nodes of all things below the root of a scene.
pub(super) fn nodes(scene: &mut String, job: &Job, models: &[Model], things: &[Thing]) {
    scene.push_str("\n[node name=\"Use\" type=\"Node3D\" parent=\".\"]\n");
    let mut taken = HashMap::<String, usize>::new();
    for t in things {
        let size = f64::from(t.place.scale);
        let mut all: Vec<_> = t
            .pieces
            .iter()
            .flat_map(|p| job.prototypes[p.model].usable.iter().map(move |u| (p, u)))
            .filter(|(_, u)| u.way.apart())
            .collect();
        // Pieces of a large leaf move as one.
        all.dedup_by(|a, b| a.1 == b.1);
        let usages = || all.iter().map(|(_, u)| *u).chain(&t.points);
        let kind = usages()
            .map(|u| u.kind.as_str())
            .find(|k| !k.is_empty())
            .or(usages().next().map(|u| u.way.name()))
            .unwrap_or("thing");
        let n = taken.entry(kind.to_owned()).or_default();
        let name = format!("{}{n}", title(kind));
        *n += 1;
        let (mut moves, mut burns) = (vec![], vec![]);
        let mut below = String::new();
        for (i, (piece, u)) in all.iter().enumerate() {
            let own = format!("Part{i}");
            let mut pin = Vec3::ZERO;
            match &u.way {
                Way::Turn {
                    at,
                    axis,
                    angle,
                    time,
                } => {
                    pin = Vec3::from_array(*at) * size;
                    let axis = Vec3::from_array(*axis);
                    let turn = angle.to_radians();
                    let axis = godot_vec(axis.normalize());
                    moves.push(format!("[\"{own}\", \"turn\", {axis}, {turn}, {time}]"));
                }
                Way::Slide { by, time } => {
                    let by = godot_vec(Vec3::from_array(*by) * size);
                    moves.push(format!("[\"{own}\", \"slide\", {by}, 0.0, {time}]"));
                }
                way => burns.push(format!("[\"{own}\", {}]", *way == Way::Flame)),
            }
            let body = if u.way.moves() {
                "AnimatableBody3D"
            } else {
                "Node3D"
            };
            let same = |p: &&Instance| job.prototypes[p.model].usable.contains(u);
            let meshes: Vec<_> = t.pieces.iter().filter(same).map(|p| p.model).collect();
            writeln!(
                below,
                "\n[node name=\"{own}\" type=\"{body}\" parent=\"Use/{name}\"]\nposition = {}\nmetadata/theo_models = {meshes:?}\nmetadata/theo_place = [{}, {size}, {}, {}, {}, {}]",
                godot_vec(pin),
                godot_vec(-pin),
                piece.at[0],
                piece.at[1],
                piece.at[2],
                f64::from(piece.yaw).to_radians(),
            )
            .unwrap();
            if u.way.moves() {
                below.push_str("sync_to_physics = false\n");
            }
            let mut count = 0;
            for &m in &meshes {
                for (j, b) in models[m].boxes.iter().enumerate() {
                    writeln!(
                        below,
                        "\n[node name=\"Shape{i}_{count}\" type=\"CollisionShape3D\" parent=\"Use/{name}/{own}\"]\nposition = {}\nscale = Vector3({size}, {size}, {size})\nshape = SubResource(\"B{m}_{j}\")",
                        godot_vec(b.shape().0 * size - pin)
                    )
                    .unwrap();
                    count += 1;
                }
            }
        }
        for (i, u) in t.points.iter().enumerate() {
            let (what, at, yaw) = match &u.way {
                Way::Sit { at, yaw } => ("Sit", at, yaw),
                Way::Lie { at, yaw } => ("Lie", at, yaw),
                _ => continue,
            };
            // The front of a model is +Z in Godot, a person looks along -Z.
            writeln!(
                below,
                "\n[node name=\"{what}{i}\" type=\"Marker3D\" parent=\"Use/{name}\"]\nposition = {}\nrotation = Vector3(0, {}, 0)",
                godot_vec(Vec3::from_array(*at) * size),
                (yaw + 180.).rem_euclid(360.).to_radians()
            )
            .unwrap();
        }
        writeln!(
            scene,
            "\n[node name=\"{name}\" type=\"Node3D\" parent=\"Use\"]\nposition = {}\nrotation = Vector3(0, {}, 0)\nscript = ExtResource(\"8_use\")\nkind = {}",
            godot_vec(t.at()),
            f64::from(t.place.yaw).to_radians(),
            serde_json::json!(kind)
        )
        .unwrap();
        for (key, list) in [("moves", moves), ("burns", burns)] {
            if !list.is_empty() {
                writeln!(scene, "{key} = [{}]", list.join(", ")).unwrap();
            }
        }
        if !t.glows.is_empty() {
            let list = t.glows.iter().map(|g| *g * size);
            let list: Vec<_> = list
                .map(|g| format!("{}, {}, {}", g.x, g.z, -g.y))
                .collect();
            writeln!(scene, "glows = PackedVector3Array({})", list.join(", ")).unwrap();
        }
        if let Some(home) = t.home {
            writeln!(scene, "home = {home}").unwrap();
        }
        scene.push_str(&below);
    }
}
