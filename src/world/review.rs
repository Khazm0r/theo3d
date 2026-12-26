//! Two quick views use the exact same high-detail instances. The mask keeps
//! an intentionally bright sky or dark background out of the exposure check.
//! A clear report is an invitation to inspect the images, not art approval.
use super::*;
use std::collections::HashMap;
use theo_render::{Look, Pass, Picture};

pub(super) struct Inspection<'a> {
    pub job: &'a Job,
    pub scene: &'a Built,
    pub batches: &'a [Batch],
    pub bounds: Bounds,
    pub look: &'a Look,
    pub studio_text: &'a str,
    pub script: &'a Prepared<'a>,
    pub hints: Option<&'a Value>,
    pub turf: Option<&'a ground::Turf>,
    pub survey: Option<&'a plan::Survey<'a>>,
    pub marks: Option<&'a marks::Marks>,
}

fn feed(start: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(start, |h, &v| {
        (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
    })
}
const START: u64 = 0xcbf29ce484222325;

fn bounded([w, h]: [u32; 2], limit: u32) -> [u32; 2] {
    let edge = w.max(h).max(limit);
    [w, h].map(|n| ((n * limit + edge / 2) / edge).max(1))
}

fn metrics(rgba: &[u8], mask: &[u8], size: [u32; 2], issues: &mut BTreeSet<&str>) -> Value {
    let mut hist = [0usize; 256];
    let mut count = 0usize;
    let mut edges = 0usize;
    let mut total = 0usize;
    let mut clipped = 0usize;
    let mut floor = 0usize;
    let [w, h] = size.map(|n| n as usize);
    // Mean colours of 8x6 cells help compare compositions across machines
    // without demanding byte-identical noise patterns from CPU and GPU.
    let mut cells = [[0usize; 4]; 48];
    let mut previous = 0;
    for (i, p) in rgba.chunks_exact(4).enumerate() {
        let x = i % w;
        let y = i / w;
        let c = &mut cells[(y * 6 / h) * 8 + x * 8 / w];
        c[3] += 1;
        for j in 0..3 {
            c[j] += p[j] as usize;
        }
        if mask[i] < 128 {
            continue;
        }
        let lum = (54 * p[0] as usize + 183 * p[1] as usize + 19 * p[2] as usize + 128) / 256;
        hist[lum] += 1;
        total += lum;
        count += 1;
        edges += usize::from(x > 0 && mask[i - 1] >= 128 && lum.abs_diff(previous) > 25);
        previous = lum;
        clipped += usize::from(lum >= 250);
        floor += usize::from(lum <= 8);
    }
    let coverage = count as f64 / (w * h) as f64;
    let ratio = |n: usize| n as f64 / count.max(1) as f64;
    let percentile = |p: usize| {
        let mut sum = 0;
        hist.iter()
            .position(|&n| {
                sum += n;
                sum * 100 >= p * count
            })
            .unwrap_or(0)
    };
    let (dark, bright) = (percentile(5), percentile(95));
    if coverage < 0.015 {
        issues.insert("little_or_no_subject");
    }
    if count > 0 {
        if ratio(clipped) > 0.045 {
            issues.insert("clipped_highlights");
        }
        if ratio(floor) > 0.55 || bright < 37 {
            issues.insert("crushed_shadows");
        }
        if bright - dark < 26 {
            issues.insert("low_contrast");
        }
        if ratio(edges) < 0.0015 && coverage > 0.15 {
            issues.insert("little_surface_detail");
        }
    }
    let grid = cells.map(|c| c[..3].iter().map(|&x| x / c[3].max(1)).collect::<Vec<_>>());
    json!({"coverage":coverage,"luma":ratio(total),"p05":dark,"p95":bright,"clipped":ratio(clipped),
        "near_black":ratio(floor),"edges":ratio(edges),"rgb_grid":grid.as_slice()})
}

impl Inspection<'_> {
    fn positions(&self) -> String {
        let mut id = START;
        for p in self.batches.iter().flat_map(|b| &b.items) {
            id = feed(id, &(p.model as u32).to_le_bytes());
            for n in p.at.into_iter().chain([p.yaw, p.scale]) {
                id = feed(id, &n.to_le_bytes());
            }
        }
        format!("{id:016x}")
    }

    fn selected(&self, model: usize) -> bool {
        let id = &self.job.prototypes[model].id;
        self.script.focus.is_some_and(|key| {
            id == key
                || id
                    .strip_prefix(key)
                    .is_some_and(|suffix| suffix.starts_with("__"))
        })
    }

    fn focus_bounds(&self) -> Result<Option<Bounds>> {
        let Some(id) = self.script.focus else {
            return Ok(None);
        };
        let bounds = self
            .batches
            .iter()
            .filter(|b| self.selected(b.model))
            .map(|b| b.bounds)
            .reduce(Bounds::union);
        bounds
            .map(Some)
            .ok_or_else(|| fail("focus", "expected a placed model name").detail("model", id))
    }

    fn visibility(&self, bytes: &[u8], flags: &mut BTreeSet<&str>) -> (Vec<u8>, Value) {
        // IDs are the very same one-based instance slots as Batch::layout.
        let mut pixels =
            vec![0usize; 1 + self.batches.iter().map(|b| b.items.len()).sum::<usize>()];
        let mask: Vec<_> = bytes
            .chunks_exact(2)
            .map(|p| {
                let id = u16::from_be_bytes([p[0], p[1]]) as usize;
                if id > 0 && id < pixels.len() {
                    pixels[id] += 1;
                    255
                } else {
                    0
                }
            })
            .collect();
        let mut per_model = vec![0usize; self.scene.models.len()];
        let mut focus = 0;
        let mut coarse = std::collections::BTreeMap::new();
        for batch in self.batches {
            let model = batch.model;
            let ids = &pixels[1 + batch.first..1 + batch.first + batch.items.len()];
            let count = ids.iter().sum::<usize>();
            per_model[model] += count;
            let selected = self.selected(model);
            if selected {
                focus += count;
            }
            let m = &self.scene.models[model];
            if (selected || ids.iter().any(|&n| n * 10 > mask.len()))
                && m.terrain.is_none()
                && (m.levels[0].triangles <= 96 || (m.parts == 1 && m.levels[0].triangles <= 384))
            {
                coarse.insert(&self.job.prototypes[model].id, m.levels[0].triangles);
                flags.insert(if selected {
                    "coarse_focus"
                } else {
                    "coarse_prominent_model"
                });
            }
        }
        let mut key: Vec<_> = per_model
            .iter()
            .enumerate()
            .filter(|(_, count)| **count > 0)
            .collect();
        key.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        let ratio = |n: usize| n as f64 / mask.len() as f64;
        let prominent: Vec<_> = key
            .iter()
            .take(6)
            .map(|(i, n)| {
                json!({
                    "model":self.job.prototypes[*i].id,"coverage":ratio(**n),
                    "triangles_per_copy":self.scene.models[*i].levels[0].triangles
                })
            })
            .collect();
        if self.script.focus.is_some() && ratio(focus) < 0.01 {
            flags.insert("focus_hidden_or_small");
        }
        let mut visible = json!({"models":key.len(),"prominent":prominent,
            "focus_coverage":self.script.focus.map(|_|ratio(focus))});
        if !coarse.is_empty() {
            visible["coarse"] = json!(coarse)
        }
        (mask, visible)
    }

    fn views(&self, groups: &[LayoutGroup], focus: Option<Bounds>) -> Result<[Look; 2]> {
        let mut a = self.look.clone();
        a.size = bounded(a.size, 768);
        a.samples = a.samples.min(8);
        let mut b = a.clone();
        let target = a
            .camera
            .target
            .map(Vec3::from_array)
            .unwrap_or((self.bounds.min + self.bounds.max) * 0.5);
        let v = point(self.job.view) - target;
        let up = a
            .camera
            .up
            .map(Vec3::from_array)
            .unwrap_or(Vec3::Z)
            .normalize_or_zero();
        let axis = if up.cross(v).length() < 0.001 * v.length() {
            v.normalize().any_orthonormal_vector()
        } else {
            up
        };
        let orbit = |angle: f64| {
            let (s, c) = libm::sincos(angle.to_radians());
            v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1. - c))
        };
        b.camera.eye = Some((target + orbit(24.) * 0.91).to_array());
        if let Some(bounds) = focus {
            let center = (bounds.min + bounds.max) * 0.5;
            let radius = bounds.min.distance(center);
            let aspect = (a.size[0] as f64 / a.size[1] as f64).min(1.);
            let mut candidates = vec![];
            for angle in [24., -24., 42., -42., 14., -14.] {
                for step in [1., 0.74, 0.56] {
                    let mut view = a.clone();
                    view.size = bounded(a.size, 112);
                    view.camera.target = Some(center.to_array());
                    let distance = if let Some(fov) = a.camera.fov {
                        let aperture = (0.5 * fov.to_radians()).tan() * aspect;
                        radius * (1. + 0.94 / aperture) * step
                    } else {
                        view.camera.height = Some(radius * 2.35 * step / aspect);
                        v.length()
                    };
                    view.camera.eye =
                        Some((center + orbit(angle).normalize() * distance).to_array());
                    if theo_render::Library::check_studio(self.bounds, &view).is_ok() {
                        candidates.push(view);
                    }
                }
            }
            let mut selected = vec![false; 1 + groups.iter().map(|g| g.nodes.len()).sum::<usize>()];
            for batch in self.batches.iter().filter(|b| self.selected(b.model)) {
                selected[1 + batch.first..1 + batch.first + batch.items.len()].fill(true);
            }
            let probes =
                self.scene
                    .catalog
                    .library
                    .camera_probes(groups, self.bounds, &candidates)?;
            let mut best = i64::MIN;
            for (candidate, ids) in candidates.into_iter().zip(probes) {
                let [w, h] = candidate.size.map(|n| n as usize);
                // Reward visible area. Penalise cropping along the border,
                // even if an extremely close camera would fill the frame.
                let mut score = 0i64;
                for (i, id) in ids.into_iter().enumerate() {
                    if selected[id as usize] {
                        let (x, y) = (i % w, i / w);
                        let edge = x == 0 || x + 1 == w || y == 0 || y + 1 == h;
                        score += if edge { -24 } else { 1 };
                    }
                }
                if score > best {
                    b.camera = candidate.camera;
                    best = score;
                }
            }
        }
        Ok([a, b])
    }

    pub fn write(&self, dir: &Path) -> Result<Value> {
        if self.look.pass != Pass::Beauty {
            return Err(fail("look.pass", "--review needs a beauty studio"));
        }
        let mut issues = BTreeSet::new();
        if self.script.draft {
            issues.insert("draft_maps_skipped");
        }
        if self.script.quality == "blockout" {
            issues.insert("blockout");
        }
        if self.look.camera.target.is_none() {
            issues.insert("implicit_camera");
        }
        if self.hints.is_some() {
            issues.insert("model_hints");
        }
        if self.survey.is_some_and(plan::Survey::differs) {
            issues.insert("plan_mismatch");
        }
        let models = &self.scene.models;
        let mut parts = 0;
        let mut baked = 0;
        let mut textured = 0;
        let mut detail = 0;
        let mut normals = 0;
        for (m, p) in models.iter().zip(&self.job.prototypes) {
            let r = &m.levels[0].report;
            parts += m.parts;
            baked += usize::from(r.get("baked_surface").is_some());
            textured += usize::from(r["image_bytes"].as_u64().unwrap_or(0) > 0);
            normals += usize::from(r.get("normal_map").is_some());
            detail += usize::from(
                p.look
                    .as_ref()
                    .is_some_and(|l| l.materials.iter().any(|m| m.detail.is_some())),
            );
        }
        if models
            .iter()
            .all(|m| m.levels[0].triangles <= 96 || (m.parts == 1 && m.levels[0].triangles <= 384))
        {
            issues.insert("coarse_geometry");
        }
        if textured == 0 && detail == 0 {
            issues.insert("flat_materials");
        }
        if detail > 0 && baked == 0 {
            issues.insert("detail_without_surface_bake");
        }
        let mut groups = self
            .batches
            .iter()
            .enumerate()
            .map(|(i, b)| LayoutGroup {
                name: format!("Batch_{i}"),
                nodes: b.layout(models, self.job, 0),
            })
            .collect::<Vec<_>>();
        let mut views = vec![];
        let mut scaled = None;
        let mut sheets = vec![];
        let mut compared = None;
        let library = &self.scene.catalog.library;
        let looks = self.views(&groups, self.focus_bounds()?)?;
        groups.extend(
            self.turf
                .and_then(|t| t.group(turf_id(self.job, self.batches))),
        );
        for (look, name) in looks.into_iter().zip(["world.png", "angle.png"]) {
            let frame = library.render(&groups, self.bounds, &look)?;
            frame.write_png(File::create(dir.join(name))?)?;
            if let Some(survey) = self.survey.filter(|_| name == "world.png") {
                scaled = Some(survey.draw(dir, library, &groups, &look, &frame)?);
            }
            if let Some(concept) = self.script.concept.filter(|_| name == "world.png") {
                let picture = Picture::from_channels(frame.size(), frame.pixels(), 4)?;
                let (sheet, mut result) = crate::concept::compare(concept, &picture);
                sheet.write(dir, "concept.png")?;
                result["file"] = json!("concept.png");
                compared = Some(result);
            }
            let ids = library.render(
                &groups,
                self.bounds,
                &Look {
                    pass: Pass::Id,
                    samples: 1,
                    denoise: false,
                    caustics: None,
                    bloom: None,
                    ..look.clone()
                },
            )?;
            let mut flags = BTreeSet::new();
            let (mask, visible) = self.visibility(ids.pixels(), &mut flags);
            let stats = metrics(frame.pixels(), &mask, frame.size(), &mut flags);
            issues.extend(flags.iter().copied());
            views.push(
                json!({"file":name,"eye":look.camera.eye,"target":look.camera.target,
                "size":frame.size(),"samples":frame.samples(),"renderer":frame.renderer(),
                "metrics":stats,"visibility":visible,"issues":flags}),
            );
        }
        let marks = self
            .marks
            .filter(|m| !m.list.is_empty() || !m.routes.is_empty());
        if let Some(marks) = marks {
            let facts = self.script.facts;
            let rooms: Vec<_> = (self.script.zones.iter())
                .chain(&facts.spaces)
                .cloned()
                .collect();
            // Grass would only hide what lies on the ground.
            groups.truncate(self.batches.len());
            let prototypes = self.job.prototypes.iter();
            let kinds: Vec<_> = prototypes
                .map(|p| marks::Heat::of(&p.id, p.look.as_ref()?))
                .collect();
            let mut heat = HashMap::new();
            for (b, group) in self.batches.iter().zip(&groups) {
                if let Some(kind) = kinds[b.model] {
                    heat.extend(group.nodes.iter().map(|n| (n.object_id, kind)));
                }
            }
            // Smoke hides the summit that it comes from.
            for g in &mut groups {
                g.nodes
                    .retain(|n| heat.get(&n.object_id) != Some(&marks::Heat::Smoke));
            }
            groups.retain(|g| !g.nodes.is_empty());
            let sheet = marks::Sheet {
                marks,
                rooms: &rooms,
                library,
                groups: &groups,
                bounds: self.bounds,
                look: self.look,
                heat,
            };
            sheets = sheet.write(dir)?;
        }
        let [geometry, shading] = library.review_ids();
        let raw = self.script.source.replace("\r\n", "\n");
        let text = raw.trim_start_matches('\u{feff}').trim_end();
        let studio: Value = serde_json::from_str(self.studio_text).unwrap_or(Value::Null);
        let scene_id = feed(START, text.as_bytes());
        let look_id = feed(
            START,
            json!([self.job.view, studio, self.script.focus])
                .to_string()
                .as_bytes(),
        );
        let colliders = self
            .batches
            .iter()
            .map(|b| {
                let model = &models[b.model];
                (model.boxes.len() + usize::from(model.terrain.is_some())) * b.items.len()
            })
            .sum::<usize>();
        let mut report = json!({
            "v":1,"kind":"review","theo":env!("CARGO_PKG_VERSION"),"source_id":env!("THEO_SOURCE_ID"),
            "script_id":format!("{scene_id:016x}"),"geometry_id":geometry,"shading_id":shading,
            "placement_id":self.positions(),"studio_id":format!("{look_id:016x}"),
            "focus":self.script.focus,"draft":self.script.draft,"quality":self.script.quality,"seed":self.job.seed,
            "models":models.len(),"colliders":colliders,"parts":parts,"instances":self.batches.iter().map(|b|b.items.len()).sum::<usize>(),
            "triangles":self.scene.catalog.expanded,"stored_triangles":self.scene.catalog.triangles,
            "surfaces":{"textured_models":textured,"detail_models":detail,"baked_models":baked,"normal_models":normals},
            "studio":{"size":self.look.size,"samples":self.look.samples,"seed":self.look.seed,"bounces":self.look.bounces,
                "lights":self.look.lights.len(),"fov":self.look.camera.fov,"exposure":self.look.exposure},
            "views":views,"issues":issues,"status":if issues.is_empty(){"inspect"}else{"attention"},
            "next":"Inspect both images against the reference. Check silhouettes, joints, material scale, lighting and clear paths."
        });
        if let Some(hints) = self.hints {
            report["hints"] = hints.clone();
        }
        if let Some(marks) = marks {
            report["marks"] = marks.report(self.script.facts.unit);
            report["marks"]["files"] = json!(sheets);
        }
        if let Some(plan) = scaled {
            report["plan"] = plan;
        }
        if let Some(concept) = compared {
            report["concept"] = concept;
        }
        fs::write(
            dir.join("review.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        )?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_is_excluded_and_dark_or_empty_frames_are_flagged() {
        let mut flags = BTreeSet::new();
        let r = metrics(
            &[255, 255, 255, 255, 0, 0, 0, 255],
            &[0, 255],
            [2, 1],
            &mut flags,
        );
        assert!(flags.contains("crushed_shadows"));
        assert!(!flags.contains("clipped_highlights"));
        assert_eq!(r["coverage"], 0.5);
        let mut flags = BTreeSet::new();
        metrics(&[255; 4], &[0], [1, 1], &mut flags);
        assert_eq!(flags, BTreeSet::from(["little_or_no_subject"]));
        metrics(&[255; 4], &[255], [1, 1], &mut flags);
        assert!(flags.contains("clipped_highlights"));
    }
}
