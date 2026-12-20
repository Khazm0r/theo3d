//! Two-level acceleration: one BVH per distinct packed mesh, another over
//! placement bounds. A ray visits an instance in its own local frame.
//! The input is our in-memory encoder data, never an untrusted GLB.
use super::{Error, JoinedMesh, LayoutGroup, LayoutNode, Library, Result};
use crate::{
    Camera, Image, Look, Pass, Ray, Vec3,
    brdf::Brdf,
    bvh::Index,
    camera::Space,
    filter, image,
    lighting::{Lighting, Shading, ShadingPoint},
    mesh::{Face, Geometry, Hit},
    texture::Texture,
    world::World,
};
use std::io::Cursor;
#[cfg(feature = "gpu")]
mod pack;
#[cfg(test)]
mod tests;
use theo_geom::Bounds;

struct Vertex {
    normal: Vec3,
    uv: [f64; 2],
}
struct Finish {
    effects: crate::optics::Effects,
    base: Vec3,
    tile: Option<usize>,
    metal: f64,
    rough: f64,
}
struct Object {
    geom: Geometry,
    index: Index,
    attributes: Vec<Vertex>,
    materials: Vec<Finish>,
    textures: Vec<Texture>,
    space: Space,
    half: Vec3,
    clamp: bool,
}
fn vector(bytes: &[u8]) -> Vec3 {
    let [x, z, y] = std::array::from_fn(|i| scalar(&bytes[i * 4..]));
    Vec3::new(x, -y, z)
}
fn scalar(bytes: &[u8]) -> f64 {
    f32::from_le_bytes(bytes[..4].try_into().unwrap()) as f64
}

impl Object {
    fn color(&self, m: &Finish, h: Hit) -> Vec3 {
        let obj = self;
        let face = self.geom.faces[h.face as usize];
        let [a, b, c] = face.indices.map(|id| &self.attributes[id as usize]);
        let w = h.bary;
        if let Some(tile) = m.tile {
            let t = &obj.textures[tile];
            let uv = std::array::from_fn(|i| {
                let coord = a.uv[i] * w.x + b.uv[i] * w.y + c.uv[i] * w.z;
                let half = 0.5 / t.size as f64;
                if obj.clamp {
                    coord.clamp(half, 1. - half)
                } else {
                    coord
                }
            });
            t.at(uv)
        } else {
            m.base
        }
    }
    fn new(model: &JoinedMesh, texels: &mut usize) -> Result<Self> {
        let mut geom = Geometry {
            vertices: vec![],
            faces: vec![],
            normals: vec![],
        };
        let mut attributes = vec![];
        let mut textures = vec![];
        let mut materials = vec![];
        for (_, png) in &model.pngs {
            let fail = || Error::invalid("library.png", "invalid internal texture payload");
            let mut reader = png::Decoder::new(Cursor::new(png))
                .read_info()
                .map_err(|_| fail())?;
            let n = reader.info().width;
            if n > 2048 || n != reader.info().height || !n.is_power_of_two() {
                return Err(fail());
            }
            *texels += n as usize * n as usize;
            const MAX: usize = 32 * 1024 * 1024;
            if *texels > MAX {
                return Err(Error::Limit {
                    resource: "world_preview_texels",
                    max: MAX,
                });
            }
            let mut pixels = vec![0; 3 * (n as usize).pow(2)];
            reader.next_frame(&mut pixels).map_err(|_| fail())?;
            textures.push(Texture { size: n, pixels });
        }
        let mut bounds = Bounds {
            min: Vec3::splat(f64::INFINITY),
            max: Vec3::splat(f64::NEG_INFINITY),
        };
        for (mat, group) in &model.groups {
            let pbr = &model.materials[*mat]["pbrMetallicRoughness"];
            let tile = pbr["baseColorTexture"]["index"]
                .as_u64()
                .map(|n| n as usize);
            let base = Vec3::from_array(std::array::from_fn(|i| {
                pbr["baseColorFactor"][i].as_f64().unwrap_or(1.)
            }));
            let metal = pbr["metallicFactor"].as_f64().unwrap();
            let rough = pbr["roughnessFactor"].as_f64().unwrap();
            let part = materials.len() as u32;
            materials.push(Finish {
                effects: model.effects[*mat],
                base,
                tile,
                metal,
                rough,
            });
            let offset = geom.vertices.len() as u32;
            for v in group.data.chunks_exact(group.stride) {
                let p = vector(v);
                geom.vertices.push(p);
                bounds.min = bounds.min.min(p);
                bounds.max = bounds.max.max(p);
                let normal = vector(&v[12..]);
                let uv = if group.stride >= 32 {
                    [scalar(&v[24..]), scalar(&v[28..])]
                } else {
                    [0.; 2]
                };
                attributes.push(Vertex { normal, uv });
            }
            for f in group.indices.chunks_exact(3) {
                geom.faces.push(Face {
                    indices: [offset + f[0], offset + f[1], offset + f[2]],
                    part,
                });
            }
        }
        let space = Space::from_bounds(bounds);
        let half = (bounds.max - bounds.min) * (0.5 / space.unit);
        for p in &mut geom.vertices {
            *p = space.local(*p);
        }
        for i in 0..geom.faces.len() {
            let [a, b, c] = geom.triangle(i as u32);
            geom.normals.push((b - a).cross(c - a).normalize());
        }
        let index = Index::new(&geom);
        Ok(Self {
            geom,
            index,
            attributes,
            materials,
            textures,
            space,
            half,
            clamp: model.clamp,
        })
    }
}
struct Placement {
    mesh: usize,
    center: Vec3,
    zoom: f64,
    s: f64,
    c: f64,
    bounds: Bounds,
    object_id: u16,
}
impl Placement {
    fn new(node: &LayoutNode, mesh: usize, obj: &Object, space: Space) -> Result<Self> {
        let (s, c) = libm::sincos((node.degrees as f64).to_radians());
        let zoom = obj.space.unit * node.scale as f64 / space.unit;
        let v = obj.space.center;
        let shift = Vec3::from_array(node.position.map(f64::from));
        let center = space.local(
            shift + Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z) * node.scale as f64,
        );
        if !zoom.is_finite()
            || zoom <= 0.
            || !center.is_finite()
            || !node.degrees.is_finite()
            || node.object_id == 0
        {
            return Err(Error::invalid("layout", "invalid placement or object id"));
        }
        let h = obj.half * zoom;
        let delta = Vec3::new(
            c.abs() * h.x + s.abs() * h.y,
            c.abs() * h.y + s.abs() * h.x,
            h.z,
        );
        let bounds = Bounds {
            min: center - delta,
            max: center + delta,
        };
        Ok(Self {
            mesh,
            center,
            zoom,
            s,
            c,
            bounds,
            object_id: node.object_id,
        })
    }
    #[inline]
    fn inverse(&self, p: Vec3) -> Vec3 {
        Vec3::new(
            self.c * p.x + self.s * p.y,
            self.c * p.y - self.s * p.x,
            p.z,
        )
    }
    #[inline]
    fn rotate(&self, p: Vec3) -> Vec3 {
        Vec3::new(
            self.c * p.x - self.s * p.y,
            self.c * p.y + self.s * p.x,
            p.z,
        )
    }
}

struct Layout {
    space: Space,
    objects: Vec<Object>,
    placements: Vec<Placement>,
    index: Index,
}
impl Layout {
    fn build(lib: &Library, groups: &[LayoutGroup], space: Space) -> Result<Self> {
        let mut objects = vec![];
        let mut placements = vec![];
        let mut cache = vec![None; lib.meshes.len()];
        let mut texels = 0;
        for node in groups.iter().flat_map(|g| &g.nodes) {
            if node.mesh >= cache.len() {
                return Err(Error::invalid("layout", "invalid mesh index"));
            }
            let key = if let Some(key) = cache[node.mesh] {
                key
            } else {
                let key = objects.len();
                objects.push(Object::new(&lib.meshes[node.mesh].1, &mut texels)?);
                cache[node.mesh] = Some(key);
                key
            };
            placements.push(Placement::new(node, key, &objects[key], space)?);
        }
        if placements.is_empty() {
            return Err(Error::invalid("layout", "no placed geometry"));
        }
        let index = Index::from_bounds(placements.iter().map(|p| p.bounds));
        Ok(Self {
            space,
            objects,
            placements,
            index,
        })
    }
    fn hit<const ANY: bool>(&self, ray: Ray, maximum: f64) -> Option<Hit> {
        self.index.visit::<ANY>(ray, maximum, |i, limit| {
            let p = &self.placements[i as usize];
            let obj = &self.objects[p.mesh];
            let local = Ray {
                origin: p.inverse(ray.origin - p.center) / p.zoom,
                dir: p.inverse(ray.dir),
            };
            let mut h = obj
                .index
                .trace(&obj.geom)
                .intersect::<ANY>(local, limit / p.zoom)?;
            h.instance = i;
            h.t *= p.zoom;
            Some(h)
        })
    }
    fn point(&self, hit: Hit, ray: Ray) -> ShadingPoint {
        let inst = &self.placements[hit.instance as usize];
        let obj = &self.objects[inst.mesh];
        let face = obj.geom.faces[hit.face as usize];
        let m = &obj.materials[face.part as usize];
        let [a, b, c] = face.indices.map(|id| &obj.attributes[id as usize]);
        let ng = inst.rotate(obj.geom.normals[hit.face as usize]);
        let w = hit.bary;
        let mut n = inst
            .rotate(a.normal * w.x + b.normal * w.y + c.normal * w.z)
            .normalize_or_zero();
        if n.dot(-ray.dir) <= 1e-8 {
            n = ng;
        }
        let p = inst.center + inst.rotate(obj.geom.point(hit)) * inst.zoom;
        let base = obj.color(m, hit);
        let guide = n;
        let (base, n, rough, optics) =
            m.effects
                .surface(self.space.world(p), n, base, m.rough, ng, -ray.dir);
        let material = Brdf::new(base, m.metal, rough, n, -ray.dir);
        ShadingPoint {
            guide,
            optics,
            p,
            part: (hit.instance << 10) | face.part,
            base,
            ng,
            material,
        }
        .interface()
    }
}
impl Shading for Layout {
    fn query(&self, ray: Ray) -> Option<ShadingPoint> {
        self.hit::<false>(ray, f64::INFINITY)
            .map(|h| self.point(h, ray))
    }
    fn visibility(&self, ray: Ray, maximum: f64) -> Vec3 {
        let mut shadow = crate::shadow::Shadow::default();
        let blocked = self
            .index
            .visit::<true>(ray, maximum, |i, limit| {
                let p = &self.placements[i as usize];
                let obj = &self.objects[p.mesh];
                let local = Ray {
                    origin: p.inverse(ray.origin - p.center) / p.zoom,
                    dir: p.inverse(ray.dir),
                };
                let projection = crate::mesh::Projection::new(local);
                obj.index.visit::<true>(local, limit / p.zoom, |face, cap| {
                    let h = projection.test(&obj.geom, face, cap)?;
                    let k = face as usize;
                    let part = obj.geom.faces[k].part;
                    let m = &obj.materials[part as usize];
                    let pos = self.space.world(ray.origin + ray.dir * (h.t * p.zoom));
                    let Some(glass) = m.effects.shadow_glass(pos) else {
                        return Some(h);
                    };
                    shadow
                        .record(
                            h.t * p.zoom,
                            (i, part),
                            obj.geom.normals[k].dot(local.dir),
                            glass,
                            obj.color(m, h),
                        )
                        .then_some(h)
                })
            })
            .is_some();
        shadow.visibility(blocked, maximum, self.space.unit)
    }
    fn distance(&self, ray: Ray, radius: f64) -> f64 {
        self.hit::<false>(ray, radius).map_or(radius, |h| h.t)
    }
}
impl Library {
    /// Trace the packed positions and textures, sharing one acceleration
    /// structure per distinct model. Pass the same enclosing bounds for
    /// different LODs to keep camera framing and depth comparable.
    pub fn render(&self, groups: &[LayoutGroup], bounds: Bounds, look: &Look) -> Result<Image> {
        image::limits(look)?;
        if !look.materials.is_empty() {
            return Err(Error::invalid(
                "look.materials",
                "assign materials inside each prototype",
            ));
        }
        if !bounds.min.is_finite() || !bounds.max.is_finite() || !bounds.min.cmplt(bounds.max).all()
        {
            return Err(Error::invalid(
                "bounds",
                "expected finite increasing bounds",
            ));
        }
        let space = Space::from_bounds(bounds);
        let corners = (0..8).map(|mask| {
            Vec3::from_array(std::array::from_fn(|i| {
                if mask & (1 << i) == 0 {
                    bounds.min[i]
                } else {
                    bounds.max[i]
                }
            }))
        });
        let camera = Camera::frame(space, &look.camera, look.size, corners, true)?;
        let world = World::in_bounds(bounds, space, look)?;
        let mut trace = Layout::build(self, groups, space)?;
        for object in &mut trace.objects {
            for finish in &mut object.materials {
                finish.effects.set_time(look.time);
            }
        }
        crate::backend::choose(
            look,
            #[cfg(feature = "gpu")]
            || crate::gpu::render(trace.pack_gpu()?, camera, &world, look),
            || {
                if look.pass == Pass::Beauty {
                    let stage = Lighting {
                        trace: &trace,
                        world: &world,
                    };
                    if look.reconstruct() {
                        return filter::render(&stage, camera, look);
                    }
                    return image::raster(look, camera, &world, |ray, stream| {
                        stage.sample(ray, stream).map(|p| p.0)
                    });
                }
                image::raster(look, camera, &world, |ray, _| {
                    let h = trace.hit::<false>(ray, f64::INFINITY)?;
                    Some(match look.pass {
                        Pass::Beauty => unreachable!(),
                        Pass::Mask => Vec3::ONE,
                        Pass::Id => {
                            Vec3::splat(trace.placements[h.instance as usize].object_id as f64)
                        }
                        Pass::Depth => Vec3::splat(
                            (camera.far - camera.depth(trace.point(h, ray).p))
                                / (camera.far - camera.near),
                        ),
                        Pass::Normal => trace.point(h, ray).material.n,
                        Pass::Albedo => trace.point(h, ray).base,
                    })
                })
            },
        )
    }
}
