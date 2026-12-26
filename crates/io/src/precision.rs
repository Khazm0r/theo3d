use crate::{ExportError, Scene};
use theo_geom::{Mesh, Solid, Vec3, check_shell_separation, material_parents, material_volume};

/// Reject material distortion in addition to outright collapses.
const MAX_DRIFT: f64 = 0.001;

pub(crate) fn rounded(p: Vec3) -> Vec3 {
    p.as_vec3().as_dvec3()
}

pub(crate) fn check(solid: &Solid) -> Result<Option<Solid>, String> {
    let source = solid.mesh();
    if source.vertices.iter().all(|&p| rounded(p) == p) {
        return Ok(None);
    }

    let target = Mesh {
        vertices: source.vertices.iter().copied().map(rounded).collect(),
        triangles: source.triangles.clone(),
    };
    let result = if solid.is_swarm() {
        target.validate_swarm()
    } else {
        target.validate()
    };
    let result = result.map_err(|e| e.to_string())?;
    let target = result.mesh();
    let metrics = result.metrics();
    for (i, &tri) in source.triangles.iter().enumerate() {
        let normal = |mesh: &Mesh| {
            let [a, b, c] = tri.map(|j| mesh.vertices[j as usize]);
            (b - a).cross(c - a)
        };
        if normal(source).dot(normal(target)) <= 0.0 {
            return Err(format!("face {i} flipped"));
        }
    }
    let before = solid.metrics();
    for (name, old, new) in [
        ("area", before.area, metrics.area),
        ("volume", before.volume, metrics.volume),
    ] {
        if (old - new).abs() > MAX_DRIFT * old {
            return Err(format!("{name} changed by more than 0.1%"));
        }
    }
    Ok(Some(result))
}

pub(crate) fn check_scene(scene: &Scene) -> Result<(), ExportError> {
    let grouped = scene.roles.len() > 1;
    let rounded = theo_geom::try_parts(
        scene.parts().iter(),
        scene.size().triangles,
        |p| p.solid.metrics().size.triangles,
        |part, p| {
            let copy = check(&p.solid).map_err(|reason| ExportError::Precision { part, reason })?;
            Ok::<_, ExportError>(if grouped { copy } else { None })
        },
    )?;
    if !grouped || rounded.iter().all(Option::is_none) {
        return Ok(());
    }
    // Two individually valid f32 surfaces may close a gap or erase a wall.
    let solids = rounded
        .iter()
        .zip(scene.parts())
        .map(|(r, p)| r.as_ref().unwrap_or(&p.solid));
    check_shell_separation(solids.clone()).map_err(|e| ExportError::Precision {
        part: 0,
        reason: format!("shell separation after rounding: {e}"),
    })?;
    let before = scene
        .parts()
        .iter()
        .zip(&scene.roles)
        .map(|(p, r)| (r.cavity, &p.solid));
    let after = solids.zip(&scene.roles).map(|(s, r)| (r.cavity, s));
    // Global volume alone cannot tell whether an island changed cavities.
    let containment = |e| ExportError::Precision {
        part: 0,
        reason: format!("shell nesting: {e}"),
    };
    if material_parents(before.clone()).map_err(containment)?
        != material_parents(after.clone()).map_err(containment)?
    {
        return Err(ExportError::Precision {
            part: 0,
            reason: "shell nesting changed after rounding".into(),
        });
    }
    let original = material_volume(before);
    let converted = material_volume(after);
    if (original - converted).abs() > MAX_DRIFT * original {
        return Err(ExportError::Precision {
            part: 0,
            reason: "material volume changed by more than 0.1%".into(),
        });
    }
    Ok(())
}
