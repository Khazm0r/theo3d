//! Short forms for native studio settings. Like the long forms they affect
//! the preview, never the positions, topology or baked light in an exported GLB.
use super::*;

pub(super) fn shaft(args: &str) -> Result<Value> {
    let mut w = Words::parse(args)?;
    let start = w.point()?;
    let end = w.point()?;
    if start.distance(end) < 0.00001 {
        return Err(error("shaft target must differ from its source"));
    }
    let power = w.dim()?;
    let [inner, outer] = number_list(w.pop("cone").unwrap_or("5,16"))?;
    if !(0.1..=89.).contains(&outer) || inner < 0. || outer - inner < 0.0001 {
        return Err(error("use cone=inner,outer (0 <= inner < outer <= 89)"));
    }
    let scale: [f64; 2] = number_list(w.pop("scale").unwrap_or("2.7,.67"))?;
    let light = json!({
        "at":point(start), "power":power, "color":w.pop("color").unwrap_or("ffe3bc"),
        "volume":w.limited("volume",1.4,0.,100.)?, "radius":w.limited("radius",0.12,0.,1e5)?,
        "range":w.size("range",start.distance(end)*1.6)?,
        "spot":{"target":point(end),"inner":inner,"outer":outer,"breakup":w.limited("breakup",0.86,0.,1.)?,
          "seed":to_seed(w.pop("seed").unwrap_or("1"))?,
          "gobo":{"scale":scale, "rotate":w.limited("rotate",35.,-360.,360.)?,
            "cutoff":w.limited("cutoff",0.04,-1.,1.)?, "softness":w.limited("softness",0.42,0.02,2.)?}}
    });
    w.finish()?;
    Ok(light)
}
pub(super) fn indirect(w: &mut Words<'_>) -> Result<(usize, Value)> {
    let depth = w.length(6)?;
    let paths = w.n("paths", 1, 4)?;
    let mut guides = Vec::new();
    while w.has() {
        if guides.len() == 4 {
            return Err(error("use at most four indirect light guides"));
        }
        let s = w.next("x,y,z,radius[,weight]")?;
        let (p, weight) = if s.matches(',').count() == 4 {
            let (p, a) = s.rsplit_once(',').unwrap();
            (p, range(num(a)?, 0., 0.85)?)
        } else {
            (s, 0.32)
        };
        let [x, y, z, r] = number_list(p)?;
        guides.push(json!({"target":[x,y,z],"radius":positive(r)?,"weight":weight}));
    }
    Ok((
        depth,
        json!({"paths":paths,"guides":guides,"sky_exit":w.flag("sky")?}),
    ))
}
