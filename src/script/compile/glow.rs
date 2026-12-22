//! Lights carried by models and what a `light` line says about the game.
use super::*;
use crate::world::lamps::Tag;

/// `glow x,y,z power=.4 range=3 color=ffc070 flicker=.2 radius=.05`
pub(super) fn glow(args: &str, unit: Unit) -> Result<Value> {
    let mut w = Words::parse(args, unit)?;
    let at = w.point()?;
    let power = w.limited("power", 0.4, 0.0001, 1e6)?;
    let color = w.pop("color").unwrap_or("ffc070");
    if color.len() != 6 || !color.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(error("use color=RRGGBB").detail("option", "color"));
    }
    let glow = json!({"at":point(at),"power":power,"color":color,
        "range":w.limited_len("range",(25.*power).sqrt(),0.001,1e5)?,
        "radius":w.limited_len("radius",0.05,0.,1e3)?,
        "flicker":w.limited("flicker",0.,0.,1.)?});
    w.finish()?;
    Ok(glow)
}

/// Take `game` and `flicker` out of a light, the renderer has no use for them.
pub(super) fn tag(light: &mut Value, game: bool) -> Result<Option<Tag>> {
    let Some(map) = light.as_object_mut() else {
        return Ok(None);
    };
    let mut tag = Tag { game, flicker: 0. };
    if let Some(v) = map.remove("game") {
        tag.game = v
            .as_bool()
            .ok_or_else(|| error("use game=true or game=false").detail("option", "game"))?;
    }
    if let Some(v) = map.remove("flicker") {
        tag.flicker = v
            .as_f64()
            .filter(|x| (0.0..=1.).contains(x))
            .ok_or_else(|| error("value must be in 0..1").detail("option", "flicker"))?;
    }
    Ok((!tag.game || tag.flicker > 0.).then_some(tag))
}
