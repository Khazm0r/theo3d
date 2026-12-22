//! Distances inside a finished layout, in metres. Measuring a room needs
//! neither materials nor lights, only the packed triangles of the preview.
use super::{Layout, LayoutGroup, Library, Look, Ray, Result, Space, Vec3};
use crate::Camera;
use theo_geom::Bounds;

/// First surface along a ray.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub distance: f64,
    /// Geometric normal. It points along the ray when the ray leaves a solid.
    pub normal: Vec3,
    pub object_id: u16,
}

/// One acceleration structure for any number of single rays.
pub struct Probe {
    layout: Layout,
    bounds: Bounds,
}

impl Probe {
    /// `dir` need not be normalised.
    pub fn cast(&self, origin: Vec3, dir: Vec3) -> Option<Contact> {
        let space = self.layout.space;
        let ray = Ray {
            origin: space.local(origin),
            dir: dir.try_normalize()?,
        };
        let hit = self.layout.hit::<false>(ray, f64::INFINITY)?;
        let place = &self.layout.placements[hit.instance as usize];
        let object = &self.layout.objects[place.mesh];
        Some(Contact {
            distance: hit.t * space.unit,
            normal: place.rotate(object.geom.normals[hit.face as usize]),
            object_id: place.object_id,
        })
    }
    /// The camera that `Library::render` uses for the same bounds.
    pub fn camera(&self, look: &Look) -> Result<Camera> {
        Library::layout_camera(self.bounds, look)
    }
}

impl Library {
    pub fn probe(&self, groups: &[LayoutGroup], bounds: Bounds) -> Result<Probe> {
        Ok(Probe {
            layout: Layout::outline(self, groups, Space::from_bounds(bounds))?,
            bounds,
        })
    }
}
