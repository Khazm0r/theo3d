//! GPU scene packet. One shared, deinterleaved triangle stream is used for
//! ray queries and interpolation. Repeated placements only add transforms.
use super::failure;
use crate::{
    Camera, FinishPattern, Look, Pass, Result, Vec3,
    detail::Mark,
    material::Palette,
    mesh::Geometry,
    optics::Effects,
    sample::Samples,
    surface::{Corner, Surface},
    texture::Texture,
    world::{Kind, World},
};
pub(super) type Row = [f32; 4];
fn row(v: Vec3, x: f64) -> Row {
    [v.x as f32, v.y as f32, v.z as f32, x as f32]
}
fn u4(a: u32, b: u32, c: u32, d: u32) -> Row {
    [a, b, c, d].map(f32::from_bits)
}

#[derive(Clone, Copy)]
pub(crate) struct Tile {
    offset: u32,
    side: f32,
}

pub(super) struct Instance {
    pub mesh: usize,
    pub transform: [f32; 12],
}

#[derive(Default)]
pub(crate) struct Packed {
    pub(super) vertices: Vec<Row>,
    pub(super) faces: Vec<[Row; 4]>,
    pub(super) materials: Vec<[Row; 19]>,
    pub(super) texels: Vec<u32>,
    pub(super) meshes: Vec<(u32, u32)>,
    pub(super) transforms: Vec<Instance>,
    pub(super) placements: Vec<Row>,
    /// World position and scale of each placement, stored behind them.
    pub(crate) origins: Vec<Row>,
    pub(super) transmission: bool,
    pub(super) sent: super::soils::Sent,
}
impl Packed {
    pub(crate) fn single(
        g: &Geometry,
        surface: Option<&Surface>,
        palette: &Palette,
    ) -> Result<Self> {
        let mut out = Self::default();
        let textures = palette
            .materials
            .iter()
            .map(|m| m.texture.as_ref().map(|t| out.texture(t, false)))
            .collect::<Vec<_>>();
        let first = out.first_material();
        for (i, &id) in palette.indices.iter().enumerate() {
            let m = &palette.materials[id];
            out.material(
                i,
                m.base,
                m.roughness,
                m.metal,
                m.effects.clone(),
                textures[id].as_ref(),
            );
        }
        if let Some(s) = surface.filter(|s| !s.marks.is_empty()) {
            out.marks(first, s.marks.iter().copied());
        }
        let mesh = out.mesh(g, first, |i| {
            surface.map_or([Corner::default(); 3], |s| s.corners[i])
        })?;
        out.instance(mesh, Vec3::ZERO, 1., 0., 1., 0)?;
        out.origins.push([0., 0., 0., 1.]);
        Ok(out)
    }
    pub(crate) fn texture(&mut self, map: &Texture, clamp: bool) -> Tile {
        let offset = self.texels.len() as u32;
        self.texels.extend(
            map.pixels
                .chunks_exact(3)
                .map(|p| u32::from_le_bytes([p[0], p[1], p[2], 0])),
        );
        Tile {
            offset,
            side: if clamp {
                -(map.size as f32)
            } else {
                map.size as f32
            },
        }
    }
    /// Append local-space tangent frames to the existing texture buffer.
    /// Each baked prototype shares its payload across every placement.
    pub(crate) fn normal_map(
        &mut self,
        first: usize,
        tile: &Tile,
        g: &Geometry,
        tangents: &[[f32; 4]],
    ) {
        let start = self.texels.len() as u32;
        for mat in &mut self.materials[first..] {
            mat[7][2] = f32::from_bits(tile.offset);
            mat[7][3] = f32::from_bits(start);
        }
        for f in &g.faces {
            for id in f.indices {
                self.texels.extend(tangents[id as usize].map(f32::to_bits));
            }
        }
    }

    /// Edge distances and body numbers of every corner, see detail/age.rs.
    pub(crate) fn marks(&mut self, first: usize, all: impl Iterator<Item = [Mark; 3]>) {
        // Offset zero stands for a mesh without marks.
        if self.texels.is_empty() {
            self.texels.push(0);
        }
        let start = self.texels.len() as u32;
        for m in &mut self.materials[first..] {
            m[18][2] = f32::from_bits(start);
        }
        self.texels
            .extend(all.flatten().flatten().map(f32::to_bits));
    }

    pub(crate) fn first_material(&self) -> usize {
        self.materials.len()
    }
    pub(crate) fn material(
        &mut self,
        part: usize,
        base: Vec3,
        rough: f64,
        metal: f64,
        e: Effects,
        tile: Option<&Tile>,
    ) {
        let glass = e.optics.glass;
        self.transmission |= glass.is_some();
        let mut m = [[0.; 4]; 19];
        m[10] = row(e.optics.sheen, 0.);
        if let Some(c) = e.optics.coat {
            m[7] = [c.weight as f32, c.roughness as f32, 0., 0.];
        }
        m[0] = row(base, rough);
        m[1] = row(e.optics.emission, metal);
        if let Some(g) = glass {
            m[2] = row(g.absorption, g.amount);
            m[3][0] = g.ior as f32;
            m[11] = row(g.scatter, 0.);
        }
        if let Some(t) = tile {
            m[3][1] = f32::from_bits(t.offset);
            m[3][2] = t.side;
        }
        m[3][3] = part as f32;
        if let Some(d) = e.detail {
            if let Some(w) = d.weather {
                m[16] = [
                    w.waterline.unwrap_or(0.) as f32,
                    w.fade as f32,
                    w.waterline.map_or(0., |_| w.wetness) as f32,
                    w.wear as f32,
                ];
            }
            if let Some(layer) = d.deposit {
                m[8] = row(layer.color, layer.scale);
                m[9] = [
                    layer.coverage as f32,
                    layer.roughness as f32,
                    layer.slope as f32,
                    layer.bump as f32,
                ];
            }
            if let Some(f) = d.flow {
                let [level, fade] = f.crest.unwrap_or_default();
                m[11][3] = f.shore as f32;
                m[12] = row(f.offset, f.foam);
                m[13] = row(f.phase, level);
                m[14] = row(f.color, fade);
                m[15] = row(f.direction, f.streaks);
            }
            m[4] = row(d.basis.n, d.scale);
            m[10][3] = d.grain as f32;
            if let Some(a) = d.age {
                let [e, d, s, r, dust, cracks] = a.values().map(|v| v as f32);
                m[17] = [e, d, s, r];
                m[18] = [dust, cracks, 0., 1.];
            }
            let mode = match d.kind {
                FinishPattern::Stone => 1.,
                FinishPattern::Bark => 2.,
                FinishPattern::Oxide => 3.,
                FinishPattern::Ripples => 4.,
                FinishPattern::Fabric => 5.,
                FinishPattern::Current => 6.,
                FinishPattern::Root => 7.,
                FinishPattern::Moss => 8.,
                FinishPattern::Foliage => 9.,
                // 10 and up, in the order of the enum.
                other => f64::from(other as u32 + 1),
            };
            let none = if d.kind.worked() {
                -Vec3::from_array(d.kind.second())
            } else {
                Vec3::splat(-1.)
            };
            // From 100 the grain follows each body.
            let mode = if d.follow { mode + 100. } else { mode };
            m[5] = row(d.tint.unwrap_or(none), mode);
            m[6] = [
                d.bump as f32,
                d.contrast as f32,
                d.variation as f32,
                f32::from_bits(d.seed),
            ];
        }
        if let Some(ground) = &e.ground {
            m[5] = [f32::from_bits(self.ground(ground)), 0., 0., 200.];
        }
        self.materials.push(m);
    }
    pub(crate) fn mesh(
        &mut self,
        g: &Geometry,
        first: usize,
        attrs: impl Fn(usize) -> [Corner; 3],
    ) -> Result<usize> {
        let start = self.faces.len();
        if g.faces.is_empty() || start + g.faces.len() > 2_097_152 {
            return Err(failure("expected 1..2097152 stored triangles"));
        }
        self.faces.reserve(g.faces.len());
        self.vertices.reserve(g.faces.len() * 3);
        for (i, f) in g.faces.iter().enumerate() {
            let a = attrs(i);
            let mut face = [[0.; 4]; 4];
            face[0] = row(g.normals[i], (first + f.part as usize) as f64);
            let points = f.indices.map(|j| g.vertices[j as usize].as_vec3());
            let [p, q, r] = points;
            if !p.is_finite()
                || !(q - p).cross(r - p).is_finite()
                || (q - p).cross(r - p).length_squared() == 0.
            {
                return Err(failure(
                    "triangle loses area in float32, render this model with --device cpu",
                ));
            }
            for j in 0..3 {
                let [x, y, z] = points[j].to_array();
                self.vertices.push([x, y, z, a[j].uv[0]]);
                let [x, y, z] = a[j].normal;
                face[j + 1] = [x, y, z, a[j].uv[1]];
            }
            self.faces.push(face);
        }
        let id = self.meshes.len();
        self.meshes.push((start as u32, g.faces.len() as u32));
        Ok(id)
    }
    pub(crate) fn instance(
        &mut self,
        mesh: usize,
        p: Vec3,
        zoom: f64,
        s: f64,
        c: f64,
        id: u16,
    ) -> Result<()> {
        let transform = [
            c * zoom,
            -s * zoom,
            0.,
            p.x,
            s * zoom,
            c * zoom,
            0.,
            p.y,
            0.,
            0.,
            zoom,
            p.z,
        ]
        .map(|v| v as f32);
        if !transform.iter().all(|v| v.is_finite())
            || transform[10] <= 0.
            || self.transforms.len() >= 0x3fffff
        {
            return Err(failure("placement outside GPU transform range"));
        }
        self.transforms.push(Instance { mesh, transform });
        self.placements
            .push([c as f32, s as f32, self.meshes[mesh].0 as f32, id as f32]);
        Ok(())
    }
}

/// Keep the same 32 low-discrepancy dimensions as the CPU integrator.
/// Follow the dimensions with the linear transfer table for 8-bit textures.
pub(super) fn sequence(look: &Look) -> Vec<f32> {
    let set = Samples::for_look(look);
    let mut buffer: Vec<f32> = (0..=255)
        .map(|v| crate::color::linear(v as f64 / 255.) as f32)
        .collect();
    for (&film, path) in set.offsets().iter().zip(&set.paths) {
        buffer.extend(film.map(|x| x as f32));
        buffer.extend(path.map(|x| x as f32));
    }
    buffer
}

pub(super) fn uniforms(camera: Camera, world: &World, look: &Look, glass: bool) -> Vec<Row> {
    let pass = match look.pass {
        Pass::Beauty => 0,
        Pass::Albedo => 1,
        Pass::Mask => 2,
        Pass::Depth => 3,
        Pass::Normal => 4,
        Pass::Id => 5,
    };
    let flags = u32::from(glass)
        | (u32::from(world.background.is_some()) << 1)
        | (u32::from(world.ground.is_some()) << 2);
    let mist = world.atmosphere.and_then(|a| a.mist);
    let mut u = vec![
        u4(look.size[0], look.size[1], look.sample_count(), look.seed),
        u4(pass, world.bounces, world.lights.len() as u32, flags),
        [0.; 4], // y offset, height of strip, first sample, exclusive end
        row(camera.eye, camera.half),
        row(camera.right, camera.aspect),
        row(
            camera.up,
            if camera.fov_radians.is_some() { 1. } else { 0. },
        ),
        row(camera.back, camera.near),
        row(camera.space.center, camera.far),
        [
            world.unit as f32,
            world.environment as f32,
            world.occlusion as f32,
            world.indirect_limit as f32,
        ],
        row(world.background.unwrap_or_default(), 0.),
        world.ground.map_or([0.; 4], |(z, c)| row(c, z)),
        world
            .atmosphere
            .map_or([0.; 4], |a| row(a.color, a.density)),
        world.atmosphere.map_or([0.; 4], |a| {
            [
                a.start as f32,
                a.distance as f32,
                a.g as f32,
                a.steps as f32,
            ]
        }),
        {
            let [r, f] = camera.lens.unwrap_or([0., 0.]);
            [r as f32, f as f32, world.direct_limit as f32, 0.]
        },
        world
            .guides
            .first()
            .map_or([0.; 4], |g| row(g.target, g.radius)),
        [
            world.guides.first().map_or(0., |g| g.weight) as f32,
            world.paths as f32,
            u8::from(world.sky_gradient.is_some()) as f32,
            u8::from(mist.is_some()) as f32,
        ],
        world.sky_gradient.map_or([0.; 4], |s| row(s.zenith, 0.)),
        world.sky_gradient.map_or([0.; 4], |s| row(s.horizon, 0.)),
        world.sky_gradient.map_or([0.; 4], |s| row(s.ground, 0.)),
        mist.map_or([0.; 4], |m| {
            [
                m.height as f32,
                m.falloff as f32,
                m.halo as f32,
                m.scale as f32,
            ]
        }),
        mist.map_or([0.; 4], |m| {
            [m.strength as f32, f32::from_bits(m.seed), 0., 0.]
        }),
        mist.map_or([0.; 4], |m| row(m.offset, 0.)),
    ];
    for light in &world.lights {
        let (p, spread, kind) = match light.kind {
            Kind::Point { position } => (position, 0., 1.),
            Kind::Sun { frame, spread } => (frame.n, spread, 0.),
        };
        u.push(row(p, kind));
        u.push(row(light.color, light.power));
        u.push([
            light.radius as f32,
            light.range.unwrap_or_default() as f32,
            spread as f32,
            light.volume as f32,
        ]);
        u.push(light.cone.map_or([0.; 4], |c| row(c.frame.n, c.cosine)));
        u.push(light.cone.map_or([0.; 4], |c| {
            [
                c.feather as f32,
                c.stretch as f32,
                c.breakup as f32,
                f32::from_bits(c.seed),
            ]
        }));
        u.push(light.area.map_or([0.; 4], |a| row(a.x, 1.)));
        u.push(light.area.map_or([0.; 4], |a| row(a.y, 0.)));
        u.push(
            light
                .cone
                .map_or([0.; 4], |c| c.mask.axes.map(|v| v as f32)),
        );
        u.push(light.cone.map_or([0.; 4], |c| {
            [c.mask.offset as f32, c.mask.slope as f32, 0., 0.]
        }));
        u.last_mut().unwrap()[2] = light.clear as f32;
    }
    u.resize(22 + 9 * crate::world::MAX_LIGHTS, [0.; 4]);
    if let Some(map) = &world.caustics {
        u.push(row(map.center, map.scale));
        u.push(row(map.frame.x, map.spec.resolution as f64));
        u.push(row(map.frame.y, map.spec.light as f64));
    } else {
        u.extend([[0.; 4]; 3]);
    }
    for i in 1..4 {
        u.push(
            world
                .guides
                .get(i)
                .map_or([0.; 4], |g| row(g.target, g.radius)),
        );
    }
    u.push([
        world.guides.get(1).map_or(0., |g| g.weight) as f32,
        world.guides.get(2).map_or(0., |g| g.weight) as f32,
        world.guides.get(3).map_or(0., |g| g.weight) as f32,
        u8::from(world.sky_exit) as f32,
    ]);
    u
}
