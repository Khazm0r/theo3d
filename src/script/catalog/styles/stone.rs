//! The plain stone hall as rooms of a building. A single hall in this style
//! comes from `spaces`.
use super::*;
mod outside;

pub(super) const STYLE: Style = Style {
    name: "stone",
    prefix: "Th",
    arch: "round",
    roof: "beams",
    windows: "tall",
    bay: 0.3,
    columns: f64::INFINITY,
    thick: [0.03, 0.35, 1.4],
    lamp: ("ffdcb0", 1.),
    // The other materials belong to all plain spaces.
    materials: r#"mat ThHouseStone b29c7c detail=hewn frequency=1.8 dirt=.3
mat ThHousePale cdbb9a detail=hewn frequency=1.8 dirt=.3
mat ThHouseDark 8d7a63 detail=hewn frequency=1.8 dirt=.3
mat ThHouseTile a4573a detail=blocks frequency=2.6 tint=6b3222 age=.25 cracks=0
mat ThHouseShutter 56725f detail=wood contrast=.3 edges=.4 dirt=.2
mat ThHouseSash e9e0cc detail=plain edges=.2 dirt=.2
mat ThHouseIron 6a6662 detail=metal rust=.3
mat ThHouseLeaf 5b7a37 detail=stone frequency=6 contrast=.4 bump=.1 rough=.8
mat ThHouseBloom c9503f detail=stone frequency=6 contrast=.2 rough=.7
mat ThHouseGlow ffcf7d glow=4,2.1,.6 rough=.4"#,
    hooks: Hooks {
        doorway: Some(|k, s| k.stone_doorway(s)),
        facade: Some(|k, s| k.stone_facade(s)),
        corner: Some(|k, s| k.stone_corner(s)),
        whole: Some(|k, s| k.stone_whole(s)),
        rail: Some(|k, long| k.stone_rail(long)),
        side: Some(|k, d| k.stone_side(d)),
        ..Hooks::NONE
    },
};

impl Kit<'_> {
    pub(super) fn stone(&mut self) {
        let [width, _, height] = self.size;
        let (bay, t) = (self.bay, self.thick);
        let [wall, trim, floor, timber, bark, slate] =
            ["Wall", "Trim", "Floor", "HouseBoard", "HouseBeam", "Slate"].map(|r| self.mat(r));
        if self.roof == "pitched" {
            self.pitched(&timber, &bark, &wall, 0.);
        }
        let top = self.top;
        let fine = self.q != Quality::Blockout;

        let pilaster = (0.05 * bay).clamp(0.08, 0.6);
        let bulge = 0.5 * pilaster.min(0.02 * width);
        let band = (0.022 * top).clamp(0.06, 0.5);
        let hole = self.window(0.44 * bay, 0.16, 0.86);
        let mut s = self.wall(&wall, bay, top, [0., t], hole, 0.);
        self.model("Bay", true, &s);
        self.sides("Bay");
        s = block(&trim, [0., -1.4 * bulge, top - band], [bay, 0.02, top]);
        s += &block(&trim, [0., -1.3 * bulge, 0.], [bay, 0.02, 1.3 * band]);
        for x in [[0., pilaster], [bay - pilaster, bay]] {
            s += &block(&trim, [x[0], -bulge, 1.3 * band], [x[1], 0.02, top - band]);
        }
        if let Some(h) = hole.filter(|_| fine) {
            s += &self.frame(&trim, h, -0.01, 0.12 * h.half + 0.03, [-0.8 * bulge, t]);
        }
        self.model("Trim", false, &s);
        self.sides("Trim");
        if let Some(h) = hole.filter(|_| self.glass) {
            let body = self.pane(h, 0.6 * t);
            self.model("Glass", false, &body);
            self.sides("Glass");
        }

        let l = self.end_length();
        let gate = self.door(0.2, 1.3, 5., 1.6);
        let gates = self.gates();
        for (part, faced, open) in [("Door", "Gate", true), ("End", "Face", false)] {
            if gates.iter().all(|g| *g != open) {
                continue;
            }
            let o = open.then_some(gate);
            let body = self.wall(&wall, l, self.ends_top(), [0., t], o, 0.);
            self.model(part, true, &body);
            let rim = (0.15 * gate.half).clamp(0.08, 0.4);
            let gap = if open { gate.half + 0.5 * rim } else { 0. };
            let mid = 0.5 * l;
            let mut s = String::new();
            for x in [[t, mid - gap], [mid + gap, l - t]] {
                s += &block(&trim, [x[0], -1.3 * bulge, 0.], [x[1], 0.02, 1.3 * band]);
            }
            if open {
                s += &self.frame(&trim, gate, -0.01, rim, [-bulge - 0.02, t + 0.04]);
            }
            self.model(faced, false, &s);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(part, near);
                self.end(faced, near);
            }
        }
        self.slab(&slate);
        self.paving(
            &format!("{floor}/{floor}/{wall}"),
            (width / 14.).clamp(0.5, 3.),
            0.012,
            0.012,
        );

        if self.columns > 0 {
            let high = self.crown(0.);
            let r = (0.045 * high)
                .min(0.14 * bay)
                .clamp(0.12, 0.035 * width.max(8.));
            let beam = (1.5 * r).min(0.1 * high);
            let shaft = high - beam;
            let profile: Vec<_> = [
                [0.05, 0.],
                [1.45, 0.],
                [1.45, 0.35],
                [1.2, 0.5],
                [1.25, 0.75],
                [1., 1.],
            ]
            .map(|[a, z]| [a * r, z * r])
            .into_iter()
            .chain(
                [
                    [0.86, 1.6],
                    [1., 1.45],
                    [0.9, 1.3],
                    [1.35, 0.45],
                    [1.5, 0.4],
                    [1.5, 0.],
                    [0.05, 0.],
                ]
                .map(|[a, z]| [a * r, shaft - z * r]),
            )
            .collect();
            let body = lathe(&trim, [0.; 3], &profile, self.q.pick(10, 18, 32));
            self.model("Column", true, &body);
            self.model("Beam", true, &block(&wall, [-r, 0., shaft], [r, bay, high]));
            for x in [-self.aisle, self.aisle] {
                self.lines("Column", x, 0.);
                self.bays("Beam", x, 0.);
            }
        }

        match self.roof {
            "vault" => {
                self.vault(&[&wall], &trim);
                self.seam(&wall);
            }
            "flat" => self.lid(&wall),
            "beams" => {
                self.lid(&timber);
                let b = (0.018 * width).clamp(0.06, 0.5).min(0.03 * height);
                let half = self.half[0];
                self.model(
                    "Truss",
                    false,
                    &block(&bark, [-half, -b, height - 2.4 * b], [half, b, height]),
                );
                self.lines("Truss", 0., 0.);
            }
            "open" => self.coping(&trim, 0.03 * height, 0.04),
            _ => {}
        }
    }
}
