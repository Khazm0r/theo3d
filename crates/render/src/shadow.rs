//! Straight shadow segments through closed dielectrics. Surface paths use
//! Snell's law, here we approximate a straight light connection and apply
//! interface transmission and absorption. No extra BVH query per boundary.
use crate::{Vec3, optics::Glass};

const MAX_CROSSINGS: usize = 16;

#[derive(Default)]
pub(crate) struct Shadow {
    // Opaque scenes allocate nothing. A BVH does not guarantee hit order.
    hits: Vec<Crossing>,
}
struct Crossing {
    t: f64,
    key: (u32, u32),
    cosine: f64,
    glass: Glass,
    base: Vec3,
}

impl Shadow {
    /// Stop immediately at an opaque surface or when the crossing budget
    /// runs out. Shared edges and corners count only once per interface.
    pub fn record(
        &mut self,
        t: f64,
        key: (u32, u32),
        cosine: f64,
        glass: Glass,
        base: Vec3,
    ) -> bool {
        if self
            .hits
            .iter()
            .any(|h| h.key == key && (h.t - t).abs() <= 2e-12 * (1. + t))
        {
            return false;
        }
        if self.hits.len() == MAX_CROSSINGS {
            return true;
        }
        self.hits.push(Crossing {
            t,
            key,
            cosine,
            glass,
            base,
        });
        false
    }

    pub fn visibility(mut self, blocked: bool, maximum: f64, unit: f64, replace: f64) -> Vec3 {
        if blocked {
            return Vec3::ZERO;
        }
        if self.hits.is_empty() {
            return Vec3::ONE;
        }
        // Replace the straight estimate once per light path, even if it
        // crosses several boundaries. Unbent connections retain full weight.
        let mut pass = Vec3::ONE;
        if replace > 0. && self.hits.iter().any(|h| h.glass.ior != 1.) {
            if replace >= 1. {
                return Vec3::ZERO;
            }
            pass *= 1. - replace;
        }
        self.hits
            .sort_unstable_by(|a, b| a.t.total_cmp(&b.t).then(a.key.cmp(&b.key)));
        for (i, h) in self.hits.iter().enumerate() {
            // Use the external angle at either interface of the straight
            // segment. The actual refracted path is sampled in lighting.rs.
            let c = h.cosine.abs().min(1.);
            let incoming = Vec3::new((1. - c * c).sqrt(), 0., -c);
            pass *= 1. - h.glass.boundary(incoming, Vec3::Z, true).fresnel;
            if h.cosine < 0. {
                pass *= h.base * h.glass.amount;
                let end = self.hits[i + 1..]
                    .iter()
                    .find(|q| q.key == h.key && q.cosine > 0.)
                    .map_or(maximum, |q| q.t);
                if !end.is_finite() {
                    return Vec3::ZERO;
                }
                pass *= h.glass.absorb((end - h.t) * unit);
            } else if !self.hits[..i]
                .iter()
                .any(|q| q.key == h.key && q.cosine < 0.)
            {
                // Both the camera and a volume sample can be inside a solid.
                pass *= h.glass.absorb(h.t * unit);
            }
        }
        pass
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, Transmission};
    #[test]
    fn filter_orders_edges_matches_ends_and_respects_blockers() {
        let water = Glass::new(
            &Transmission {
                ior: 1.,
                attenuation: Color::Linear([0.25, 0.5, 1.]),
                ..Default::default()
            },
            "test",
        )
        .unwrap();
        let sheet = || {
            let mut s = Shadow::default();
            for (t, c) in [(7., 1.), (3., -1.), (3., -1.), (7., 1.)] {
                assert!(!s.record(t, (0, 1), c, water, Vec3::ONE));
            }
            s
        };
        assert_eq!(sheet().visibility(true, 12., 0.25, 0.), Vec3::ZERO);
        assert!(
            sheet()
                .visibility(false, f64::INFINITY, 0.25, 0.)
                .distance(water.attenuation)
                < 1e-12
        );
        let mut s = Shadow::default();
        for i in 0..=MAX_CROSSINGS {
            assert_eq!(
                s.record(i as f64, (0, 1), 1., water, Vec3::ONE),
                i == MAX_CROSSINGS
            );
        }
    }
}
