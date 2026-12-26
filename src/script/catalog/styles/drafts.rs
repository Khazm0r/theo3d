//! Drawings of rooms and of their outsides, made once and used by all equal
//! ones. Everything here follows from its key alone, so it does not matter who
//! draws it first: another building, another worker or an earlier edit.
use super::openings::{Around, Draw, Edge, Span};
use super::*;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Mutex, OnceLock};

pub(super) type Boxes = Vec<[[f64; 3]; 2]>;

/// Results by their keys. Two workers never make the same one twice.
struct Once<K, T>(Mutex<HashMap<K, Arc<OnceLock<T>>>>);
impl<K, T> Default for Once<K, T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}
impl<K: Eq + Hash, T: Clone> Once<K, T> {
    fn get(&self, key: K, make: impl FnOnce() -> T) -> T {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let slot = all.entry(key).or_default().clone();
        drop(all);
        slot.get_or_init(make).clone()
    }
}

#[derive(Default)]
struct Store {
    rooms: Once<String, Arc<Drawing>>,
    /// Short numbers for the long descriptions of rooms.
    names: Mutex<HashMap<String, usize>>,
    spans: Once<(usize, String, Vec<u64>), Sketch>,
    boxes: Once<String, Arc<Boxes>>,
}
/// All copies share what they know.
#[derive(Clone, Default)]
pub(in crate::script::catalog) struct Drafts(Arc<Store>);

/// Texts of one piece of the outside.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sketch {
    pub solid: Arc<str>,
    pub trim: Arc<str>,
    pub steps: Arc<str>,
}
impl Sketch {
    fn new(kit: &mut Kit<'_>, draw: Draw, span: &Span) -> Self {
        let drawn = kit.hook(draw, span);
        Self {
            solid: drawn.solid.into(),
            trim: drawn.trim.into(),
            steps: std::mem::take(&mut kit.steps).into(),
        }
    }
}

/// One copy in the frame of its hall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    pub model: usize,
    pub at: [f64; 2],
    pub yaw: f64,
}

/// What a style leaves in the kit of a hall.
#[derive(Debug, PartialEq)]
struct Drawing {
    placed: Arc<Vec<Placed>>,
    models: Vec<(String, String)>,
    names: [Vec<String>; 2],
    text: String,
    steps: String,
    sizes: ([f64; 2], [f64; 8]),
    counts: [usize; 4],
    flags: (Quality, bool, bool, Option<[bool; 2]>),
    hang: Vec<[f64; 2]>,
    rng: u32,
    openings: [Option<Hole>; 3],
}
impl Drawing {
    /// Names every field, so that a new one is not forgotten.
    fn new(kit: Kit<'_>, placed: Vec<Placed>) -> Self {
        let Kit {
            site: _,
            style: _,
            size: _,
            windows: _,
            arch: _,
            roof: _,
            place: _,
            hinged: _,
            dim: _,
            q,
            half,
            bays,
            bay,
            thick,
            columns,
            aisle,
            doors,
            glass,
            rise,
            top,
            ceiling,
            hang,
            bowls,
            rng,
            models,
            text,
            entries,
            large,
            light,
            gate,
            view,
            between,
            across,
            steps,
            overhang,
            boxes,
        } = kit;
        Self {
            placed: Arc::new(placed),
            models,
            names: [between, across],
            text,
            steps,
            sizes: (
                half,
                [bay, thick, aisle, rise, top, ceiling, large, overhang],
            ),
            counts: [bays, columns, doors, boxes],
            flags: (q, glass, bowls, entries),
            hang,
            rng: rng.0,
            openings: [light, gate.get(), view],
        }
    }
    /// The same kit as after drawing. It keeps its own place and words.
    fn wear(&self, kit: &mut Kit<'_>) {
        let [bay, thick, aisle, rise, top, ceiling, large, overhang] = self.sizes.1;
        kit.half = self.sizes.0;
        (kit.bay, kit.thick, kit.aisle, kit.rise) = (bay, thick, aisle, rise);
        (kit.top, kit.ceiling, kit.large, kit.overhang) = (top, ceiling, large, overhang);
        [kit.bays, kit.columns, kit.doors, kit.boxes] = self.counts;
        (kit.q, kit.glass, kit.bowls, kit.entries) = self.flags;
        kit.models.clone_from(&self.models);
        [kit.between, kit.across] = self.names.clone();
        kit.text.clone_from(&self.text);
        kit.steps.clone_from(&self.steps);
        kit.hang.clone_from(&self.hang);
        kit.rng = Rng(self.rng);
        kit.light = self.openings[0];
        kit.gate.set(self.openings[1]);
        kit.view = self.openings[2];
    }
}

impl Kit<'_> {
    /// Everything that its drawings follow from.
    pub(super) fn describe(&self, set: Setup<'_>) -> String {
        let set = Setup {
            windows: self.windows,
            ..set
        };
        format!(
            "{} {:?} {:?} {set:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {}",
            self.style.name,
            self.q,
            self.size,
            self.doors,
            self.entries,
            self.overhang,
            self.large,
            [self.bowls, self.hinged, self.dim],
            self.hang,
            self.place,
            self.boxes
        )
    }
}

impl Drafts {
    /// Let the style draw a hall. `sort` finds its copies.
    pub(super) fn hall(
        &self,
        kit: &mut Kit<'_>,
        set: Setup<'_>,
        sort: impl Fn(&Kit<'_>) -> Vec<Placed>,
    ) -> Arc<Vec<Placed>> {
        let make = |kit: &Kit<'_>| {
            let mut fresh = kit.clone();
            fresh.draw();
            let placed = sort(&fresh);
            Arc::new(Drawing::new(fresh, placed))
        };
        let old = self.0.rooms.get(kit.describe(set), || make(kit));
        debug_assert_eq!(old, make(kit));
        old.wear(kit);
        old.placed.clone()
    }
    /// A number for everything that the hooks of a room follow from.
    pub(super) fn room(&self, text: String) -> usize {
        let mut all = self.0.names.lock().unwrap_or_else(|e| e.into_inner());
        let next = all.len();
        *all.entry(text).or_insert(next)
    }
    pub(super) fn draw(
        &self,
        room: usize,
        kit: &mut Kit<'_>,
        (draw, part): (Draw, &str),
        span: &Span,
    ) -> Sketch {
        let key = (room, part.to_owned(), bits(span));
        let kept = self.0.spans.get(key, || Sketch::new(kit, draw, span));
        debug_assert_eq!(kept, Sketch::new(kit, draw, span), "{part}");
        kept
    }
    pub(super) fn extents(&self, body: &str) -> Arc<Boxes> {
        let make = || Arc::new(house::extents(body));
        self.0.boxes.get(body.to_owned(), make)
    }
}

/// All numbers of a span. Names every field as well.
fn bits(span: &Span) -> Vec<u64> {
    let Span {
        length,
        height,
        thick,
        low,
        crest,
        hole,
        door,
        end,
        outside,
        ends,
        at,
        way,
        from,
        whole,
        raised,
        covered,
        deck,
        reach,
        valley,
        beside,
        around,
    } = *span;
    let Around {
        lift,
        over,
        porch,
        ends: edges,
        beside: corners,
        bay,
        main,
    } = around;
    let mut flags = 0;
    let more = [
        door, end, outside, ends[0], ends[1], raised, covered, deck, over, main,
    ];
    let set = [
        hole.is_some(),
        way.is_some(),
        valley[0].is_some(),
        valley[1].is_some(),
    ];
    for flag in more.into_iter().chain(set) {
        flags = flags << 1 | u64::from(flag);
    }
    for edge in edges {
        let n = match edge {
            Edge::Inside => 0,
            Edge::Corner => 1,
            Edge::Blunt => 2,
        };
        flags = flags << 2 | n;
    }
    let mut all = vec![flags, bay[0] as u64, bay[1] as u64];
    let mut add = |v: &[f64]| all.extend(v.iter().map(|v| v.to_bits()));
    add(&[length, height, thick, low, crest, from, whole, lift, porch]);
    [at, reach, beside, corners].iter().for_each(|v| add(v));
    if let Some(h) = hole {
        add(&[h.mid, h.half, h.sill, h.spring, h.rise, h.point]);
    }
    way.iter().for_each(|v| add(v));
    valley.iter().flatten().for_each(|v| add(v));
    all
}
