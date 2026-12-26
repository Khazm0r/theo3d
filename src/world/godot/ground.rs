//! Files, materials and nodes for grounds made of soils. The textures come
//! with import settings, every Godot 4 reads them the same way.
use super::super::ground::Ground;
use super::{Job, Path, Result, fs, json};
use std::fmt::Write as _;
use theo_render::{GroundSpec, Layer, Soil, blade_colors, numbers_png, tiles_png};

/// One material and the name it replaces.
struct Entry<'a> {
    name: String,
    spec: &'a GroundSpec,
    layers: Vec<Layer>,
}
pub(super) struct Soils<'a> {
    entries: Vec<Entry<'a>>,
    /// Soils of all materials in the order of the texture.
    soils: Vec<Layer>,
    ground: Option<&'a Ground>,
    first: usize,
}
impl<'a> Soils<'a> {
    pub fn new(job: &'a Job, ground: Option<&'a Ground>) -> Option<Self> {
        let mut entries: Vec<Entry<'a>> = vec![];
        let mut first = 0;
        for (i, p) in job
            .prototypes
            .iter()
            .enumerate()
            .filter(|(_, p)| p.atlas.is_none())
        {
            for m in p.look.iter().flat_map(|l| &l.materials) {
                let (Some(name), Some(spec)) = (&m.name, &m.ground) else {
                    continue;
                };
                if spec.map.is_some() && entries.iter().all(|e| e.spec.map.is_none()) {
                    first = i;
                }
                if entries.iter().all(|e| e.name != *name) {
                    entries.push(Entry {
                        name: name.clone(),
                        spec,
                        layers: spec.layers(),
                    });
                }
            }
        }
        let mut soils: Vec<Layer> = vec![];
        for l in entries.iter().flat_map(|e| &e.layers) {
            if soils.iter().all(|s| s.soil != l.soil) {
                soils.push(*l);
            }
        }
        (!entries.is_empty()).then_some(Self {
            entries,
            soils,
            ground,
            first,
        })
    }
    fn index(&self, soil: Soil) -> usize {
        self.soils.iter().position(|l| l.soil == soil).unwrap_or(0)
    }
    fn grows(&self) -> Option<&'a Ground> {
        self.ground.filter(|g| g.grass.iter().any(|&v| v > 0))
    }
    pub fn blades(&self) -> bool {
        self.grows().is_some()
    }
    /// Number of files and resources of the scene.
    pub fn steps(&self) -> usize {
        2 + self.entries.len()
            + usize::from(self.ground.is_some())
            + if self.grows().is_some() { 4 } else { 0 }
    }
    pub fn files(&self) -> Vec<&'static str> {
        let mut names = vec!["ground.gdshader", "ground_tiles.png"];
        if self.ground.is_some() {
            names.push("ground_map.png");
        }
        if self.grows().is_some() {
            names.extend(["grass.gd", "grass.gdshader", "ground_grass.png"]);
        }
        names
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::write(
            dir.join("ground.gdshader"),
            include_str!("../ground/ground.gdshader"),
        )?;
        fs::write(dir.join("ground_tiles.png"), tiles_png(&self.soils)?)?;
        fs::write(
            dir.join("ground_tiles.png.import"),
            settings(
                "2d_array_texture",
                "CompressedTexture2DArray",
                self.soils.len() + 1,
            ),
        )?;
        if let Some(g) = self.ground {
            let numbers: Vec<u8> = g.map.weights.iter().flatten().copied().collect();
            picture(dir, "ground_map.png", &numbers, g.map.size)?;
        }
        if let Some(g) = self.grows() {
            picture(dir, "ground_grass.png", &g.grass, g.map.size)?;
            fs::write(dir.join("grass.gd"), include_str!("../ground/grass.gd"))?;
            fs::write(
                dir.join("grass.gdshader"),
                include_str!("../ground/grass.gdshader"),
            )?;
        }
        Ok(())
    }
    pub fn external(&self, scene: &mut String) {
        let mut add = |kind: &str, file: &str, id: &str| {
            writeln!(
                scene,
                "[ext_resource type=\"{kind}\" path=\"{file}\" id=\"{id}\"]"
            )
            .unwrap();
        };
        add("Shader", "ground.gdshader", "5_ground");
        add("Texture2DArray", "ground_tiles.png", "5_tiles");
        if self.ground.is_some() {
            add("Texture2D", "ground_map.png", "5_map");
        }
        if self.grows().is_some() {
            add("Script", "grass.gd", "5_blades");
            add("Shader", "grass.gdshader", "5_grass");
            add("Texture2D", "ground_grass.png", "5_dense");
        }
    }
    pub fn materials(&self, scene: &mut String) {
        for (i, e) in self.entries.iter().enumerate() {
            // Unused places repeat the first soil.
            let five = || (0..5).map(|k| e.layers.get(k).unwrap_or(&e.layers[0]));
            let color = |f: fn(&Layer) -> [f64; 3]| list("Vector3", five().flat_map(f));
            let index: Vec<_> = five().map(|l| self.index(l.soil).to_string()).collect();
            let form = five().flat_map(|l| {
                [
                    l.metres,
                    l.relief,
                    l.drifting,
                    f64::from(u8::from(l.soil.laid())),
                ]
            });
            write!(
                scene,
                r#"
[sub_resource type="ShaderMaterial" id="Ground{i}"]
resource_local_to_scene = true
shader = ExtResource("5_ground")
shader_parameter/tiles = ExtResource("5_tiles")
shader_parameter/count = {}
shader_parameter/broad_layer = {}
shader_parameter/patches = {}
shader_parameter/layer = PackedInt32Array({})
shader_parameter/low = {}
shader_parameter/high = {}
shader_parameter/accent = {}
shader_parameter/drift = {}
shader_parameter/form = {}
shader_parameter/rough = {}
"#,
                e.layers.len(),
                self.soils.len(),
                e.spec.cover.growth(e.spec.season).patches,
                index.join(", "),
                color(|l| l.low.to_array()),
                color(|l| l.high.to_array()),
                color(|l| l.accent.to_array()),
                color(|l| l.drift.to_array()),
                list("Float32", form),
                list("Vector2", five().flat_map(|l| l.rough)),
            )
            .unwrap();
            if let (Some(g), true) = (self.ground, e.spec.map.is_some()) {
                write!(
                    scene,
                    "shader_parameter/mapped = true\nshader_parameter/weights = ExtResource(\"5_map\")\nshader_parameter/area = {}\n",
                    placed(g)
                )
                .unwrap();
            }
        }
        let Some(g) = self.grows() else { return };
        let layers = g.spec.layers();
        let two = &layers[..2];
        let ends = |k: usize| {
            list(
                "Vector3",
                two.iter().flat_map(|l| blade_colors(l)[k].to_array()),
            )
        };
        write!(
            scene,
            r#"
[sub_resource type="ShaderMaterial" id="Grass"]
resource_local_to_scene = true
shader = ExtResource("5_grass")
shader_parameter/tiles = ExtResource("5_tiles")
shader_parameter/weights = ExtResource("5_map")
shader_parameter/dense = ExtResource("5_dense")
shader_parameter/area = {}
shader_parameter/broad_layer = {}
shader_parameter/root_color = {}
shader_parameter/tip_color = {}
shader_parameter/drift = {}
shader_parameter/drifting = Vector2({}, {})
shader_parameter/height = {}
shader_parameter/span = Vector2({}, {})
shader_parameter/flowers = {}
"#,
            placed(g),
            self.soils.len(),
            ends(0),
            ends(1),
            list("Vector3", two.iter().flat_map(|l| l.drift.to_array())),
            two[0].drifting,
            two[1].drifting,
            g.growth.height,
            g.span[0],
            g.span[1],
            g.growth.flowers,
        )
        .unwrap();
    }
    /// The material table of the root node.
    pub fn property(&self, scene: &mut String) {
        let list: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| format!("{}: SubResource(\"Ground{i}\")", json!(e.name)))
            .collect();
        writeln!(scene, "grounds = {{{}}}", list.join(", ")).unwrap();
    }
    pub fn node(&self, scene: &mut String) {
        let Some(g) = self.grows() else { return };
        let count = g.grid[0] * g.grid[1];
        let tiles: Vec<_> = (0..count)
            .map(|i| format!("SubResource(\"{}H{}\")", g.turf().0, self.first + i))
            .collect();
        write!(
            scene,
            r#"
[node name="Grass" type="Node3D" parent="."]
script = ExtResource("5_blades")
material = SubResource("Grass")
tiles = Array[HeightMapShape3D]([{}])
columns = {}
step = {}
area = {}
span = Vector2({}, {})
"#,
            tiles.join(", "),
            g.grid[0],
            g.turf().1,
            area(g),
            g.span[0],
            g.span[1],
        )
        .unwrap();
        if g.spec.shift != [0.; 2] {
            writeln!(scene, "shift = {}", shift(g.spec.shift)).unwrap();
        }
    }
}
/// A place in a larger world for the engine.
pub(super) fn shift([x, y]: [f64; 2]) -> String {
    format!("Vector3({x}, 0, {})", -y + 0.)
}
/// Numbers as a packed array of the engine.
fn list(kind: &str, numbers: impl IntoIterator<Item = f64>) -> String {
    let text: Vec<_> = numbers
        .into_iter()
        .map(|n| (n as f32).to_string())
        .collect();
    format!("Packed{kind}Array({})", text.join(", "))
}
/// Corner of the ground with the smallest X and Y, and its size.
fn area(g: &Ground) -> String {
    let [w, h] = g.map.size.map(|n| n as f64 * g.map.texel);
    let [x, y] = g.map.origin;
    format!("Vector4({x}, {y}, {w}, {h})")
}
/// The same in a larger world, as the shaders read it.
fn placed(g: &Ground) -> String {
    let [w, h] = g.map.size.map(|n| n as f64 * g.map.texel);
    let [x, y] = [0, 1].map(|k| g.map.origin[k] + g.spec.shift[k]);
    format!("Vector4({x}, {y}, {w}, {h})")
}
fn picture(dir: &Path, name: &str, data: &[u8], size: [usize; 2]) -> Result<()> {
    fs::write(dir.join(name), numbers_png(data, size)?)?;
    fs::write(
        dir.join(format!("{name}.import")),
        settings("texture", "CompressedTexture2D", 0),
    )?;
    Ok(())
}
/// Lossless numbers. Godot adds its own paths on the first import.
fn settings(importer: &str, kind: &str, slices: usize) -> String {
    let more = if slices > 0 {
        format!("mipmaps/generate=true\nslices/horizontal=1\nslices/vertical={slices}\n")
    } else {
        "mipmaps/generate=false\nprocess/fix_alpha_border=false\nprocess/premult_alpha=false\n\
         detect_3d/compress_to=0\n"
            .to_owned()
    };
    format!(
        "[remap]\n\nimporter=\"{importer}\"\ntype=\"{kind}\"\n\n[params]\n\n\
         compress/mode=0\ncompress/channel_pack=0\n{more}"
    )
}
