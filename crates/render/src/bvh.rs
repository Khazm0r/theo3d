//! A render-only accelerator. Splitting by median bounds the maximum depth
//! independently of scene shape. Original primitive ids decide ties.
use super::{
    Ray, Vec3,
    mesh::{Geometry, Hit, Projection, Trace, update},
};
use theo_geom::Bounds;

#[derive(Debug)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    first: u32, // first ordered face in a leaf, otherwise right child
    count: u32, // zero for interior nodes. The left child always follows.
}
struct Item {
    bounds: Bounds,
    id: u32,
}

pub(crate) struct Index {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

fn build(nodes: &mut Vec<Node>, items: &mut [Item], offset: usize) -> u32 {
    let index = nodes.len() as u32;
    let mut bounds = items[0].bounds;
    let mut min_c = bounds.min + bounds.max;
    let mut max_c = min_c;
    for it in items.iter().skip(1) {
        bounds = bounds.union(it.bounds);
        let c = it.bounds.min + it.bounds.max;
        min_c = min_c.min(c);
        max_c = max_c.max(c);
    }
    // Positions live in the scene's unit box. This margin can only admit
    // extra candidate triangles, it never moves the actual intersection.
    let pad = Vec3::splat(32. * f64::EPSILON);
    nodes.push(Node {
        lo: bounds.min - pad,
        hi: bounds.max + pad,
        first: offset as u32,
        count: items.len() as u32,
    });
    if items.len() > 5 {
        let span = max_c - min_c;
        let axis = if span.x >= span.y && span.x >= span.z {
            0
        } else if span.y >= span.z {
            1
        } else {
            2
        };
        let split = items.len() / 2;
        let center = |i: &Item| i.bounds.min[axis] + i.bounds.max[axis];
        items.select_nth_unstable_by(split, |a, b| {
            center(a).total_cmp(&center(b)).then(a.id.cmp(&b.id))
        });
        let (left, right) = items.split_at_mut(split);
        build(nodes, left, offset);
        let child = build(nodes, right, offset + split);
        let n = &mut nodes[index as usize];
        n.first = child;
        n.count = 0;
    }
    index
}

impl Index {
    pub fn new(data: &Geometry) -> Self {
        let items: Vec<_> = (0..data.faces.len() as u32)
            .map(|id| {
                let [a, b, c] = data.triangle(id);
                Item {
                    id,
                    bounds: Bounds {
                        min: a.min(b).min(c),
                        max: a.max(b).max(c),
                    },
                }
            })
            .collect();
        Self::from_items(items)
    }
    pub fn from_bounds(bounds: impl Iterator<Item = Bounds>) -> Self {
        Self::from_items(
            bounds
                .enumerate()
                .map(|(i, bounds)| Item {
                    id: i as u32,
                    bounds,
                })
                .collect(),
        )
    }
    fn from_items(mut items: Vec<Item>) -> Self {
        let mut nodes = Vec::with_capacity(items.len());
        build(&mut nodes, &mut items, 0);
        let order = items.into_iter().map(|x| x.id).collect();
        Self { nodes, order }
    }
    pub fn trace<'a>(&'a self, data: &'a Geometry) -> Accelerated<'a> {
        Accelerated { data, index: self }
    }
}

struct Slabs {
    origin: Vec3,
    inverse: Vec3,
}
impl Slabs {
    #[inline]
    fn new(r: Ray) -> Self {
        Self {
            origin: r.origin,
            inverse: r.dir.recip(),
        }
    }
    #[inline]
    fn entry(&self, b: &Node, maximum: f64) -> f64 {
        let mut lo = 0.0f64;
        let mut hi = maximum;
        for i in 0..3 {
            let o = self.origin[i];
            let t = self.inverse[i];
            if t.is_infinite() {
                if o < b.lo[i] || o > b.hi[i] {
                    return f64::INFINITY;
                }
            } else {
                let a = (b.lo[i] - o) * t;
                let z = (b.hi[i] - o) * t;
                lo = lo.max(a.min(z));
                hi = hi.min(a.max(z));
                if hi < lo {
                    return f64::INFINITY;
                }
            }
        }
        lo
    }
}

pub(crate) struct Accelerated<'a> {
    data: &'a Geometry,
    index: &'a Index,
}

impl Accelerated<'_> {
    #[inline]
    pub(crate) fn intersect<const ANY: bool>(&self, ray: Ray, maximum: f64) -> Option<Hit> {
        let projection = Projection::new(ray);
        self.index.visit::<ANY>(ray, maximum, |face, limit| {
            projection.test(self.data, face, limit)
        })
    }
}
impl Index {
    #[inline]
    pub(crate) fn visit<const ANY: bool>(
        &self,
        ray: Ray,
        mut maximum: f64,
        mut test: impl FnMut(u32, f64) -> Option<Hit>,
    ) -> Option<Hit> {
        let slabs = Slabs::new(ray);
        let nodes = &self.nodes;
        if !slabs.entry(&nodes[0], maximum).is_finite() {
            return None;
        }
        // Fewer than 21 levels for at most a million triangles, even if
        // every centroid is identical. Only the far sibling is stacked.
        let mut deferred = [(0u32, 0f64); 32];
        let mut top = 0;
        let mut node = 0u32;
        let mut best = None;
        loop {
            let n = &nodes[node as usize];
            if n.count != 0 {
                for &face in &self.order[n.first as usize..(n.first + n.count) as usize] {
                    if let Some(h) = test(face, maximum) {
                        if ANY {
                            return Some(h);
                        }
                        update(&mut best, &mut maximum, h);
                    }
                }
            } else {
                let left = node + 1;
                let right = n.first;
                let a = slabs.entry(&nodes[left as usize], maximum);
                let b = slabs.entry(&nodes[right as usize], maximum);
                let (near, far) = if a <= b {
                    ((left, a), (right, b))
                } else {
                    ((right, b), (left, a))
                };
                if near.1.is_finite() {
                    node = near.0;
                    if far.1.is_finite() {
                        deferred[top] = far;
                        top += 1;
                    }
                    continue;
                }
            }
            loop {
                if top == 0 {
                    return best;
                }
                top -= 1;
                let (next, t) = deferred[top];
                if t <= maximum {
                    node = next;
                    break;
                }
            }
        }
    }
}

impl Trace for Accelerated<'_> {
    #[inline]
    fn nearest(&self, ray: Ray, maximum: f64) -> Option<Hit> {
        self.intersect::<false>(ray, maximum)
    }
    #[inline]
    fn occluded(&self, ray: Ray, maximum: f64, mut test: impl FnMut(Hit) -> bool) -> bool {
        let projection = Projection::new(ray);
        self.index
            .visit::<true>(ray, maximum, |face, limit| {
                projection.test(self.data, face, limit).filter(|h| test(*h))
            })
            .is_some()
    }
}
