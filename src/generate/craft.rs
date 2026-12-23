use serde_json::{Value, json};
use std::collections::BTreeMap;
use theo_geom::Vec3;
pub(super) const UP: Vec3 = Vec3::Z;
pub(super) const ZERO: Vec3 = Vec3::ZERO;
pub(super) type Face = [u32; 3];
pub(super) fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}
pub(super) fn radial(r: f64, a: f64, z: f64) -> Vec3 {
    let (s, c) = libm::sincos(a);
    v(r * c, r * s, z)
}
pub(super) fn quad(tris: &mut Vec<Face>, a: u32, b: u32, c: u32, d: u32) {
    tris.extend([[a, b, c], [a, c, d]]);
}

pub(crate) fn hash(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

pub(super) struct Craft {
    rng: u32,
    parts: Vec<Value>,
    materials: BTreeMap<&'static str, Value>,
}
impl Craft {
    pub fn new(seed: u32) -> Self {
        Self {
            rng: seed,
            parts: Vec::new(),
            materials: BTreeMap::new(),
        }
    }
    pub fn rand(&mut self, lo: f64, hi: f64) -> f64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9);
        lo + (hi - lo) * hash(self.rng) as f64 / 4_294_967_296.
    }
    /// The names of all parts so far.
    pub fn ids(&self) -> impl Iterator<Item = String> {
        let ids = self.parts.iter().filter_map(|p| p["id"].as_str());
        ids.map(str::to_owned)
    }
    pub fn paint(&mut self, name: &'static str, color: &str) {
        self.materials.insert(
            name,
            json!({"name":name,"color":color,"parts":[],"smooth":0.0,"roughness":0.78}),
        );
    }
    pub fn tile(&mut self, name: &'static str, color: &str, other: &str, pattern: &str) {
        self.paint(name, color);
        self.materials.get_mut(name).unwrap()["texture"] =
            json!({"pattern":pattern,"size":128,"other":other,"scale":[1,1],"vary":true});
    }
    pub fn metal(&mut self, name: &'static str, color: &str) {
        self.paint(name, color);
        let m = self.materials.get_mut(name).unwrap();
        m["metal"] = json!(0.72);
        m["roughness"] = json!(0.31);
    }
    fn add(&mut self, id: &str, mat: &str, shape: Value, rotation: Vec3, pos: Vec3) {
        let mut ops = vec![];
        if rotation != ZERO {
            ops.push(json!({"rotate":rotation.to_array()}));
        }
        if pos != ZERO {
            ops.push(json!({"move":pos.to_array()}));
        }
        self.parts.push(json!({"id":id,"shape":shape,"ops":ops}));
        self.materials.get_mut(mat).expect("generator palette")["parts"]
            .as_array_mut()
            .unwrap()
            .push(json!(id));
    }
    pub fn block(&mut self, id: &str, mat: &str, size: Vec3, pos: Vec3) {
        self.rotated(id, mat, size, ZERO, pos);
    }
    pub fn rotated(&mut self, id: &str, mat: &str, size: Vec3, angles: Vec3, pos: Vec3) {
        self.add(id, mat, json!({"box":size.to_array()}), angles, pos);
    }
    pub fn column(
        &mut self,
        id: &str,
        mat: &str,
        radii: [f64; 2],
        between: [Vec3; 2],
        segments: u32,
    ) {
        let [a, b] = between;
        let delta = b - a;
        let azimuth = libm::atan2(delta.y, delta.x).to_degrees();
        let tilt = libm::atan2(delta.truncate().length(), delta.z).to_degrees();
        let shape = json!({"cone":{"radius":radii[0],"top":radii[1],"height":delta.length(),"segments":segments}});
        self.add(id, mat, shape, v(0., tilt, azimuth), (a + b) * 0.5);
    }
    pub fn mesh(&mut self, id: &str, mat: &str, points: Vec<Vec3>, triangles: Vec<Face>) {
        let vertices = points.iter().map(|p| p.to_array()).collect::<Vec<_>>();
        self.add(
            id,
            mat,
            json!({"mesh":{"vertices":vertices,"triangles":triangles}}),
            ZERO,
            ZERO,
        );
    }
    /// Rings must be counterclockwise from above. Two poles close the ends.
    pub fn rings(
        &mut self,
        id: &str,
        mat: &str,
        n: usize,
        mut points: Vec<Vec3>,
        base: Vec3,
        tip: Vec3,
    ) {
        let bottom = points.len();
        let mut tris = Vec::with_capacity(points.len() * 2);
        points.extend([base, tip]);
        for i in 0..n {
            let j = (i + 1) % n;
            tris.push([bottom as u32, j as u32, i as u32]);
            for start in (0..bottom - n).step_by(n) {
                let a = (start + i) as u32;
                let b = (start + j) as u32;
                quad(&mut tris, a, b, b + n as u32, a + n as u32);
            }
            tris.push([
                (bottom - n + i) as u32,
                (bottom - n + j) as u32,
                (bottom + 1) as u32,
            ]);
        }
        self.mesh(id, mat, points, tris);
    }
    pub fn finish(self, seed: u32) -> (Value, Value) {
        let materials = self
            .materials
            .into_values()
            .filter(|m| !m["parts"].as_array().unwrap().is_empty())
            .collect::<Vec<_>>();
        let look = json!({"size":[800,800],"samples":16,"seed":seed,"denoise":true,"bounces":1,
            "camera":{"from":[0.92,-1.7,0.82],"margin":1.17},"ground":"687b80",
            "background":"b3d2db","environment":0.75,"occlusion":0.86,
            "lights":[{"from":[-0.7,-0.9,1.35],"power":3.35,"angle":12,"color":"ffe2b7"},
                      {"from":[1.25,-0.3,0.35],"power":0.96,"angle":26,"color":"c3ddff"},
                      {"from":[0.6,1.1,1.08],"power":2.55,"angle":16,"color":"fff1c8"}],
            "materials":materials});
        (json!({"v":1,"parts":self.parts}), look)
    }
}
