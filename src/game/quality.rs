//! Framing is computed exactly once, from LOD 0. Pixel ownership and
//! foreground/background are separate tests: an internal spoke can disappear
//! without changing the outside contour.
use crate::Result;
use serde_json::{Value, json};
use theo_io::Scene;
use theo_render::{Camera, CameraSpec, Look, Pass, render};

const VIEWS: [&str; 4] = ["front", "right", "top", "iso"];

fn mask(scene: &Scene, look: &Look) -> Result<Vec<u16>> {
    let image = render(scene, look)?;
    Ok(image
        .pixels()
        .chunks_exact(2)
        .map(|p| u16::from_be_bytes([p[0], p[1]]))
        .collect())
}
pub(super) struct Reference {
    views: Vec<(Look, Vec<u16>)>,
    pub contour: Vec<usize>,
    pub pixels: Vec<usize>,
}
impl Reference {
    pub fn new(scene: &Scene, side: u32) -> Result<Self> {
        let mut pixels = vec![0; scene.parts().len()];
        let mut contour = pixels.clone();
        let mut views = vec![];
        let w = side as usize;
        for name in VIEWS {
            let spec = CameraSpec::view(name)?;
            let camera = Camera::new(scene, &spec, [side; 2])?;
            let look = Look {
                camera: CameraSpec {
                    height: camera.height(),
                    eye: Some(camera.position().to_array()),
                    ..Default::default()
                },
                pass: Pass::Id,
                size: [side; 2],
                samples: 1,
                ..Default::default()
            };
            let ids = mask(scene, &look)?;
            for (p, &id) in ids.iter().enumerate() {
                if id == 0 {
                    continue;
                }
                let i = id as usize - 1;
                pixels[i] += 1;
                if p < w
                    || p >= ids.len() - w
                    || p % w == 0
                    || p % w == w - 1
                    || [p - w, p + w, p - 1, p + 1].iter().any(|&n| ids[n] == 0)
                {
                    contour[i] += 1;
                }
            }
            views.push((look, ids));
        }
        Ok(Self {
            views,
            pixels,
            contour,
        })
    }

    pub fn weight(&self, i: usize) -> f64 {
        // A visible outline has priority over interior and hidden parts of similar scale.
        let n = self.pixels[i] as f64;
        if n == 0. {
            return 0.35;
        }
        1. + (self.contour[i] as f64 / n.sqrt()).min(5.) * 0.4
    }

    pub fn compare(&self, scene: Option<&Scene>) -> Result<(f64, Value)> {
        let mut out = json!({});
        let mut worst = 0f64;
        for ((look, original), name) in self.views.iter().zip(VIEWS) {
            let other = scene.map(|s| mask(s, look)).transpose()?;
            let current = other.as_deref().unwrap_or(original);
            let mut union = 0;
            let mut xor = 0;
            let mut changed = 0;
            for (&a, &b) in original.iter().zip(current) {
                if a != 0 || b != 0 {
                    union += 1;
                    xor += usize::from(a == 0 || b == 0);
                    changed += usize::from(a != b);
                }
            }
            let loss = if union > 0 {
                xor as f64 / union as f64
            } else {
                0.
            };
            worst = worst.max(loss);
            out[name] = json!({"loss":loss,"union_pixels":union,"xor_pixels":xor,"changed_id_pixels":changed});
        }
        Ok((worst, out))
    }
}
