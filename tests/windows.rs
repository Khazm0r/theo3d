//! Distant buildings show a pretended room behind their open windows.
use std::{fs, process::Command};

fn export(script: &str, more: &[&str]) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.ths");
    fs::write(&file, script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_theo"))
        .arg("script")
        .arg(&file)
        .arg("-o")
        .arg(dir.path().join("out"))
        .arg("--godot-only")
        .args(more)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let scene = fs::read_to_string(dir.path().join("out/world.tscn")).unwrap();
    (dir, scene)
}
fn rooms(scene: &str) -> Vec<Vec<f64>> {
    let line = scene.lines().find_map(|l| l.strip_prefix("rooms = "));
    serde_json::from_str(line.unwrap_or("[]")).unwrap()
}
const GROUND: &str =
    "world W seed=1\nlandscape 400,400 relief=0 edge=open cover=none density=0 ground=meadow\n";

#[test]
fn a_room_brings_its_size_its_lamp_and_its_colours() {
    let house = |name: &str, x: i32, style: &str, more: &str| {
        format!(
            "building {name} at={x},0 style={style} yaw=90\n  room A 6,7,3 furnish=bedroom{more}\n  room B 5,7,3 left=A furnish=store{more}\nend\n"
        )
    };
    let text = format!(
        "{GROUND}{}{}{}",
        house("H0", -60, "stone", ""),
        house("H1", 0, "timber", ""),
        house("H2", 60, "stone", " lamps=0")
    );
    let (_dir, scene) = export(&text, &[]);
    assert!(scene.contains("id=\"Room\"") && scene.contains("room = SubResource(\"Room\")"));
    let rows = rooms(&scene);
    assert_eq!(rows.len(), 6, "{rows:?}");
    for r in &rows {
        assert_eq!(r.len(), 26);
        assert!(r[5..8] == [6., 3., 7.] || r[5..8] == [5., 3., 7.], "{r:?}");
        // Colours of surfaces, neither missing nor white.
        assert!(r[17..].iter().all(|v| (0.005..0.95).contains(v)), "{r:?}");
    }
    let of = |home: f64| rows.iter().filter(move |r| r[0] == home);
    for r in of(0.).chain(of(1.)) {
        // Its lamp hangs in the room, warm and with a range.
        assert!(r[8].abs() < 0.5 * r[5] && r[10].abs() < 0.5 * r[7] && r[9] > 0. && r[9] < r[6]);
        assert!(r[11] > 1. && r[12] > r[14] && r[14] > 0., "{r:?}");
    }
    let sum = |home: f64| of(home).map(|r| r[12]).sum::<f64>();
    assert!(sum(2.) < 0.2 * sum(0.), "{} {}", sum(2.), sum(0.));
    let walls = |home: f64| of(home).next().unwrap()[17..20].to_vec();
    assert_ne!(walls(0.), walls(1.));
    assert_eq!(walls(0.), walls(2.));
}

#[test]
fn an_open_house_has_no_pretended_room_and_a_dark_scene_no_light() {
    let house = "building H at=0,0 style=stone\n  room A 6,7,3 furnish=bedroom\nend\n";
    let (_dir, scene) = export(&format!("{GROUND}{house}"), &["--no-lights"]);
    let rows = rooms(&scene);
    assert_eq!(rows.len(), 1);
    assert!(rows[0][8..16].iter().all(|v| *v == 0.), "{rows:?}");
    let (_dir, scene) = export(
        &format!("{GROUND}building H at=0,0 style=stone roof=open\n  room A 6,7,3\nend\n"),
        &[],
    );
    assert!(scene.contains("\nhomes = ") && rooms(&scene).is_empty());
    // Too small for simple models.
    let (_dir, scene) = export(&format!("world W seed=1\n{house}"), &[]);
    assert!(!scene.contains("id=\"Room\"") && rooms(&scene).is_empty());
}

#[test]
fn tiles_hold_the_same_rooms() {
    let mut text = GROUND.to_owned();
    for (i, x) in [-120, -40, 40, 120].iter().enumerate() {
        text +=
            &format!("building H{i} at={x},50 style=nordic\n  room A 6,7,3 furnish=study\nend\n");
    }
    let (_dir, whole) = export(&text, &[]);
    let (dir, main) = export(&text, &["--tiles", "100"]);
    assert!(rooms(&main).is_empty());
    let mut all = vec![];
    for f in fs::read_dir(dir.path().join("out")).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|e| e == "tscn") {
            let scene = fs::read_to_string(&path).unwrap();
            let rows = rooms(&scene);
            // The main scene shows those of tiles that are not loaded.
            let away = scene.contains("\npretended = ");
            assert_eq!(scene.contains("id=\"Room\""), away || !rows.is_empty());
            all.extend(rows);
        }
    }
    let bare = |mut rows: Vec<Vec<f64>>| {
        // Buildings are counted per tile.
        rows.iter_mut().for_each(|r| r[0] = 0.);
        rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rows
    };
    assert_eq!(all.len(), 4);
    assert_eq!(bare(all), bare(rooms(&whole)));
}

/// Everything of an export that stands in the frame of a building, with the
/// middle of its first room as the origin and Y up.
struct Shown {
    doc: serde_json::Value,
    glb: Vec<u8>,
    scene: String,
}
impl Shown {
    fn new(dir: &std::path::Path, scene: String) -> Self {
        let file = fs::read(dir.join("out/library.glb")).unwrap();
        let size = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        let doc = serde_json::from_slice(&file[20..20 + size]).unwrap();
        let glb = file[28 + size..].to_vec();
        Self { doc, glb, scene }
    }
    fn row(&self, name: &str) -> serde_json::Value {
        let line = self.scene.lines().find_map(|l| l.strip_prefix(name));
        serde_json::from_str(line.unwrap()).unwrap()
    }
    fn mesh(&self, name: &str) -> Vec<Face> {
        let num = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
        let u32_at = |at: usize| u32::from_le_bytes(self.glb[at..at + 4].try_into().unwrap());
        let meshes = self.doc["meshes"].as_array().unwrap();
        let mesh = meshes.iter().find(|m| m["name"] == name).unwrap();
        let mut all = vec![];
        for part in mesh["primitives"].as_array().unwrap() {
            let start = |a: &serde_json::Value| {
                let view = &self.doc["bufferViews"][num(&a["bufferView"])];
                let from = num(&view["byteOffset"]) + num(&a["byteOffset"]);
                (from, num(&view["byteStride"]).max(12))
            };
            let (from, step) = start(&self.doc["accessors"][num(&part["attributes"]["POSITION"])]);
            let point = |i: usize| {
                [0, 4, 8].map(|k| f64::from(f32::from_bits(u32_at(from + i * step + k))))
            };
            let index = &self.doc["accessors"][num(&part["indices"])];
            let (from, _) = start(index);
            let corner = |i: usize| match num(&index["componentType"]) {
                5125 => u32_at(from + 4 * i) as usize,
                _ => {
                    usize::from(self.glb[from + 2 * i])
                        | usize::from(self.glb[from + 2 * i + 1]) << 8
                }
            };
            let count = num(&index["count"]) / 3;
            all.extend((0..count).map(|t| [0, 1, 2].map(|k| point(corner(3 * t + k)))));
        }
        all
    }
    /// All parts of a building in full detail, each on its own.
    fn building(&self, i: usize) -> Vec<Vec<Face>> {
        let line =
            (self.scene.lines()).find_map(|l| l.strip_prefix("placements = PackedFloat32Array("));
        let places: Vec<f64> = (line.unwrap().trim_end_matches(')').split(','))
            .map(|v| v.trim().parse().unwrap())
            .collect();
        let home = &self.row("homes = ")[i];
        let home: Vec<f64> = home
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let mut all = vec![];
        for b in self.row("batches = ").as_array().unwrap() {
            // Walls with pictures belong to no simple model.
            let away = (0..3).map(|k| (b[3 + k].as_f64().unwrap() - home[1 + k]).powi(2));
            let near = b[7].is_null() && away.sum::<f64>().sqrt() < home[4] + 2.;
            if b[7] != i && !near {
                continue;
            }
            let num = |k: usize| b[k].as_u64().unwrap() as usize;
            let mesh = self.mesh(&format!("P{:03}L0", num(0)));
            for p in places[5 * num(1)..].chunks_exact(5).take(num(2)) {
                let part = mesh.iter().map(|f| {
                    f.map(|v| {
                        let v = turned(v, p[3]).map(|v| v * p[4]);
                        turned([0, 1, 2].map(|k| v[k] + p[k] - home[5 + k]), -home[8])
                    })
                });
                all.push(part.collect());
            }
        }
        all
    }
}
type Face = [[f64; 3]; 3];
fn turned([x, y, z]: [f64; 3], turn: f64) -> [f64; 3] {
    let (s, c) = turn.to_radians().sin_cos();
    [c * x + s * z, y, c * z - s * x]
}

/// Square metres of walls that the sides of a pretended room would cover:
/// nothing of the building hides them from outside, but a face that looks out
/// lies behind them.
fn covered(room: &[f64], parts: &[Vec<Face>]) -> f64 {
    const GRAIN: f64 = 0.2;
    let [wide, high, deep] = [room[5], room[6], room[7]];
    let sides = room.get(26).map_or(4, |n| *n as usize);
    // Directions of the sides, metres to them and half their widths.
    let walls: Vec<_> = (0..sides)
        .map(|k| {
            let (s, c) = (std::f64::consts::TAU * k as f64 / sides as f64).sin_cos();
            let half = 0.5 * wide * (std::f64::consts::PI / sides as f64).tan();
            match (sides, k % 2) {
                (4, 0) => (s, c, 0.5 * wide, 0.5 * deep),
                (4, _) => (s, c, 0.5 * deep, 0.5 * wide),
                _ => (s, c, 0.5 * wide, half),
            }
        })
        .collect();
    let count = |v: f64| (v / GRAIN).round().max(1.) as usize;
    let rows = count(high);
    let mut points: Vec<_> = (walls.iter())
        .map(|w| vec![[false; 2]; count(2. * w.3) * rows])
        .collect();
    for part in parts {
        let part: Vec<Face> = (part.iter())
            .map(|f| f.map(|p| turned([p[0] - room[1], p[1] - room[2], p[2] - room[3]], -room[4])))
            .collect();
        // A chimney or a cupboard in the room is no wall of it.
        let wall = (part.iter().flatten()).any(|p| {
            walls
                .iter()
                .any(|(s, c, far, _)| c * p[0] + s * p[2] > far + 0.03)
        });
        for ((s, c, far, half), points) in walls.iter().zip(&mut points) {
            for f in &part {
                // Along the side, up and out.
                let f = f.map(|p| [c * p[2] - s * p[0] + half, p[1], c * p[0] + s * p[2] - far]);
                let ends = |k: usize| {
                    let v = f.map(|p| p[k]);
                    (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]))
                };
                let span = |k: usize, n: usize| {
                    let (low, high) = ends(k);
                    (0..n)
                        .skip((low / GRAIN - 0.5).max(0.) as usize)
                        .take_while(move |i| (*i as f64 + 0.5) * GRAIN <= high)
                };
                if ends(2).0 > 1.5 || ends(2).1 < -1.5 {
                    continue;
                }
                for (i, j) in
                    span(0, points.len() / rows).flat_map(|i| span(1, rows).map(move |j| (i, j)))
                {
                    let at = [i, j].map(|v| (v as f64 + 0.5) * GRAIN);
                    let side = |a: [f64; 3], b: [f64; 3]| {
                        (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])
                    };
                    let n = [side(f[1], f[2]), side(f[2], f[0]), side(f[0], f[1])];
                    let sum: f64 = n.iter().sum();
                    if sum.abs() < 1e-9 || n.iter().any(|v| v * sum < 0.) {
                        continue;
                    }
                    let out = (0..3).map(|k| n[k] * f[k][2]).sum::<f64>() / sum;
                    let point = &mut points[i * rows + j];
                    point[0] |= (-0.05..1.5).contains(&out);
                    // Seen from outside its corners run the other way round.
                    point[1] |= wall && (-1.5..-0.05).contains(&out) && sum < 0.;
                }
            }
        }
    }
    let covered = points.iter().flatten().filter(|p| p[1] && !p[0]);
    covered.count() as f64 * GRAIN * GRAIN
}

const STYLES: [&str; 11] = [
    "stone",
    "castle",
    "temple",
    "industrial",
    "timber",
    "elven",
    "dwarven",
    "desert",
    "station",
    "nordic",
    "underworld",
];

fn all_fit(text: &str) -> usize {
    let (dir, scene) = export(text, &["--no-lights"]);
    let shown = Shown::new(dir.path(), scene);
    let rows = rooms(&shown.scene);
    let mut last = (usize::MAX, vec![]);
    for r in &rows {
        let home = r[0] as usize;
        if last.0 != home {
            last = (home, shown.building(home));
        }
        let area = covered(r, &last.1);
        assert!(area < 0.3, "{area:.2} square metres behind {r:?}\n{text}");
    }
    rows.len()
}

#[test]
fn pretended_rooms_cover_no_wall() {
    for styles in STYLES.chunks(3) {
        let mut text = GROUND.replace("seed=1\n", "seed=1\nquality blockout\n");
        for (i, style) in styles.iter().enumerate() {
            let y = 80 * i as i32 - 80;
            text += &format!(
                "tower T{i} 7,4 floors=2 sides=8 style={style} at=-120,{y}\n\
                 tower U{i} 9,4 style={style} at=-80,{y}\n\
                 building H{i} style={style} at=-20,{y}\n  room A 10,8,3.4\n  room B 7,7,4 sides=8 right=A\n  room C 8,7,3 above=A\nend\n\
                 building R{i} style={style} ruin=.25 at=60,{y}\n  room A 10,8,3.4\nend\n\
                 tower V{i} 7,4 ruin=.25 sides=8 style={style} at=120,{y}\n"
            );
        }
        assert!(all_fit(&text) >= 5 * styles.len(), "{text}");
    }
}

#[test]
fn a_church_has_a_round_steeple_and_choir_behind_its_windows() {
    let text = format!("{GROUND}village V houses=12 church=stone at=0,0\n");
    assert!(all_fit(&text) > 10);
}

/// The shader draws a room this far behind its walls.
#[test]
fn a_closed_door_hangs_before_the_pretended_room() {
    let shader = include_str!("../src/world/godot/room.gdshader");
    let leaf = shader.split("float LEAF = ").nth(1).unwrap();
    let leaf: f64 = leaf.split(';').next().unwrap().parse().unwrap();
    for styles in STYLES.chunks(4) {
        let mut text = GROUND.replace("seed=1\n", "seed=1\nquality blockout\n");
        for (i, style) in styles.iter().enumerate() {
            let y = 40 * i as i32 - 60;
            text += &format!(
                "building H{i} at=0,{y} style={style} doors=true\n  room A 7,6,3.4\nend\n"
            );
        }
        let (_dir, scene) = export(&text, &["--no-lights"]);
        let rows = rooms(&scene);
        assert_eq!(rows.len(), styles.len());
        let doors: Vec<f64> = (scene.split("[node name=\"Door").skip(1))
            .map(|d| {
                let at = d.split("position = Vector3(").nth(1).unwrap();
                let at = at.split(')').next().unwrap();
                at.split(", ").nth(2).unwrap().parse().unwrap()
            })
            .collect();
        assert_eq!(doors.len(), styles.len());
        for (i, z) in doors.iter().enumerate() {
            // The door is in the wall towards the viewer.
            let middle = 60. - 40. * i as f64;
            let behind = middle + 3. - z;
            assert!(behind + 0.05 < leaf, "{} {behind}", styles[i]);
        }
    }
}

#[test]
fn a_house_far_away_has_its_closed_door() {
    let house = "building H at=0,0 style=timber doors=true\n  room A 7,6,3\nend\n";
    let (dir, scene) = export(&format!("{GROUND}{house}"), &[]);
    let doc = Shown::new(dir.path(), scene).doc;
    let boards = |form: &str| {
        let mesh = doc["meshes"].as_array().unwrap().iter();
        let mesh = mesh.clone().find(|m| m["name"] == form).unwrap();
        mesh["primitives"].as_array().unwrap().iter().any(|p| {
            let material = &doc["materials"][p["material"].as_u64().unwrap() as usize];
            material["name"].as_str().unwrap().contains("DoorAged")
        })
    };
    // Close by, the door is a thing to use.
    assert!(boards("F000") && !boards("N000"));
}
