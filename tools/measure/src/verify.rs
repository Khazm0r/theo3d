//! Compare actual surfaces, not identical tessellations. Blender can use
//! n-gons for a cap that Theo splits around a central vertex.
use crate::{Case, Result};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use theo_geom::{Mesh, Solid, Vec3};

#[derive(Deserialize)]
struct Data {
    version: String,
    scenes: BTreeMap<String, Vec<Raw>>,
}

#[derive(Deserialize)]
struct Raw {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

impl From<Raw> for Mesh {
    fn from(m: Raw) -> Mesh {
        Mesh {
            vertices: m.vertices.into_iter().map(Vec3::from_array).collect(),
            triangles: m.triangles,
        }
    }
}

fn blender_data(dir: &Path, cases: &str) -> Result<Data> {
    let source = dir.join("cases.json");
    let adapter = dir.join("probe.py");
    let output = dir.join("geometry.json");
    fs::write(&source, cases)?;
    fs::write(&adapter, include_str!("../blender_probe.py"))?;
    let result = Command::new("blender")
        .env("BLENDER_USER_CONFIG", dir.join("config"))
        .env("BLENDER_USER_EXTENSIONS", dir.join("extensions"))
        .args([
            "-b",
            "--factory-startup",
            "--threads",
            "1",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(adapter)
        .arg("--")
        .arg(source)
        .arg(&output)
        .output()?;
    if !result.status.success() {
        return Err(format!("Blender probe failed: {result:?}").into());
    }
    Ok(serde_json::from_slice(&fs::read(output)?)?)
}

/// Read only the documented Theo OBJ subset, independently of its writer.
fn parse_obj(data: &str) -> Result<Vec<Solid>> {
    let mut parts = Vec::new();
    let mut mesh = Mesh::default();
    let mut offset = 1;
    for line in data.lines() {
        let w: Vec<_> = line.split_whitespace().collect();
        match w.as_slice() {
            ["o", _] => {
                if !mesh.vertices.is_empty() {
                    offset += mesh.vertices.len() as u32;
                    parts.push(mesh.validate()?);
                    mesh = Mesh::default();
                }
            }
            ["v", x, y, z] => mesh
                .vertices
                .push(Vec3::new(x.parse()?, y.parse()?, z.parse()?)),
            ["f", i, j, k] => {
                let idx = |s: &str| -> Result<u32> {
                    s.parse::<u32>()?
                        .checked_sub(offset)
                        .ok_or("bad OBJ base".into())
                };
                mesh.triangles.push([idx(i)?, idx(j)?, idx(k)?]);
            }
            ["#", ..] | ["s", "off"] => (),
            _ => return Err(format!("unexpected record {line}").into()),
        }
    }
    parts.push(mesh.validate()?);
    Ok(parts)
}

fn edge_d2(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let edge = b - a;
    let u = ((p - a).dot(edge) / edge.length_squared()).clamp(0., 1.);
    p.distance_squared(a + u * edge)
}

fn triangle_d2(p: Vec3, [a, b, c]: [Vec3; 3]) -> f64 {
    let n = (b - a).cross(c - a);
    let inside = |x: Vec3, y: Vec3| (y - x).cross(p - x).dot(n) >= 0.;
    if inside(a, b) && inside(b, c) && inside(c, a) {
        (p - a).dot(n).powi(2) / n.length_squared()
    } else {
        edge_d2(p, a, b).min(edge_d2(p, b, c)).min(edge_d2(p, c, a))
    }
}

/// Maximum distance on a finite sample. This is not a continuous Hausdorff bound.
fn directed(a: &Mesh, b: &Mesh) -> f64 {
    let centroids = a.triangles.iter().map(|t| {
        let [x, y, z] = t.map(|i| a.vertices[i as usize]);
        (x + y + z) / 3.
    });
    let target: Vec<_> = b
        .triangles
        .iter()
        .map(|t| t.map(|i| b.vertices[i as usize]))
        .collect();
    a.vertices
        .iter()
        .copied()
        .chain(centroids)
        .map(|p| {
            target
                .iter()
                .map(|t| triangle_d2(p, *t))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0., f64::max)
        .sqrt()
}

fn compare(a: &[Solid], mut remaining: Vec<Solid>) -> Result<Value> {
    if a.len() != remaining.len() {
        return Err("part count mismatch".into());
    }
    let mut distance = 0.0_f64;
    let mut area = 0.0_f64;
    let mut volume = 0.0_f64;
    let mut bbox = 0.0_f64;
    let mut ka = 0;
    let mut bl = 0;
    for solid in a {
        let ma = solid.metrics();
        let delta = |other: &Solid| {
            let b = other.metrics().bounds;
            b.min
                .distance(ma.bounds.min)
                .max(b.max.distance(ma.bounds.max))
        };
        // These fixtures have distinct boxes within each scene.
        let i = remaining
            .iter()
            .enumerate()
            .min_by(|(_, x), (_, y)| delta(x).total_cmp(&delta(y)))
            .unwrap()
            .0;
        let other = remaining.swap_remove(i);
        let mb = other.metrics();
        if ma.genus != mb.genus {
            return Err("different surface genus".into());
        }
        bbox = bbox.max(delta(&other));
        area = area.max((mb.area / ma.area - 1.0).abs());
        volume = volume.max((mb.volume / ma.volume - 1.0).abs());
        distance = distance
            .max(directed(solid.mesh(), other.mesh()))
            .max(directed(other.mesh(), solid.mesh()));
        ka += ma.size.triangles;
        bl += mb.size.triangles;
    }
    let passed = distance <= 1e-5 && bbox <= 1e-5 && area <= 1e-5 && volume <= 1e-5;
    Ok(
        json!({"ok":passed,"parts":a.len(),"theo_triangles":ka,"blender_triangles":bl,
        "max_area_relative":area,"max_volume_relative":volume,"max_box_corner_m":bbox,"max_sample_m":distance}),
    )
}

fn solids(data: &mut Data, id: &str) -> Result<Vec<Solid>> {
    let parts = data.scenes.remove(id).ok_or("missing scene")?;
    if parts.is_empty() {
        return Err(format!("empty scene: {id}").into());
    }
    parts
        .into_iter()
        .map(|part| Mesh::from(part).validate())
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| format!("{id}: {e}").into())
}

pub fn compare_exports(dir: &Path, ids: &[String]) -> Result<Value> {
    let mut files = vec![];
    for id in ids {
        for engine in ["theo", "blender"] {
            let key = format!("{id}-{engine}");
            files.push(json!({"id":key,"glb":dir.join(format!("{key}.glb"))}));
        }
    }
    let mut data = blender_data(dir, &serde_json::to_string(&files)?)?;
    let mut checks = json!({});
    for id in ids {
        let a = solids(&mut data, &format!("{id}-theo"))?;
        let b = solids(&mut data, &format!("{id}-blender"))?;
        let check = compare(&a, b)?;
        if check["ok"] != true {
            return Err(format!("{id} GLB mismatch: {check}").into());
        }
        checks[id] = check;
    }
    Ok(json!({"blender":data.version,"checks":checks}))
}

pub fn verify(cases: &[Case], theo: &Path) -> Result<Value> {
    let dir = tempfile::tempdir()?;
    let mut data = blender_data(dir.path(), &serde_json::to_string(cases)?)?;
    let mut rows = vec![];
    for c in cases {
        let path = dir.path().join(format!("{}.obj", c.id));
        let out = Command::new(theo)
            .arg(&c.theo)
            .arg("-o")
            .arg(&path)
            .output()?;
        if !out.status.success() {
            return Err(format!("{} Theo: {out:?}", c.id).into());
        }
        let failed = Command::new(theo).arg(format!("{}?", c.theo)).output()?;
        if failed.status.code() != Some(2) {
            return Err(format!("{} negative probe passed", c.id).into());
        }
        let a = parse_obj(&fs::read_to_string(&path)?)?;
        let b = solids(&mut data, &c.id)?;
        let mut row = compare(&a, b)?;
        let wagon = (c.id == "wagon").then_some(include_str!("../../../examples/handwagen.theo"));
        for full in c.expanded.as_deref().into_iter().chain(wagon) {
            let out = Command::new(theo).arg(full).arg("-o").arg(&path).output()?;
            if !out.status.success() {
                return Err(format!("{} expanded: {out:?}", c.id).into());
            }
            let baseline = parse_obj(&fs::read_to_string(&path)?)?;
            let equiv = compare(&a, baseline)?;
            if equiv["ok"] != true
                || equiv["max_sample_m"].as_f64().unwrap() > 1e-12
                || equiv["theo_triangles"] != equiv["blender_triangles"]
            {
                return Err(format!("{} generator changed the surface: {equiv}", c.id).into());
            }
            let key = if Some(full) == wagon {
                "max_example_sample_m"
            } else {
                "max_expanded_sample_m"
            };
            row[key] = equiv["max_sample_m"].clone();
        }
        row["id"] = json!(c.id);
        rows.push(row);
    }
    let passed = rows.iter().filter(|r| r["ok"] == true).count();
    Ok(json!({"blender":data.version,"passed":passed,"total":rows.len(),"cases":rows}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_both_face_and_edge_distance() {
        let t = [Vec3::ZERO, Vec3::X, Vec3::Y];
        assert_eq!(triangle_d2(Vec3::new(0.2, 0.2, 2.), t), 4.);
        assert_eq!(triangle_d2(Vec3::new(1., 1., 0.), t), 0.5);
        assert_eq!(triangle_d2(-Vec3::X, t), 1.);
    }
}
