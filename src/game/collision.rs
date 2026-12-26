//! Deterministic greedy grouping of part bounds. Boxes are a conservative
//! collision approximation. They may close holes or overlap each other.
use crate::generate::net::Patches;
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use theo_geom::{Bounds, Primitive, Transform, Vec3};
use theo_io::{Format, Part, Scene};

#[derive(Clone, Debug)]
pub(crate) struct BoxGroup {
    pub bounds: Bounds,
    members: Vec<usize>,
    /// Rise along X around the middle.
    pub slope: f64,
}
fn volume(b: Bounds) -> f64 {
    let s = b.max - b.min;
    s.x * s.y * s.z
}
impl BoxGroup {
    /// A box whose upper and lower side rise along X from height 0 at X = 0.
    pub fn slanted(lo: Vec3, hi: Vec3, slope: f64) -> Self {
        let up = Vec3::Z * (slope * 0.5 * (lo.x + hi.x));
        Self {
            bounds: Bounds {
                min: lo + up,
                max: hi + up,
            },
            members: vec![],
            slope,
        }
    }
    /// The eight corners of a slanted box around the centre of `shape`.
    pub fn sheared(&self, id: &str) -> String {
        let h = self.shape().1 * 0.5;
        let list: Vec<_> = [-1., 1.]
            .into_iter()
            .flat_map(|x| [[x, -1., -1.], [x, 1., -1.], [x, 1., 1.], [x, -1., 1.]])
            .flat_map(|[x, y, z]| [x * h.x, z * h.z + self.slope * x * h.x, -y * h.y])
            .map(|v| v.to_string())
            .collect();
        format!(
            "[sub_resource type=\"ConvexPolygonShape3D\" id=\"{id}\"]\npoints = PackedVector3Array({})",
            list.join(", ")
        )
    }
    pub fn shape(&self) -> (Vec3, Vec3) {
        let b = self.bounds;
        let c = ((b.min + b.max) * 0.5).as_vec3().as_dvec3();
        let half = (b.max - c).max(c - b.min);
        let size = (half * (2. + 4. * f32::EPSILON as f64))
            .as_vec3()
            .as_dvec3();
        (c, size)
    }
    /// The slope that rises along +Y through the same bounds, around the
    /// centre of `shape`.
    pub fn ramp(&self, id: &str) -> String {
        let h = self.shape().1 * 0.5;
        let list: Vec<_> = [-1., 1.]
            .into_iter()
            .flat_map(|x| [[x, -1., -1.], [x, 1., -1.], [x, 1., 1.]])
            .flat_map(|[x, y, z]| [x * h.x, z * h.z, -y * h.y])
            .map(|v| v.to_string())
            .collect();
        format!(
            "[sub_resource type=\"ConvexPolygonShape3D\" id=\"{id}\"]\npoints = PackedVector3Array({})",
            list.join(", ")
        )
    }
    /// The convex hull of its parts, around the centre of `shape`.
    pub fn hull(&self, id: &str, scene: &Scene) -> String {
        let c = self.shape().0;
        let parts = self.members.iter().map(|i| &scene.parts()[*i].solid);
        let list: Vec<_> = parts
            .flat_map(|s| s.mesh().vertices.iter())
            .flat_map(|p| [p.x - c.x, p.z - c.z, c.y - p.y])
            .map(|v| (v as f32).to_string())
            .collect();
        format!(
            "[sub_resource type=\"ConvexPolygonShape3D\" id=\"{id}\"]\npoints = PackedVector3Array({})",
            list.join(", ")
        )
    }
    /// The same as a step of winding stairs. Both ends point at the origin of
    /// the model, so that the next one goes on without an edge. Such a slope
    /// is twisted, narrow strips follow it where one hull would be too steep.
    pub fn wind(&self, id: &str) -> String {
        let (c, size) = self.shape();
        let b = self.bounds;
        let (side, near, far) = if c.x < 0. {
            (-1., -b.max.x, -b.min.x)
        } else {
            (1., b.min.x, b.max.x)
        };
        let near = near.max(0.05 * far);
        let n = (libm::log(far / near) / 0.08).ceil().clamp(1., 40.) as usize;
        let slope = b.max.y / far;
        let z = 0.5 * size.z;
        // Low and high end of the slope and what lies below, across strips.
        let line = |i: usize| {
            let r = near + (far - near) * i as f64 / n as f64;
            let r = if i == n { far } else { r };
            let x = side * r - c.x;
            let [lo, hi] = [-1., 1.].map(|k| k * r * slope - c.y);
            [[x, lo, -z], [x, hi, z], [x, hi, -z]]
        };
        let mut list = vec![];
        for i in 0..n {
            let ([a, b, c], [d, e, f]) = (line(i), line(i + 1));
            for quad in [[a, d, e, b], [b, e, f, c], [c, f, d, a]] {
                let [p, q, r, s] = quad;
                list.extend([p, q, r, p, r, s]);
            }
        }
        let ends = [line(0), line(n)];
        list.extend(ends.into_iter().flatten());
        let list: Vec<_> = list
            .into_iter()
            .flat_map(|[x, y, z]| [x, z, -y])
            .map(|v| v.to_string())
            .collect();
        format!(
            "[sub_resource type=\"ConcavePolygonShape3D\" id=\"{id}\"]\ndata = PackedVector3Array({})\nbackface_collision = true",
            list.join(", ")
        )
    }
}
/// The trunk of a plant. Nothing stops at its leaves.
pub(crate) fn trunk([radius, height]: [f64; 2]) -> Vec<BoxGroup> {
    let r = 0.9 * radius;
    vec![BoxGroup {
        bounds: Bounds {
            min: Vec3::new(-r, -r, 0.),
            max: Vec3::new(r, r, height),
        },
        members: vec![0],
        slope: 0.,
    }]
}
pub(crate) fn groups(
    scene: &Scene,
    count: usize,
    opening: Option<[f64; 2]>,
) -> Result<Vec<BoxGroup>> {
    if count == 0 {
        return Ok(vec![]);
    }
    let mut groups = scene
        .parts()
        .iter()
        .enumerate()
        .map(|(i, p)| BoxGroup {
            bounds: p.solid.metrics().bounds,
            members: vec![i],
            slope: 0.,
        })
        .collect::<Vec<_>>();
    while groups.len() > count {
        let mut pick = (f64::INFINITY, 0, 1);
        for (i, p) in groups.iter().enumerate() {
            for (j, q) in groups.iter().enumerate().skip(i + 1) {
                let joined = p.bounds.union(q.bounds);
                if let Some([width, height]) = opening {
                    let margin = width * 1e-10;
                    if joined.max.x > -width * 0.5 + margin
                        && joined.min.x < width * 0.5 - margin
                        && joined.min.z < height - margin
                    {
                        continue;
                    }
                }
                let added = volume(joined) - volume(p.bounds) - volume(q.bounds);
                if added < pick.0 {
                    pick = (added, i, j);
                }
            }
        }
        if !pick.0.is_finite() {
            return Err(Diagnostic::new(
                "collision",
                json!({"field":"colliders","need":groups.len()}),
                "more boxes are needed to keep the opening clear",
            ));
        }
        let (_, i, j) = pick;
        let second = groups.remove(j);
        groups[i].bounds = groups[i].bounds.union(second.bounds);
        groups[i].members.extend(second.members);
    }
    Ok(groups)
}

pub(super) fn write(
    scene: &Scene,
    groups: &[BoxGroup],
    dir: &Path,
    meshopt: bool,
) -> Result<Value> {
    let mut boxes = vec![];
    let mut parts = vec![];
    for (i, g) in groups.iter().enumerate() {
        let (center, size) = g.shape();
        let names = g
            .members
            .iter()
            .map(|&i| scene.parts()[i].id.as_str())
            .collect::<Vec<_>>();
        let solid = Primitive::Cuboid { size }
            .mesh()
            .and_then(|m| m.transformed(&[Transform::Translate(center)]))
            .and_then(|m| m.validate())
            .map_err(|e| Diagnostic::geometry(i, e))?;
        parts.push(Part {
            id: format!("Box{i}"),
            solid,
        });
        boxes.push(json!({"center":center.to_array(),"size":size.to_array(),"parts":names}));
    }
    if parts.is_empty() {
        return Ok(Value::Null);
    }
    let file = "collision.glb";
    let mesh = Scene::new(parts)?;
    let mut bytes = Vec::new();
    mesh.write(Format::Glb, &mut bytes)?;
    let plain = bytes.len();
    if meshopt {
        bytes = theo_io::meshopt::pack(&bytes)?;
    }
    fs::write(dir.join(file), &bytes)?;
    let mut report = json!({"type":"boxes","file":file,"file_bytes":bytes.len(),"triangles":mesh.size().triangles,"boxes":boxes});
    if meshopt {
        report["meshopt"] = json!({"uncompressed_bytes":plain});
    }
    Ok(report)
}

pub(crate) fn godot_vec(v: Vec3) -> String {
    format!("Vector3({}, {}, {})", v.x, v.z, -v.y)
}
pub(crate) fn godot_size(v: Vec3) -> String {
    format!("Vector3({}, {}, {})", v.x, v.z, v.y)
}

/// Fixed-step collision grid, independent of which render level is active.
/// Rows increase along Godot Z, which is the reverse of Theo Y.
#[derive(Clone)]
pub(crate) struct HeightField {
    pub side: usize,
    pub step: f64,
    pub center: Vec3,
    pub heights: Vec<f64>,
    /// Used instead of the whole map where stairs lead below the ground.
    pub patches: Option<Patches>,
    /// Heights below grass on a ground with splits. Empty for others.
    pub turf: Vec<f64>,
}
impl HeightField {
    pub fn from_terrain(source: &Scene, cells: usize) -> Self {
        let side = cells + 1;
        let points = &source.parts()[0].solid.mesh().vertices;
        let a = points[0];
        let b = points[side * side - 1];
        let mut center = (a + b) * 0.5;
        center.z = 0.;
        let step = (b.x - a.x) / cells as f64;
        let heights = points[..side * side]
            .chunks_exact(side)
            .rev()
            .flatten()
            .map(|p| p.z)
            .collect();
        Self {
            side,
            step,
            center,
            heights,
            patches: None,
            turf: vec![],
        }
    }
    /// Stand on the bed of a lake, not on the terrain hidden below it.
    pub fn on(mut self, floor: Option<&Vec<f64>>) -> Self {
        if let Some(h) = floor {
            self.heights.clone_from(h);
        }
        self
    }
    pub fn save(&self, dir: &Path) -> Result<Value> {
        let file = "heightmap.json";
        let heights = json!({"v":1,"width":self.side,"step":self.step,"center":self.center.to_array(),
            "rows":"Godot +Z, columns +X, heights in metres","heights":self.heights});
        let bytes = serde_json::to_vec(&heights).unwrap();
        fs::write(dir.join(file), &bytes)?;
        Ok(
            json!({"type":"heightmap","file":file,"width":self.side,"step":self.step,
            "triangles":2*(self.side-1)*(self.side-1),"file_bytes":bytes.len()}),
        )
    }
    /// Shapes of an exported world: resources, then for each the name of its
    /// resource, its centre and its scale.
    pub(crate) fn shapes(&self, s: &mut String, id: &str, grass: bool) -> Vec<(String, Vec3, f64)> {
        if grass && !self.turf.is_empty() {
            let side = self.turf.len().isqrt();
            let step = self.step * (self.side - 1) as f64 / (side - 1) as f64;
            let data: Vec<_> = self.turf.iter().map(|h| short(h / step)).collect();
            writeln!(s,"\n[sub_resource type=\"HeightMapShape3D\" id=\"T{id}\"]\nmap_width = {side}\nmap_depth = {side}\nmap_data = PackedFloat32Array({})",data.join(", ")).unwrap();
        }
        let Some(p) = &self.patches else {
            self.resource(s, id);
            return vec![(id.to_owned(), self.center, self.step)];
        };
        let mut list = vec![];
        let n = self.side - 1;
        for (k, map) in p.solid.maps.iter().enumerate() {
            let name = format!("{id}_{k}");
            let step = map.step(self.step);
            let [wide, deep] = map.size();
            let data: Vec<_> = map.heights.iter().map(|h| short(h / step)).collect();
            writeln!(s,"\n[sub_resource type=\"HeightMapShape3D\" id=\"{name}\"]\nmap_width = {wide}\nmap_depth = {deep}\nmap_data = PackedFloat32Array({})",data.join(", ")).unwrap();
            let [x, y] = map.middle().map(|v| (v - 0.5 * n as f64) * self.step);
            list.push((name, self.center + Vec3::new(x, y, 0.), step));
        }
        if p.solid.faces.is_empty() {
            return list;
        }
        let name = format!("{id}_open");
        let data: Vec<_> = p
            .solid
            .faces
            .chunks(3)
            // Fronts are clockwise in Godot.
            .flat_map(|f| [f[0], f[2], f[1]])
            .map(|v| {
                let v = v - self.center;
                [v.x, v.z, -v.y].map(short).join(", ")
            })
            .collect();
        writeln!(s,"\n[sub_resource type=\"ConcavePolygonShape3D\" id=\"{name}\"]\ndata = PackedVector3Array({})",data.join(", ")).unwrap();
        list.push((name, self.center, 1.));
        list
    }
    /// Number of shapes in an exported world.
    pub fn count(&self) -> usize {
        self.patches.as_ref().map_or(1, |p| p.solid.count())
    }
    pub(crate) fn resource(&self, s: &mut String, id: &str) {
        let data = self
            .heights
            .iter()
            .map(|h| ((h / self.step) as f32).to_string())
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(s,"\n[sub_resource type=\"HeightMapShape3D\" id=\"{id}\"]\nmap_width = {}\nmap_depth = {}\nmap_data = PackedFloat32Array({data})",self.side,self.side).unwrap();
    }
    fn node(&self, s: &mut String) {
        let scale = self.step;
        writeln!(s,"\n[node name=\"Surface\" type=\"CollisionShape3D\" parent=\"Collision\"]\nposition = {}\nscale = Vector3({scale}, {scale}, {scale})\nshape = SubResource(\"Ground\")",godot_vec(self.center)).unwrap();
    }
}

/// A tenth of a millimetre is enough for feet and halves the text.
fn short(v: f64) -> String {
    ((v * 10_000.).round() / 10_000.).to_string()
}

pub(super) fn godot(
    dir: &Path,
    groups: &[BoxGroup],
    terrain: Option<&HeightField>,
    center: Vec3,
    distances: &[f64],
) -> Result<()> {
    let mut s = String::new();
    let n = distances.len() + 1;
    writeln!(
        s,
        "[gd_scene load_steps={} format=3]\n",
        n + groups.len() + 2 + usize::from(terrain.is_some())
    )
    .unwrap();
    writeln!(
        s,
        "[ext_resource type=\"Script\" path=\"lod.gd\" id=\"1_script\"]"
    )
    .unwrap();
    for i in 0..n {
        writeln!(
            s,
            "[ext_resource type=\"PackedScene\" path=\"lod{i}.glb\" id=\"{}_lod\"]",
            i + 2
        )
        .unwrap();
    }
    for (i, g) in groups.iter().enumerate() {
        let (_, size) = g.shape();
        writeln!(
            s,
            "\n[sub_resource type=\"BoxShape3D\" id=\"Box_{i}\"]\nsize = {}",
            godot_size(size)
        )
        .unwrap();
    }
    if let Some(h) = terrain {
        h.resource(&mut s, "Ground");
    }
    let thresholds = distances
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(s,"\n[node name=\"TheoAsset\" type=\"Node3D\"]\nscript = ExtResource(\"1_script\")\ncenter = {}\ndistances = PackedFloat64Array({thresholds})",godot_vec(center)).unwrap();
    for i in 0..n {
        writeln!(
            s,
            "\n[node name=\"LOD{i}\" parent=\".\" instance=ExtResource(\"{}_lod\")]",
            i + 2
        )
        .unwrap();
        if i > 0 {
            s.push_str("visible = false\n");
        }
    }
    if !groups.is_empty() || terrain.is_some() {
        writeln!(
            s,
            "\n[node name=\"Collision\" type=\"StaticBody3D\" parent=\".\"]"
        )
        .unwrap();
        if let Some(h) = terrain {
            h.node(&mut s);
        }
        for (i, g) in groups.iter().enumerate() {
            let (pos, _) = g.shape();
            writeln!(s,"\n[node name=\"Shape{i}\" type=\"CollisionShape3D\" parent=\"Collision\"]\nposition = {}\nshape = SubResource(\"Box_{i}\")",godot_vec(pos)).unwrap();
        }
    }
    fs::write(dir.join("lod.gd"), include_str!("lod.gd"))?;
    fs::write(dir.join("asset.tscn"), s)?;
    Ok(())
}
