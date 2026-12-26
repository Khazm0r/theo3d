//! What lies on a shelf: which things belong into a kind of room, how they
//! share a board, and the things that only some rooms need.
use super::*;

/// What a shelf holds, one number for each kind of room.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super::super) enum Hold {
    /// A bit of all, as on a shelf that a script places itself.
    Mixed,
    Books,
    Food,
    Stores,
    Tools,
    Linen,
}
/// Copies of a shelf that hold the same kind of things.
pub(in super::super::super) const COPIES: usize = 4;
impl Hold {
    const ALL: [Self; 6] = [
        Self::Mixed,
        Self::Books,
        Self::Food,
        Self::Stores,
        Self::Tools,
        Self::Linen,
    ];
    /// Its place in the list above, to write it down.
    pub fn number(self) -> u8 {
        self as u8
    }
    pub fn numbered(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n)).copied()
    }
    /// Number of the first copy. Those from 20 on are forms of a station.
    const fn first(self) -> usize {
        match self {
            Self::Mixed => 0,
            Self::Books => 4,
            Self::Food => 8,
            Self::Stores => 12,
            Self::Tools => 16,
            Self::Linen => 40,
        }
    }
    /// What the shelves of a room hold.
    pub fn of(kind: &str) -> Self {
        match kind {
            "study" | "library" => Self::Books,
            "kitchen" | "tavern" | "dining" => Self::Food,
            "store" => Self::Stores,
            "workshop" => Self::Tools,
            "bedroom" | "dormitory" => Self::Linen,
            _ => Self::Mixed,
        }
    }
    pub fn variant(self, copy: usize) -> usize {
        self.first() + copy % COPIES
    }
    pub fn read(variant: usize) -> Self {
        let own = |h: &&Self| (h.first()..h.first() + COPIES).contains(&variant);
        *Self::ALL.iter().find(own).unwrap_or(&Self::Mixed)
    }
}

/// Things for one copy, in no order. Each copy has a main thing of its own, so
/// that two shelves side by side differ at first sight.
fn list(hold: Hold, style: &str, copy: usize) -> &'static str {
    let modern = matches!(style, "industrial" | "station");
    let all: [&str; COPIES] = match hold {
        // The usual things come first.
        Hold::Mixed if style == "station" => [
            "",
            "tote canister2 roll cells4",
            "tote cells5 canister3 tote",
            "roll case tote canister1",
        ],
        Hold::Mixed if modern => [
            "",
            "binders5 rope tote mallets2",
            "tote cans2 binders4 pile2",
            "rope tote carton trays",
        ],
        Hold::Mixed => [
            "",
            "sacks2 bottles3 pile2 basket",
            "rope keg cloths3 lean4",
            "scrollpot loaves2 sacks1 bottles4",
        ],
        Hold::Books if modern => [
            "binders7 binders5 drawers binders8 trays binders4 carton binders6",
            "books6 binders5 pile3 trays lean5 binders6 tote books4",
            "carton trays binders6 tote carton binders3 pile4 trays",
            "drawers binders4 lean4 binders7 pile2 drawers tote books5",
        ],
        Hold::Books => [
            "books8 lean6 books7 pile3 books6 lean5 books9 bowls1",
            "scrolls6 scrollpot scrolls9 books4 scrolls3 pile2 books5 lean4",
            "pile4 books4 pile3 lean4 pile5 box pile2 books3",
            "books6 box lean5 scrolls6 jar7 books5 pile3 scrollpot",
        ],
        Hold::Food if modern => [
            "plates7 mugs3 plates5 bowls4 mugs4 cans2 bowls3 crock",
            "cans3 carton cans2 bottles4 tote cans3 carton cans1",
            "bottles5 bowls3 cans2 bottles3 mugs3 basket bottles4 cans2",
            "tote plates4 carton mugs3 cans3 loaves2 crock bowls2",
        ],
        Hold::Food => [
            "plates7 bowls4 mugs3 plates5 jar8 bowls3 mugs4 crock",
            "crock jar8 basket crock8 jar7 sacks1 crock flask8",
            "loaves3 basket cheese2 bowls3 loaves2 basket cheese1 jar7",
            "bottles4 mugs3 sacks2 keg plates4 bottles3 crock cloths2",
        ],
        Hold::Stores if modern => [
            "carton tote carton cans3 carton carton rope",
            "drawers cans2 rope toolbox tote drawers cans3 carton",
            "tote cans3 tote tin2 bottles4 tote cans2",
            "cans3 tin3 rope toolbox bottles5 tote keg",
        ],
        Hold::Stores => [
            "jar crock jar8 crock8 jar7 crock jar8 sacks1",
            "wine6 keg bottles5 wine3 keg flask8 wine6 bottles3",
            "box sacks2 basket box rope sacks3 basket box",
            "cheese2 crock keg basket jar8 loaves2 cheese3 wine3",
        ],
        Hold::Tools if modern => [
            "toolbox drawers plane toolbox cans2 mallets2 drawers",
            "drawers rope cans3 caddy tote drawers mallets3",
            "tote carton toolbox rope cans2 tote plane",
            "caddy mallets3 cans3 plane toolbox rope tin2",
        ],
        Hold::Tools => [
            "caddy plane mallets2 box plane caddy crock8",
            "rope mallets3 box rope basket caddy sacks1",
            "box caddy crock box mallets2 basket plane",
            "plane jar7 rope caddy bottles3 mallets3 roll",
        ],
        Hold::Linen if modern => [
            "cloths4 pillows2 cloths3 roll carton cloths5",
            "boots roll tote cloths3 boots books4 cloths2",
            "carton cloths3 roll tote pillows1 mugs1",
            "roll cloths5 pillows1 boots roll carton lean4",
        ],
        Hold::Linen => [
            "cloths4 pillows2 cloths3 cloths5 box cloths4",
            "roll basket pillows1 roll cloths3 boots bowls1",
            "box boots cloths3 box pile2 jar7 cloths5",
            "pillows2 roll cloths5 boots basket roll lean4",
        ],
    };
    all[copy % COPIES]
}
/// Things that only shelves of one style hold, one for each copy.
fn marks(hold: Hold, style: &str, copy: usize) -> &'static str {
    let all: [&str; COPIES] = match (style, hold) {
        ("elven", Hold::Mixed | Hold::Tools) => ["", "plant", "plant", "flask8"],
        ("elven", _) => ["plant", "flask8", "plant", "plant"],
        ("dwarven", Hold::Books) => ["tablet", "geode", "tablet", "ingots3"],
        ("dwarven", Hold::Stores | Hold::Tools) => ["ingots3", "ingots6", "geode", "ingots5"],
        ("nordic", Hold::Food) => ["horn", "", "horn", ""],
        ("nordic", Hold::Linen | Hold::Tools) => ["shield", "horn", "", "shield"],
        ("underworld", Hold::Books) => ["skull", "flask9", "skull shards", "shards"],
        ("underworld", Hold::Linen) => ["skull", "", "shards", "skull"],
        ("underworld", Hold::Food | Hold::Stores | Hold::Tools) => {
            ["flask9", "skull", "flask8 shards", "skull"]
        }
        ("temple", Hold::Food | Hold::Stores) => ["urn9", "urn8", "", "urn10"],
        _ => [""; COPIES],
    };
    all[copy % COPIES]
}

fn shuffle<T>(rng: &mut Rng, all: &mut [T]) {
    for i in (1..all.len()).rev() {
        all.swap(i, (rng.unit() * (i + 1) as f64) as usize);
    }
}
/// The name of a thing and how many of it.
pub(super) fn split(name: &str) -> (&str, usize) {
    let at = name.find(|c: char| c.is_ascii_digit());
    let (name, n) = name.split_at(at.unwrap_or(name.len()));
    (name, n.parse().unwrap_or(1))
}

/// The boards of a shelf with things that fit its room. `plan` is what the
/// style usually holds.
pub(super) fn mixed(g: &mut Good, bays: &[Bay], plan: &[&str]) -> String {
    let (hold, copy) = (Hold::read(g.variant), g.variant % COPIES);
    let usual = plan.join(" ");
    let own = if hold == Hold::Mixed { &usual } else { "" };
    let names = [own, list(hold, g.style, copy), marks(hold, g.style, copy)];
    let names = names.iter().flat_map(|s| s.split_whitespace());
    let mut deck: Vec<_> = names.filter(|name| *name != ".").collect();
    shuffle(&mut g.rng, &mut deck);
    // One board is packed, another one almost empty.
    let mut fill: Vec<f64> = vec![0.92, 0.8, 0.68, 0.45, 0.74];
    fill.truncate(bays.len().max(1));
    shuffle(&mut g.rng, &mut fill);
    let mut next = deck.iter().cycle();
    let mut s = String::new();
    let mut parts = 0;
    for (i, (bay, fill)) in bays.iter().zip(fill.iter().cycle()).enumerate() {
        let most = g.load * (i + 1) / bays.len();
        let wide = bay.x[1] - bay.x[0];
        let mut row = vec![];
        let mut used = 0.;
        for _ in 0..7 {
            let (name, n) = split(next.next().unwrap());
            let (text, w) = item(g, name, n, bay.room);
            let (text, w, off) = askew(g, name, text, w);
            let n = text.lines().count();
            if used + w < (fill + 0.08).min(0.97) * wide && parts + n <= most {
                parts += n;
                used += w;
                row.push((text, w, off));
            }
            if used > (fill - 0.14) * wide {
                break;
            }
        }
        // Things stand in groups, what is left is mostly one gap.
        let mut gaps: Vec<_> = (0..=row.len()).map(|_| g.rng.between(0.02, 0.3)).collect();
        let k = (g.rng.unit() * gaps.len() as f64) as usize;
        gaps[k] += g.rng.between(0.5, 1.6);
        let sum: f64 = gaps.iter().sum();
        let mut x = bay.x[0];
        for ((text, w, [u, v]), gap) in row.into_iter().zip(gaps) {
            x += (wide - used) * gap / sum;
            // They stand a hair in the wood, so that they touch it.
            s += &moved(&text, [x + u, bay.y + v, bay.z - 0.0008]);
            x += w;
        }
    }
    g.load = parts;
    s
}
/// Someone put a box back without care. Its text, its width and how far it
/// moves for that.
fn askew(g: &mut Good, name: &str, text: String, w: f64) -> (String, f64, Flat) {
    let deep = match name {
        "box" | "basket" | "caddy" => 0.19,
        "cloths" | "plane" => 0.17,
        _ => return (text, w, [0.; 2]),
    };
    if g.rng.unit() < 0.4 {
        return (text, w, [0.; 2]);
    }
    let a = g.rng.between(-9., 9.);
    let (sin, cos) = libm::sincos(f64::to_radians(a));
    let wide = if name == "basket" {
        w
    } else {
        w * cos + deep * sin.abs()
    };
    // The turn is one around the left end.
    let off = [0.5 * (wide - w * cos), -0.5 * w * sin];
    (with(&text, &format!("rot=0,0,{}", neat(a))), wide, off)
}

/// Leather and pale glaze look alike in all styles.
pub(super) fn leather(g: &mut Good) -> String {
    let look = "7a4f2c detail=stone frequency=9 contrast=.3 bump=.04 rough=.6";
    g.common("Leather", look)
}
pub(super) fn cream(g: &mut Good) -> String {
    let look = "c8b893 detail=stone frequency=4 contrast=.25 bump=.02 rough=.45 smooth=40";
    g.common("Cream", look)
}
/// Things of kitchens, cellars, workshops, bedrooms and offices, as `item`.
pub(super) fn more(g: &mut Good, name: &str, n: usize, room: f64) -> (String, f64) {
    let q = g.q;
    let [wood, board, frame, metal, cloth] = mats(g, ["Wood", "Board", "Frame", "Metal", "Cloth"]);
    let round = q.pick(6, 9, 16);
    // How much smaller a thing is that would be this high.
    let fit = |h: f64| (0.94 * room / h).min(1.);
    let mut s = String::new();
    let w = match name {
        "plates" => {
            let mat = match g.style {
                "temple" | "desert" => metal,
                "nordic" => wood,
                "elven" => frame,
                "station" | "industrial" => cream(g),
                _ if g.rng.unit() < 0.5 => cream(g),
                _ => clay(g),
            };
            let r = g.rng.between(0.086, 0.104);
            let mut line = vec![[0.01, 0.], [0.6 * r, 0.]];
            let mut z = 0.;
            for _ in 0..n {
                line.extend([[r, z + 0.017], [r, z + 0.021], [0.86 * r, z + 0.0165]]);
                z += 0.0135;
            }
            line.extend([[0.6 * r, z - 0.006], [0.01, z - 0.007]]);
            // The rims of a stack are what one sees of it.
            let line: Vec<_> = line[1..line.len() - 1]
                .iter()
                .map(|p| [p[0], p[1], 0.])
                .collect();
            let sides = q.pick(6, 10, 18);
            s += &vessel(&mat, [r, 0., 0.], &line, sides, 0, 0.);
            2. * r
        }
        "bottles" => {
            let glass = glass(g);
            let clay = clay(g);
            let mut x = 0.;
            for _ in 0..n {
                let k = g.rng.between(0.8, 1.) * fit(0.285);
                let r = 0.036 * k;
                let c = [x + r, g.rng.between(-0.035, 0.03), 0.];
                let line = [
                    [0.01, 0.],
                    [0.032, 0.],
                    [0.036, 0.008],
                    [0.036, 0.145],
                    [0.028, 0.172],
                    [0.0135, 0.195],
                    [0.012, 0.25],
                    [0.017, 0.254],
                    [0.017, 0.266],
                    [0.01, 0.266],
                ]
                .map(|[r, z]| [k * r, k * z]);
                let mat = if g.rng.unit() < 0.3 { &clay } else { &glass };
                s += &pot(q, mat, c, &line);
                let cork = [[0., 0.255, 0.011], [0., 0.282, 0.012]]
                    .map(|[_, z, r]| [c[0], c[1], k * z, k * r]);
                s += &tube(&board, &cork, q.pick(4, 5, 8));
                x += 2. * r + g.rng.between(0.002, 0.012);
            }
            x
        }
        "wine" => {
            // Bottles lie on each other with their necks to the front.
            let glass = glass(g);
            let r = 0.037;
            let wide = if n > 3 { 3 } else { 2 };
            let (mut count, mut left, mut row) = (wide, n, 0);
            while left > 0 && count > 0 {
                let z = r * (1. + q.pick(1.5, 1.58, 1.72) * row as f64);
                for i in 0..count.min(left) {
                    let x = 0.012 + r * (1. + row as f64 + 2. * i as f64);
                    let y = g.rng.between(-0.008, 0.008);
                    let line = [
                        [x, y + 0.108, z, 0.9 * r],
                        [x, y + 0.1, z, r],
                        [x, y - 0.03, z, r],
                        [x, y - 0.058, z, 0.4 * r],
                        [x, y - 0.1, z, 0.36 * r],
                    ];
                    s += &tube(&glass, &line[q.pick(1, 1, 0)..], q.pick(5, 7, 12));
                    let line = [[x, y - 0.098, z, 0.42 * r], [x, y - 0.109, z, 0.42 * r]];
                    s += &tube(&board, &line, q.pick(4, 5, 8));
                }
                left -= count.min(left);
                count -= 1;
                row += 1;
            }
            // Strips of wood keep them from rolling.
            let w = 0.024 + 2. * r * wide as f64;
            for x in [[0., 0.024], [w - 0.024, w]] {
                s += &block(&board, [x[0], -0.05, 0.], [x[1], 0.08, 0.02]);
            }
            w
        }
        "keg" => {
            let k = fit(0.2);
            let (r, z) = (0.088 * k, 0.106 * k);
            let l = 0.108;
            let line = [
                [0.86 * r, -l],
                [0.97 * r, -0.5 * l],
                [r, 0.],
                [0.97 * r, 0.5 * l],
                [0.86 * r, l],
            ]
            .map(|[r, y]| [0.096, y, z, r]);
            s += &tube(&wood, &line, round);
            for y in [-0.92 * l, -0.42 * l, 0.42 * l] {
                let r = r * if y < -0.8 * l { 0.9 } else { 0.99 };
                let line = [[0.096, y - 0.008, z, r], [0.096, y + 0.008, z, r + 0.001]];
                s += &tube(&metal, &line, round);
            }
            // The tap.
            let (y, z0) = (-l, z - 0.45 * r);
            s += &tube(
                &board,
                &[[0.096, y + 0.004, z0, 0.009], [0.096, y - 0.011, z0, 0.007]],
                q.pick(4, 5, 8),
            );
            for y in [-0.07, 0.056] {
                s += &block(&board, [0.028, y, 0.], [0.164, y + 0.024, 0.055 * k]);
            }
            0.192
        }
        "sacks" => {
            let linen = g.own("ShelfPaper", PAPER);
            let mut x = 0.;
            for _ in 0..n {
                let k = g.rng.between(0.82, 1.) * fit(0.2);
                let r = 0.074 * k;
                let c = [x + r, g.rng.between(-0.025, 0.025), 0.];
                let line = [
                    [0.054, 0., 0.],
                    [0.072, 0.022, 0.],
                    [0.07, 0.075, 0.],
                    [0.045, 0.125, 0.08],
                    [0.017, 0.145, 0.1],
                    [0.02, 0.152, 0.1],
                    [0.036, 0.186, 0.25],
                    [0.012, 0.176, 0.],
                ]
                .map(|[r, z, d]| [k * r, k * z, d]);
                s += &vessel(&linen, c, &line, q.pick(6, 8, 16), 8, 0.);
                let line = [[0.02, 0.143], [0.02, 0.154]].map(|[r, z]| [c[0], c[1], k * z, k * r]);
                s += &tube(&board, &line, q.pick(5, 6, 10));
                x += 2. * r + 0.004;
            }
            x
        }
        "cheese" => {
            let rind = g.common(
                "Cheese",
                "cf9d45 detail=stone frequency=7 contrast=.2 bump=.03 rough=.6 smooth=50",
            );
            let mut z = 0.;
            for i in 0..n {
                let r = 0.092 - 0.011 * i as f64;
                let h = g.rng.between(0.046, 0.06);
                let c = [0.094 + g.rng.between(-0.002, 0.002) * i as f64, 0., z];
                let line = [
                    [0.01, 0.],
                    [r - 0.01, 0.],
                    [r, 0.01],
                    [r, h - 0.01],
                    [r - 0.01, h],
                    [0.01, h],
                ];
                s += &pot(Quality::Hero, &rind, c, &line);
                z += h - 0.0006;
            }
            0.188
        }
        "loaves" => {
            let bread = g.own("ShelfBread", BREAD);
            let mut x = 0.;
            for _ in 0..n {
                let (r, l) = (g.rng.between(0.042, 0.052), g.rng.between(0.082, 0.11));
                let (y, h) = (g.rng.between(-0.006, 0.006), g.rng.between(0.036, 0.044));
                s += &format!(
                    "  orb {bread} {} {} sides={}\n",
                    show([x + r, y, 0.88 * h]),
                    show([r, l, h]),
                    q.pick(5, 8, 14)
                );
                x += 2. * r + 0.003;
            }
            x
        }
        "rope" => {
            let hemp = wicker(g);
            let r = 0.082;
            for i in 0..4 {
                let (x, y) = (g.rng.between(-0.002, 0.002), g.rng.between(-0.002, 0.002));
                s += &format!(
                    "  hoop {hemp} {} {} .0135 sides={}\n",
                    show([0.102 + x, y, 0.0092 + 0.0165 * f64::from(i)]),
                    neat(r - 0.001 * f64::from(i)),
                    q.pick(6, 10, 20)
                );
            }
            // Its end is wound around the coil.
            s += &tube(
                &hemp,
                &[
                    [0.05, -0.1, 0.02, 0.011],
                    [0.058, -0.09, 0.066, 0.011],
                    [0.072, -0.056, 0.078, 0.011],
                    [0.085, -0.036, 0.05, 0.011],
                ],
                q.pick(4, 5, 8),
            );
            0.204
        }
        "mallets" => {
            let k = fit(0.27);
            for i in 0..n {
                let c = [0.05 + 0.104 * i as f64, g.rng.between(-0.03, 0.03)];
                let iron = g.rng.unit() < 0.5;
                let [a, d, h] = if iron {
                    [0.026, 0.055, 0.046]
                } else {
                    [0.038, 0.06, 0.07]
                };
                let mat = if iron { &metal } else { &board };
                s += &soft(
                    q,
                    mat,
                    [c[0] - a, c[1] - d, 0.],
                    [c[0] + a, c[1] + d, h],
                    0.006,
                );
                let l = k * g.rng.between(0.22, 0.265);
                s += &tube(
                    &wood,
                    &[
                        [c[0], c[1], h - 0.004, 0.0125],
                        [c[0], c[1], 0.6 * l + 0.4 * h, 0.011],
                        [c[0], c[1], l, 0.0145],
                    ],
                    q.pick(4, 6, 10),
                );
            }
            0.104 * n as f64 - 0.004
        }
        "plane" => {
            let (w, d, h) = (0.25, 0.034, 0.056);
            s += &soft(q, &board, [0., -d, 0.], [w, d, h], 0.005);
            // Iron and wedge stand in its mouth, a grip behind them.
            for (mat, x, top, t) in [(&metal, 0.108, 0.05, 0.006), (&wood, 0.12, 0.036, 0.012)] {
                let ring = |y: f64| {
                    [
                        [x, h - 0.01],
                        [x + t, h - 0.01],
                        [x + t + 0.6 * top, h + top],
                        [x + 0.6 * top, h + top],
                    ]
                    .map(|[x, z]| [x, y, z])
                    .to_vec()
                };
                s += &loft(mat, &[ring(-0.022), ring(0.022)]);
            }
            let grip = [
                [0.215, 0., h - 0.006, 0.013],
                [0.208, 0., h + 0.03, 0.0115],
                [0.222, 0., h + 0.058, 0.012],
            ];
            s += &tube(&wood, &grip, q.pick(4, 6, 10));
            let knob = [[0.04, 0., h - 0.004, 0.009], [0.04, 0., h + 0.03, 0.016]];
            s += &tube(&wood, &knob, q.pick(4, 6, 10));
            w
        }
        "caddy" => {
            // An open box with a grip, tools stand in it.
            let (w, d, h) = (0.29, 0.085, 0.085);
            let up = 0.2 * fit(0.225);
            let t = 0.012;
            s += &block(&board, [0.004, -d + 0.004, 0.], [w - 0.004, d - 0.004, t]);
            for m in [-1., 1.] {
                let y = m * (d - 0.5 * t);
                let [a, b] = [y - 0.5 * t, y + 0.5 * t];
                s += &bar(&board, [0.003, a, 0.], [w - 0.003, b, h], 0.003);
                let x = if m < 0. { [0., t] } else { [w - t, w] };
                let line = [
                    [-d + 0.002, 0.],
                    [d - 0.002, 0.],
                    [d - 0.002, h],
                    [0.022, up],
                    [-0.022, up],
                    [-d + 0.002, h],
                ];
                s += &along(&board, &line, x, 0.);
            }
            let z = up - 0.02;
            let line = [[0.004, 0., z, 0.011], [w - 0.004, 0., z, 0.011]];
            s += &tube(&wood, &line, q.pick(4, 6, 10));
            for i in 0..4 {
                let x = 0.045 + 0.066 * f64::from(i);
                let m = if i % 2 == 0 { 1. } else { -1. };
                let l = (up + 0.02) * g.rng.between(0.8, 1.);
                let y = m * g.rng.between(0.036, 0.05);
                let line = [[x, y, 0.008, 0.006], [x, y, 0.6 * l, 0.0065]];
                s += &tube(&metal, &line, 4);
                let line = [[x, y, 0.58 * l, 0.012], [x, y, l, 0.0145]];
                s += &tube(&wood, &line, q.pick(4, 5, 8));
            }
            w
        }
        "pillows" => {
            let page = g.own("ShelfPaper", PAPER);
            let first = usize::from(g.rng.unit() < 0.5);
            let mut z = 0.;
            for i in 0..n {
                let h = g.rng.between(0.07, 0.085);
                let shy = g.rng.between(0., 0.01);
                let ring = |k: f64, z: f64| {
                    let (a, b, c) = (0.145 * k, 0.1 * k, 0.03 * k);
                    let x = 0.147 + shy;
                    [
                        [-a, -b + c],
                        [-a + c, -b],
                        [a - c, -b],
                        [a, -b + c],
                        [a, b - c],
                        [a - c, b],
                        [-a + c, b],
                        [-a, b - c],
                    ]
                    .map(|[u, v]| [x + u, v, z])
                    .to_vec()
                };
                let mut rings = vec![
                    ring(0.78, z),
                    ring(0.94, z + 0.2 * h),
                    ring(1., z + 0.5 * h),
                    ring(0.94, z + 0.8 * h),
                    ring(0.72, z + h),
                ];
                if q != Quality::Hero {
                    rings = vec![rings[0].clone(), rings[2].clone(), rings[4].clone()];
                }
                s += &loft([&page, &cloth][(i + first) % 2], &rings);
                z += h - 0.004;
            }
            0.304
        }
        "boots" => {
            let hide = leather(g);
            for i in 0..2 {
                let x = 0.042 + 0.088 * f64::from(i);
                let y = g.rng.between(0., 0.02);
                let h = 0.21 * fit(0.225);
                let line = [
                    [x, y + 0.045, h, 0.04],
                    [x, y + 0.045, 0.5 * h, 0.034],
                    [x, y + 0.036, 0.045, 0.037],
                    [x, y - 0.03, 0.036, 0.034],
                    [x, y - 0.09, 0.027, 0.025],
                ];
                s += &tube(&hide, &line, q.pick(5, 7, 14));
                let line = [[x, y + 0.045, h - 0.022, 0.0415], [x, y + 0.045, h, 0.044]];
                s += &tube(&board, &line, q.pick(5, 7, 14));
                s += &block(
                    &board,
                    [x - 0.026, y - 0.1, 0.],
                    [x + 0.026, y + 0.07, 0.013],
                );
            }
            0.176
        }
        "scrollpot" => {
            let page = g.own("ShelfPaper", PAPER);
            let mat = clay(g);
            let k = fit(0.29);
            let line = [
                [0.01, 0.],
                [0.05, 0.],
                [0.064, 0.02],
                [0.068, 0.09],
                [0.06, 0.135],
                [0.068, 0.15],
                [0.058, 0.15],
                [0.05, 0.12],
                [0.01, 0.115],
            ]
            .map(|[r, z]| [r, k * z]);
            s += &pot(q, &mat, [0.07, 0., 0.], &line);
            let turn = g.rng.between(0., TAU);
            for i in 0..4 {
                let (sn, c) = libm::sincos(turn + 0.25 * TAU * f64::from(i));
                let (r, l) = (0.0165, k * g.rng.between(0.2, 0.28));
                let p = |k: f64, z: f64| [0.07 + k * c, k * sn, z, r];
                s += &tube(&page, &[p(0.022, 0.1 * k), p(0.044, l)], q.pick(4, 6, 10));
            }
            0.14
        }
        "binders" => {
            let green = g.own("ShelfGreen", GREEN);
            let red = g.own("ShelfRed", RED);
            let page = g.own("ShelfPaper", PAPER);
            let covers = [&frame, &cloth, &red, &green];
            // Files of one year look the same.
            let main = (g.rng.unit() * 4.) as usize % 4;
            let d = 0.105;
            let slope = g.rng.unit() < 0.5 && n > 3;
            let h = 0.27_f64.min(room - 0.025);
            let mut x = 0.;
            for i in 0..n {
                let t = g.rng.between(0.042, 0.062);
                let mat = if g.rng.unit() < 0.7 {
                    covers[main]
                } else {
                    covers[(g.rng.unit() * 4.) as usize % 4]
                };
                let shy = g.rng.between(0., 0.01);
                let (sin, cos) = if slope && i + 1 == n {
                    libm::sincos(0.2)
                } else {
                    (0., 1.)
                };
                let at = x + h * sin;
                let ring = |[a, b]: Flat, [p, q]: Flat, w: f64| {
                    [[a, p], [b, p], [b, q], [a, q]]
                        .map(|[u, v]| [at + u * cos - w * sin, v + shy, u * sin + w * cos])
                        .to_vec()
                };
                let y = [-d, d - 0.012];
                s += &loft(mat, &[ring([0., t], y, 0.), ring([0., t], y, h)]);
                let (u, y) = ([0.16 * t, 0.84 * t], [-d - 0.0012, -d + 0.004]);
                s += &loft(&page, &[ring(u, y, 0.52 * h), ring(u, y, 0.86 * h)]);
                let u = [0.36 * t, 0.64 * t];
                s += &loft(&metal, &[ring(u, y, 0.14 * h), ring(u, y, 0.2 * h)]);
                x = at + t * cos + 0.0012;
            }
            x
        }
        "trays" => {
            // Letters in three trays above each other.
            let page = g.own("ShelfPaper", PAPER);
            let (w, d) = (0.25, 0.115);
            let up = 0.066 * fit(0.21);
            for i in 0..3 {
                let z = 0.004 + up * f64::from(i);
                s += &block(&frame, [0.004, -d, z], [w - 0.004, d - 0.01, z + 0.006]);
                let h = up * g.rng.between(0.12, 0.62);
                let e = g.rng.between(0.014, 0.03);
                s += &block(
                    &page,
                    [e, -d + 0.008, z + 0.005],
                    [e + 0.21, d - 0.02, z + 0.006 + h],
                );
            }
            for x in [0., w - 0.008] {
                for y in [-d + 0.02, d - 0.04] {
                    s += &block(&metal, [x, y, 0.], [x + 0.008, y + 0.012, 2.3 * up]);
                }
            }
            w
        }
        "tote" => {
            // A box of plastic with a rim, a lid or what is in it.
            let red = g.own("ShelfRed", RED);
            let page = g.own("ShelfPaper", PAPER);
            let mats = [&frame, &cloth, &metal, &red];
            let mat = mats[(g.rng.unit() * 4.) as usize % 4];
            let (w, d) = (g.rng.between(0.22, 0.32), 0.108);
            let h = g.rng.between(0.12, 0.19) * fit(0.21);
            let ring = |e: f64, z: f64| {
                [[e, -d + e], [w - e, -d + e], [w - e, d - e], [e, d - e]]
                    .map(|[x, y]| [x, y, z])
                    .to_vec()
            };
            s += &loft(mat, &[ring(0.016, 0.), ring(0.006, h)]);
            let shut = g.rng.unit() < 0.6;
            let lid = if shut && mat != &frame { &frame } else { mat };
            let top = if shut { h + 0.016 } else { h + 0.002 };
            s += &loft(lid, &[ring(0., h - 0.014), ring(0., top)]);
            if !shut {
                for i in 0..3 {
                    let x = 0.03 + (w - 0.1) * 0.5 * i as f64;
                    let up = g.rng.between(0.008, 0.02);
                    let mat = [&metal, &board, &page][i];
                    s += &block(mat, [x, -0.07, h - 0.01], [x + 0.045, 0.066, h + up]);
                }
            }
            s += &block(
                &page,
                [0.5 * w - 0.045, -d + 0.0045, 0.35 * h],
                [0.5 * w + 0.045, -d + 0.03, 0.68 * h],
            );
            w
        }
        "cans" => {
            // Tins with paper around them, some on top of others.
            let red = g.own("ShelfRed", RED);
            let green = g.own("ShelfGreen", GREEN);
            let cream = cream(g);
            let mats = [&red, &cream, &green];
            let kind = (g.rng.unit() * 3.) as usize;
            let (r, h) = (0.038, 0.1 * fit(0.21));
            let up = n.saturating_sub(1);
            for i in 0..n + up {
                let (k, row) = if i < n { (i, 0.) } else { (i - n, 1.) };
                let x = r + (2. * r + 0.003) * (k as f64 + 0.5 * row);
                let c = [
                    x,
                    0.02 * (1. - 2. * (k % 2) as f64) * (1. - row),
                    row * (h - 0.0005),
                ];
                let line = [[r, 0.], [r, h]].map(|[r, z]| [c[0], c[1], c[2] + z, r]);
                s += &tube(&metal, &line, round);
                let e = 0.13 * h;
                let line = [[r, e], [r, h - e]].map(|[r, z]| [c[0], c[1], c[2] + z, r + 0.0009]);
                let mat = mats[(kind + usize::from(g.rng.unit() < 0.25)) % 3];
                s += &tube(mat, &line, round);
            }
            (2. * r + 0.003) * n as f64
        }
        _ => 0.,
    };
    (s, w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::compile;

    type Mesh = Vec<[Vec3; 3]>;
    /// Triangles of finished models, in the order of `list`.
    fn meshes(look: &Look, own: &[(String, String)], list: &[String]) -> Vec<Mesh> {
        #[derive(serde::Deserialize)]
        struct Job<'a> {
            #[serde(borrow)]
            prototypes: Vec<&'a serde_json::value::RawValue>,
        }
        let mut text = "world A\n".to_owned();
        for (role, s) in &look.materials {
            text += &format!("{}\n", declare(&format!("{}{role}", look.prefix), s));
        }
        for (name, s) in own {
            text += &format!("{}\n", declare(name, s));
        }
        for (i, lines) in list.iter().enumerate() {
            text += &format!("model M{i:03}\n{lines}end\nput M{i:03} {},0\n", 3 * i);
        }
        let source = expand(&text, &Styles::new()).unwrap();
        let built = compile::compile(&source, false, None, true).unwrap();
        let job: Job<'_> = serde_json::from_str(&built.world).unwrap();
        let mesh = |data: &&serde_json::value::RawValue| {
            let scene = crate::game::prototype::solid(data.get(), 0).unwrap();
            let mut all = vec![];
            for part in scene.parts() {
                let m = part.solid.mesh();
                let corners = |t: &[u32; 3]| t.map(|i| m.vertices[i as usize]);
                all.extend(m.triangles.iter().map(corners));
            }
            all
        };
        assert_eq!(job.prototypes.len(), list.len());
        job.prototypes.iter().map(mesh).collect()
    }
    fn bounds(mesh: &Mesh) -> [Vec3; 2] {
        let far = Vec3::splat(f64::INFINITY);
        let all = mesh.iter().flatten();
        all.fold([far, -far], |[lo, hi], p| [lo.min(*p), hi.max(*p)])
    }
    /// Height of the board at a point of the foot of a thing. Round things
    /// sink in a little.
    fn board(mesh: &Mesh, p: Vec3) -> Option<f64> {
        let mut best: Option<f64> = None;
        for [a, b, c] in mesh {
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if area < 1e-9 {
                continue;
            }
            let u = ((b.x - p.x) * (c.y - p.y) - (b.y - p.y) * (c.x - p.x)) / area;
            let v = ((c.x - p.x) * (a.y - p.y) - (c.y - p.y) * (a.x - p.x)) / area;
            let z = u * a.z + v * b.z + (1. - u - v) * c.z;
            if u.min(v).min(1. - u - v) >= -1e-6 && (z - p.z).abs() < 0.015 {
                best = Some(best.map_or(z, |b| b.max(z)));
            }
        }
        best
    }
    /// The part of a triangle inside a box.
    fn inside(tri: &[Vec3; 3], [lo, hi]: [Vec3; 2]) -> Vec<Vec3> {
        let mut poly = tri.to_vec();
        for i in 0..3 {
            for (m, at) in [(1., lo[i]), (-1., -hi[i])] {
                let off = |p: &Vec3| m * p[i] - at;
                let mut next = vec![];
                for (k, p) in poly.iter().enumerate() {
                    let q = &poly[(k + 1) % poly.len()];
                    let (a, b) = (off(p), off(q));
                    if a > 0. {
                        next.push(*p);
                    }
                    if (a > 0.) != (b > 0.) {
                        next.push(*p + (*q - *p) * (a / (a - b)));
                    }
                }
                poly = next;
            }
        }
        poly
    }
    fn made(look: &Look, variant: usize, sd: u32, load: Option<usize>) -> Good {
        let thing = find("shelf").unwrap();
        let mut g = Good::new(look, thing, Quality::Standard, variant);
        g.rng = Rng(sd);
        if let Some(n) = load {
            g.load = n;
            let s = filled(&mut g);
            g.add(&s);
        } else {
            shelf(&mut g);
        }
        g
    }

    #[test]
    fn things_stand_on_their_boards_and_touch_nothing_else() {
        let test = |look: &Look| {
            let mut faults: Vec<String> = vec![];
            for hold in Hold::ALL {
                for turn in 0..3 * COPIES {
                    let variant = hold.variant(turn);
                    let sd = seed("shelf", (31 * turn + 7) as u32);
                    let g = made(look, variant, sd, None);
                    let bare = made(look, variant, sd, Some(0)).text;
                    let goods = g.text.strip_prefix(&bare).unwrap();
                    // Lines of one thing end with the same place.
                    let mut things: Vec<(String, String)> = vec![];
                    for line in goods.lines() {
                        let at = line.rsplit_once(" at=").unwrap().1;
                        match things.last_mut().filter(|t| t.0 == at) {
                            Some(t) => t.1 += &format!("{line}\n"),
                            None => things.push((at.to_owned(), format!("{line}\n"))),
                        }
                    }
                    assert!(
                        things.len() > 4,
                        "{} {hold:?}: {}",
                        look.style,
                        things.len()
                    );
                    let mut list = vec![bare];
                    list.extend(things.iter().map(|t| t.1.clone()));
                    let all = meshes(look, &g.own, &list);
                    let boxes: Vec<_> = all.iter().map(bounds).collect();
                    for i in 1..all.len() {
                        let [lo, hi] = boxes[i];
                        let first = list[i].lines().next().unwrap();
                        let why = format!(
                            "{} {hold:?} {turn}: {lo:.3} to {hi:.3} {first:.60}",
                            look.style
                        );
                        let mut top = lo.z;
                        for p in all[i].iter().flatten().filter(|p| p.z < lo.z + 0.0015) {
                            // Some boards leave a gap between their planks.
                            let z = [0., -0.01, 0.01]
                                .iter()
                                .filter_map(|y| board(&all[0], *p + Vec3::new(0., *y, 0.)))
                                .max_by(f64::total_cmp);
                            match z.filter(|z| *z > p.z - 0.0015) {
                                Some(z) => top = top.max(z),
                                None => faults.push(format!("{why} stands at {p:.3} over {z:?}")),
                            }
                        }
                        if lo.y < -0.2 || hi.y > 0.2 {
                            faults.push(format!("{why} stands out"));
                        }
                        let e = Vec3::splat(0.003);
                        let inner = [Vec3::new(lo.x, lo.y, top) + e, hi - e];
                        let near: Vec<_> = all[0]
                            .iter()
                            .filter(|t| !inside(t, inner).is_empty())
                            .collect();
                        // Slice by slice, for a bottle is slim at its neck.
                        let step = (inner[1].z - inner[0].z) / 12.;
                        for k in 0..if near.is_empty() { 0 } else { 12 } {
                            let mut cut = inner;
                            cut[0].z += step * k as f64;
                            cut[1].z = cut[0].z + step;
                            let part: Vec<_> = all[i].iter().flat_map(|t| inside(t, cut)).collect();
                            let far = Vec3::splat(f64::INFINITY);
                            let [a, b] = part
                                .iter()
                                .fold([far, -far], |[a, b], p| [a.min(*p), b.max(*p)]);
                            let hit = near.iter().find(|t| !inside(t, [a + e, b - e]).is_empty());
                            if hit.is_some() {
                                faults.push(format!("{why} touches {hit:.3?}"));
                            }
                        }
                        for (k, [a, b]) in boxes.iter().enumerate().skip(1).take(i - 1) {
                            let apart =
                                (0..3).any(|j| hi[j] < a[j] + 0.002 || lo[j] > b[j] - 0.002);
                            if !apart {
                                faults.push(format!("{why} is in {:.60}", list[k]));
                            }
                        }
                    }
                }
            }
            assert!(faults.is_empty(), "{}", faults.join("\n"));
        };
        std::thread::scope(|s| {
            for part in LOOKS.chunks(3) {
                s.spawn(move || part.iter().for_each(test));
            }
        });
    }

    #[test]
    fn copies_of_a_shelf_hold_other_things() {
        for look in &LOOKS {
            for hold in Hold::ALL {
                let names = |copy: usize| {
                    let mut all: Vec<_> = list(hold, look.style, copy).split(' ').collect();
                    all.sort_unstable();
                    all
                };
                for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0), (0, 2), (1, 3)] {
                    assert_ne!(names(a), names(b), "{} {hold:?}", look.style);
                }
            }
        }
        assert_eq!(Hold::read(Hold::Linen.variant(3)), Hold::Linen);
        assert_eq!(Hold::read(0), Hold::Mixed);
    }
}
