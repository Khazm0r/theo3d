//! Leaves out points of finished shapes that nobody can see: those that lie
//! almost on the line between their neighbours, and sides of thin rods.
//! Corners, chamfers and the first and last ring stay as they are drawn.
use super::spaces::show;
use theo_geom::Vec3;

/// How far the surface of furniture may move. From the distance of an arm this
/// is less than a pixel.
pub(super) const NEAR: f64 = 0.0006;
/// The same for walls and ceilings.
pub(super) const WALLS: f64 = 0.001;

/// What may be left out of the shapes of a model.
pub(super) struct Slim<'a> {
    /// How far the surface may move, in metres.
    pub off: f64,
    /// The angle below which the edges of a material look round.
    pub smooth: &'a dyn Fn(&str) -> f64,
}
/// Numbers of sides that shapes of about the same size share.
const SIDES: [usize; 12] = [5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 32, 40];

/// The angle of the settings of a `mat` line or of the JSON of a `material`.
pub(super) fn smooth(settings: &str) -> f64 {
    let rest = ["\"smooth\":", " smooth="]
        .iter()
        .find_map(|key| settings.split_once(key));
    let number = |s: &str| {
        let end = |c: char| !(c.is_ascii_digit() || c == '.');
        s.split(end).next().and_then(|n| n.parse().ok())
    };
    rest.and_then(|(_, s)| number(s)).unwrap_or(40.)
}

impl Slim<'_> {
    /// The same lines with fewer points.
    pub fn lines(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for line in text.lines() {
            match self.line(line) {
                Some(line) => out += &line,
                None => out += line,
            }
            out.push('\n');
        }
        out
    }
    fn line(&self, line: &str) -> Option<String> {
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        let (kind, mat) = (*words.first()?, *words.get(1)?);
        let end = words.iter().position(|w| w.contains('='));
        let (shape, options) = words.split_at(end.unwrap_or(words.len()));
        let smooth = (self.smooth)(mat);
        let turn = (0.8 * smooth).min(30.).to_radians();
        let (mut shape, mut options) = (shape.to_vec(), options.to_vec());
        // The radius that decides about the sides of a round shape.
        let radius = match kind {
            "tube" if options.contains(&"steps=1") && !line.contains(" flute=") => {
                let path = numbers::<4>(&shape[2..])?;
                let kept = self.path(&path, turn);
                shape = pick(&shape, 2, &kept);
                path.iter().fold(0., |r, p| p[3].max(r))
            }
            "lathe" => {
                let line = numbers::<2>(&shape[3..])?;
                let ring: Vec<_> = line.iter().map(|p| Vec3::new(p[0], p[1], 0.)).collect();
                let kept = self.chain(ring.len() + 1, &|a, b| self.flat(&ring, a, b, turn));
                shape = pick(&shape, 3, &around(ring.len(), 3, kept));
                line.iter().fold(0., |r, p| p[0].max(r))
            }
            "leaf" => return leaf(&shape, &options),
            "cylinder" | "hoop" => shape.get(3)?.parse().ok()?,
            "loft" => return self.loft(&shape, &options, turn),
            _ => return None,
        };
        let at = options.iter().position(|w| w.starts_with("sides="))?;
        let n = options[at][6..].parse().ok()?;
        let sides = format!("sides={}", self.sides(radius, n, smooth));
        options[at] = &sides;
        Some(format!("  {} {}", shape.join(" "), options.join(" ")))
    }
    /// The fewest sides with which a shape looks as round as with `n`.
    fn sides(&self, r: f64, n: usize, smooth: f64) -> usize {
        let angle = |n: usize| 360. / n as f64;
        let fits = |m: usize| {
            r * (1. - (std::f64::consts::PI / m as f64).cos()) <= self.off
                && (angle(m) < smooth || angle(n) >= smooth || r < 0.003)
        };
        let few = SIDES.into_iter().find(|m| *m >= n || fits(*m));
        few.map_or(n, |m| m.min(n))
    }

    /// The points of a tube that are needed, with their radius.
    fn path(&self, path: &[[f64; 4]], turn: f64) -> Vec<usize> {
        let at = |i: usize| Vec3::new(path[i][0], path[i][1], path[i][2]);
        self.chain(path.len(), &|a, b| {
            let ends = [at(a), at(b)];
            (a + 1..b).all(|i| {
                let (far, t) = beside(at(i), ends);
                let r = path[a][3] + (path[b][3] - path[a][3]) * t;
                far + (path[i][3] - r).abs() <= self.off
            }) && bend((a..=b).map(at)) <= turn
        })
    }
    /// The first point, the last one and as few as possible between them.
    fn chain(&self, n: usize, fits: &dyn Fn(usize, usize) -> bool) -> Vec<usize> {
        let mut kept = vec![0];
        let mut a = 0;
        while a + 1 < n {
            let mut b = a + 1;
            while b + 1 < n && fits(a, b + 1) {
                b += 1;
            }
            kept.push(b);
            a = b;
        }
        kept
    }
    /// Whether the points between two others may be left out.
    fn flat(&self, line: &[Vec3], a: usize, b: usize, turn: f64) -> bool {
        let at = |i: usize| line[i % line.len()];
        let ends = [at(a), at(b)];
        (a + 1..b).all(|i| beside(at(i), ends).0 <= self.off) && bend((a..=b).map(at)) <= turn
    }
    fn loft(&self, shape: &[&str], options: &[&str], turn: f64) -> Option<String> {
        let words: Vec<Vec<_>> = shape[2..].iter().map(|r| r.split('|').collect()).collect();
        let rings: Vec<Vec<Vec3>> = words
            .iter()
            .map(|r| numbers::<3>(r).map(|r| r.into_iter().map(Vec3::from_array).collect()))
            .collect::<Option<_>>()?;
        let width = rings.first()?.len();
        if rings.iter().any(|r| r.len() != width) {
            return None;
        }
        let [closed, strip] = ["caps=closed", "caps=strip"].map(|c| options.contains(&c));
        // Longer faces of a twisted surface fold deeper. In a thin board or a
        // cloth the front would even pass the back.
        let mut deep = 2. * self.off;
        if strip || width == 4 {
            let thick = |r: &Vec<Vec3>| {
                let across = (0..width / 2).map(|i| r[i].distance(r[width - 1 - i]));
                across.fold(f64::MAX, f64::min)
            };
            deep = rings.iter().map(thick).fold(deep, |d, t| d.min(0.3 * t));
        }
        let even = |[a, b]: [usize; 2], [i, j]: [usize; 2]| {
            let (a, b) = (&rings[a % rings.len()], &rings[b % rings.len()]);
            fold([a[i % width], a[j % width], b[j % width], b[i % width]]) <= deep
        };
        let side = |a: usize, b: usize| {
            rings.iter().all(|ring| self.flat(ring, a, b, turn))
                && (1..rings.len()).all(|k| even([k - 1, k], [a, b]))
        };
        let across = if strip {
            // The caps join every point of the front with one of the back.
            let last = width - 1;
            let mut front = self.chain(width / 2, &|a, b| side(a, b) && side(last - b, last - a));
            let back: Vec<_> = front.iter().rev().map(|i| last - i).collect();
            front.extend(back);
            front
        } else if width > 4 {
            around(width, 4, self.chain(width + 1, &side))
        } else {
            (0..width).collect()
        };
        let lines: Vec<Vec<_>> = across
            .iter()
            .map(|i| rings.iter().map(|r| r[*i]).collect())
            .collect();
        let row = |a: usize, b: usize| {
            lines.iter().all(|line| self.flat(line, a, b, turn))
                && (0..across.len()).all(|k| {
                    let next = across[(k + 1) % across.len()];
                    even([a, b], [across[k], next])
                })
        };
        let along = if closed {
            around(rings.len(), 3, self.chain(rings.len() + 1, &row))
        } else {
            self.chain(rings.len(), &row)
        };
        let rings: Vec<_> = along
            .iter()
            .map(|k| {
                let ring: Vec<_> = across.iter().map(|i| words[*k][*i]).collect();
                ring.join("|")
            })
            .collect();
        let mut line = format!("  loft {} {}", shape[1], rings.join(" "));
        for option in options {
            line.push(' ');
            line += option;
        }
        Some(line)
    }
}
/// The rows and columns of an open surface of cloth that are needed.
pub(super) fn grid(rows: &[Vec<Vec3>]) -> [Vec<usize>; 2] {
    let slim = Slim {
        off: NEAR,
        smooth: &|_| 60.,
    };
    let turn = 30_f64.to_radians();
    let even = |[a, b]: [usize; 2], [i, j]: [usize; 2]| {
        fold([rows[a][i], rows[a][j], rows[b][j], rows[b][i]]) <= 2. * NEAR
    };
    let across = slim.chain(rows[0].len(), &|a, b| {
        rows.iter().all(|row| slim.flat(row, a, b, turn))
            && (1..rows.len()).all(|k| even([k - 1, k], [a, b]))
    });
    let lines: Vec<Vec<_>> = across
        .iter()
        .map(|i| rows.iter().map(|row| row[*i]).collect())
        .collect();
    let along = slim.chain(rows.len(), &|a, b| {
        lines.iter().all(|line| slim.flat(line, a, b, turn))
            && across.windows(2).all(|w| even([a, b], [w[0], w[1]]))
    });
    [along, across]
}
/// A small folded leaf without the fold on its lower side.
fn leaf(shape: &[&str], options: &[&str]) -> Option<String> {
    let point = |word: &str| Some(Vec3::from_array(numbers::<3>(&[word])?[0]));
    let (a, b) = (point(shape.get(2)?)?, point(shape.get(3)?)?);
    let width: f64 = shape.get(4)?.parse().ok()?;
    let up = options.iter().find_map(|w| w.strip_prefix("normal="));
    let up = up.map_or(Some(Vec3::Z), point)?;
    if width >= 0.25 {
        return None;
    }
    let way = (b - a).try_normalize()?;
    let side = way.cross(up).try_normalize()?;
    let up = side.cross(way);
    // The same sections as in the shape `leaf`.
    let rings = [(0., 0.075), (0.37, 1.), (0.76, 0.58), (1., 0.055)].map(|(t, k)| {
        let p = a.lerp(b, t) + up * width * (t * std::f64::consts::PI).sin() * 0.24;
        let (s, h) = (
            side * width * k * 0.5,
            up * (width * k * 0.125).max(0.00003),
        );
        [p - s, p + h, p + s].map(|p| show(p.to_array())).join("|")
    });
    let mut line = format!("  loft {} {}", shape[1], rings.join(" "));
    for option in options.iter().filter(|w| !w.starts_with("normal=")) {
        line.push(' ');
        line += option;
    }
    Some(line)
}
/// The points kept of a closed line of `n`, which ends where it starts. All of
/// them if fewer than `least` would be left.
fn around(n: usize, least: usize, mut kept: Vec<usize>) -> Vec<usize> {
    kept.pop();
    if kept.len() < least {
        return (0..n).collect();
    }
    kept
}
/// The words before `first` and those of the points that are kept.
fn pick<'a>(words: &[&'a str], first: usize, kept: &[usize]) -> Vec<&'a str> {
    let points = kept.iter().map(|i| words[first + i]);
    words[..first].iter().copied().chain(points).collect()
}
fn numbers<const N: usize>(words: &[&str]) -> Option<Vec<[f64; N]>> {
    let one = |word: &&str| {
        let mut out = [0.; N];
        let mut list = word.split(',');
        for v in &mut out {
            *v = list.next()?.parse().ok()?;
        }
        list.next().is_none().then_some(out)
    };
    words.iter().map(one).collect()
}
/// How far a point lies from a line between two others, and its share of the
/// way.
fn beside(p: Vec3, [a, b]: [Vec3; 2]) -> (f64, f64) {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-18)).clamp(0., 1.);
    (p.distance(a + d * t), t)
}
/// How far the two diagonals of a face with four corners pass each other.
fn fold([a, b, c, d]: [Vec3; 4]) -> f64 {
    let normal = (c - a).cross(d - b).try_normalize();
    normal.map_or(0., |n| (b - a).dot(n).abs())
}
/// The sum of all turns along a line, in radians.
fn bend(line: impl Iterator<Item = Vec3>) -> f64 {
    let (mut sum, mut last, mut way) = (0., None::<Vec3>, None::<Vec3>);
    for p in line {
        if let Some(q) = last {
            let Some(d) = (p - q).try_normalize().filter(|_| p.distance(q) > 1e-6) else {
                continue;
            };
            if let Some(w) = way {
                sum += w.dot(d).clamp(-1., 1.).acos();
            }
            way = Some(d);
        }
        last = Some(p);
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slim(line: &str) -> String {
        let slim = Slim {
            off: WALLS,
            smooth: &|_| 40.,
        };
        slim.lines(line)
    }
    #[test]
    fn straight_parts_lose_their_points_and_corners_stay() {
        assert_eq!(
            slim("  tube M 0,0,0,.1 1,0,0,.1 2,0,0,.1 2,1,0,.1 steps=1 sides=8"),
            "  tube M 0,0,0,.1 2,0,0,.1 2,1,0,.1 steps=1 sides=8\n"
        );
        // A chamfer of one millimetre is a corner, too.
        let edge = "  loft M 0,0,0|1,0,0|1,1,0 0,0,1|1,0,1|1,1,1 .001,0,1.001|1,0,1.001|1,1,1.001";
        assert_eq!(slim(edge), format!("{edge}\n"));
        // The radius of a tube is no straight line here.
        let bulge = "  tube M 0,0,0,.1 1,0,0,.2 2,0,0,.1 steps=1 sides=8";
        assert_eq!(slim(bulge), format!("{bulge}\n"));
    }
    #[test]
    fn a_thin_twisted_board_keeps_its_rings() {
        let ring = |k: f64| {
            let (x, z) = (k, k * 1.5);
            let y = 0.2 * k;
            format!(
                "{x},0,{z}|{x},3,{}|{},3,{}|{},0,{}",
                z - y,
                x - 0.05,
                z - y + 0.04,
                x - 0.05,
                z + 0.04
            )
        };
        let rings: Vec<_> = (0..6).map(|i| ring(i as f64 * 0.4)).collect();
        let line = format!("  loft M {}", rings.join(" "));
        assert_eq!(slim(&line), format!("{line}\n"));
    }
    #[test]
    fn both_sides_of_cloth_lose_the_same_points() {
        let ring = |y: f64| format!("0,{y},.01|1,{y},.01|2,{y},.01|2,{y},0|1,{y},0|0,{y},0");
        let line = format!("  loft M {} {} caps=strip", ring(0.), ring(1.));
        let ring = |y: f64| format!("0,{y},.01|2,{y},.01|2,{y},0|0,{y},0");
        let less = format!("  loft M {} {} caps=strip\n", ring(0.), ring(1.));
        assert_eq!(slim(&line), less);
    }
    #[test]
    fn thin_rods_get_fewer_sides_but_no_facets() {
        assert!(slim("  tube M 0,0,0,.002 1,0,0,.002 steps=1 sides=12").ends_with("sides=5\n"));
        assert!(slim("  tube M 0,0,0,.01 1,0,0,.01 steps=1 sides=16").ends_with("sides=10\n"));
        assert!(slim("  tube M 0,0,0,.5 1,0,0,.5 steps=1 sides=32").ends_with("sides=32\n"));
    }
}
