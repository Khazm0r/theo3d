//! Deterministic UVs for the game exporter. Coordinates belong to corners.
//! Geometry, normals and part identities are unaffected by island seams.
mod bake;
mod charts;
mod normal;
use super::{Error, Result, Vec3, image, material::Palette, mesh::Geometry, surface::Surface};
use bake::Baker;
use charts::{Tri, cross};
pub(crate) use normal::Projector;
use serde_json::{Value, json};

/// Packing options in pixels. Atlas width and height are equal.
#[derive(Clone, Copy, Debug)]
pub struct AtlasOptions {
    pub size: u32,
    pub padding: u32,
}

pub(crate) type Frame = [[f32; 4]; 3];
pub(crate) struct Atlas {
    pub tangents: Vec<Frame>,
    pub png: Vec<u8>,
    pub normal: Option<normal::Map>,
    pub surface: Option<[Vec<u8>; 2]>,
    pub report: Value,
    pub rmse: f64,
}

fn tangent(normal: [f32; 3], v: Vec3, sign: f64, tri: [Vec3; 3], uv: Tri) -> Result<[f32; 4]> {
    let n = Vec3::from_array(normal.map(f64::from)).normalize();
    let mut t = v.cross(n) * sign;
    // At a smooth silhouette the interpolated normal can be parallel to
    // the chart's v axis. Use the actual face derivative as a fallback.
    let du = ((tri[1] - tri[0]) * (uv[2][1] - uv[0][1])
        - (tri[2] - tri[0]) * (uv[1][1] - uv[0][1]))
        * sign;
    if t.dot(du) < 0. {
        t = -t;
    }
    if t.length_squared() < 1e-14 {
        t = du - n * n.dot(du);
    }
    t = t.normalize();
    if !t.is_finite() || t.dot(n).abs() > 1e-5 {
        return Err(Error::invalid(
            "atlas.tangents",
            "cannot construct an orthogonal tangent",
        ));
    }
    Ok([t.x as f32, t.y as f32, t.z as f32, sign as f32])
}

pub(crate) fn build(
    g: &Geometry,
    surface: &mut Surface,
    palette: &Palette,
    store: &[bool],
    options: AtlasOptions,
    projection: Option<(&Projector, crate::camera::Space, bool)>,
) -> Result<Atlas> {
    let side = options.size as usize;
    let padding = options.padding as usize;
    if !(32..=2048).contains(&side) || !side.is_power_of_two() {
        return Err(Error::invalid(
            "atlas.size",
            "expected a power of two in 32..2048",
        ));
    }
    if !(1..=8).contains(&padding) {
        return Err(Error::invalid("atlas.padding", "expected 1..8 pixels"));
    }
    if g.faces.len() > 262_144 {
        return Err(Error::Limit {
            resource: "atlas triangles",
            max: 262_144,
        });
    }
    let mut charts = charts::collect(g, surface, store);
    charts::pack(&mut charts, side, padding)?;
    let mut frame = vec![[[0.; 4]; 3]; g.faces.len()];
    let mut uv = vec![[[0.; 2]; 3]; g.faces.len()];
    let mut total_area = 0.;
    let mut packed = 0usize;
    let mut work = 8_000_000;
    let mut tiny = 0;
    let mut min_area = f64::INFINITY;
    for chart in &charts {
        packed += chart.size[0] * chart.size[1];
        for &f in &chart.faces {
            let tri = g.triangle(f as u32);
            let u = tri.map(|p| chart.map(p, padding, side).map(f64::from));
            let det = cross(u[0], u[1], u[2]);
            let axis = chart.bitangent_axis();
            if !det.is_finite() || det == 0. || !chart.valid_sign(det) {
                return Err(Error::invalid(
                    "atlas.uv",
                    format!("UV precision lost on face {f}"),
                ));
            }
            for (k, c) in surface.corners[f].iter().enumerate() {
                frame[f][k] = tangent(c.normal, axis, det.signum(), tri, u)?;
            }
            uv[f] = u;
            let area = det.abs() * 0.5;
            let px = area * (side * side) as f64;
            total_area += area;
            tiny += usize::from(px < 1.);
            min_area = min_area.min(px);
        }
        // Repeat the test on the actual binary32 coordinates in the file.
        if charts::overlaps(&chart.faces, |i| uv[i], &mut work) {
            return Err(Error::invalid(
                "atlas.overlap",
                "overlap or pair budget exceeded after UV rounding",
            ));
        }
    }
    let baker = Baker {
        g,
        palette,
        source: surface,
        uv: &uv,
        side,
    };
    let mut sites = projection.map(|_| vec![u32::MAX; side * side]);
    let texture = baker.bake(&charts, sites.as_deref_mut())?;
    let mut surface_tiles = None;
    let normal = if let (Some((projector, space, paint)), Some(sites)) = (projection, sites) {
        let direct = if paint {
            let painted = projector.paint(&baker, &frame, &sites, space)?;
            surface_tiles = Some(painted.tiles);
            painted.normals
        } else {
            None
        };
        Some(match direct {
            Some(map) => map,
            None => projector.bake(&baker, &frame, &sites, space)?,
        })
    } else {
        None
    };
    let (rmse, peak, samples) = baker.errors(&charts, &texture);
    let mut png = Vec::new();
    image::encode(
        &mut png,
        [options.size; 2],
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        true,
        &texture.pixels,
    )?;
    for chart in &charts {
        for &i in &chart.faces {
            for (c, p) in surface.corners[i].iter_mut().zip(uv[i]) {
                c.uv = p.map(|v| v as f32);
            }
        }
    }
    Ok(Atlas {
        tangents: frame,
        normal,
        surface: surface_tiles,
        png,
        rmse,
        report: json!({"size":side,"padding":padding,"islands":charts.len(),
        "uv_area":total_area,"reserved_area":packed as f64/(side*side) as f64,"subpixel_triangles":tiny,
        "min_triangle_pixels":min_area,"overlaps":0,"degenerate":0,"color_rmse":rmse,"peak_channel_error":peak,
        "color_samples":samples,"tangents":true}),
    })
}
