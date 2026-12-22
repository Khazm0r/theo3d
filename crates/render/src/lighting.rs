//! Both integrators use exactly the same primary, material and visibility
//! queries. Preview lighting is analytic, secondary paths are stochastic.
use super::{
    Ray, Vec3,
    brdf::{Basis, Brdf},
    detail::Site,
    material::Palette,
    mesh::{Geometry, Trace},
    sample::Stream,
    surface::Surface,
    world::World,
};

pub(crate) trait Shading: Sync {
    fn query(&self, ray: Ray) -> Option<ShadingPoint>;
    fn visibility(&self, ray: Ray, maximum: f64, replace: f64) -> Vec3;
    #[cfg(test)]
    fn blocked(&self, ray: Ray, maximum: f64) -> bool {
        self.visibility(ray, maximum, 0.) == Vec3::ZERO
    }
    fn distance(&self, ray: Ray, radius: f64) -> f64;
}
impl<T: Shading> Shading for &T {
    fn query(&self, ray: Ray) -> Option<ShadingPoint> {
        T::query(*self, ray)
    }
    fn visibility(&self, ray: Ray, maximum: f64, replace: f64) -> Vec3 {
        T::visibility(*self, ray, maximum, replace)
    }
    fn distance(&self, ray: Ray, radius: f64) -> f64 {
        T::distance(*self, ray, radius)
    }
}

pub(crate) struct Lighting<'a, T: Shading> {
    pub trace: T,
    pub world: &'a World,
}

pub(crate) struct Single<'a, T: Trace> {
    pub g: &'a Geometry,
    pub space: crate::camera::Space,
    pub trace: &'a T,
    pub surface: &'a Surface,
    pub palette: &'a Palette,
}

#[derive(Clone, Copy)]
pub(crate) struct ShadingPoint {
    pub optics: crate::optics::Optics,
    /// Unperturbed smooth normal, including the back of a curved dielectric.
    pub smooth: Vec3,
    pub p: Vec3,
    pub part: u32,
    pub base: Vec3,
    pub ng: Vec3,
    pub material: Brdf,
}

impl ShadingPoint {
    pub fn guide(&self) -> Vec3 {
        if self.smooth.dot(self.material.v) <= 1e-8 {
            self.ng
        } else {
            self.smooth
        }
    }

    pub fn interface(mut self) -> Self {
        self.material.sheen = self.optics.sheen;

        if let Some(glass) = self.optics.glass {
            self.material.f0 = Vec3::splat(glass.reflectance());
            self.material.diffuse *= 1. - glass.amount;
        }
        self
    }
    #[inline]
    fn coating(&self) -> Option<(Brdf, f64)> {
        let layer = self.optics.coat?;
        let b = self.material;
        if self.ng.dot(b.v) <= 0. {
            return None;
        }
        Some((
            Brdf::new(Vec3::ONE, 1., layer.roughness, b.n, b.v),
            layer.share(b.nv),
        ))
    }
    #[inline]
    pub(crate) fn spawn(&self, dir: Vec3) -> Ray {
        // All triangles share a normalised scene frame. Offset along the
        // geometric normal even when the displayed corner normal is smooth.
        Ray {
            origin: self.p
                + self.ng
                    * ((if dir.dot(self.ng) < 0. { -2e-12 } else { 2e-12 })
                        * (1. + self.p.abs().max_element())),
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
        let smooth = self.surface.normal(h);
        let n = if smooth.dot(v) <= 1e-8 { ng } else { smooth };
        let base = self.surface.color(h, m);
        let at = self.space.world(self.g.point(h));
        let site = Site::still(at).with(self.surface.marks(h), h.bary);
        let (base, n, [rough, metal], optics) =
            m.effects
                .surface(at, n, base, [m.roughness, m.metal], ng, v, &site);
        let material = Brdf::new(base, metal, rough, n, v);
        Some(
            ShadingPoint {
                smooth,
                optics,
                p: self.g.point(h),
                part: self.g.faces[face].part,
                base,
                ng,
                material,
            }
            .interface(),
        )
    }
    fn visibility(&self, ray: Ray, maximum: f64, replace: f64) -> Vec3 {
        let mut shadow = crate::shadow::Shadow::default();
        let blocked = self.trace.occluded(ray, maximum, |h| {
            let i = h.face as usize;
            let part = self.g.faces[i].part;
            let m = self.palette.get(part);
            let Some(glass) = m.effects.shadow_glass(self.space.world(self.g.point(h))) else {
                return true;
            };
            shadow.record(
                h.t,
                (0, part),
                self.g.normals[i].dot(ray.dir),
                glass,
                self.surface.color(h, m),
            )
        });
        shadow.visibility(blocked, maximum, self.space.unit, replace)
    }
    fn distance(&self, ray: Ray, radius: f64) -> f64 {
        self.trace.nearest(ray, radius).map_or(radius, |h| h.t)
    }
}
impl<T: Shading> Lighting<'_, T> {
    #[inline]
    pub(crate) fn floor(&self, ray: Ray) -> Option<(f64, Vec3)> {
        let (z, color) = self.world.ground?;
        if ray.dir.z >= -1e-10 || ray.origin.z <= z {
            return None;
        }
        let distance = (z - ray.origin.z) / ray.dir.z;
        Some((distance, color))
    }

    /// White water where a visible surface comes close to its bed, a stone
    /// or a wall. Fixed directions keep both renderers equal.
    fn foam(&self, point: &mut ShadingPoint) {
        let Some(shore) = point.optics.shore.filter(|_| point.ng.z > 0.5) else {
            return;
        };
        let reach = shore.reach / self.world.unit;
        let mut near = reach;
        for [x, y, z] in [
            [0., 0., -1.],
            [0.8, 0., -0.6],
            [-0.4, 0.69282, -0.6],
            [-0.4, -0.69282, -0.6],
        ] {
            let ray = point.spawn(Vec3::new(x, y, z));
            // Another piece of the same water is no shore.
            if self.trace.distance(ray, reach) < near {
                let hit = self.trace.query(ray).filter(|h| h.optics.glass.is_none());
                near = near.min(hit.map_or(reach, |h| (h.p - ray.origin).dot(ray.dir)));
            }
        }
        let foam = shore.foam(near * self.world.unit);
        if foam <= 0. {
            return;
        }
        point.base = point.base.lerp(shore.color, foam);
        if let Some(mut glass) = point.optics.glass {
            glass.amount *= 1. - foam;
            point.optics.glass = (glass.amount > 0.).then_some(glass);
        }
        let old = point.material;
        let rough = old.roughness + (0.79 - old.roughness) * foam;
        point.material = Brdf::new(point.base, 0., rough, old.n, old.v);
        *point = point.interface();
    }

    pub(crate) fn intersect(&self, ray: Ray, primary: bool) -> Option<ShadingPoint> {
        let v = -ray.dir;
        if let Some(mut point) = self.trace.query(ray) {
            if primary {
                self.foam(&mut point);
            }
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
                optics: crate::optics::Optics::default(),
                smooth: Vec3::Z,
                part: u32::MAX - 1,
                base: color,
                ng: Vec3::Z,
                material: Brdf::new(color, 0., 0.9, Vec3::Z, v),
            })
        }
    }

    #[inline]
    // Diffuse irradiance at the illuminated entry boundary also supplies
    // the homogeneous water source. Share all visibility and light samples.
    fn direct(&self, point: &ShadingPoint, stream: &mut Stream<'_>) -> (Vec3, Vec3) {
        let albedo = point.optics.glass.map_or(Vec3::ZERO, |g| g.scatter);
        let mut source = Vec3::ZERO;
        let coating = point.coating();
        let mut radiance = point.optics.emission * (1. - coating.map_or(0., |(_, w)| w));
        if point.optics.glass.is_some() && point.ng.dot(point.material.v) <= 0. {
            // Light transmitted out of the solid is accounted for on the
            // next path segment. A back-facing BRDF can diverge here.
            return (radiance, source);
        }
        let sides = [point.material.n, point.ng];
        let unit = self.world.unit;
        self.world
            .lamps(point.p, sides, stream, |i, share, stream| {
                let light = &self.world.lights[i];
                let Some((l, intensity, distance)) = light.sample(point.p, unit, stream) else {
                    return;
                };
                let layer = |d| {
                    let base = point.material.eval(d);
                    coating.map_or(base, |(coat, w)| base.lerp(coat.eval(d), w))
                };
                let mut replace = 0.;
                let mut value = Vec3::ZERO;
                // A refracted path can reach a point in geometric shadow.
                if let Some(map) = self
                    .world
                    .caustics
                    .as_ref()
                    .filter(|m| m.spec.light == i && point.optics.glass.is_none())
                {
                    let beam = map.gather(point);
                    replace = beam.replace;
                    if point.ng.dot(beam.light) > 0. && point.material.n.dot(beam.light) > 0. {
                        value = layer(beam.light) * intensity * beam.flux;
                    }
                }
                if point.ng.dot(l) > 0. && point.material.n.dot(l) > 0. {
                    let ray = point.spawn(l);
                    if !self.floor(ray).is_some_and(|(t, _)| t < distance) {
                        let mut reach = distance;
                        if light.clear > 0. {
                            reach = (distance - light.clear / unit).max(1e-6);
                        }
                        let visibility = self.trace.visibility(ray, reach, replace);
                        if visibility != Vec3::ZERO {
                            if albedo != Vec3::ZERO {
                                source += intensity
                                    * visibility
                                    * (point.ng.dot(l) * std::f64::consts::FRAC_1_PI * share);
                            }
                            value += layer(l) * intensity * visibility;
                        }
                    }
                }
                let limit = self.world.direct_limit;
                if limit > 0. && value.max_element() > limit {
                    value *= limit / value.max_element();
                }
                radiance += value * share;
            });
        (radiance, albedo * source)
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
        let lit = point.coating().map_or(ambient + specular, |(coat, w)| {
            let spec = self.world.sky(reflection, coat.roughness)
                * (1. - 0.50 * coat.roughness * coat.roughness);
            (ambient + specular).lerp(spec, w)
        });
        lit * (1. - occlusion)
    }

    pub fn sample(&self, ray: Ray, stream: &mut Stream<'_>) -> Option<(Vec3, ShadingPoint)> {
        let hit = self.intersect(ray, true);
        let Some(air) = self.world.atmosphere else {
            let point = hit?;
            return Some((self.shade(point, stream), point));
        };
        if let Some(point) = hit {
            let surface = self.shade(point, stream);
            let d = ray.origin.distance(point.p);
            Some((air.segment(self, ray, d, surface, stream), point))
        } else {
            // Preserve alpha for an explicitly transparent background.
            let bg = self.world.background?;
            let d = (air.distance / self.world.unit).min(1e15);
            let rgb = air.segment(self, ray, d, bg, stream);
            let n = -ray.dir;
            Some((
                rgb,
                ShadingPoint {
                    p: ray.origin + ray.dir * d,
                    smooth: n,
                    part: u32::MAX - 2,
                    base: bg,
                    ng: n,
                    optics: crate::optics::Optics::default(),
                    material: Brdf::new(bg, 0., 1., n, n),
                },
            ))
        }
    }

    // Each boundary spends one camera bounce or one light crossing. Keep
    // the historical geometric exit for the camera. Forward flux can use
    // smooth exits on a glass lens without moving a single camera sample.
    pub(crate) fn interface(
        point: &ShadingPoint,
        glass: crate::optics::Glass,
        stream: &mut Stream<'_>,
        exit: Vec3,
    ) -> (crate::optics::Interface, Basis, bool) {
        let incoming = -point.material.v;
        let entering = incoming.dot(point.ng) <= 0.;
        let normal = if entering { point.ng } else { -point.ng };
        let front = if entering {
            point.material.n
        } else if exit.dot(incoming) > 1e-8 && exit.dot(point.ng) > 0.02 {
            -exit
        } else {
            normal
        };
        // Perturb the interface with bounded micro-roughness in its tangent
        // frame. Fall back to the geometric interface across the horizon.
        let frame = Basis::new(front);
        let width = point.material.roughness.powi(2) * 0.43;
        let [u, v] = stream.pair();
        let n = (front + width * (frame.x * (2. * u - 1.) + frame.y * (2. * v - 1.)))
            .normalize_or_zero();
        let mut iface = glass.boundary(incoming, n, entering);
        if n.dot(incoming) >= 0.
            || iface.reflection.dot(normal) <= 0.
            || iface.transmitted.is_some_and(|l| l.dot(normal) >= 0.)
        {
            iface = glass.boundary(incoming, normal, entering);
        }
        (iface, frame, entering)
    }

    fn dielectric(
        &self,
        point: ShadingPoint,
        glass: crate::optics::Glass,
        stream: &mut Stream<'_>,
    ) -> (Vec3, Vec3, bool) {
        let (iface, frame, entering) = Self::interface(&point, glass, stream, point.ng);
        let pick = stream.next();
        if let Some(t) = iface.transmitted {
            if pick >= iface.fresnel {
                if entering && point.optics.water {
                    // A partially aerated surface reflects diffusely on
                    // its opaque fraction. Split the remaining probability,
                    // not the ray. Both outcomes spend the same bounce.
                    if pick >= iface.fresnel + (1. - iface.fresnel) * glass.amount {
                        let d = frame.cosine(stream.pair());
                        let weight = if d.dot(point.ng) > 0. {
                            point.base * (1. - glass.boundary(-d, frame.n, true).fresnel)
                        } else {
                            Vec3::ZERO
                        };
                        return (d, weight, false);
                    }
                    return (t.normalize_or_zero(), point.base, true);
                }
                let weight = if entering {
                    point.base * glass.amount
                } else {
                    Vec3::ONE
                };
                return (t.normalize_or_zero(), weight, true);
            }
        }
        (iface.reflection.normalize_or_zero(), Vec3::ONE, false)
    }

    fn shade(&self, point: ShadingPoint, stream: &mut Stream<'_>) -> Vec3 {
        let (direct, source) = self.direct(&point, stream);
        if self.world.bounces == 0 {
            return direct + self.preview(&point, stream);
        }
        if self.world.paths == 1 {
            return self.path(point, stream, direct, source);
        }
        let mut indirect = self.path(point, stream, Vec3::ZERO, source);
        for i in 1..self.world.paths {
            indirect += self.path(point, &mut stream.fork(i), Vec3::ZERO, source);
        }
        direct + indirect / self.world.paths as f64
    }

    fn path(
        &self,
        mut point: ShadingPoint,
        stream: &mut Stream<'_>,
        mut radiance: Vec3,
        mut source: Vec3,
    ) -> Vec3 {
        let mut throughput = Vec3::ONE;
        let mut medium: Option<(crate::optics::Glass, Vec3)> = None;
        for depth in 0..self.world.bounces {
            // The same Fresnel share weights direct light and selects a
            // single secondary lobe. No splitting or extra bounce budget.
            let coat = point.coating().filter(|(_, w)| stream.next() < *w);
            let (dir, weight) = if let Some((brdf, _)) = coat {
                let Some((dir, weight)) = brdf.scatter(0., stream.pair()) else {
                    break;
                };
                if dir.dot(point.ng) <= 0. {
                    break;
                }
                (dir, weight)
            } else if let Some(glass) = point.optics.glass {
                let (d, w, crossing) = self.dielectric(point, glass, stream);
                if crossing {
                    medium = if point.ng.dot(d) < 0. {
                        Some((glass, source))
                    } else {
                        None
                    };
                }
                (d, w)
            } else {
                let cone = crate::indirect::proposal(&self.world.guides, point.p, point.material.n);
                let Some((dir, weight)) = point.material.sample(stream.next(), stream.pair(), cone)
                else {
                    break;
                };
                if dir.dot(point.ng) <= 0. {
                    break;
                }
                (dir, weight)
            };
            throughput *= weight;
            if throughput == Vec3::ZERO {
                break;
            }
            let next = point.spawn(dir);
            match self.intersect(next, false) {
                Some(p) => {
                    let mut bounce = Vec3::ZERO;
                    if let Some((glass, light)) = medium {
                        let through = glass.absorb(point.p.distance(p.p) * self.world.unit);
                        bounce += throughput * light * (Vec3::ONE - through);
                        throughput *= through;
                    }
                    let (direct, entry) = self.direct(&p, stream);
                    source = entry;
                    bounce += throughput * direct;
                    // Closing a truncated path against the environment is useful
                    // in deep arcades. Never add light behind a real occluder.
                    if self.world.sky_exit
                        && depth + 1 == self.world.bounces
                        && medium.is_none()
                        && p.optics.glass.is_none()
                        && p.coating().is_none()
                    {
                        let cone = crate::indirect::proposal(&self.world.guides, p.p, p.material.n);
                        if let Some((l, weight)) =
                            p.material.sample(stream.next(), stream.pair(), cone)
                        {
                            if l.dot(p.ng) > 0. && self.intersect(p.spawn(l), false).is_none() {
                                bounce += throughput * weight * self.world.sky(l, 0.);
                            }
                        }
                    }
                    let limit = self.world.indirect_limit;
                    if limit > 0. && bounce.max_element() > limit {
                        bounce *= limit / bounce.max_element();
                    }
                    radiance += bounce;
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
