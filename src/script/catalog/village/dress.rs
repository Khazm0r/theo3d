//! A finished plan as lines of the script: streets, houses, and all the small
//! things that show that people live there.
use super::homes::Use;
use super::map::*;
use super::plan::{House, Market, Plan, along};
use super::*;

/// What the script around the village already has.
pub(super) struct Around<'a> {
    pub seed: u32,
    /// Painted kinds of paths, of which one ground takes two.
    pub painted: Vec<&'a str>,
    /// Ways that are still free.
    pub ways: usize,
    pub camera: bool,
}

/// Width of the plain edge of a street in a town.
const SIDE: f64 = 1.2;
/// A fence of whole panels may stand this far within its yard, at the sides
/// and at the back.
const FENCE: Flat = [1.2, 2.4];

struct Writer<'a> {
    ask: &'a Ask,
    plan: &'a Plan,
    map: &'a Map,
    text: String,
    rng: Rng,
    /// Things that already stand somewhere.
    full: Vec<Block>,
    /// Trunks in the gardens and along the streets.
    trunks: Vec<Block>,
    /// Graveyards and yards that get their fences later.
    closed: Vec<Block>,
    painted: Vec<&'a str>,
    ways: usize,
    lamps: usize,
    /// Things of a house stand close before its front.
    close: bool,
    /// What stands there by its kind, and what was wanted.
    count: BTreeMap<&'static str, [usize; 2]>,
    missing: Vec<serde_json::Value>,
}

fn show(p: Flat) -> String {
    format!("{},{}", tidy(p[0]), tidy(p[1]))
}
/// Centimetres are fine enough for a plan.
fn tidy(v: f64) -> f64 {
    let v = (v * 100.).round() / 100.;
    if v == 0. { 0. } else { v }
}
fn angle(d: Flat) -> f64 {
    libm::atan2(d[1], d[0]).to_degrees()
}
/// The turn of a thing whose front looks along `d`.
fn facing(d: Flat) -> f64 {
    let a = angle(d) + 90.;
    if a > 180. { a - 360. } else { a }
}
/// The ground below a thing.
fn spot(at: Flat, yaw: f64, size: Flat) -> Block {
    Block {
        mid: at,
        dir: heading(yaw.to_radians()),
        half: size.map(|v| 0.5 * v),
    }
}
/// Whether a person gets from the gate to all free ground between the things
/// of a yard, the last of which is new.
fn passable(yard: &Block, gate: Flat, things: &[Block]) -> bool {
    const STEP: f64 = 0.25;
    // Who comes through the gate has to turn beside what stands there.
    if things.last().is_some_and(|b| b.off(gate) < 1.) {
        return false;
    }
    // Half of the shoulders, and a little more beside a fence.
    let room = yard.wider(-0.45);
    let n = room.half.map(|h| (2. * h / STEP) as usize + 1);
    let at = |k: usize| {
        let place = |i: usize, a: usize| i as f64 * STEP - room.half[a];
        room.at(place(k % n[0], 0), place(k / n[0], 1))
    };
    let mut free: Vec<_> = (0..n[0] * n[1])
        .map(|k| things.iter().all(|b| b.off(at(k)) > 0.32))
        .collect();
    let all = free.iter().filter(|f| **f).count();
    let near = |k: &usize| far(at(*k), gate);
    let first = (0..free.len())
        .filter(|k| free[*k])
        .min_by(|a, b| near(a).total_cmp(&near(b)));
    let Some(first) = first else {
        return false;
    };
    free[first] = false;
    let (mut next, mut reached) = (vec![first], 0);
    while let Some(k) = next.pop() {
        reached += 1;
        let (x, y) = (k % n[0], k / n[0]);
        let beside = [
            (x > 0).then(|| k - 1),
            (x + 1 < n[0]).then_some(k + 1),
            (y > 0).then(|| k - n[0]),
            (y + 1 < n[1]).then_some(k + n[0]),
        ];
        for k in beside.into_iter().flatten() {
            if std::mem::take(&mut free[k]) {
                next.push(k);
            }
        }
    }
    // A corner behind a barrel may stay closed.
    10 * reached >= 8 * all
}
pub(super) fn write(
    ask: &Ask,
    plan: &Plan,
    map: &Map,
    around: &Around<'_>,
) -> (String, serde_json::Value) {
    let mut w = Writer {
        ask,
        plan,
        map,
        text: String::new(),
        rng: Rng(seed("dress", around.seed)),
        full: vec![],
        trunks: vec![],
        closed: vec![],
        painted: around.painted.clone(),
        ways: around.ways,
        lamps: 0,
        close: false,
        count: BTreeMap::new(),
        missing: vec![],
    };
    let graves = plan.houses.iter().filter_map(|h| h.graves);
    let yards = plan.houses.iter().filter_map(|h| w.yard(h));
    w.closed = graves.chain(yards).collect();
    w.ground();
    w.streets();
    w.houses();
    w.market();
    w.close = true;
    w.trades();
    w.close = false;
    w.ends();
    w.graves();
    w.wall();
    w.fields();
    w.orchards();
    w.lights();
    w.green();
    w.yards();
    w.plants();
    if !around.camera {
        w.camera();
    }
    w.report()
}

impl Writer<'_> {
    /// Note that `what` was wanted, and why it is not there.
    fn want(&mut self, what: &'static str, where_: &str, found: std::result::Result<(), &str>) {
        let n = self.count.entry(what).or_insert([0; 2]);
        n[0] += usize::from(found.is_ok());
        n[1] += 1;
        if let Err(why) = found {
            (self.missing).push(serde_json::json!({"what":what,"where":where_,"why":why}));
        }
    }
    fn report(self) -> (String, serde_json::Value) {
        let count: serde_json::Map<_, _> = (self.count.iter())
            .map(|(k, [have, wanted])| ((*k).to_owned(), serde_json::json!([have, wanted])))
            .collect();
        let report = serde_json::json!({
            "name":self.ask.name, "placed":count, "missing":self.missing,
        });
        (self.text, report)
    }
    fn say(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }
    fn name(&self, what: &str) -> String {
        format!("{}_{what}", self.ask.name)
    }
    /// The first kind of path the ground still takes, else single stones.
    fn soil(&mut self, wants: &[&'static str], laid: &'static str) -> &'static str {
        for k in wants {
            if self.painted.contains(k) {
                return k;
            }
            if self.painted.len() < 2 {
                self.painted.push(k);
                return k;
            }
        }
        laid
    }
    /// Whether a thing of this size fits between everything else.
    fn room(&self, b: &Block, street: f64) -> bool {
        let meets = |o: &Block| o.meets(b);
        // Gables reach out farther than fronts.
        let bays = self.ask.bays() * if self.close { 1. } else { 1.6 };
        let house = |h: &House| {
            far(h.at, b.mid) < 45.
                && (h.rooms.iter().any(|r| r.wider(0.1 + bays).meets(b)) || h.porch().meets(b))
        };
        if self.full.iter().any(|o| o.wider(0.25).meets(b)) || self.plan.houses.iter().any(house) {
            return false;
        }
        // The town wall with its foot and towers.
        if let Some(wall) = self.plan.wall.as_ref().filter(|_| self.ask.wall) {
            let n = wall.line.len();
            let reach = b.half[0].max(b.half[1]) + 1.6;
            let line = |i: usize| off_line(b.mid, wall.line[i], wall.line[(i + 1) % n]);
            let tower = |t: &Flat| far(*t, b.mid) < reach + 1.6;
            if (0..n).any(|i| line(i) < reach) || wall.towers.iter().any(tower) {
                return false;
            }
        }
        for s in &self.plan.streets {
            for l in s.line.windows(2) {
                let long = far(l[0], l[1]);
                if off_line(b.mid, l[0], l[1]) > 12. {
                    continue;
                }
                let strip = Block {
                    mid: [0.5 * (l[0][0] + l[1][0]), 0.5 * (l[0][1] + l[1][1])],
                    dir: sub(l[1], l[0]).map(|v| v / long.max(1e-9)),
                    half: [0.5 * long, (0.5 * s.width + street).max(0.1)],
                };
                if meets(&strip) {
                    return false;
                }
            }
        }
        let dry = |p: &Flat| self.map.free(*p, 0.8) && (!self.map.marsh(*p) || self.paved(*p));
        b.corners().iter().all(dry)
    }
    /// Whether a street or the market reaches a point, with their round ends.
    fn paved(&self, p: Flat) -> bool {
        let mut streets = self.plan.streets.iter();
        let market = |m: &Market| {
            let [x, y] = m.block.half;
            off_line(p, m.block.at(-x, 0.), m.block.at(x, 0.)) < y + 0.3
        };
        streets.any(|s| off_lines(p, &s.line) < 0.5 * s.width + 0.3)
            || self.plan.market.as_ref().is_some_and(market)
    }
    /// Whether a thing may stand here. `yaw` in degrees.
    fn fits(&self, at: Flat, yaw: f64, size: Flat, street: f64) -> bool {
        let b = spot(at, yaw, size);
        // No fence of a neighbour is to run through it.
        let fenced = self.closed.iter().any(|y| y.wider(0.25).meets(&b));
        !fenced && self.room(&b, street)
    }
    /// Put a thing where nothing else is.
    fn stand(&mut self, what: &str, at: Flat, yaw: f64, size: Flat, street: f64) -> bool {
        if !self.fits(at, yaw, size, street) {
            return false;
        }
        self.full.push(spot(at, yaw, size));
        self.say(&format!(
            "put {what} {} yaw={} snap=true",
            show(at),
            tidy(yaw)
        ));
        true
    }

    fn streets(&mut self) {
        let town = self.ask.town;
        self.say(&format!("# Streets of {}", self.ask.name));
        let plan = self.plan;
        let main = if town {
            "cobble kerb=true wear=.3"
        } else {
            self.soil(&["gravel", "earth"], "pebbles")
        };
        if let Some(m) = &plan.market {
            let b = &m.block;
            let [x, y] = b.half;
            let ends = |x: f64| [b.at(-x, 0.), b.at(x, 0.)].map(show).join(" ");
            let kind = if town { "cobble wear=.35" } else { main };
            let mut width = 2. * y;
            if town {
                let side = self.soil(&["cobbles", "gravel", "earth"], "gravel");
                let wide = tidy((width + 1.2).min(20.));
                // Paint ends in a half circle.
                let line = ends((x + 1.2 - 0.5 * wide).max(0.5));
                self.say(&format!("path {line} width={wide} kind={side}"));
                self.ways = self.ways.saturating_sub(1);
                width -= 2. * SIDE;
            }
            let line = ends(if town { x } else { (x - 0.5 * y).max(0.5) });
            self.say(&format!(
                "path {line} width={} kind={kind}",
                tidy(width.min(20.))
            ));
            self.ways = self.ways.saturating_sub(1);
        }
        for s in plan.streets.iter().filter(|s| !s.given) {
            let kind = if s.country {
                self.soil(&["earth", "gravel"], "pebbles")
            } else if s.main {
                main
            } else if town {
                "cobble wear=.4"
            } else {
                self.soil(&["earth", "gravel"], "pebbles")
            };
            let points: Vec<_> = s.points.iter().map(|p| show(*p)).collect();
            let points = points.join(" ");
            let mut width = s.width;
            if town && !s.country {
                // Plain ground in front of the houses, stones for the carts.
                let side = self.soil(&["cobbles", "gravel", "earth"], "gravel");
                let wide = tidy((width + 1.2).min(20.));
                self.say(&format!("path {points} width={wide} kind={side}"));
                self.ways = self.ways.saturating_sub(1);
                width -= 2. * SIDE;
            }
            self.say(&format!("path {points} width={} kind={kind}", tidy(width)));
            self.ways = self.ways.saturating_sub(1);
        }
    }

    /// Colours of the houses. Each skin shares the shapes of its style.
    fn skins(&mut self) -> Vec<String> {
        let mut looks = vec![];
        let n = self.ask.houses;
        for (i, base) in self.ask.styles.clone().into_iter().enumerate() {
            looks.push(base.clone());
            if base != "timber" || n < 8 {
                continue;
            }
            let all = [
                (
                    "Rose",
                    "Plaster d3a588 detail=plaster",
                    "Paint 3f5a6b detail=wood",
                ),
                (
                    "Ochre",
                    "Plaster d6b271 detail=plaster",
                    "Paint 7a3b2c detail=wood",
                ),
            ];
            let more = if n < 30 { 1 } else { 2 };
            for (role, wall, door) in all.into_iter().take(more) {
                let more = if i == 0 { String::new() } else { i.to_string() };
                let name = format!("{}-{role}{more}", self.ask.name.replace('_', "-"));
                self.say(&format!(
                    "style {name} from={base} goods=base\n  mat {wall}\n  mat {door}\nend"
                ));
                looks.push(name);
            }
        }
        looks
    }

    fn houses(&mut self) {
        let plan = self.plan;
        let looks = self.skins();
        let turn = (self.rng.unit() * looks.len() as f64) as usize;
        let mut counts: BTreeMap<Use, usize> = BTreeMap::new();
        for h in &plan.houses {
            let n = counts.entry(h.usage).or_insert(0);
            *n += 1;
            let many = matches!(h.usage, Use::Home | Use::Farm | Use::Barn) || *n > 1;
            let id = if many {
                self.name(&format!("{}{n}", h.usage.name()))
            } else {
                self.name(h.usage.name())
            };
            let style = match h.usage {
                Use::Church => self.ask.church.clone(),
                Use::Hall => self.ask.hall().to_owned(),
                Use::Barn => self.ask.styles[0].clone(),
                Use::Home => looks[(h.look + turn) % looks.len()].clone(),
                _ => looks[0].clone(),
            };
            let at = match h.floor {
                Some(z) => format!("{},{}", show(h.at), tidy(z)),
                None => show(h.at),
            };
            let yaw = tidy(h.yaw);
            self.say(&format!(
                "building {id} style={style} at={at} yaw={yaw} doors=true"
            ));
            for r in &h.design.rooms {
                let line = if self.ask.furnish {
                    r.as_str()
                } else {
                    r.split(" furnish=").next().unwrap_or(r)
                };
                self.say(&format!("  {line}"));
            }
            self.say("end");
            if self.ask.furnish {
                // Pillars stand along the nave of a temple.
                let pillars = self.ask.bays() > 0.5;
                for l in &h.design.after {
                    match l.strip_prefix("put bench ").filter(|_| pillars) {
                        Some(l) => self.say(&format!("put bench {}", l.replacen("2,", "1.45,", 1))),
                        None => self.say(l),
                    }
                }
            }
            self.want("houses", &id, Ok(()));
            for r in &h.design.rooms {
                self.want("rooms", &id, Ok(()));
                if self.ask.furnish && r.contains("furnish=") && !r.ends_with("furnish=none") {
                    self.want("furnished", &id, Ok(()));
                }
            }
            if h.usage != Use::Home {
                self.want(h.usage.name(), &id, Ok(()));
            }
            let way = self.path_to(h, &id);
            self.want("ways to doors", &id, way);
        }
    }
    /// The last metres to a door.
    fn path_to(&mut self, h: &House, id: &str) -> std::result::Result<(), &'static str> {
        let back = far(h.door, h.street);
        // The street itself reaches the doors of a town.
        if back < 2.2 || self.ask.town && h.usage != Use::Church {
            return Ok(());
        }
        if self.ways == 0 {
            return Err("one ground takes 128 paths, this door opens on the grass");
        }
        self.ways -= 1;
        let (kind, width) = match h.usage {
            Use::Church | Use::Hall | Use::Inn => ("flagstones", 2.2),
            Use::Farm | Use::Barn => ("pebbles", 2.),
            _ => (
                self.rng
                    .pick("stepping/pebbles/stepping/pebbles/flagstones"),
                1.2,
            ),
        };
        self.say(&format!(
            "path {} to={id} width={width} kind={kind}",
            show(h.street)
        ));
        Ok(())
    }

    fn market(&mut self) {
        let Some(m) = &self.plan.market else {
            // A handful of houses shares a well by the street.
            let s = &self.plan.streets[0];
            let found = (0..60).any(|i| {
                let t = 0.5 * s.used + 4. * f64::from((i / 2 + 1) / 2 * (1 - i / 2 % 2 * 2));
                if t < 0. || t > s.used {
                    return false;
                }
                let (p, d) = along(&s.line, t);
                let side = if i % 2 == 0 { 1. } else { -1. };
                let at = add(p, side * (0.5 * s.width + 2.6), left(d));
                self.stand("well", at, angle(d), [2.4, 2.2], 0.4)
            });
            self.want(
                "well",
                "",
                found.then_some(()).ok_or("no free place by the street"),
            );
            if self.ask.houses >= 6 {
                let why = "no level ground beside the main street";
                self.want("market", "", Err(why));
            }
            return;
        };
        let b = m.block;
        self.say("# Market");
        let site = self.name("Market");
        self.say(&format!(
            "site {site} market {} {},{} yaw={}",
            show(b.mid),
            tidy(2. * b.half[0]),
            tidy(2. * b.half[1]),
            tidy(b.yaw())
        ));
        // From here on y runs from the main street into the place.
        let turn = if dot(left(b.dir), m.out) > 0. {
            1.
        } else {
            -1.
        };
        let at = |x: f64, y: f64| b.at(x, turn * y);
        let front = facing(m.out.map(|v| -v));
        let [hx, hy] = b.half;
        let skew = self.rng.between(-14., 14.);
        let wx = self.rng.between(-0.12, 0.12) * hx;
        self.want("market", "", Ok(()));
        // The way over the place starts and ends free.
        for x in [-1., 1.] {
            let mid = b.at(x * (hx - if self.ask.town { 0. } else { 0.5 * hy }), 0.);
            self.full.push(Block {
                mid,
                dir: b.dir,
                half: [0.6; 2],
            });
        }
        let mut spots = vec![at(wx, 0.05 * hy)];
        spots.extend(b.wider(-2.).grid(2.));
        let turn = front + skew;
        let found = (spots.iter()).any(|p| self.stand("well", *p, turn, [2.4, 2.1], 0.3));
        self.want("well", "", found.then_some(()).ok_or("the market is full"));
        self.stand(
            "trough",
            at(wx + 2.6, 0.05 * hy + 0.3),
            front + skew + 90.,
            [2., 0.8],
            0.3,
        );
        // Stalls look at the well from both sides, the last rows at the street.
        let rows = ((2. * hx - 9.) / 2. / 3.6).floor().clamp(1., 4.) as usize;
        for side in [-1., 1.] {
            for i in 0..rows {
                let x = side * (4.6 + 3.7 * i as f64) + wx + self.rng.between(-0.3, 0.3);
                for y in [0.5 * hy, -0.32 * hy] {
                    if y < 0. && (i + usize::from(side > 0.)) % 2 == 1 {
                        continue;
                    }
                    let look = if y > 0. { front } else { front + 180. };
                    let yaw = look + self.rng.between(-7., 7.);
                    let p = at(x, y);
                    if self.stand("stall", p, yaw, [2.7, 2.], 0.4) {
                        self.want("stalls", "", Ok(()));
                        // Supplies behind the counter.
                        let d = heading((look - 90.).to_radians());
                        let what = self.rng.pick("crate/barrel/sack/crate/barrel");
                        let q = add(add(p, -1.65, d), self.rng.between(-0.8, 0.8), left(d));
                        let yaw = self.rng.between(-40., 40.);
                        self.stand(what, q, yaw, [0.8, 0.8], 0.2);
                    }
                }
            }
        }
        let cart = self.rng.between(-0.3, 0.3) * hx;
        for x in [cart, -0.85 * hx, 0.85 * hx] {
            if self.stand("cart", at(x, 0.78 * hy), front + 80., [1.8, 3.6], 0.3) {
                break;
            }
        }
        for (x, y) in [(-0.93, -0.8), (0.93, -0.8), (0.93, 0.85), (-0.93, 0.85)] {
            let p = at(x * hx, y * hy);
            let to = sub(b.mid, p);
            if self.stand("lantern_post", p, facing(to), [0.5, 0.9], 0.2) {
                self.lamps += 1;
            }
        }
        for (x, y) in [
            (-0.35, 0.9),
            (0.4, 0.9),
            (-0.92, 0.2),
            (0.92, 0.1),
            (0.1, 0.9),
        ] {
            let p = at(x * hx, y * hy);
            let side = x.abs() > 0.9;
            let look = if side {
                facing(sub(at(0., y * hy), p))
            } else {
                front
            };
            self.stand("bench", p, look, [1.6, 0.6], 0.3);
        }
    }

    /// Signs and tools before the houses of the trades.
    fn trades(&mut self) {
        // Houses of a town keep their things on the pavement.
        let edge = if self.ask.town { -SIDE } else { 0.1 };
        let bays = self.ask.bays();
        for h in &self.plan.houses {
            let (out, side) = (h.out(), left(h.out()));
            let [x0, x1, ..] = h.design.bounds();
            let back = far(h.door, h.street);
            if let Some(sign) = h.usage.sign() {
                for k in [1.9, -1.9, 2.8, -2.8] {
                    // The arm reaches over the street, so both ways see it.
                    let reach = (back - 2.4).min(1.6).max(0.7 + 1.5 * bays);
                    let p = add(add(h.door, reach, out), k, side);
                    if self.stand(sign, p, angle(out), [1.2, 0.4], -2.) {
                        break;
                    }
                }
            }
            // `side` runs from +x to -x of the house.
            let along = |x: f64, y: f64| add(add(h.door, y + bays, out), -x, side);
            let wall = facing(out);
            // A leaf may open flat to the wall, nobody gets past it otherwise.
            let clear = |x: f64, wide: f64| {
                let far = x.abs().max(2.45 + 0.5 * wide);
                let end = if x < 0. { -x0 } else { x1 };
                (far + 0.5 * wide < end + 0.2).then(|| far * x.signum())
            };
            match h.usage {
                Use::Inn => {
                    for x in [x0 + 2.2, x1 - 2.2]
                        .into_iter()
                        .filter_map(|x| clear(x, 1.6))
                    {
                        self.stand("bench", along(x, 0.45), wall, [1.6, 0.6], edge);
                    }
                    self.stand("barrel", along(x1 - 0.9, 0.5), 20., [0.8, 0.8], edge);
                }
                Use::Smithy => {
                    self.stand("woodpile", along(x1 - 1.6, 0.45), wall, [2.1, 0.7], edge);
                    self.stand("barrel", along(x0 + 1., 0.5), 70., [0.8, 0.8], edge);
                }
                Use::Bakery | Use::Store => {
                    self.stand("sack", along(x0 + 1.4, 0.4), wall, [0.7, 0.7], edge);
                    self.stand("crate", along(x1 - 1.3, 0.5), wall + 8., [0.8, 0.8], edge);
                }
                Use::Home if self.rng.unit() < 0.55 => {
                    let what = self.rng.pick("bench/barrel/woodpile/bench/crate");
                    let size = match what {
                        "woodpile" => [2.1, 0.7],
                        "bench" => [1.6, 0.6],
                        _ => [0.8, 0.8],
                    };
                    let x = if self.rng.unit() < 0.5 {
                        x0 + 1.7
                    } else {
                        x1 - 1.7
                    };
                    if let Some(x) = clear(x, size[0]) {
                        self.stand(what, along(x, 0.45), wall, size, edge);
                    }
                }
                _ => {}
            }
        }
    }

    /// Something to turn around where a lane ends before a wall.
    fn ends(&mut self) {
        let plan = self.plan;
        for (i, s) in plan
            .streets
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.main && !s.country && !s.given)
        {
            let [.., from, end] = s.line[..] else {
                continue;
            };
            let others = plan.streets.iter().enumerate().filter(|(j, _)| *j != i);
            let mut near = others.flat_map(|(_, o)| o.line.windows(2));
            if near.any(|w| off_line(end, w[0], w[1]) < 6.) {
                continue;
            }
            let d = sub(end, from).map(|v| v / far(end, from).max(1e-9));
            let turn = angle(d) + 90.;
            let all: [(&str, Flat); 3] = [
                ("well", [2.4, 2.2]),
                ("cart", [1.8, 3.6]),
                ("trough", [2., 0.8]),
            ];
            for k in 0..3 {
                let (what, size) = all[(i + k) % 3];
                let p = add(end, 0.5 * size[1] + 0.9 + 0.5 * s.width, d);
                if self.stand(what, p, turn, size, 0.) {
                    break;
                }
            }
        }
    }

    /// Rows of graves on both sides of a path.
    fn graves(&mut self) {
        let all = self.plan.houses.iter().filter_map(|h| h.graves).count();
        self.closed.drain(..all);
        for h in &self.plan.houses {
            let Some(g) = h.graves else { continue };
            self.want("graveyard", "", Ok(()));
            self.say("# Graveyard");
            let site = self.name("Graveyard");
            let [hx, hy] = g.half;
            self.say(&format!(
                "site {site} graveyard {} {},{} yaw={}",
                show(g.mid),
                tidy(2. * hx),
                tidy(2. * hy),
                tidy(g.yaw())
            ));
            if self.ways > 0 {
                self.ways -= 1;
                let bays = self.ask.bays();
                let line = [g.at(0., -hy - 1.5 + bays), g.at(0., 0.), g.at(0., hy - 1.2)].map(show);
                self.say(&format!(
                    "path {} width=1.5 kind=flagstones wear=.6",
                    line.join(" ")
                ));
            }
            // The path opens a gate.
            let line = g.wider(-0.3).corners().map(show).join(" ");
            self.say(&format!(
                "barrier {line} close=true kind=fieldstone height=1"
            ));
            let rows = ((2. * hy - 1.5) / 3.1) as usize;
            let cols = ((hx - 1.4) / 1.75) as usize;
            for j in 0..rows {
                let y = -hy + 2.2 + 3.1 * j as f64;
                for side in [-1., 1.] {
                    for i in 0..cols {
                        if self.rng.unit() < 0.14 {
                            continue;
                        }
                        let x = side * (1.75 + 1.75 * i as f64) + self.rng.between(-0.12, 0.12);
                        let y = y + self.rng.between(-0.12, 0.12);
                        let yaw = g.yaw() + self.rng.between(-4., 4.);
                        if self.stand("gravestone", g.at(x, y), yaw, [0.85, 2.2], 0.4) {
                            self.want("graves", "", Ok(()));
                        }
                    }
                }
            }
        }
    }

    fn lights(&mut self) {
        let town = self.ask.town;
        self.say("# Lanterns along the streets");
        for s in &self.plan.streets {
            if !s.main && !town {
                continue;
            }
            let step = if s.main { 24. } else { 34. };
            let mut t = if s.main { 8. } else { 16. };
            let mut side = 1.;
            while t < s.used - 4. {
                if self.lamps >= 60 {
                    return;
                }
                for (dt, k) in [
                    (0., side),
                    (0., -side),
                    (3., side),
                    (-3., -side),
                    (6., side),
                ] {
                    if t + dt > s.used {
                        continue;
                    }
                    let (p, d) = along(&s.line, t + dt);
                    let out = left(d).map(|v| k * v);
                    // On the grass beside a lane, on the pavement of a town.
                    let (off, edge) = if town { (-0.6, -SIDE) } else { (0.65, 0.1) };
                    let at = add(p, 0.5 * s.width + off, out);
                    let look = facing(out.map(|v| -v));
                    if self.stand("lantern_post", at, look, [0.4, 0.8], edge) {
                        self.lamps += 1;
                        side = -k;
                        break;
                    }
                }
                t += step;
            }
        }
    }

    /// The yard of a house, narrower where a way needs the ground.
    fn yard(&self, h: &House) -> Option<Block> {
        let mut y = h.yard?;
        // The way from a church to its graves stays wide enough.
        let ways: Vec<_> = (self.plan.houses.iter())
            .filter_map(|h| h.graves)
            .map(|g| Block::new(g.mid, g.dir, [-1.6, 1.6, -g.half[1] - 3., 0.]))
            .collect();
        while y.half[0] > 3. && ways.iter().any(|w| w.meets(&y)) {
            y.half[0] -= 0.5;
        }
        Some(y)
    }
    /// Gardens and farmyards behind the houses.
    fn yards(&mut self) {
        self.say("# Gardens and yards");
        self.closed.clear();
        let mut n = 0;
        for h in &self.plan.houses {
            let home = h.usage == Use::Home;
            let Some(y) = self.yard(h) else {
                // In a town many have none.
                if home && !self.ask.town {
                    let at = show(h.at);
                    self.want("gardens", &at, Err("no free ground behind this house"));
                }
                continue;
            };
            if home {
                self.want("gardens", "", Ok(()));
            }
            n += 1;
            let farm = matches!(h.usage, Use::Farm | Use::Barn);
            let kind = match h.usage {
                Use::Farm => "farm",
                Use::Home => "garden",
                _ => "yard",
            };
            let site = self.name(&format!("Yard{n}"));
            let [hx, hy] = y.half;
            self.say(&format!(
                "site {site} {kind} {} {},{} yaw={}",
                show(y.mid),
                tidy(2. * hx),
                tidy(2. * hy),
                tidy(y.yaw())
            ));
            let yaw = y.yaw();
            let (inside, gate) = self.fence(&y, farm);
            let mut things = self.trunks.clone();
            things.retain(|t| t.meets(&inside));
            let list: &[(&str, Flat)] = if farm {
                &[
                    ("haystack", [3., 3.]),
                    ("cart", [1.8, 3.6]),
                    ("trough", [2., 0.8]),
                    ("woodpile", [2.1, 0.7]),
                    ("haystack", [3., 3.]),
                    ("barrel", [0.8, 0.8]),
                    ("sack", [0.7, 0.7]),
                    ("crate", [0.9, 0.9]),
                    ("sack", [0.7, 0.7]),
                ]
            } else {
                &[
                    ("privy", [1.4, 1.6]),
                    ("clothesline", [3.8, 1.]),
                    ("woodpile", [2.1, 0.7]),
                    ("beehive", [0.7, 0.7]),
                    ("beehive", [0.7, 0.7]),
                    ("barrel", [0.8, 0.8]),
                    ("bench", [1.6, 0.6]),
                    ("crate", [0.9, 0.9]),
                ]
            };
            for (what, size) in list {
                if !farm && self.rng.unit() < 0.25 {
                    continue;
                }
                for _ in 0..4 {
                    let x = self.rng.between(-1., 1.) * (hx - 0.6 * size[0]).max(0.);
                    // Small houses stand at the far end.
                    let back = if *what == "privy" { 0.7 } else { -0.8 };
                    let v = self.rng.between(back, 0.95) * (hy - 0.6 * size[1]).max(0.);
                    let turn = self.rng.between(-10., 10.);
                    let (at, turn) = (y.at(x, v), yaw + turn);
                    if !self.fits(at, turn, *size, 0.6) {
                        continue;
                    }
                    // Better none than one that closes the yard.
                    things.push(spot(at, turn, *size));
                    if passable(&inside, gate, &things) {
                        self.stand(what, at, turn, *size, 0.6);
                    } else {
                        things.pop();
                    }
                    break;
                }
            }
        }
    }

    /// Three sides around a yard, the house is the fourth. Gives the ground
    /// inside and the middle of the gate.
    fn fence(&mut self, y: &Block, farm: bool) -> (Block, Flat) {
        // Neighbours build alike, and whole panels let them share pieces.
        let few = [
            "wattle/planks",
            "rails/wattle",
            "planks/rails",
            "wattle/hedge",
        ];
        let many = if self.ask.houses > 12 { 3 } else { 4 };
        let few = few[seed(&self.ask.name, self.ask.seed.unwrap_or(1)) as usize % many];
        let kind = match (farm, self.ask.town) {
            (true, _) => "rails",
            (_, true) => "planks",
            _ => self.rng.pick(few),
        };
        let panel = match kind {
            "rails" => 2.4,
            "wattle" => 1.8,
            _ => 2.,
        };
        let whole = |long: f64| (long / panel + 0.01).floor().max(1.) * panel;
        let z = y.half[1];
        let x = 0.5 * whole(2. * y.half[0]);
        let sides = whole(2. * z - 1.2);
        // A gate needs a side of 3.4 m.
        let far = (sides + 1.2).max(f64::min(3.5, 2. * z)) - z;
        let line = [[-x, -z], [-x, far], [x, far], [x, -z]].map(|[a, b]| show(y.at(a, b)));
        let side = if self.rng.unit() < 0.5 { -x } else { x };
        // The gate in the middle of a side, between whole panels.
        let before = whole(0.5 * sides).min(sides);
        let gate = y.at(side, before + 0.6 - z);
        let line = line.join(" ");
        for (mid, half) in [
            ([-x, 0.], [0.25, z]),
            ([x, 0.], [0.25, z]),
            ([0., far], [x, 0.25]),
        ] {
            self.full.push(Block {
                mid: y.at(mid[0], mid[1]),
                dir: y.dir,
                half,
            });
        }
        self.say(&format!(
            "barrier {line} kind={kind} gate={},1.2 crossing=none variants=2",
            show(gate)
        ));
        let inside = Block {
            mid: y.at(0., 0.5 * (far - z)),
            dir: y.dir,
            half: [x, 0.5 * (far + z)],
        };
        (inside, gate)
    }

    /// Marks keep enemies off this ground.
    fn ground(&mut self) {
        let ring = match &self.plan.wall {
            Some(wall) if self.ask.wall => wall.line.clone(),
            _ => self.plan.ring(6.),
        };
        if let Some(b) = Block::around(&ring) {
            self.say("# People live here in peace");
            self.say(&format!(
                "site {} village {} {},{} yaw={}",
                self.ask.name,
                show(b.mid),
                tidy(2. * b.half[0]),
                tidy(2. * b.half[1]),
                tidy(b.yaw())
            ));
        }
    }

    /// A town wall around everything, with gates over the streets.
    fn wall(&mut self) {
        if !self.ask.wall {
            return;
        }
        let Some(wall) = &self.plan.wall else {
            let why = "no line around the houses leaves room for its gates";
            self.want("wall", "", Err(why));
            return;
        };
        let ring = &wall.line;
        let map = self.map;
        let dry = |w: [Flat; 2]| {
            let n = (far(w[0], w[1]) / 4.).ceil() as usize;
            (0..=n).all(|i| {
                let p = add(w[0], i as f64 / n as f64, sub(w[1], w[0]));
                map.free(p, 2.5)
            })
        };
        let n = ring.len();
        if n < 3 || !(0..n).all(|i| dry([ring[i], ring[(i + 1) % n]])) {
            let why = "water, things or the edge of the ground lie in its way";
            self.want("wall", "", Err(why));
            return;
        }
        self.want("wall", "", Ok(()));
        self.say("# Around the place");
        let line: Vec<_> = ring.iter().map(|p| show(*p)).collect();
        let line = line.join(" ");
        if !self.ask.town {
            self.say(&format!("barrier {line} close=true kind=palisade"));
            return;
        }
        let gates = wall
            .gates
            .iter()
            .map(|g| format!("{},{}", show(g.at), tidy(g.wide)));
        let gates = gates.collect::<Vec<_>>().join("|");
        let towers: Vec<_> = wall.towers.iter().map(|p| show(*p)).collect();
        self.say(&format!(
            "barrier {line} close=true kind=town gate={gates} crossing=none towers={} variants=2",
            towers.join("|")
        ));
        wall.gates
            .iter()
            .for_each(|_| self.want("gates", "", Ok(())));
    }

    fn fields(&mut self) {
        let farms = self.plan.houses.iter().filter(|h| h.usage == Use::Farm);
        for i in 0..2 * farms.count() {
            let found = i < self.plan.fields.len();
            let why = "no free level ground around the farms";
            self.want("fields", "", found.then_some(()).ok_or(why));
        }
        let mut first = true;
        for (i, b) in self.plan.fields.iter().enumerate() {
            if first {
                self.say("# Fields");
                first = false;
            }
            let crops = match self.ask.town {
                true => [
                    "cabbage", "carrots", "tomatoes", "pumpkins", "cabbage", "flowers",
                ],
                _ => ["wheat", "cabbage", "wheat", "corn", "wheat", "pumpkins"],
            };
            let turn = (self.rng.unit() * 6.) as usize;
            let site = self.name(&format!("Field{}", i + 1));
            let size = b.half.map(|v| tidy(2. * v));
            let (at, yaw) = (show(b.mid), tidy(b.yaw()));
            self.say(&format!(
                "site {site} farm {at} {},{} yaw={yaw}",
                size[0], size[1]
            ));
            let crop = crops[(i + turn) % crops.len()];
            let less = if self.ask.houses > 30 {
                " detail=.5"
            } else {
                ""
            };
            self.say(&format!(
                "field {at} {},{} crop={crop} yaw={yaw}{less}",
                size[0], size[1]
            ));
            self.full.push(*b);
        }
    }

    /// Rows of small trees on open ground within the wall.
    fn orchards(&mut self) {
        for b in &self.plan.orchards {
            self.say("# Orchard");
            let count = b.half.map(|h| (2. * h / 5.).floor().max(1.));
            let step = [0, 1].map(|k| 2. * b.half[k] / count[k]);
            for i in 0..count[0] as usize {
                for j in 0..count[1] as usize {
                    let x = (i as f64 + 0.5) * step[0] - b.half[0] + self.rng.between(-0.4, 0.4);
                    let y = (j as f64 + 0.5) * step[1] - b.half[1] + self.rng.between(-0.4, 0.4);
                    let at = show(b.at(x, y));
                    let turn = tidy(self.rng.between(0., 360.));
                    let scale = tidy(self.rng.between(0.34, 0.44));
                    self.say(&format!("put linden {at} yaw={turn} scale={scale}"));
                }
            }
            self.full.push(*b);
        }
    }

    /// Beds and bushes behind the houses, hedgerows at the edge of the lanes.
    fn plants(&mut self) {
        self.say("# Beds and bushes");
        let plan = self.plan;
        for h in plan.houses.iter().filter(|h| h.usage != Use::Barn) {
            let Some(y) = h.yard else { continue };
            let [hx, hy] = y.half;
            // Beds side by side, the rest of the yard is grass.
            let beds = if hy > 3. { 3 } else { 2 };
            let side = if self.rng.unit() < 0.5 { 1. } else { -1. };
            for i in 0..beds {
                let size = [2.4, (1.3 * hy).min(6.)];
                let x = side * (hx - 1.6 - 3. * f64::from(i));
                if x.abs() > hx - 1.3 {
                    continue;
                }
                let b = Block {
                    mid: y.at(x, 0.25 * hy),
                    dir: y.dir,
                    half: size.map(|v| 0.5 * v),
                };
                if !self.room(&b, 0.4) || b.grid(0.8).iter().any(|p| self.paved(*p)) {
                    continue;
                }
                self.full.push(b);
                let crop = self
                    .rng
                    .pick("cabbage/tomatoes/pumpkins/flowers/cabbage/carrots");
                self.say(&format!(
                    "field {} {},{} crop={crop} yaw={}",
                    show(b.mid),
                    tidy(size[0]),
                    tidy(size[1]),
                    tidy(b.yaw())
                ));
            }
            for _ in 0..3 {
                let what = self.rng.pick("berry_bush/bush/flower_bush/berry_bush");
                let (x, v) = (self.rng.between(-0.9, 0.9), self.rng.between(-0.6, 0.95));
                let turn = self.rng.between(0., 360.);
                self.stand(what, y.at(x * hx, v * hy), turn, [1.3, 1.3], 0.4);
            }
        }
        // Flowers beside the doors.
        for h in &plan.houses {
            let side = left(h.out());
            for k in [-1., 1.] {
                if self.rng.unit() < 0.45 {
                    let p = add(add(h.door, 0.75, h.out()), k * 2.2, side);
                    let turn = self.rng.between(0., 360.);
                    let what = self.rng.pick("flower/flower_bush/flower");
                    self.stand(what, p, turn, [0.8, 0.8], 0.1);
                }
            }
        }
        if self.ask.town {
            return;
        }
        for s in &plan.streets {
            let mut t = self.rng.between(4., 14.);
            while t < s.used {
                let (p, d) = along(&s.line, t);
                let k = if self.rng.unit() < 0.5 { 1. } else { -1. };
                let out = 0.5 * s.width + self.rng.between(1.1, 2.6);
                let what = self.rng.pick("bush/berry_bush/bush/fern");
                let turn = self.rng.between(0., 360.);
                self.stand(what, add(p, k * out, left(d)), turn, [1.3, 1.3], 0.3);
                t += self.rng.between(7., 17.);
            }
        }
    }

    /// Whether a crown of this radius stays off all roofs.
    fn airy(&self, p: Flat, crown: f64) -> bool {
        let clear = |h: &House| h.rooms.iter().all(|r| r.off(p) > crown);
        self.plan.houses.iter().all(clear)
    }
    /// Trees in the gardens and at the edge of the streets.
    fn green(&mut self) {
        self.say("# Trees");
        // An old tree on the place, people sit below it.
        if let Some(m) = self.plan.market.as_ref().filter(|_| !self.ask.town) {
            let [hx, hy] = m.block.half;
            let what = self.rng.pick("linden/oak_tree");
            let corners = [(0.72, 0.55), (-0.72, 0.55), (0.72, -0.55), (-0.72, -0.55)];
            let mut spots = corners.map(|(x, y)| m.block.at(x * hx, y * hy));
            let k = (self.rng.unit() * 4.) as usize;
            spots.rotate_left(k.min(3));
            for p in spots {
                let turn = self.rng.between(0., 360.);
                let what = if self.airy(p, 5.5) { what } else { "birch" };
                if self.airy(p, 3.5) && self.stand(what, p, turn, [2.2; 2], 0.2) {
                    break;
                }
            }
        }
        let (mut spots, mut yards) = (vec![], vec![]);
        for h in &self.plan.houses {
            if let Some(y) = self.yard(h) {
                yards.push(y);
                let [hx, hy] = y.half;
                let x = self.rng.between(-0.7, 0.7) * hx;
                let side = (hx - FENCE[0] - 1.45).max(0.);
                let back = hy - FENCE[1] - 1.45;
                spots.push(y.at(x.clamp(-side, side), back.min(0.6 * hy)));
            }
        }
        // Roots need room on both sides of a fence.
        let fenced = |p: Flat, room: f64| {
            yards.iter().any(|y| {
                let half = [0, 1].map(|k| y.half[k] - FENCE[k] - room);
                let within = half.iter().all(|v| *v >= 0.) && Block { half, ..*y }.off(p) <= 0.;
                y.off(p) < room && !within
            })
        };
        for s in &self.plan.streets {
            let mut t = self.rng.between(6., 18.);
            while t < s.used {
                let (p, d) = along(&s.line, t);
                let k = if self.rng.unit() < 0.5 { 1. } else { -1. };
                let far = self.rng.between(2.6, 7.);
                spots.push(add(p, k * (0.5 * s.width + far), left(d)));
                t += self.rng.between(16., 30.);
            }
        }
        for p in spots {
            let scale = self.rng.between(0.75, 1.2);
            let yaw = self.rng.between(0., 360.);
            let b = Block {
                mid: p,
                dir: [1., 0.],
                half: [1.9 * scale; 2],
            };
            if !self.room(&b, 0.) || !self.airy(p, 3.5 * scale) || fenced(p, 1.2 * scale) {
                continue;
            }
            self.full.push(b);
            self.trunks.push(b.wider(-1.6 * scale));
            // Willows where water is close, and here and there one more.
            let wet = !self.map.dry(p, 14.);
            let hang = self.rng.unit() < 0.15 || wet;
            let what = if hang && self.airy(p, 5.2 * scale) {
                "willow"
            } else if self.airy(p, 6. * scale) {
                self.rng.pick("birch/linden/beech/oak_tree")
            } else {
                "birch"
            };
            self.say(&format!(
                "put {what} {} yaw={} scale={} snap=true",
                show(p),
                yaw.round(),
                tidy(scale)
            ));
        }
    }

    /// Someone who walks up the main street.
    fn camera(&mut self) {
        let s = &self.plan.streets[0];
        let goal = (self.plan.market.as_ref()).map_or(self.plan.middle, |m| m.block.mid);
        let n = s.used as usize;
        let near = (0..=n)
            .map(|t| t as f64)
            .min_by(|a, b| {
                let d = |t: f64| far(along(&s.line, t).0, goal);
                d(*a).total_cmp(&d(*b))
            })
            .unwrap_or(0.);
        let back = if near > 0.5 * s.used {
            near - 34.
        } else {
            near + 34.
        };
        let eye = along(&s.line, back.clamp(1., (s.used - 1.).max(1.))).0;
        let aim = along(&s.line, near).0;
        let z = |p: Flat, up: f64| tidy(self.map.height(p) + up);
        let (a, b) = (z(eye, 1.7), z(aim, 2.2));
        self.say("# Up the main street at eye height");
        self.say(&format!(
            "camera {},{a} {},{b} fov=60",
            show(eye),
            show(aim)
        ));
    }
}
