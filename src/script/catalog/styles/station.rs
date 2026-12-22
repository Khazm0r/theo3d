//! Metal panels, strips of light and round bulkheads.
use super::*;

pub(super) const STYLE: Style = Style {
    name: "station",
    prefix: "ThStation",
    arch: "flat",
    roof: "flat",
    windows: "none",
    bay: 0.3,
    columns: 16.,
    thick: [0.05, 0.5, 1.8],
    lamp: ("dcecff", 0.9),
    materials: r#"mat ThStationWall 8b939b detail=stone frequency=1 contrast=.3 bump=.1 rough=.8 smooth=30
mat ThStationTrim 4a525b detail=stone frequency=1 contrast=.2 bump=.05 rough=.7 smooth=30"#,
};

impl Kit<'_> {
    pub(super) fn station(&mut self) {
        let [wall, trim] = ["Wall", "Trim"].map(|r| self.mat(r));
        if self.roof == "pitched" {
            self.pitched(&trim, &trim, &wall, 0.);
        }
        let hole = self.window(0.4 * self.bay, 0.2, 0.75);
        let body = self.wall(&wall, self.bay, self.top, [0., self.thick], hole, 0.);
        self.model("Bay", true, &body);
        self.sides("Bay");
        let gate = self.door(0.2, 1.3, 5., 1.7);
        let gates = self.gates();
        for (part, open) in [("Door", true), ("End", false)] {
            let size = [self.end_length(), self.ends_top()];
            let o = open.then_some(gate);
            let body = self.wall(&wall, size[0], size[1], [0., self.thick], o, 0.);
            self.model(part, true, &body);
            for (near, _) in [true, false].into_iter().zip(gates).filter(|g| g.1 == open) {
                self.end(part, near);
            }
        }
        self.slab(&trim);
        match self.roof {
            "vault" => self.vault(&[&wall], &trim),
            "pitched" => {}
            "open" => self.coping(&trim, 0.03 * self.size[2], 0.05),
            _ => self.lid(&wall),
        }
    }
}
