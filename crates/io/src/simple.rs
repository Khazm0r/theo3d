use crate::{Scene, precision};
use std::io::{self, Write};

pub(crate) fn obj(scene: &Scene, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "# Theo | metres | Z up\ns off")?;
    let mut base = 1u32;
    for (i, part) in scene.parts().iter().enumerate() {
        writeln!(out, "o {}", part.id)?;
        let mesh = part.solid.mesh();
        for p in &mesh.vertices {
            writeln!(out, "v {} {} {}", p.x, p.y, p.z)?;
        }
        for tri in &mesh.triangles {
            let [a, b, c] = scene.oriented(i, *tri).map(|v| v + base);
            writeln!(out, "f {a} {b} {c}")?;
        }
        base += mesh.vertices.len() as u32;
    }
    Ok(())
}

pub(crate) fn stl(scene: &Scene, out: &mut impl Write) -> io::Result<()> {
    let mut header = [0u8; 80];
    let label = b"Theo | coordinates in metres | Z up";
    header[..label.len()].copy_from_slice(label);
    out.write_all(&header)?;
    out.write_all(&(scene.size().triangles as u32).to_le_bytes())?;
    for (i, part) in scene.parts().iter().enumerate() {
        let mesh = part.solid.mesh();
        for tri in &mesh.triangles {
            let [a, b, c] = scene
                .oriented(i, *tri)
                .map(|i| precision::rounded(mesh.vertices[i as usize]));
            let normal = (b - a).cross(c - a).normalize();
            let mut record = [0u8; 50];
            for (bytes, point) in record.chunks_exact_mut(12).zip([normal, a, b, c]) {
                for (field, v) in bytes.chunks_exact_mut(4).zip(point.to_array()) {
                    field.copy_from_slice(&(v as f32).to_le_bytes());
                }
            }
            // The final two bytes are the zero attribute byte count.
            out.write_all(&record)?;
        }
    }
    Ok(())
}
