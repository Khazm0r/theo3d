use crate::{GeometryError, Mesh, Vec3};
use glam::DMat3;

/// Operations act in order in world space, about the origin. Rotations use
/// degrees, first about X, then Y, then Z. Scale factors may be negative.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Transform {
    Translate(Vec3),
    Rotate(Vec3),
    Scale(Vec3),
}

/// Using exact quadrant values avoids tiny seams at axis-aligned placements.
pub(crate) fn sin_cos_degrees(angle: f64) -> (f64, f64) {
    let a = angle % 360.0;
    match a {
        0.0 => (0.0, 1.0),
        90.0 | -270.0 => (1.0, 0.0),
        180.0 | -180.0 => (0.0, -1.0),
        270.0 | -90.0 => (-1.0, 0.0),
        _ => libm::sincos(a.to_radians()),
    }
}

fn rotation(deg: Vec3) -> DMat3 {
    let (sx, cx) = sin_cos_degrees(deg.x);
    let (sy, cy) = sin_cos_degrees(deg.y);
    let (sz, cz) = sin_cos_degrees(deg.z);
    let x = DMat3::from_cols(Vec3::X, Vec3::new(0.0, cx, sx), Vec3::new(0.0, -sx, cx));
    let y = DMat3::from_cols(Vec3::new(cy, 0.0, -sy), Vec3::Y, Vec3::new(sy, 0.0, cy));
    let z = DMat3::from_cols(Vec3::new(cz, sz, 0.0), Vec3::new(-sz, cz, 0.0), Vec3::Z);
    z * y * x
}

/// Turn a vector by degrees about X, then Y, then Z, exactly like a rotation
/// operation. Use it to move something around a circle without turning it.
pub fn rotated(v: Vec3, degrees: Vec3) -> Vec3 {
    rotation(degrees) * v
}

impl Mesh {
    /// Compose operations before visiting the vertices. A reflection swaps two
    /// corners of every face, including when combined with non-uniform scaling.
    /// The returned raw mesh still needs validation after floating-point rounding.
    pub fn transformed(mut self, ops: &[Transform]) -> Result<Self, GeometryError> {
        if ops.is_empty() {
            return Ok(self);
        }
        let mut linear = DMat3::IDENTITY;
        let mut offset = Vec3::ZERO;
        let mut reflected = false;

        for (op, &transform) in ops.iter().enumerate() {
            let fail = |rule| GeometryError::Transform { op, rule };
            let (Transform::Translate(v) | Transform::Rotate(v) | Transform::Scale(v)) = transform;
            if !v.is_finite() {
                return Err(fail("components must be finite"));
            }
            match transform {
                Transform::Translate(t) => offset += t,
                Transform::Rotate(r) => {
                    let rotation = rotation(r);
                    linear = rotation * linear;
                    offset = rotation * offset;
                }
                Transform::Scale(s) => {
                    if s.x == 0.0 || s.y == 0.0 || s.z == 0.0 {
                        return Err(fail("scale factors must be nonzero"));
                    }
                    // Sign parity cannot overflow like a product of the factors.
                    reflected ^= (s.x < 0.0) ^ (s.y < 0.0) ^ (s.z < 0.0);
                    linear = DMat3::from_diagonal(s) * linear;
                    offset *= s;
                }
            }
            if !linear.is_finite() || !offset.is_finite() {
                return Err(fail("affine composition overflowed"));
            }
        }

        for (vertex, p) in self.vertices.iter_mut().enumerate() {
            *p = linear * *p + offset;
            if !p.is_finite() {
                return Err(GeometryError::Coordinate { vertex });
            }
        }
        if reflected {
            for triangle in &mut self.triangles {
                triangle.swap(1, 2);
            }
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::Transform::*;
    use super::*;

    fn triangle() -> Mesh {
        Mesh {
            vertices: vec![Vec3::X, Vec3::Y, Vec3::Z],
            triangles: vec![[0, 1, 2]],
        }
    }

    #[test]
    fn order_and_rotation_axes() {
        let m = triangle()
            .transformed(&[
                Translate(Vec3::Y),
                Scale(Vec3::splat(2.0)),
                Rotate(Vec3::new(90.0, 90.0, 90.0)),
            ])
            .unwrap();
        assert_eq!(m.vertices[0], Vec3::new(0.0, 2.0, -2.0));
        assert_eq!(m.vertices[1], Vec3::new(0.0, 4.0, 0.0));
        assert_eq!(m.vertices[2], Vec3::new(2.0, 2.0, 0.0));
        assert_eq!(m.triangles, triangle().triangles);
        assert_eq!(triangle().transformed(&[]).unwrap(), triangle());
    }

    #[test]
    fn reflection_parity_includes_all_axes_and_operations() {
        let reflect = Scale(Vec3::new(-1.0, 1.0, 1.0));
        let m = triangle().transformed(&[reflect]).unwrap();
        assert_eq!(m.vertices[0], -Vec3::X);
        assert_eq!(m.triangles[0], [0, 2, 1]);
        assert_eq!(
            triangle().transformed(&[reflect, reflect]).unwrap(),
            triangle()
        );
        assert_eq!(
            triangle()
                .transformed(&[Scale(Vec3::splat(-1.0))])
                .unwrap()
                .triangles[0],
            [0, 2, 1]
        );
    }

    #[test]
    fn angles_wrap_and_invert() {
        assert_eq!(sin_cos_degrees(-450.), (-1., 0.));
        assert_eq!(sin_cos_degrees(540.), (0., -1.));
        let t = Vec3::new(0., 0., 42.);
        let back = triangle().transformed(&[Rotate(t), Rotate(-t)]).unwrap();
        assert!((back.vertices[0] - Vec3::X).length() < 1e-14);
    }

    #[test]
    fn invalid_components_have_an_operation_index() {
        for t in [
            Scale(Vec3::new(1.0, -0.0, 1.0)),
            Translate(Vec3::NAN),
            Rotate(Vec3::splat(f64::INFINITY)),
        ] {
            assert!(matches!(
                triangle().transformed(&[Rotate(Vec3::X), t]),
                Err(GeometryError::Transform { op: 1, .. })
            ));
        }
        let huge = Scale(Vec3::splat(f64::MAX));
        assert!(matches!(
            triangle().transformed(&[huge, huge]),
            Err(GeometryError::Transform { op: 1, .. })
        ));
        assert!(matches!(
            triangle().transformed(&[huge, Translate(Vec3::splat(f64::MAX))]),
            Err(GeometryError::Coordinate { vertex: 0 })
        ));
    }
}
