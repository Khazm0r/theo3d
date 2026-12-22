use super::*;
pub(super) fn path(w: &mut Words<'_>) -> Result<Vec<(Vec3, f64)>> {
    let mut pts = vec![];
    let unit = w.unit;
    while w.has() {
        let [x, y, z, r] = unit.list(w.next("x,y,z,radius")?)?;
        if pts.len() == 512 {
            return Err(Diagnostic::limit("guides", 512));
        }
        let p = v(x, y, z);
        if pts
            .last()
            .is_some_and(|(q, _): &(Vec3, f64)| q.distance(p) < 0.00001)
        {
            return Err(error("duplicate neighbouring points"));
        }
        pts.push((p, positive(r)?));
    }
    if pts.len() < 2 {
        return Err(error("need at least two guides x,y,z,radius"));
    }
    Ok(pts)
}
impl Builder<'_> {
    pub(super) fn form(&mut self, cmd: &str, w: &mut Words<'_>) -> Result<()> {
        let mat = w.name()?;
        match cmd {
            "box" => self.block(mat, w.point()?, w.point()?, w.vector("angle", O)?),
            "orb" => self.sphere(
                mat,
                w.point()?,
                w.point()?,
                w.vector("angle", O)?,
                w.n("sides", 16, 192)?,
            ),
            "ico" => {
                let p = w.point()?;
                let size = w.point()?;
                self.shape(
                    mat,
                    json!({"icosphere":{"radius":1,"level":w.n("level",1,5)?}}),
                    p,
                    w.vector("angle", O)?,
                    size,
                )
            }
            "cylinder" | "cone" => {
                let p = w.point()?;
                let r = w.dim()?;
                let h = w.dim()?;
                let mut shape = json!({"radius":r,"height":h,"segments":w.n("sides",20,256)?});
                if cmd == "cone" {
                    shape["top"] = json!(w.len("top", 0.)?);
                }
                self.shape(
                    mat,
                    json!({(cmd):shape}),
                    p,
                    w.vector("angle", O)?,
                    Vec3::ONE,
                )
            }
            "hoop" => self.hoop(mat, w.point()?, w.dim()?, w.dim()?, w.n("sides", 32, 256)?),
            "beam" => {
                let a = w.point()?;
                let b = w.point()?;
                let d = b - a;
                let size = v(w.dim()?, w.dim()?, positive(d.length())?);
                let angle = v(
                    0.,
                    d.truncate().length().atan2(d.z).to_degrees(),
                    d.y.atan2(d.x).to_degrees(),
                );
                self.block(mat, (a + b) * 0.5, size, angle)
            }
            "tube" => self.tube(
                mat,
                &path(w)?,
                w.n("sides", 10, 128)?,
                w.n("steps", 2, 32)?,
                w.opt("flute", 0.)?,
                w.opt("twist", 0.)?,
            ),
            "lathe" => {
                let p = w.point()?;
                let mut profile = vec![];
                let unit = w.unit;
                while w.has() {
                    profile.push(unit.list(w.next("radius,height")?)?);
                }
                self.lathe(mat, p, &profile, w.n("sides", 40, 256)?)
            }
            "loft" => {
                let mut rings = vec![];
                let unit = w.unit;
                while w.has() {
                    rings.push(
                        w.next("x,y,z|x,y,z|...")?
                            .split('|')
                            .map(|s| unit.xyz(s))
                            .collect::<Result<Vec<_>>>()?,
                    );
                }
                self.loft(mat, &rings, w.pop("caps").unwrap_or("fan"))
            }
            _ => Err(error(format!("unknown shape {:.48}", cmd))),
        }
    }
}
