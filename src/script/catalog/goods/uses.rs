//! `interactive` turns finished things into usable ones: a chest is cut in
//! two along its lid and gets an inside, flames come under a line of their
//! own, and seats and beds name the places for people.
use super::*;

type Point = [f64; 3];

/// Things a script may make usable, with what belongs to each word.
pub(super) const WORDS: [(&str, &[&str]); 5] = [
    ("chests", &["chest"]),
    ("lamps", &["lamp", "candle"]),
    ("fires", &["campfire", "stove", "brazier"]),
    ("seats", &["chair", "bench", "stool", "throne"]),
    ("beds", &["bed"]),
];

/// The box around one line of a drawing, larger rather than smaller.
fn extent(line: &str) -> Option<[Point; 2]> {
    let mut words = line.split_ascii_whitespace();
    let kind = words.next()?;
    words.next()?;
    let read = |s: &str| -> Vec<f64> { s.split(',').filter_map(|v| v.parse().ok()).collect() };
    let (mut points, mut sizes) = (vec![], vec![]);
    let (mut turn, mut shift) = (0., [0.; 3]);
    for w in words {
        if let Some((key, value)) = w.split_once('=') {
            match (key, &read(value)[..]) {
                ("rot", [_, _, z]) => turn = *z,
                ("at", [x, y, z]) => shift = [*x, *y, *z],
                _ => {}
            }
            continue;
        }
        for p in w.split('|').map(read) {
            if p.len() > 1 {
                points.push(p);
            } else {
                sizes.extend(p);
            }
        }
    }
    let r = sizes.iter().fold(0_f64, |a, b| a.max(*b));
    let mut grow = [r; 3];
    if matches!(kind, "box" | "orb") && points.len() > 1 {
        let k = if kind == "box" { 0.5 } else { 1. };
        let size = points.remove(1);
        grow = std::array::from_fn(|i| k * size.get(i).copied().unwrap_or(0.));
    }
    if kind == "lathe" && points.len() > 1 {
        let at = points.remove(0);
        let r = points.iter().fold(0_f64, |a, p| a.max(p[0]));
        let z = points.iter().map(|p| p[1]);
        let ends = z.fold([f64::MAX, f64::MIN], |e, z| [e[0].min(z), e[1].max(z)]);
        points = ends.map(|z| vec![at[0], at[1], at[2] + z]).to_vec();
        grow = [r, r, 0.];
    }
    let (s, c) = libm::sincos(f64::to_radians(turn));
    let mut out = [[f64::MAX; 3], [f64::MIN; 3]];
    for p in points.iter().filter(|p| p.len() > 2) {
        let r = p.get(3).copied().unwrap_or(0.);
        let flat = grow[0].max(grow[1]);
        let half = if turn == 0. {
            grow
        } else {
            [flat, flat, grow[2]]
        };
        let at = [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]];
        for i in 0..3 {
            out[0][i] = out[0][i].min(at[i] + shift[i] - half[i] - r);
            out[1][i] = out[1][i].max(at[i] + shift[i] + half[i] + r);
        }
    }
    (out[0][0] <= out[1][0]).then_some(out)
}

/// Where a chest opens: the height of the joint, half the width and depth of
/// the inside, and how far that reaches up into the lid.
fn seam(style: &str) -> [f64; 4] {
    match style {
        "castle" => [0.356, 0.43, 0.215, 0.12],
        "temple" => [0.452, 0.4, 0.17, 0.04],
        "industrial" => [0.44, 0.42, 0.21, 0.1],
        "timber" => [0.5545, 0.36, 0.17, 0.],
        "elven" => [0.376, 0.37, 0.155, 0.09],
        "dwarven" => [0.3955, 0.37, 0.155, 0.1],
        "desert" => [0.3355, 0.43, 0.205, 0.13],
        "station" => [0.356, 0.42, 0.2, 0.14],
        "nordic" => [0.3925, 0.29, 0.14, 0.11],
        "underworld" => [0.405, 0.39, 0.165, 0.05],
        _ => [0.557, 0.42, 0.215, 0.],
    }
}
/// The farthest a lid goes behind its hinge while it opens, so that a chest
/// can stand close to a wall.
pub(in super::super) const BEHIND: f64 = 0.12;

fn chest(g: &mut Good) {
    let [z, a, b, up] = seam(g.style);
    // Nobody sees what lies deep in a tall chest.
    let floor = f64::max(0.13, neat(z - 0.28));
    let (mut lid, mut body) = (
        [String::new(), String::new()],
        [String::new(), String::new()],
    );
    // Free edges of what belongs to the lid, seen from the side.
    let mut edge = vec![];
    let within = |e: &[Point; 2], z: [f64; 2]| {
        e[0][0] < a
            && e[1][0] > -a
            && e[0][1] < b
            && e[1][1] > -b
            && e[0][2] < z[1]
            && e[1][2] > z[0]
    };
    for line in g.text.lines() {
        let Some(e) = extent(line) else { continue };
        let line = format!("{line}\n");
        if e[1][2] > z + 0.001 {
            // Only what the joint or the inside touches has to be cut.
            let cut = e[0][2] < z || within(&e, [z, z + up]);
            lid[usize::from(cut)] += &line;
            edge.push([e[1][1], e[0][2].max(z), e[1][2]]);
        }
        if e[0][2] < z - 0.001 {
            let cut = e[1][2] > z || within(&e, [floor, z]);
            body[usize::from(cut)] += &line;
        }
    }
    let pin = edge.iter().fold(0_f64, |a, e| a.max(e[0]));
    // Its back swings out behind the hinge. A tall lid opens less.
    let behind = |angle: f64| {
        let (s, c) = libm::sincos(angle.to_radians());
        let far = edge.iter().map(|e| (e[2] - z) * s - (pin - e[0]) * c);
        far.fold(0., f64::max)
    };
    let angle = (0..=12)
        .map(|i| 110. - 5. * f64::from(i))
        .find(|a| behind(*a) <= BEHIND)
        .unwrap_or(50.);
    let cut = |z: [f64; 2], a: f64, b: f64| {
        let size = [2. * a, 2. * b, z[1] - z[0]];
        format!(
            "  cut {} {}\n",
            show([0., 0., 0.5 * (z[0] + z[1])]),
            show(size)
        )
    };
    let mut s = body[1].clone();
    if !body[1].is_empty() {
        s += &cut([z, z + 1.], 1., 1.);
        s += &cut([floor, z + 0.01], a, b);
    }
    s += &body[0];
    // Cloth over a floor of boards, with something folded on it.
    let [cloth, board] = [g.mat("Cloth"), g.mat("Board")];
    s += &block(
        &board,
        [-a - 0.004, -b - 0.004, floor - 0.012],
        [a + 0.004, b + 0.004, floor + 0.004],
    );
    for (i, k) in [[-0.5, 0.42, 0.07], [0.46, 0.4, 0.05], [0.44, 0.33, 0.085]]
        .into_iter()
        .enumerate()
    {
        let [x, w, h] = k;
        let c = 0.012;
        let low = floor + if i == 2 { 0.046 } else { 0.002 };
        let (x, w, d) = (x * a, w * a, (0.8 - 0.1 * i as f64) * b);
        let mat = if i == 1 { &board } else { &cloth };
        let h = if i == 2 { h - 0.045 } else { h };
        s += &super::stores::hewn(mat, [x - w, -d, low], [x + w, d, low + h], c);
    }
    s += &format!(
        "  usable turn at=0,{},{} axis=1,0,0 angle={} time=.9 colliders=1 as=chest\n",
        neat(pin),
        neat(z),
        neat(-angle)
    );
    s += &lid[1];
    if !lid[1].is_empty() {
        s += &cut([z - 1., z], 1., 1.);
        if up > 0. {
            s += &cut([z - 0.01, z + up], a, b.min(0.75 * b + 0.02));
        }
    }
    s += &lid[0];
    g.text = s;
}

/// Everything that glows goes below its own line, the rest stays above it.
/// Flames disappear, embers and glass only turn dark.
fn burning(g: &mut Good, candle: bool) {
    let look = LOOKS.iter().find(|l| l.prefix == g.prefix);
    let glows = |s: &str| s.contains("glow=") || s.contains("\"emission\"");
    let usual = look.map_or(&LOOKS[0].materials, |l| &l.materials).iter();
    let usual = usual.filter(|m| glows(m.1)).map(|m| g.mat(m.0));
    let own = g.own.iter().filter(|m| glows(&m.1)).map(|m| m.0.clone());
    let mats: Vec<_> = usual.chain(own).collect();
    // Tubes and crystals are no flames.
    let tube = matches!(g.style, "station" | "industrial" | "elven" | "underworld");
    let wick = candle && !tube;
    g.text = apart(&g.text, &mats, |m| wick && m.ends_with("Glow"));
}

/// The lamp that hangs in a room of a style with these materials.
pub(in crate::script::catalog) fn hanging(body: &str, materials: &str) -> String {
    let glows = materials.lines().filter(|l| l.contains(" glow="));
    let mats = glows.filter_map(|l| l.split_ascii_whitespace().nth(1));
    let mats: Vec<_> = mats.map(str::to_owned).collect();
    let text = apart(body, &mats, |_| false);
    // Bowls and candles below a roof are a lamp as well.
    text.replace("  usable flame\n", "  usable flame as=lamp\n")
}

/// A model whose glowing parts stand below lines of their own.
fn apart(text: &str, mats: &[String], wick: impl Fn(&str) -> bool) -> String {
    let (mut still, mut lamp, mut flame) = (String::new(), String::new(), String::new());
    for line in text.lines() {
        let mat = line.split_ascii_whitespace().nth(1).unwrap_or("");
        let part = if mats.iter().any(|m| m == mat) {
            if mat.contains("Flame") || wick(mat) {
                &mut flame
            } else {
                &mut lamp
            }
        } else {
            &mut still
        };
        *part += line;
        part.push('\n');
    }
    for (way, part) in [("lamp", lamp), ("flame", flame)] {
        if !part.is_empty() {
            still += &format!("  usable {way}\n{part}");
        }
    }
    still
}

/// The highest surface around a point of the plan.
fn surface(text: &str, [x, y]: [f64; 2], most: f64) -> f64 {
    let list = text.lines().filter_map(extent);
    let below = list.filter(|[a, b]| a[0] < x && x < b[0] && a[1] < y && y < b[1] && b[2] < most);
    below.fold(0., |z, e| z.max(e[1][2]))
}

/// Make a thing usable in its own way.
pub(super) fn fit(g: &mut Good, name: &str) {
    match name {
        "chest" => chest(g),
        "candle" | "campfire" | "stove" | "brazier" => burning(g, name == "candle"),
        "chair" | "stool" | "bench" | "throne" => {
            let places: &[f64] = if name == "bench" { &[-0.4, 0.4] } else { &[0.] };
            for x in places {
                let z = surface(&g.text, [*x, -0.02], 0.66).clamp(0.3, 0.6);
                let line = format!("  usable sit at={}\n", show([*x, -0.02, z]));
                g.text.insert_str(0, &line);
            }
        }
        "bed" => {
            let z = surface(&g.text, [0., 0.], 0.85).clamp(0.2, 0.8);
            // From the pillow to the foot, which points into the room.
            g.text
                .insert_str(0, &format!("  usable lie at={}\n", show([0., 0., z])));
        }
        _ => {}
    }
}
