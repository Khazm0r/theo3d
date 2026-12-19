//! A metre grid and mating planes stay fixed. Only inset decoration, roof
//! colour, masonry and other details depend on the seed.
use super::{
    Result,
    craft::{Craft, UP, quad, v},
    range,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Module {
    Wall,
    Window,
    Gate,
    Corner,
    Tower,
    Roof,
    House,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Building {
    module: Module,
    span: f64,
    height: f64,
    thickness: f64,
}
fn palette(c: &mut Craft) {
    c.tile("Timber", "7e4630", "3e2420", "grain");
    c.tile("Door", "b06a3c", "733719", "grain");
    c.tile("Lime", "f5d6a1", "deb177", "stone");
    c.tile("Masonry", "9293a1", "616173", "stone");
    let trim = if c.rand(0., 1.) < 0.44 {
        "bdb4a5"
    } else {
        "cec1a8"
    };
    c.paint("Cutstone", trim);
    c.paint("Dark", "292734");
    c.paint("Glass", "ffbd48");
    c.paint("Slate", "285165");
    c.paint("SlateLight", "388191");
    c.paint("SlateMid", "306679");
    c.paint("Terra", "923e34");
    c.paint("TerraMid", "b25234");
    c.paint("TerraLight", "ce6c43");
    c.metal("Brass", "e7a457");
}

fn window(c: &mut Craft, name: &str, x: f64, y: f64, z: f64, w: f64, h: f64) {
    let d = w * 0.082;
    let pane = |a: f64, b: f64| v(x + a, y - b, z);
    c.block(
        &format!("{name}_frame"),
        "Timber",
        v(w + 2. * d, d * 2., h + 2. * d),
        pane(0., d * 0.5),
    );
    c.block(
        &format!("{name}_light"),
        "Glass",
        v(w, d, h),
        pane(0., 1.4 * d),
    );
    c.block(
        &format!("{name}_cross"),
        "Timber",
        v(w, d * 0.6, d * 0.71),
        pane(0., 1.99 * d),
    );
    c.block(
        &format!("{name}_post"),
        "Timber",
        v(d * 0.68, d * 0.68, h),
        pane(0., 1.99 * d),
    );
    c.block(
        &format!("{name}_sill"),
        "Cutstone",
        v(w + 4. * d, d * 4., 1.25 * d),
        pane(0., d * 1.6) - UP * (h * 0.5 + d),
    );
    for (i, s) in [-1., 1.].iter().enumerate() {
        let p = pane(s * (0.5 * w + 2.38 * d), 0.52 * d);
        c.block(
            &format!("{name}_shutter{i}"),
            "SlateMid",
            v(2.6 * d, 1.3 * d, h + 1.5 * d),
            p,
        );
        for (j, t) in [-0.29, 0.29].iter().enumerate() {
            c.block(
                &format!("{name}_hinge{i}_{j}"),
                "Dark",
                v(2.65 * d, d * 0.52, d * 0.68),
                p + v(0., -d * 0.78, t * h),
            );
        }
    }
}

fn gable(c: &mut Craft, name: &str, length: f64, width: f64, z: f64, h: f64) {
    let x = 0.5 * width;
    let mut pts = vec![];
    for y in [-0.5 * length, 0.5 * length] {
        pts.extend([v(-x, y, z), v(x, y, z), v(0., y, z + h)]);
    }
    let mut faces = vec![[0, 1, 2], [3, 5, 4]];
    for i in 0..3 {
        let j = (i + 1) % 3;
        quad(&mut faces, i, i + 3, j + 3, j);
    }
    c.mesh(name, "Lime", pts, faces);
}

fn roof(c: &mut Craft, span: f64, z: f64, rise: f64, warm: bool) {
    let r = 0.57 * span;
    let length = 1.14 * span;
    let slope = libm::atan2(rise, r);
    let angle = slope.to_degrees();
    let width = libm::hypot(r, rise);
    let colors = if warm {
        ["Terra", "TerraMid", "TerraLight"]
    } else {
        ["Slate", "SlateMid", "SlateLight"]
    };
    gable(c, "gable", span, 2. * r, z, rise);
    let trim = span * 0.038;
    let slope_center = v(0., 0., z + rise);
    for (i, &sign) in [-1., 1.].iter().enumerate() {
        let rot = v(0., sign * angle, 0.);
        let at = |t: f64| slope_center + v(sign * r * t, 0., -rise * t);
        c.rotated(
            &format!("under{i}"),
            colors[0],
            v(width, length, trim * 0.9),
            rot,
            at(0.5),
        );
        for row in 0..7 {
            let t = 1. - (row as f64 + 0.5) / 7.;
            let chunks = if row % 2 == 0 { 5 } else { 6 };
            for col in 0..chunks {
                let band = length / chunks as f64;
                let y = (col as f64 + 0.5) * band - length * 0.5;
                let pos = at(t) + v(0., y, trim * c.rand(0.62, 0.75));
                let shade = if c.rand(0., 1.) > 0.72 { 2 } else { 1 };
                c.rotated(
                    &format!("tile{i}_{row}_{col}"),
                    colors[shade],
                    v(width * 0.161, band * 0.98, trim * 0.49),
                    rot + v(0., sign * 4., 0.),
                    pos,
                );
            }
        }
        for (end, side) in [-1., 1.].iter().enumerate() {
            c.rotated(
                &format!("verge{i}_{end}"),
                "Timber",
                v(width * 1.04, trim, trim * 1.64),
                rot,
                at(0.5) + v(0., side * 0.5 * length, trim * 0.34),
            );
        }
        c.block(&format!("eave{i}"), "Timber", v(trim, length, trim), at(1.));
    }
    c.block(
        "ridge",
        colors[0],
        v(trim * 2.35, length * 1.052, trim * 1.3),
        v(0., 0., z + rise + trim * 0.6),
    );
    for (i, sign) in [-1., 1.].iter().enumerate() {
        c.column(
            &format!("finial{i}"),
            "Brass",
            [trim, 0.],
            [
                v(0., sign * length / 2., z + rise + trim * 0.8),
                v(0., sign * length / 2., z + rise + trim * 2.6),
            ],
            6,
        );
    }
    let chimney = v(-0.253 * span, 0.22 * span, z + rise * 0.83);
    c.block(
        "chimney",
        "Masonry",
        v(0.13 * span, 0.14 * span, rise * 0.85),
        chimney,
    );
    for i in 0..2 {
        c.block(
            &format!("cap{i}"),
            "Cutstone",
            v(0.16 * span, 0.172 * span, trim * 0.6),
            chimney + UP * (rise * 0.41 - i as f64 * trim),
        );
    }
    c.block(
        "flue",
        "Dark",
        v(0.104 * span, 0.115 * span, trim * 0.25),
        chimney + UP * (rise * 0.41 + 0.29 * trim),
    );
    let gable_y = -0.5 * span;
    c.block(
        "gable_post",
        "Timber",
        v(trim, trim, rise * 0.91),
        v(0., gable_y, z + rise * 0.43),
    );
    for (i, sign) in [-1., 1.].iter().enumerate() {
        c.block(
            &format!("gable_short{i}"),
            "Timber",
            v(trim * 0.7, trim, rise * 0.55),
            v(sign * 0.225 * span, gable_y, z + rise * 0.26),
        );
    }
    c.block(
        "gable_cross",
        "Timber",
        v(0.67 * span, trim, rise * 0.076),
        v(0., gable_y, z + rise * 0.39),
    );
}

fn house(c: &mut Craft, s: f64, h: f64) {
    let ground = 0.135 * h;
    let half = s * 0.5;
    let beam = s * 0.045;
    c.block("footing", "Masonry", v(s, s, ground), UP * (0.5 * ground));
    c.block(
        "lime",
        "Lime",
        v(s * 0.976, s * 0.976, h - ground),
        UP * ((h + ground) * 0.5),
    );
    for (i, side) in [-1., 1.].iter().enumerate() {
        let edge = side * (half - 0.31 * beam);
        for (j, t) in [-1., 1.].iter().enumerate() {
            c.block(
                &format!("corner{i}_{j}"),
                "Timber",
                v(beam, beam, h - ground),
                v(edge, t * (half - 0.31 * beam), 0.5 * (h + ground)),
            );
        }
        c.block(
            &format!("stud{i}"),
            "Timber",
            v(beam * 0.62, beam, h - ground),
            v(side * 0.175 * s, -half + 0.32 * beam, 0.5 * (h + ground)),
        );
        window(
            c,
            &format!("front{i}"),
            side * 0.321 * s,
            -s * 0.488,
            0.555 * h,
            0.139 * s,
            0.34 * h,
        );
        for (j, where_y) in [-0.26, 0., 0.26].iter().enumerate() {
            c.block(
                &format!("side{i}_{j}"),
                "Timber",
                v(beam, beam * 0.67, h - ground),
                v(edge, where_y * s, 0.5 * (h + ground)),
            );
        }
        for j in 0..2 {
            let y = if j == 0 { -0.13 * s } else { 0.13 * s };
            let pos = v(side * 0.492 * s, y, 0.565 * h);
            c.block(
                &format!("side_frame{i}_{j}"),
                "Timber",
                v(beam * 0.72, s * 0.156, h * 0.411),
                pos,
            );
            c.block(
                &format!("side_glass{i}_{j}"),
                "Glass",
                v(beam * 0.2, s * 0.122, h * 0.365),
                pos + v(side * beam * 0.35, 0., 0.),
            );
            c.block(
                &format!("side_bar{i}_{j}"),
                "Timber",
                v(beam * 0.43, s * 0.13, h * 0.025),
                pos + v(side * beam * 0.38, 0., 0.),
            );
        }
        c.block(
            &format!("top_front{i}"),
            "Timber",
            v(s, beam, beam * 1.12),
            v(0., edge, h - beam * 0.37),
        );
        c.block(
            &format!("top_side{i}"),
            "Timber",
            v(beam, s, beam * 1.12),
            v(edge, 0., h - beam * 0.37),
        );
    }
    let door_height = h * 0.66;
    let pos = v(0., -half, ground + door_height * 0.5);
    c.block(
        "entrance",
        "Timber",
        v(s * 0.288, beam, door_height + beam),
        pos,
    );
    for i in 0..5 {
        c.block(
            &format!("plank{i}"),
            "Door",
            v(s * 0.044, beam * 0.58, door_height),
            pos + v((i as f64 - 2.) * s * 0.046, -beam * 0.544, 0.),
        );
    }
    for i in 0..2 {
        let a = pos + v(0., -beam * 0.91, (i as f64 - 0.5) * door_height * 0.62);
        c.block(
            &format!("strap{i}"),
            "Dark",
            v(s * 0.223, beam * 0.413, h * 0.031),
            a,
        );
    }
    c.block(
        "latch",
        "Brass",
        v(s * 0.024, beam * 0.6, h * 0.08),
        pos + v(0.071 * s, -beam, 0.),
    );
    for i in 0..3 {
        let depth = (3 - i) as f64 * 0.057 * s;
        c.block(
            &format!("step{i}"),
            "Cutstone",
            v(s * 0.315, depth, ground / 3.),
            v(0., -half - depth * 0.5, (i as f64 + 0.5) * ground / 3.),
        );
    }
    let warm = c.rand(0., 1.) < 0.39;
    roof(c, s, h, h * 0.63, warm);
}

impl Building {
    pub(super) fn build(&self, c: &mut Craft) -> Result<Value> {
        let (s, h, d) = (self.span, self.height, self.thickness);
        range("span", s, 1., 30.)?;
        range("height", h, s * 0.42, s * 1.4)?;
        range("thickness", d, s * 0.04, s * 0.22)?;
        palette(c);
        let half = 0.5 * s;
        let socket = |id: &str, at: [f64; 3], normal: [i32; 3]| json!({"id":id,"position":at,"normal":normal,"section":[d,h]});
        let west = socket("west", [-half, 0., 0.], [-1, 0, 0]);
        let east = socket("east", [half, 0., 0.], [1, 0, 0]);
        let north = socket("north", [0., half, 0.], [0, 1, 0]);
        let south = socket("south", [0., -half, 0.], [0, -1, 0]);
        let mut sockets = vec![west.clone(), east.clone()];
        let mut opening = Value::Null;
        match self.module {
            Module::Wall | Module::Window => {
                c.block("panel", "Lime", v(s, d, h), UP * (0.5 * h));
                for (i, sign) in [-1., 1.].iter().enumerate() {
                    c.block(
                        &format!("support{i}"),
                        "Timber",
                        v(0.065 * s, 0.25 * d, h),
                        v(sign * 0.407 * s, -0.5 * d, h * 0.5),
                    );
                }
                c.block(
                    "sill",
                    "Masonry",
                    v(s * 0.984, 1.17 * d, 0.175 * h),
                    UP * (0.0875 * h),
                );
                c.block(
                    "plate",
                    "Timber",
                    v(s * 0.984, 1.2 * d, 0.103 * h),
                    UP * (0.9485 * h),
                );
                if self.module == Module::Window {
                    window(c, "lantern", 0., -0.5 * d, h * 0.53, 0.35 * s, h * 0.42);
                } else {
                    let angle = libm::atan2(0.56 * h, s * 0.72);
                    let flip = if c.rand(0., 1.) < 0.5 { 1. } else { -1. };
                    c.rotated(
                        "brace",
                        "Timber",
                        v(libm::hypot(0.56 * h, s * 0.72), d * 0.18, h * 0.071),
                        v(0., flip * angle.to_degrees(), 0.),
                        v(0., -0.55 * d, h * 0.54),
                    );
                }
            }
            Module::Gate => {
                let gap = 0.52 * s;
                let clear = 0.746 * h;
                let w = 0.5 * (s - gap);
                for (i, sign) in [-1., 1.].iter().enumerate() {
                    let x = sign * (gap + w) * 0.5;
                    c.block(&format!("pier{i}"), "Masonry", v(w, d, h), v(x, 0., h / 2.));
                    for row in 0..6 {
                        let mat = if c.rand(0., 1.) < 0.38 {
                            "Cutstone"
                        } else {
                            "Masonry"
                        };
                        c.block(
                            &format!("brick{i}_{row}"),
                            mat,
                            v(w * 0.91, d * 0.23, h * 0.151),
                            v(x, -d / 2., (row as f64 + 0.5) * h / 6.),
                        );
                    }
                }
                c.block(
                    "lintel",
                    "Timber",
                    v(gap, d, h - clear),
                    UP * ((h + clear) * 0.5),
                );
                c.block(
                    "keystone",
                    "Cutstone",
                    v(0.15 * s, 0.4 * d, h - clear),
                    v(0., -d * 0.55, (h + clear) * 0.5),
                );
                c.block(
                    "crest",
                    "Brass",
                    v(s * 0.069, d * 0.084, h * 0.093),
                    v(0., -d * 0.775, 0.872 * h),
                );
                for (i, side) in [-1., 1.].iter().enumerate() {
                    let x = side * (gap + w) * 0.5;
                    c.block(
                        &format!("cap{i}"),
                        "Cutstone",
                        v(w * 0.96, d * 1.35, h * 0.054),
                        v(x, -d * 0.044, 0.973 * h),
                    );
                    c.block(
                        &format!("band{i}"),
                        "Dark",
                        v(w * 0.82, d * 0.23, h * 0.074),
                        v(x, -d * 0.6, clear - h * 0.045),
                    );
                    c.block(
                        &format!("bracket{i}"),
                        "Timber",
                        v(w * 0.136, d * 0.47, h * 0.105),
                        v(x, -d * 0.765, h * 0.518),
                    );
                    c.block(
                        &format!("lamp{i}"),
                        "Glass",
                        v(w * 0.22, d * 0.56, h * 0.105),
                        v(x, -d * 1.056, h * 0.56),
                    );
                    for (j, f) in [-1., 1.].iter().enumerate() {
                        c.block(
                            &format!("lamp_rim{i}_{j}"),
                            "Dark",
                            v(w * 0.261, d * 0.65, h * 0.023),
                            v(x, -d * 1.056, h * (0.56 + f * 0.057)),
                        );
                    }
                }
                opening = json!({"width":gap,"height":clear,"bottom":0.});
            }
            Module::Corner => {
                sockets = vec![west.clone(), north.clone()];
                c.block("west", "Lime", v(half, d, h), v(-half / 2., 0., h / 2.));
                c.block("north", "Lime", v(d, half, h), v(0., half / 2., h / 2.));
                c.block("post", "Timber", v(d * 1.25, d * 1.25, h), UP * (h / 2.));
                c.block(
                    "plinth",
                    "Masonry",
                    v(1.5 * d, 1.5 * d, 0.16 * h),
                    UP * 0.08 * h,
                );
            }
            Module::Tower => {
                sockets = vec![west, east, north, south];
                let width = s * 0.94;
                c.block(
                    "tower",
                    "Masonry",
                    v(width, width, h * 1.27),
                    UP * (h * 0.635),
                );
                for (i, sign) in [-1., 1.].iter().enumerate() {
                    c.block(
                        &format!("crenel{i}"),
                        "Cutstone",
                        v(s * 0.18, s * 0.18, h * 0.28),
                        v(0., sign * s * 0.39, h * 1.42),
                    );
                    for (j, t) in [-1., 1.].iter().enumerate() {
                        c.block(
                            &format!("top{i}_{j}"),
                            "Cutstone",
                            v(s * 0.21, s * 0.21, h * 0.32),
                            v(sign * 0.395 * s, t * 0.395 * s, h * 1.44),
                        );
                    }
                }
                for i in 0..2 {
                    c.block(
                        &format!("belt{i}"),
                        "Cutstone",
                        v(0.962 * s, 0.962 * s, h * 0.052),
                        UP * (h * (0.085 + 0.901 * i as f64)),
                    );
                }
                c.block("connection_y", "Masonry", v(d, s, h), UP * 0.5 * h);
                c.block("connection", "Masonry", v(s, d, h), UP * 0.5 * h);
                c.block("parapet", "Cutstone", v(s, s, h * 0.114), UP * 1.27 * h);
                window(c, "watch", 0., -width / 2., 1.132 * h, s * 0.148, 0.158 * h);
            }
            Module::Roof => {
                sockets =
                    vec![json!({"id":"base","position":[0,0,0],"normal":[0,0,-1],"section":[s,s]})];
                let warm = c.rand(0., 1.) < 0.42;
                roof(c, s, 0., h * 0.63, warm);
            }
            Module::House => {
                sockets = vec![
                    json!({"id":"entry","position":[0.,-half-0.171*s,0.],"normal":[0,-1,0],"section":[s*0.315,h*0.66]}),
                ];
                house(c, s, h);
            }
        }
        Ok(
            json!({"module":self.module,"span":s,"height":h,"thickness":d,"sockets":sockets,"opening":opening}),
        )
    }
}
