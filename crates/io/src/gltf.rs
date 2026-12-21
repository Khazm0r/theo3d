//! glTF 2.0 with a single buffer, one mesh per part and no external files.
//! All buffer sizes fit in u32 under the scene limits, including on 32-bit hosts.
use crate::{Format, Scene};
use base64::prelude::{BASE64_STANDARD, Engine};
use serde_json::{Value, json};
use std::io::{self, Write};

#[derive(Default)]
struct Buffer {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

fn pad(bytes: &mut Vec<u8>, value: u8) {
    bytes.resize(bytes.len().next_multiple_of(4), value);
}

fn append_indices(bytes: &mut Vec<u8>, vertex_count: usize, faces: &[[u32; 3]]) -> u32 {
    // glTF forbids the primitive restart value 65535 as a u16 index.
    if vertex_count <= u16::MAX as usize {
        for &idx in faces.iter().flatten() {
            bytes.extend((idx as u16).to_le_bytes());
        }
        5123
    } else {
        for &idx in faces.iter().flatten() {
            bytes.extend(idx.to_le_bytes());
        }
        5125
    }
}

impl Buffer {
    fn view(&mut self, start: usize, target: u32) -> usize {
        let length = self.data.len() - start;
        self.views.push(json!({
            "buffer":0, "byteOffset":start, "byteLength":length, "target":target,
        }));
        pad(&mut self.data, 0);
        self.views.len() - 1
    }

    fn append(&mut self, scene: &Scene, part: usize) -> (usize, usize) {
        let mesh = scene.parts()[part].solid.mesh();
        let start = self.data.len();
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in &mesh.vertices {
            // Rotation by -90 degrees around X, preserving winding and metres.
            let v = [p.x as f32, p.z as f32, -(p.y as f32)];
            for k in 0..3 {
                min[k] = min[k].min(v[k]);
                max[k] = max[k].max(v[k]);
                self.data.extend(v[k].to_le_bytes());
            }
        }
        let view = self.view(start, 34962);
        let positions = self.accessors.len();
        self.accessors.push(json!({
            "bufferView":view, "componentType":5126, "count":mesh.vertices.len(),
            "type":"VEC3", "min":min, "max":max,
        }));

        let start = self.data.len();
        let reversed;
        let indices = if scene.role(part).is_some_and(|r| r.cavity) {
            reversed = mesh
                .triangles
                .iter()
                .map(|&f| scene.oriented(part, f))
                .collect::<Vec<_>>();
            &reversed
        } else {
            &mesh.triangles
        };
        let component = append_indices(&mut self.data, mesh.vertices.len(), indices);
        let view = self.view(start, 34963);
        let indices = self.accessors.len();
        self.accessors.push(json!({
            "bufferView":view, "componentType":component,
            "count":mesh.triangles.len()*3, "type":"SCALAR",
        }));
        (positions, indices)
    }
}

pub(crate) fn write(scene: &Scene, format: Format, out: &mut impl Write) -> io::Result<()> {
    let mut buffer = Buffer::default();
    let mut nodes = Vec::new();
    let mut meshes = Vec::new();
    buffer
        .data
        .reserve(scene.size().vertices * 12 + scene.size().triangles * 6);
    for (i, p) in scene.parts().iter().enumerate() {
        let (positions, indices) = buffer.append(scene, i);
        nodes.push(json!({"name":p.id, "mesh":i}));
        if let Some(role) = scene.role(i) {
            nodes[i]["extras"] = json!({"component":role.component,"cavity":role.cavity});
        }
        meshes.push(json!({
            "name":p.id,
            "primitives":[{"attributes":{"POSITION":positions},"indices":indices,"mode":4}],
        }));
    }
    let ids: Vec<_> = (0..nodes.len()).collect();
    let document = json!({
        "asset":{"version":"2.0","generator":concat!("Theo ",env!("CARGO_PKG_VERSION"))},
        "scene":0, "scenes":[{"nodes":ids}], "nodes":nodes, "meshes":meshes,
        "bufferViews":buffer.views, "accessors":buffer.accessors,
    });
    write_gltf_container(document, buffer.data, format, out)
}

/// Package a complete glTF JSON object with one self-contained binary buffer.
/// The caller supplies and validates its views, accessors and scene graph.
/// This transport step owns buffer length, chunk padding and URI encoding.
pub fn write_gltf_container(
    mut document: Value,
    data: Vec<u8>,
    format: Format,
    mut out: impl Write,
) -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "invalid glTF container");
    if !document.is_object()
        || data.is_empty()
        || data.len() > u32::MAX as usize - 3
        || !matches!(format, Format::Glb | Format::Gltf)
    {
        return Err(invalid());
    }
    document["buffers"] = json!([{"byteLength":data.len()}]);
    if format == Format::Gltf {
        let mut uri = String::from("data:application/octet-stream;base64,");
        BASE64_STANDARD.encode_string(&data, &mut uri);
        document["buffers"][0]["uri"] = Value::String(uri);
        serde_json::to_writer(&mut out, &document)?;
    } else {
        return write_binary(document, data, out);
    }
    Ok(())
}

pub(super) fn write_binary(
    document: Value,
    mut data: Vec<u8>,
    mut out: impl Write,
) -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "oversize binary glTF");
    {
        let mut json = serde_json::to_vec(&document)?;
        pad(&mut json, b' ');
        pad(&mut data, 0);
        let length = 28u64 + json.len() as u64 + data.len() as u64;
        if length > u32::MAX as u64 {
            return Err(invalid());
        }
        out.write_all(b"glTF")?;
        out.write_all(&2_u32.to_le_bytes())?;
        out.write_all(&(length as u32).to_le_bytes())?;
        for (tag, chunk) in [(b"JSON", json), (b"BIN\0", data)] {
            out.write_all(&(chunk.len() as u32).to_le_bytes())?;
            out.write_all(tag)?;
            out.write_all(&chunk)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_container_pads_without_changing_the_declared_payload() {
        let mut bytes = Vec::new();
        write_gltf_container(json!({}), vec![1, 2, 3], Format::Glb, &mut bytes).unwrap();
        let chunk = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let doc: Value = serde_json::from_slice(&bytes[20..20 + chunk]).unwrap();
        assert_eq!(doc["buffers"][0]["byteLength"], 3);
        assert_eq!(&bytes[28 + chunk..], &[1, 2, 3, 0]);
        let mut text = Vec::new();
        write_gltf_container(json!({}), vec![1, 2, 3], Format::Gltf, &mut text).unwrap();
        let doc: Value = serde_json::from_slice(&text).unwrap();
        assert_eq!(
            doc["buffers"][0]["uri"],
            "data:application/octet-stream;base64,AQID"
        );
        for (doc, data, f) in [
            (Value::Null, vec![1], Format::Glb),
            (json!({}), vec![], Format::Glb),
            (json!({}), vec![1], Format::Obj),
        ] {
            assert!(write_gltf_container(doc, data, f, io::sink()).is_err());
        }
    }

    #[test]
    fn restart_index_switches_width_and_padding_is_outside_view() {
        let mut bytes = vec![];
        assert_eq!(append_indices(&mut bytes, 65535, &[[0, 1, 65534]]), 5123);
        assert_eq!(bytes, [0, 0, 1, 0, 254, 255]);
        pad(&mut bytes, 0);
        assert_eq!(bytes.len(), 8);
        bytes.clear();
        assert_eq!(append_indices(&mut bytes, 65536, &[[0, 1, 65535]]), 5125);
        assert_eq!(bytes, [0, 0, 0, 0, 1, 0, 0, 0, 255, 255, 0, 0]);
    }
}
