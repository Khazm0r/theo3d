//! Short forms for native studio settings. Like the long forms they affect
//! the preview, never the positions, topology or baked light in an exported GLB.
use super::*;

/// Flat studio and light settings as key=value. A bare word switches a
/// setting on. Nested blocks such as film, bloom or spot keep the JSON form.
pub(super) fn settings(cmd: &str, args: &str, unit: Unit) -> Result<Value> {
    if args.starts_with('{') {
        return object(args);
    }
    let mut w = Words::parse(args, unit)?;
    let mut out = json!({});
    if cmd == "light" {
        if let Some(s) = w.pop("from") {
            out["from"] = json!(number_list::<3>(s)?.map(plain));
        }
        if let Some(s) = w.pop("at") {
            out["at"] = json!(unit.xyz(s)?.to_array().map(plain));
        }
        for k in ["radius", "range", "clear"] {
            if let Some(s) = w.pop(k) {
                out[k] = plain(unit.len(s)?);
            }
        }
        amounts(&mut w, &mut out, &["power", "angle", "volume", "flicker"])?;
        texts(&mut w, &mut out, &["color"]);
        if let Some(s) = w.pop("game") {
            out["game"] = match s {
                "true" | "1" => json!(true),
                "false" | "0" => json!(false),
                _ => return Err(error("use game=true or game=false")),
            };
        }
    } else {
        if let Some(s) = w.pop("size") {
            out["size"] = json!(number_list::<2>(s)?.map(plain));
        }
        if let Some(s) = w.pop("sky") {
            let mut colors = s.split(',');
            for k in ["zenith", "horizon", "ground"] {
                let color = colors.next().ok_or_else(|| error(SKY))?;
                out["sky"][k] = json!(color);
            }
            if colors.next().is_some() {
                return Err(error(SKY));
            }
        }
        amounts(
            &mut w,
            &mut out,
            &[
                "samples",
                "bounces",
                "seed",
                "environment",
                "exposure",
                "contrast",
                "occlusion",
                "time",
                "direct_limit",
                "indirect_limit",
                "threads",
            ],
        )?;
        texts(
            &mut w,
            &mut out,
            &["background", "ground", "sampling", "pass"],
        );
        for k in ["denoise", "transparent"] {
            if let Some(s) = w.pop(k) {
                out[k] = match s {
                    "true" | "1" => json!(true),
                    "false" | "0" => json!(false),
                    _ => return Err(error(format!("{k} needs true or false"))),
                };
            }
        }
        while w.has() {
            let k = w.next("a setting")?;
            if !matches!(k, "denoise" | "transparent") || out.get(k).is_some() {
                return Err(error(format!("use {cmd} key=value or JSON, found {k:.48}")));
            }
            out[k] = json!(true);
        }
    }
    w.finish()?;
    if out.as_object().is_some_and(|o| o.is_empty()) {
        return Err(error(format!(
            "{cmd} needs settings, e.g. key=value or JSON"
        )));
    }
    Ok(out)
}
const SKY: &str = "use sky=ZENITH,HORIZON,GROUND with three RRGGBB colours";
/// Whole numbers stay integers, as in a hand-written JSON line.
fn plain(x: f64) -> Value {
    if x.fract() == 0. && x.abs() < 1e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}
fn amounts(w: &mut Words<'_>, out: &mut Value, keys: &[&str]) -> Result<()> {
    for &k in keys {
        if let Some(s) = w.pop(k) {
            // Seeds use the full 32 bits, beyond the range of a coordinate.
            out[k] = match s.parse::<u32>() {
                Ok(n) => json!(n),
                Err(_) => plain(num(s)?),
            };
        }
    }
    Ok(())
}
fn texts(w: &mut Words<'_>, out: &mut Value, keys: &[&str]) {
    for &k in keys {
        if let Some(s) = w.pop(k) {
            out[k] = json!(s);
        }
    }
}
pub(super) fn shaft(args: &str, unit: Unit) -> Result<Value> {
    let mut w = Words::parse(args, unit)?;
    let start = w.point()?;
    let end = w.point()?;
    if start.distance(end) < 0.00001 {
        return Err(error("shaft target must differ from its source"));
    }
    let power = w.amount()?;
    let [inner, outer] = number_list(w.pop("cone").unwrap_or("5,16"))?;
    if !(0.1..=89.).contains(&outer) || inner < 0. || outer - inner < 0.0001 {
        return Err(error("use cone=inner,outer (0 <= inner < outer <= 89)"));
    }
    let scale: [f64; 2] = number_list(w.pop("scale").unwrap_or("2.7,.67"))?;
    let light = json!({
        "at":point(start), "power":power, "color":w.pop("color").unwrap_or("ffe3bc"),
        "volume":w.limited("volume",1.4,0.,100.)?, "radius":w.limited_len("radius",0.12,0.,1e5)?,
        "range":w.size_len("range",start.distance(end)*1.6)?,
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
        let [x, y, z, r] = w.unit.list(p)?;
        guides.push(json!({"target":[x,y,z],"radius":positive(r)?,"weight":weight}));
    }
    Ok((
        depth,
        json!({"paths":paths,"guides":guides,"sky_exit":w.flag("sky")?}),
    ))
}
