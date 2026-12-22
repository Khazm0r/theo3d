//! Native actor instructions. Input files are capabilities granted on the CLI.
//! The runtime receives a compiled plan, never the source of the scene.
use super::{Args, error, words::*};
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Default)]
pub(super) struct Animation {
    actors: Vec<Actor>,
    duel: Option<Value>,
    jobs: Vec<Value>,
}

struct Actor {
    id: String,
    line: usize,
    at: [f64; 3],
    clip: String,
    settings: Value,
    walk: Option<Walk>,
    action: Option<String>,
}

struct Walk {
    to: [f64; 3],
    seconds: f64,
    line: usize,
}

impl Animation {
    pub fn instruction(&mut self, cmd: &str, tail: &str, line: usize, unit: Unit) -> Result<()> {
        if cmd == "anima" {
            if self.jobs.len() >= 256 {
                return Err(Diagnostic::limit("anima_jobs", 256));
            }
            let mut input = serde_json::Deserializer::from_str(tail).into_iter::<Value>();
            let job = input
                .next()
                .and_then(std::result::Result::ok)
                .ok_or_else(|| error("anima expects one JSON job"))?;
            let suffix = tail[input.byte_offset()..].trim_start();
            if !suffix.is_empty() && !suffix.starts_with('#') {
                return Err(error("unexpected text after anima job"));
            }
            if !job.is_object() || job.get("script").is_some() || job.get("scriptFile").is_some() {
                return Err(error("expected a non-recursive Anima job"));
            }
            self.jobs.push(json!({"line":line,"args":job}));
            return Ok(());
        }
        let mut w = Words::parse(tail, unit)?;
        let name = w.name()?;
        if self.duel.is_some() {
            return Err(error("duel must close the actor sequence"));
        }
        if cmd == "duel" {
            let other = w.name()?;
            if self.actors.len() != 2
                || name == other
                || ![name, other]
                    .iter()
                    .all(|id| self.actors.iter().any(|a| a.id == *id))
            {
                return Err(error("duel requires two distinct declared actors"));
            }
            if self.actors[0].id != name {
                self.actors.swap(0, 1)
            }
            if self
                .actors
                .iter()
                .any(|a| a.action.is_none() || a.walk.is_some() || a.clip != "Journey")
                || self.actors[0].action == self.actors[1].action
            {
                return Err(error(
                    "duel needs one frost and one glut cast, no walk, and a shared clip on duel",
                ));
            }
            let clip = ident(w.pop("clip").unwrap_or("Duell"))?;
            let range_m = w.limited_len("range", 6.6, 4., 18.)?;
            let radius = w.limited_len("clearance", 0.72, 0.3, 2.)?;
            let seconds = w
                .pop("seconds")
                .map(|v| range(num(v)?, 1., 24.))
                .transpose()?
                .map(|s| (s * 60.).round() / 60.);
            let axis = w
                .pop("axis")
                .map(number_list::<2>)
                .transpose()?
                .map(|[x, y]| [x, -y]);
            let avoid = w
                .pop("avoid")
                .map(|s| s.split(',').map(ident).collect::<Result<Vec<_>>>())
                .transpose()?;
            let terrain = w.flag("terrain")?;
            self.duel = Some(
                json!({"line":line,"clip":clip,"range":range_m,"radius":radius,"axis":axis,
                "seconds":seconds,"avoid":avoid,"terrain":terrain}),
            );
            return w.finish();
        }
        if cmd == "actor" {
            if self.actors.len() >= 2 || self.actors.iter().any(|a| a.id == name) {
                return Err(error("use at most two distinct actor names"));
            }
            let at = w.pop("at").ok_or_else(|| error("actor needs at=x,y,z"))?;
            let at = unit.place(at)?.to_array();
            let clip = ident(w.pop("clip").unwrap_or("Journey"))?.into();
            let material = w.pop("material").unwrap_or("auto");
            if !matches!(
                material,
                "auto" | "silk" | "cotton" | "wool" | "velvet" | "leather"
            ) {
                return Err(error("unknown fabric material"));
            }
            let cloth = w.pop("cloth").unwrap_or("auto");
            if !matches!(cloth, "auto" | "heavy" | "light" | "off") {
                return Err(error("unknown cloth setting"));
            }
            let wind = w.limited("wind", 0., 0., 2.)?;
            let folds = w.limited("folds", 1., 0., 2.)?;
            let mut settings = json!({"cloth":cloth,"wind":wind,"folds":folds,"material":material});
            for option in ["self", "mesh", "stitch"] {
                let enabled = match w.pop(option) {
                    None | Some("true" | "1") => true,
                    Some("false" | "0") => false,
                    _ => return Err(error(format!("{option} expects true or false"))),
                };
                settings[option] = json!(enabled);
            }
            if material != "auto" && (cloth == "off" || settings["mesh"] == false) {
                return Err(error("material requires mesh simulation"));
            }
            self.actors.push(Actor {
                id: name.to_owned(),
                at,
                line,
                clip,
                settings,
                walk: None,
                action: None,
            });
        } else {
            let actor = self
                .actors
                .iter_mut()
                .find(|a| a.id == name)
                .ok_or_else(|| error("declare the matching actor first"))?;
            if actor.action.is_some() {
                return Err(error("cast must be the final actor action"));
            }
            match cmd {
                "walk" => {
                    if actor.walk.is_some() {
                        return Err(error("one straight walk per actor"));
                    }
                    let to = w.pop("to").ok_or_else(|| error("walk needs to=x,y,z"))?;
                    // Two numbers keep the height of the starting point.
                    let to = if to.matches(',').count() == 1 {
                        let [x, y] = unit.list(to)?;
                        [x, y, actor.at[2]]
                    } else {
                        unit.xyz(to)?.to_array()
                    };
                    let seconds = range(
                        num(w
                            .pop("seconds")
                            .ok_or_else(|| error("walk needs seconds"))?)?,
                        1.,
                        24.,
                    )?;
                    if to[2] != actor.at[2] || to == actor.at {
                        return Err(error("walk requires distinct points on the same level"));
                    }
                    let seconds = (seconds * 60.).round() / 60.;
                    actor.walk = Some(Walk { to, seconds, line });
                }
                "cast" => {
                    let action = w.name()?;
                    if !matches!(action, "frost" | "glut") {
                        return Err(error("supported casts: frost, glut"));
                    }
                    actor.action = Some(action.into());
                }
                _ => return Err(error("unsupported actor instruction")),
            }
        }
        w.finish()
    }

    pub fn lower(self) -> Result<Option<Value>> {
        if self.jobs.is_empty() && self.actors.is_empty() {
            return Ok(None);
        }
        let mut plan = json!({"version":1,"jobs":self.jobs});
        if let Some(mut duel) = self.duel {
            let actors=self.actors.into_iter().map(|a|{
                let [x,y,z]=a.at;
                json!({"id":a.id,"line":a.line,"at":a.at,"translation":[x,z,-y],"cast":a.action,"options":a.settings})
            }).collect::<Vec<_>>();
            duel["actors"] = json!(actors);
            plan["duel"] = duel;
            return Ok(Some(plan));
        }
        if self.actors.len() > 1 {
            return Err(error("two actors require a duel").detail("line", self.actors[1].line));
        }
        if let Some(a) = self.actors.into_iter().next() {
            // Without a cast the figure walks or stands with its own movement.
            if a.action.as_deref() == Some("glut") {
                return Err(error("glut requires a duel").detail("line", a.line));
            }
            let [x, y, z] = a.at;
            let mut actor = json!({"id":a.id,"line":a.line,"at":a.at,"translation":[x,z,-y],
                "rotation":[0.,0.,0.,1.],"clip":a.clip,"options":a.settings,"cast":a.action});
            if let Some(w) = a.walk {
                let dx = w.to[0] - x;
                let dy = w.to[1] - y;
                let distance = dx.hypot(dy);
                if !(0.05..=2.2).contains(&(distance / w.seconds)) {
                    return Err(
                        error("walk speed must be within 0.05..2.2 m/s").detail("line", w.line)
                    );
                }
                // Anima faces local +Z, while TheoScript uses X,Y,Z -> X,Z,-Y.
                let half = dx.atan2(-dy) * 0.5;
                actor["rotation"] = json!([0., half.sin(), 0., half.cos()]);
                actor["walk"] =
                    json!({"line":w.line,"to":w.to,"distance":distance,"seconds":w.seconds});
            }
            plan["actor"] = actor;
        }
        Ok(Some(plan))
    }
}

pub(crate) struct Binding {
    plan: Value,
    runtime: std::path::PathBuf,
}

impl Binding {
    pub(super) fn bind(args: &Args, plan: Option<Value>) -> Result<Option<Self>> {
        let Some(mut value) = plan else {
            if !args.actor.is_empty() || args.anima_jobs {
                return Err(error("no matching actor or anima instruction"));
            }
            return Ok(None);
        };
        if args.expand || args.unpack {
            return Ok(None);
        }
        if args.meshopt {
            return Err(error("--meshopt cannot store animated scenes"));
        }
        let mut files = std::collections::BTreeMap::new();
        for pair in &args.actor {
            let (id, file) = pair
                .split_once('=')
                .ok_or_else(|| error("use --actor ID=character.glb"))?;
            if files.insert(id, file).is_some() {
                return Err(error("duplicate --actor binding"));
            }
        }
        let actors: &mut [Value] = if value["duel"].is_object() {
            value["duel"]["actors"].as_array_mut().unwrap()
        } else if let Some(a) = value.get_mut("actor") {
            std::slice::from_mut(a)
        } else {
            &mut []
        };
        for actor in actors {
            let id = actor["id"].as_str().unwrap();
            let file = files.remove(id).ok_or_else(|| {
                error("supply --actor ID=character.glb for this actor")
                    .detail("line", actor["line"].clone())
            })?;
            let path = Path::new(file);
            if !path.is_file()
                || !path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("glb"))
            {
                return Err(error(format!("missing GLB for actor {id}"))
                    .detail("line", actor["line"].clone()));
            }
            actor["file"] = json!(path);
        }
        if !files.is_empty() {
            return Err(error("--actor without an actor declaration"));
        }
        let jobs = value["jobs"].as_array().unwrap();
        if args.anima_jobs == jobs.is_empty() {
            return Err(
                error("use --anima-jobs only with trusted anima instructions")
                    .detail("line", value["jobs"][0]["line"].clone()),
            );
        }
        if args.anima_jobs && args.interactive {
            return Err(error(
                "interactive edits cannot replay side-effecting anima jobs",
            ));
        }
        let runtime = match &args.anima_runtime {
            Some(file) => file.clone(),
            None => std::env::current_exe()?.with_file_name("anima.mjs"),
        };
        if !runtime.is_file() {
            return Err(error(
                "missing Anima runtime, use --anima-runtime path/to/anima.mjs",
            ));
        }
        Ok(Some(Self {
            plan: value,
            runtime,
        }))
    }

    pub(crate) fn duel(&self) -> Option<&Value> {
        self.plan.get("duel")
    }
    /// Without a world the figures are only written for Godot.
    pub(crate) fn run(
        &self,
        directory: Option<&Path>,
        navigation: &Value,
        world: bool,
        godot: bool,
    ) -> Result<Value> {
        let packet = json!({"plan":self.plan,"directory":directory,"navigation":navigation,
            "world":world,"godot":godot});
        let mut cmd = Command::new("node");
        cmd.arg("--")
            .arg(&self.runtime)
            .arg("native")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| error(format!("cannot start Anima using Node.js: {e}")))?;
        let written = child
            .stdin
            .take()
            .unwrap()
            .write_all(packet.to_string().as_bytes());
        let reply = child.wait_with_output()?;
        if !reply.status.success() {
            let message = String::from_utf8_lossy(&reply.stderr);
            let detail = serde_json::from_str::<Value>(message.trim()).unwrap_or_default();
            let why = detail["error"].as_str().unwrap_or(&message);
            // Runtimes without separate figures look for the missing scenery.
            if !world && why.contains("world.glb") {
                return Err(error(super::OLD_RUNTIME));
            }
            let mut diag = error(format!("Anima: {:.1024}", why));
            if let Some(n) = detail["line"]
                .as_u64()
                .or_else(|| self.plan["actor"]["line"].as_u64())
            {
                diag = diag.detail("line", n);
            }
            return Err(diag);
        }
        written?;
        serde_json::from_slice::<Value>(&reply.stdout)
            .ok()
            .filter(|v| {
                v["ok"] == true
                    && v["version"] == 1
                    && (self.duel().is_none() || v["duel"].is_object())
            })
            .ok_or_else(|| error("invalid Anima runtime response"))
    }
}
