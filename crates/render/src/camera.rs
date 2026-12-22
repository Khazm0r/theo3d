//! Right-handed camera looking down local -Z. Work near zero even for a
//! millimetre part at world coordinates far from the origin.
use super::{Error, Ray, Result, Vec3};
use serde::Deserialize;
use theo_io::Scene;

/// Either a direction from the target (automatic distance), or an explicit
/// camera position in metres. A vertical field of view selects perspective.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CameraSpec {
    pub from: Option<[f64; 3]>,
    pub eye: Option<[f64; 3]>,
    pub target: Option<[f64; 3]>,
    pub up: Option<[f64; 3]>,
    pub fov: Option<f64>,
    pub height: Option<f64>,
    pub margin: Option<f64>,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub lens: Option<crate::LensSpec>,
}

impl CameraSpec {
    /// Replace framing with a canonical tightly fitted orthographic view.
    pub fn view(name: &str) -> Result<Self> {
        let v = match name {
            "iso" => [-0.58, -1.0, 0.87],
            "front" => [0., -1., 0.],
            "back" => [0., 1., 0.],
            "left" => [-1., 0., 0.],
            "right" => [1., 0., 0.],
            "top" => [0., 0., 1.],
            "bottom" => [0., 0., -1.],
            _ => {
                return Err(Error::invalid(
                    "view",
                    "expected iso, front, back, left, right, top or bottom",
                ));
            }
        };
        Ok(Self {
            from: Some(v),
            ..Self::default()
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Space {
    pub center: Vec3,
    pub unit: f64,
}

impl Space {
    pub(crate) fn new(scene: &Scene) -> Self {
        Self::from_bounds(scene.bounds())
    }
    pub(crate) fn from_bounds(b: theo_geom::Bounds) -> Self {
        Self {
            center: (b.min + b.max) * 0.5,
            unit: (b.max - b.min).max_element(),
        }
    }
    pub fn local(self, p: Vec3) -> Vec3 {
        (p - self.center) / self.unit
    }
    pub fn world(self, p: Vec3) -> Vec3 {
        self.center + p * self.unit
    }
}

/// Orthonormal frame. Public distances and positions are in metres.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub(crate) space: Space,
    pub(crate) eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub back: Vec3,
    pub aspect: f64,
    pub near: f64,
    pub far: f64,
    pub fov_radians: Option<f64>,
    // Half-height on the image plane. For perspective, at distance 1.
    pub(crate) half: f64,
    pub(crate) lens: Option<[f64; 2]>,
}

pub(crate) fn direction(v: Vec3, path: &str) -> Result<Vec3> {
    let s = v.abs().max_element();
    if !v.is_finite() || s == 0. {
        return Err(Error::invalid(path, "expected a finite nonzero direction"));
    }
    Ok((v / s).normalize())
}

fn point(v: [f64; 3], space: Space, path: &str) -> Result<Vec3> {
    let v = space.local(Vec3::from_array(v));
    if v.is_finite() && v.abs().max_element() <= 1e9 {
        Ok(v)
    } else {
        Err(Error::invalid(
            path,
            "position exceeds the useful precision of this scene",
        ))
    }
}

impl Camera {
    pub fn new(scene: &Scene, spec: &CameraSpec, size: [u32; 2]) -> Result<Self> {
        let space = Space::new(scene);
        Self::frame(
            space,
            spec,
            size,
            scene
                .parts()
                .iter()
                .flat_map(|p| p.solid.mesh().vertices.iter().copied()),
            false,
        )
    }
    pub(crate) fn frame(
        space: Space,
        spec: &CameraSpec,
        size: [u32; 2],
        points: impl Iterator<Item = Vec3>,
        inside: bool,
    ) -> Result<Self> {
        let [w, h] = size;
        if w == 0 || h == 0 {
            return Err(Error::invalid("size", "expected nonzero dimensions"));
        }
        let aspect = w as f64 / h as f64;
        let target = spec
            .target
            .map(|v| point(v, space, "camera.target"))
            .transpose()?
            .unwrap_or(Vec3::ZERO);
        if spec.eye.is_some() && spec.from.is_some() {
            return Err(Error::invalid("camera", "use either eye or from"));
        }
        let fixed = spec
            .eye
            .map(|v| point(v, space, "camera.eye"))
            .transpose()?;
        let back = if let Some(eye) = fixed {
            direction(eye - target, "camera.eye")?
        } else {
            direction(
                Vec3::from_array(spec.from.unwrap_or([-0.58, -1., 0.87])),
                "camera.from",
            )?
        };
        let default_up = if back.z.abs() > 0.999999 {
            Vec3::Y
        } else {
            Vec3::Z
        };
        let hint = direction(
            spec.up.map(Vec3::from_array).unwrap_or(default_up),
            "camera.up",
        )?;
        let axis = hint.cross(back);
        if axis.length_squared() < 1e-16 {
            return Err(Error::invalid(
                "camera.up",
                "up must not be parallel to sight line",
            ));
        }
        let right = axis.normalize();
        let up = back.cross(right).normalize();
        if spec.fov.is_some() && spec.height.is_some() {
            return Err(Error::invalid(
                "camera",
                "choose fov for perspective or height for orthographic projection",
            ));
        }
        if spec.margin.is_some()
            && (spec.height.is_some() || (spec.fov.is_some() && fixed.is_some()))
        {
            return Err(Error::invalid(
                "camera.margin",
                "margin requires automatic framing",
            ));
        }
        let margin = spec.margin.unwrap_or(1.13);
        if !(1.0..=10.).contains(&margin) {
            return Err(Error::invalid("camera.margin", "expected 1..10"));
        }
        let fov = spec
            .fov
            .map(|angle| {
                if !(1.0..=160.).contains(&angle) {
                    return Err(Error::invalid(
                        "camera.fov",
                        "expected 1..160 degrees vertically",
                    ));
                }
                Ok(angle.to_radians())
            })
            .transpose()?;
        let tangent = fov.map(|v| libm::tan(0.5 * v));
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        let mut fit = 0.0f64;
        for v in points {
            let p = space.local(v) - target;
            let z = back.dot(p);
            min_z = min_z.min(z);
            max_z = max_z.max(z);
            let half = up.dot(p).abs().max(right.dot(p).abs() / aspect) * margin;
            fit = fit.max(if let Some(k) = tangent {
                z + half / k
            } else {
                half
            });
        }
        let half = tangent.unwrap_or_else(|| spec.height.map_or(fit, |h| h / (2. * space.unit)));
        if !(1e-9..=1e9).contains(&half) {
            return Err(Error::invalid("camera.height", "invalid framing scale"));
        }
        let auto = if fov.is_some() {
            fit.max(max_z + 0.01)
        } else {
            max_z + 2.
        };
        let eye = fixed.unwrap_or(target + back * auto);
        let distance = (eye - target).dot(back);
        if (!inside && distance <= max_z + 1e-10) || !distance.is_finite() {
            return Err(Error::invalid(
                "camera.eye",
                "the whole scene must lie in front of the camera",
            ));
        }
        let near = if inside {
            (distance - max_z).max(1e-12) * 0.99 * space.unit
        } else {
            (distance - max_z) * 0.99 * space.unit
        };
        let far = (distance - min_z + (0.01f64).max((max_z - min_z) * 0.01)) * space.unit;
        if !near.is_finite() || !far.is_finite() || near <= 0. || near >= far {
            return Err(Error::invalid("camera", "invalid clipping distances"));
        }
        Ok(Self {
            space,
            eye,
            back,
            right,
            up,
            aspect,
            near,
            far,
            lens: spec
                .lens
                .map(|l| l.checked(space, fov.is_some()))
                .transpose()?,
            fov_radians: fov,
            half,
        })
    }

    pub fn position(&self) -> Vec3 {
        self.space.world(self.eye)
    }

    /// Orthographic height at full frame, in metres.
    pub fn height(&self) -> Option<f64> {
        self.fov_radians
            .is_none()
            .then_some(2. * self.half * self.space.unit)
    }

    // Normalised image coordinates. The upper left image edge is (0,0).
    pub(crate) fn ray(&self, u: f64, v: f64) -> Ray {
        let offset = self.right * ((2. * u - 1.) * self.half * self.aspect)
            + self.up * ((1. - 2. * v) * self.half);
        if self.fov_radians.is_some() {
            Ray {
                origin: self.eye,
                dir: (offset - self.back).normalize(),
            }
        } else {
            Ray {
                origin: self.eye + offset,
                dir: -self.back,
            }
        }
    }

    /// Origin in metres and direction of the ray through an image position.
    pub fn sight(&self, u: f64, v: f64) -> (Vec3, Vec3) {
        let ray = self.ray(u, v);
        (self.space.world(ray.origin), ray.dir)
    }
    /// Image position and view depth in metres of a point. None behind the eye.
    pub fn project(&self, p: Vec3) -> Option<([f64; 2], f64)> {
        let p = self.space.local(p) - self.eye;
        let depth = -p.dot(self.back);
        if depth <= 1e-12 {
            return None;
        }
        let half = self.half
            * if self.fov_radians.is_some() {
                depth
            } else {
                1.
            };
        let u = 0.5 + p.dot(self.right) / (2. * half * self.aspect);
        let v = 0.5 - p.dot(self.up) / (2. * half);
        Some(([u, v], depth * self.space.unit))
    }

    pub(crate) fn path_ray(
        &self,
        u: f64,
        v: f64,
        pass: crate::Pass,
        stream: &mut crate::sample::Stream<'_>,
    ) -> Ray {
        let ray = self.ray(u, v);
        if pass != crate::Pass::Beauty {
            return ray;
        }
        let Some([radius, focus]) = self.lens else {
            return ray;
        };
        let [a, b] = stream.pair();
        let (s, c) = libm::sincos(b * std::f64::consts::TAU);
        let offset = (self.right * c + self.up * s) * (radius * a.sqrt());
        let target = ray.dir * (focus / (-ray.dir.dot(self.back)));
        Ray {
            origin: self.eye + offset,
            dir: (target - offset).normalize(),
        }
    }

    pub(crate) fn depth(&self, point: Vec3) -> f64 {
        (self.eye - point).dot(self.back) * self.space.unit
    }
}
