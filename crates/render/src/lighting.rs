//! Both integrators use exactly the same primary, material and visibility
//! queries. Preview lighting is analytic, secondary paths are stochastic.
use super::{
    Ray, Vec3,
    brdf::{Basis, Brdf},
    material::Palette,
    mesh::{Geometry, Trace},
    sample::Stream,
    surface::Surface,
    world::World,
};

pub(crate) trait Shading: Sync {
    fn query(&self, ray: Ray) -> Option<ShadingPoint>;
    fn blocked(&self, ray: Ray, maximum: f64) -> bool;
    fn distance(&self, ray: Ray, radius: f64) -> f64;
}
pub(crate) struct Lighting<'a, T: Shading> {
    pub trace: T,
    pub world: &'a World,
}

pub(crate) struct Single<'a, T: Trace> {
    pub g: &'a Geometry,
    pub trace: &'a T,
    pub surface: &'a Surface,
    pub palette: &'a Palette,
}

#[derive(Clone, Copy)]
pub(crate) struct ShadingPoint {
    pub p: Vec3,
    pub part: u32,
    pub base: Vec3,
    pub ng: Vec3,
    pub material: Brdf,
}

impl ShadingPoint {
    #[inline]
    fn spawn(&self, dir: Vec3) -> Ray {
        // All triangles share a normalised scene frame. Offset along the
        // geometric normal even when the displayed corner normal is smooth.
        Ray {
            origin: self.p + self.ng * (2e-12 * (1. + self.p.abs().max_element())),
            dir,
        }
    }
}
impl<T: Trace> Shading for Single<'_, T> {
    fn query(&self, ray: Ray) -> Option<ShadingPoint> {
        let h = self.trace.nearest(ray, f64::INFINITY)?;
        let v = -ray.dir;
        let face = h.face as usize;
        let m = self.palette.get(self.g.faces[face].part);
        let ng = self.g.normals[face];
        let mut n = self.surface.normal(h);
        if n.dot(v) <= 1e-8 {
            n = ng;
        }
        let base = self.surface.color(h, m);
        let material = Brdf::new(base, m.metal, m.roughness, n, v);
        Some(ShadingPoint {
            p: self.g.point(h),
            part: self.g.faces[face].part,
            base,
            ng,
            material,
        })
    }
    fn blocked(&self, ray: Ray, maximum: f64) -> bool {
        self.trace.blocked(ray, maximum)
    }
    fn distance(&self, ray: Ray, radius: f64) -> f64 {
        self.trace.nearest(ray, radius).map_or(radius, |h| h.t)
    }
}
impl<T: Shading> Lighting<'_, T> {
    #[inline]
    fn floor(&self, ray: Ray) -> Option<(f64, Vec3)> {
        let (z, color) = self.world.ground?;
        if ray.dir.z >= -1e-10 || ray.origin.z <= z {
            return None;
        }
        let distance = (z - ray.origin.z) / ray.dir.z;
        Some((distance, color))
    }

    fn intersect(&self, ray: Ray, primary: bool) -> Option<ShadingPoint> {
        let v = -ray.dir;
        if let Some(point) = self.trace.query(ray) {
            Some(point)
        } else {
            // The plane is strictly below all model vertices. It cannot
            // occlude any primary geometry from above.
            if primary && self.world.background.is_none() {
                return None;
            }
            let (distance, color) = self.floor(ray)?;
            let p = ray.origin + distance * ray.dir;
            Some(ShadingPoint {
                p,
                part: u32::MAX - 1,
                base: color,
                ng: Vec3::Z,
                material: Brdf::new(color, 0., 0.9, Vec3::Z, v),
            })
        }
    }

    #[inline]
    fn direct(&self, point: &ShadingPoint, stream: &mut Stream<'_>) -> Vec3 {
        let mut radiance = Vec3::ZERO;
        for light in &self.world.lights {
            let Some((l, intensity, distance)) = light.sample(point.p, self.world.unit, stream)
            else {
                continue;
            };
            if point.ng.dot(l) <= 0. || point.material.n.dot(l) <= 0. {
                continue;
            }
            let ray = point.spawn(l);
            if self.floor(ray).is_some_and(|(t, _)| t < distance) {
                continue;
            }
            if !self.trace.blocked(ray, distance) {
                radiance += point.material.eval(l) * intensity;
            }
        }
        radiance
    }

    fn preview(&self, point: &ShadingPoint, stream: &mut Stream<'_>) -> Vec3 {
        if self.world.environment == 0. {
            return Vec3::ZERO;
        }
        let b = point.material;
        let reflection = b.n * (2. * b.nv) - b.v;
        let ambient = self.world.sky(b.n, 1.) * b.diffuse * 0.88;
        let specular = self.world.sky(reflection, b.roughness)
            * b.fresnel(b.nv)
            * (1. - 0.50 * b.roughness * b.roughness);
        let mut occlusion = 0.;
        if self.world.occlusion > 0. {
            let ray = point.spawn(Basis::new(point.ng).cosine(stream.pair()));
            let radius = 0.16;
            let mut distance = self.trace.distance(ray, radius);
            if let Some((t, _)) = self.floor(ray) {
                distance = distance.min(t);
            }
            occlusion = self.world.occlusion * (1. - distance / radius).powi(2);
        }
        (ambient + specular) * (1. - occlusion)
    }

    pub fn sample(&self, ray: Ray, stream: &mut Stream<'_>) -> Option<(Vec3, ShadingPoint)> {
        let point = self.intersect(ray, true)?;
        Some((self.shade(point, stream), point))
    }

    fn shade(&self, mut point: ShadingPoint, stream: &mut Stream<'_>) -> Vec3 {
        let mut radiance = self.direct(&point, stream);
        if self.world.bounces == 0 {
            return radiance + self.preview(&point, stream);
        }
        let mut throughput = Vec3::ONE;
        for _ in 0..self.world.bounces {
            let Some((dir, weight)) = point.material.scatter(stream.next(), stream.pair()) else {
                break;
            };
            if dir.dot(point.ng) <= 0. {
                break;
            }
            throughput *= weight;
            let next = point.spawn(dir);
            match self.intersect(next, false) {
                Some(p) => {
                    radiance += throughput * self.direct(&p, stream);
                    point = p;
                }
                None => {
                    radiance += throughput * self.world.sky(dir, 0.);
                    break;
                }
            }
        }
        radiance
    }
}
