//! Material assignments are resolved once. The result is a dense palette
//! shared by the renderer and the glTF writer, independent of hash ordering.
use super::{
    Color, Error, Look, Result, TextureSpec, Vec3,
    texture::{MAX_TEXELS, Texture},
};
use serde::Deserialize;
use theo_io::{MAX_PARTS, Scene, valid_id};

#[derive(Clone, Copy, Debug, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mapping {
    #[default]
    Box,
    Xy,
    Xz,
    Yz,
    Cylinder,
    Sphere,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialSpec {
    pub name: Option<String>,
    /// Missing list defines the fallback. A final `*` matches a prefix.
    #[serde(deserialize_with = "crate::strict::selectors")]
    pub parts: Option<Vec<String>>,
    pub color: Color,
    pub metal: f64,
    pub roughness: f64,
    /// Threshold in degrees. Zero forces flat triangle normals.
    pub smooth: f64,
    pub projection: Mapping,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub texture: Option<TextureSpec>,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub detail: Option<crate::DetailSpec>,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub transmission: Option<crate::Transmission>,
    #[serde(deserialize_with = "crate::strict::optional")]
    pub coat: Option<crate::CoatSpec>,
    /// Soils in world metres instead of one colour.
    #[serde(deserialize_with = "crate::strict::optional")]
    pub ground: Option<crate::GroundSpec>,
    pub sheen: Color,
    pub emission: [f64; 3],
}

impl Default for MaterialSpec {
    fn default() -> Self {
        Self {
            name: None,
            parts: None,
            color: Color::Hex("b8c5d0".into()),
            metal: 0.,
            roughness: 0.46,
            smooth: 34.,
            projection: Mapping::Box,
            texture: None,
            detail: None,
            transmission: None,
            coat: None,
            ground: None,
            sheen: Color::Linear([0.; 3]),
            emission: [0.; 3],
        }
    }
}
impl MaterialSpec {
    /// One-line override for simple jobs. The JSON form is lossless and
    /// also covers textures, UV mapping, and the smoothing threshold.
    pub fn paint(text: &str) -> Result<Self> {
        let (parts, style) = match text.split_once('=') {
            Some((ids, style)) => (Some(ids.split(',').map(str::to_owned).collect()), style),
            None => (None, text),
        };
        let mut words = style.split(',');
        let color = words.next().unwrap_or_default();
        let (hex, metal, roughness) = match color {
            "brass" => ("efba62", 1., 0.28),
            "steel" => ("c5cfd7", 1., 0.33),
            "copper" => ("e5966b", 1., 0.3),
            "porcelain" => ("f5f2e7", 0., 0.21),
            "slate" => ("344252", 0.15, 0.49),
            "walnut" => ("874730", 0., 0.54),
            _ => (color, 0., 0.46),
        };
        let parse = |word: Option<&str>, fallback: f64| -> Result<f64> {
            match word {
                Some(s) => s
                    .parse::<f64>()
                    .ok()
                    .filter(|v| (0.0..=1.).contains(v))
                    .ok_or_else(|| Error::invalid("paint", "expected metal and roughness in 0..1")),
                None => Ok(fallback),
            }
        };
        let metal = parse(words.next(), metal)?;
        let roughness = parse(words.next(), roughness)?;
        if words.next().is_some() {
            return Err(Error::invalid(
                "paint",
                "expected [part=]color[,metal[,roughness]]",
            ));
        }
        let color = Color::Hex(hex.into());
        color.read("paint")?;
        Ok(Self {
            parts,
            color,
            metal,
            roughness,
            ..Self::default()
        })
    }
}

pub(crate) struct Finish {
    pub effects: crate::optics::Effects,
    pub name: String,
    pub base: Vec3,
    pub metal: f64,
    pub roughness: f64,
    pub smooth: f64,
    pub mapping: Mapping,
    pub texture: Option<Texture>,
    pub scale: [f64; 2],
    pub rotation: [f64; 2],
    pub variation: Option<u32>,
}

impl Finish {
    pub fn color(&self, uv: [f64; 2]) -> Vec3 {
        self.texture.as_ref().map_or(self.base, |t| t.at(uv))
    }
    fn checked(spec: &MaterialSpec, i: usize, texels: &mut usize) -> Result<Self> {
        let p = format!("materials[{i}]");
        let name = spec
            .name
            .clone()
            .unwrap_or_else(|| format!("Material {}", i + 1));
        if name.trim().is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
            return Err(Error::invalid(
                format!("{p}.name"),
                "expected a printable material name of 1..128 bytes",
            ));
        }
        let base = spec.color.read(&format!("{p}.color"))?;
        for (key, value, max) in [
            ("metal", spec.metal, 1.),
            ("roughness", spec.roughness, 1.),
            ("smooth", spec.smooth, 180.),
        ] {
            if !(0.0..=max).contains(&value) {
                return Err(Error::invalid(
                    format!("{p}.{key}"),
                    format!("expected 0..{max}"),
                ));
            }
        }
        let (scale, rotation) = if let Some(tile) = &spec.texture {
            *texels += tile.validate(&format!("{p}.texture"))?;
            if *texels > MAX_TEXELS {
                return Err(Error::Limit {
                    resource: "texels",
                    max: MAX_TEXELS,
                });
            }
            let (s, c) = libm::sincos(tile.rotate.to_radians());
            (tile.scale, [c, s])
        } else {
            ([1., 1.], [1., 0.])
        };
        Ok(Self {
            name,
            effects: crate::optics::Effects::new(spec, &p)?,
            base,
            metal: spec.metal,
            roughness: spec.roughness,
            smooth: spec.smooth,
            mapping: spec.projection,
            texture: None,
            scale,
            rotation,
            variation: None,
        })
    }
}
pub(crate) struct Palette {
    pub materials: Vec<Finish>,
    pub indices: Vec<usize>,
}
impl Palette {
    pub fn new(scene: &Scene, look: &Look, bake: bool) -> Result<Self> {
        if look.materials.len() > MAX_PARTS + 1 {
            return Err(Error::Limit {
                resource: "materials",
                max: MAX_PARTS + 1,
            });
        }
        let mut assigned = vec![None; scene.parts().len()];
        let mut default = None;
        let mut checked = vec![];
        let mut texels = 0;
        // Sorted by their names, equal and similar ones lie side by side.
        let parts = scene.parts();
        let mut names: Vec<_> = (0..parts.len()).collect();
        names.sort_by_key(|k| parts[*k].id.as_str());
        for (i, spec) in look.materials.iter().enumerate() {
            checked.push(Finish::checked(spec, i, &mut texels)?);
            let path = || format!("materials[{i}].parts");
            let Some(ids) = &spec.parts else {
                if default.replace(i).is_some() {
                    return Err(Error::invalid(path(), "duplicate fallback material"));
                }
                continue;
            };
            if ids.is_empty() || ids.len() > MAX_PARTS {
                return Err(Error::invalid(path(), "expected 1..256 part selectors"));
            }
            for (j, id) in ids.iter().enumerate() {
                let at = || format!("{}[{j}]", path());
                let prefix = id.strip_suffix('*');
                if !valid_id(prefix.unwrap_or(id)) {
                    return Err(Error::invalid(
                        at(),
                        "expected part id or nonempty prefix ending in *",
                    ));
                }
                let name = prefix.unwrap_or(id);
                let from = names.partition_point(|k| parts[*k].id.as_str() < name);
                let fits = |s: &str| prefix.map_or(s == name, |p| s.starts_with(p));
                let mine = names[from..].iter().take_while(|k| fits(&parts[**k].id));
                let mut mine: Vec<_> = mine.copied().collect();
                mine.sort_unstable();
                for k in &mine {
                    if assigned[*k].replace(i).is_some() {
                        let why = format!("part {} assigned twice", parts[*k].id);
                        return Err(Error::invalid(at(), why));
                    }
                }
                if mine.is_empty() {
                    return Err(Error::invalid(at(), format!("no part matches {id}")));
                }
            }
        }
        let fallback = default.unwrap_or(checked.len());
        if default.is_none() && assigned.iter().any(Option::is_none) {
            checked.push(Finish::checked(
                &MaterialSpec::default(),
                fallback,
                &mut texels,
            )?);
        }
        let mut indices: Vec<_> = assigned
            .into_iter()
            .map(|x| x.unwrap_or(fallback))
            .collect();
        let mut remap = vec![0; checked.len()];
        let mut materials = vec![];
        for (i, mut m) in checked.into_iter().enumerate() {
            if !indices.contains(&i) {
                continue;
            }
            if bake {
                if let Some(tile) = look.materials.get(i).and_then(|s| s.texture.as_ref()) {
                    m.texture = Some(Texture::bake(tile, m.base, look.seed)?);
                    m.variation = tile.vary.then_some(tile.seed.unwrap_or(look.seed));
                }
            }
            if let Some(ground) = m.effects.ground.clone().filter(|g| bake && !g.grows()) {
                // Viewers without a ground shader get a plain picture.
                let spec = look.materials[i].ground.as_ref();
                let area = spec.and_then(|s| s.map.as_ref()).and_then(|_| {
                    let parts = scene.parts().iter().zip(&indices);
                    let mine = parts.filter(|(_, k)| **k == i).map(|(p, _)| p);
                    let b = mine
                        .map(|p| p.solid.metrics().bounds)
                        .reduce(theo_geom::Bounds::union)?;
                    m.mapping = Mapping::Xy;
                    Some([b.min.x, b.min.y, b.max.x, b.max.y])
                });
                let side = spec.map_or(256, |s| s.picture.clamp(64, 1024));
                m.texture = Some(ground.picture(side.next_power_of_two(), area));
            }
            remap[i] = materials.len();
            materials.push(m);
        }
        for i in &mut indices {
            *i = remap[*i]
        }
        Ok(Self { materials, indices })
    }
    /// The slice of marks for one part, if its material reads them.
    pub fn marks<'a>(
        &self,
        material: usize,
        surface: &'a crate::surface::Surface,
        faces: std::ops::Range<usize>,
    ) -> Option<&'a [[crate::detail::Mark; 3]]> {
        let detail = self.materials[material].effects.detail?;
        detail.marked().then(|| &surface.marks[faces])
    }
    #[inline]
    pub fn get(&self, part: u32) -> &Finish {
        &self.materials[self.indices[part as usize]]
    }
}
