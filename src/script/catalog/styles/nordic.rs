//! Dark carved wood, shields, a long hearth and a steep roof.
use super::*;

pub(super) const STYLE: Style = Style {
    name: "nordic",
    prefix: "ThNordic",
    arch: "flat",
    roof: "pitched",
    windows: "high",
    bay: 0.26,
    columns: 8.,
    thick: [0.04, 0.4, 1.4],
    lamp: ("ffc488", 0.9),
    materials: r#"mat ThNordicWall 4f3a29 detail=stone frequency=1 contrast=.3 bump=.1 rough=.8 smooth=30
mat ThNordicTrim 6a4a30 detail=stone frequency=1 contrast=.2 bump=.05 rough=.7 smooth=30"#,
};

impl Kit<'_> {
    pub(super) fn nordic(&mut self) {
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
