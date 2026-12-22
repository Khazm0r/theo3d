//! Byte-preserving EXT_meshopt_compression for canonical, single-buffer Theo GLBs.
//! No vertex reordering, topology changes, filters or quantization. Images stay PNG.
//! Views follow the original order, so the exact original padding is recoverable.
mod codec;
use serde_json::{Value, json};
use std::io::{self, Result};

const EXT: &str = "EXT_meshopt_compression";
/// Above the world payload limit, including metadata and packing overhead.
pub const MAX_BYTES: usize = 256 * 1024 * 1024;

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "expected a valid Theo GLB with contiguous views and matching Meshopt layout",
    )
}
fn require(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}
fn size(v: &Value) -> Result<usize> {
    v.as_u64()
        .filter(|n| *n <= MAX_BYTES as u64)
        .map(|n| n as usize)
        .ok_or_else(invalid)
}
fn parse(input: &[u8]) -> Result<(Value, &[u8])> {
    require((32..=MAX_BYTES).contains(&input.len()) && input[..8] == *b"glTF\x02\0\0\0")?;
    let word = |i: usize| u32::from_le_bytes(input[i..i + 4].try_into().unwrap()) as usize;
    let end = 20 + word(12).min(MAX_BYTES);
    require(
        word(8) == input.len()
            && end % 4 == 0
            && end + 8 <= input.len()
            && &input[16..20] == b"JSON"
            && word(end) == input.len() - end - 8
            && &input[end + 4..end + 8] == b"BIN\0",
    )?;
    let doc: Value = serde_json::from_slice(&input[20..end])?;
    require(
        doc["asset"]["generator"]
            .as_str()
            .is_some_and(|s| s.starts_with("Theo "))
            && doc["asset"]["version"] == "2.0"
            && doc["buffers"][0].get("uri").is_none()
            && doc["bufferViews"].as_array().is_some_and(|v| !v.is_empty()),
    )?;
    let data = &input[end + 8..];
    require(data.len() == size(&doc["buffers"][0]["byteLength"])? && data.len() % 4 == 0)?;
    Ok((doc, data))
}
fn part<'a>(view: &Value, bytes: &'a [u8], cursor: &mut usize) -> Result<&'a [u8]> {
    let len = size(&view["byteLength"])?;
    let start = *cursor;
    require(view["buffer"] == 0 && size(&view["byteOffset"])? == start && len > 0)?;
    *cursor = (start + len).next_multiple_of(4);
    require(*cursor <= bytes.len() && bytes[start + len..*cursor].iter().all(|b| *b == 0))?;
    Ok(&bytes[start..start + len])
}
fn layout(doc: &Value) -> Result<Vec<usize>> {
    let views = doc["bufferViews"].as_array().ok_or_else(invalid)?;
    let mut strides = vec![0; views.len()];
    for a in doc["accessors"].as_array().ok_or_else(invalid)? {
        let id = size(&a["bufferView"])?;
        let v = views.get(id).ok_or_else(invalid)?;
        let stride = match (v["target"].as_u64(), a["componentType"].as_u64()) {
            (Some(34962), Some(5126)) => match v.get("byteStride") {
                Some(n) => size(n)?,
                None => 12,
            },
            (Some(34963), Some(5123)) => 2,
            (Some(34963), Some(5125)) => 4,
            _ => return Err(invalid()),
        };
        require(
            (if v["target"] == 34962 {
                matches!(stride, 12 | 24 | 32 | 40 | 48 | 64)
            } else {
                matches!(stride, 2 | 4)
            }) && (strides[id] == 0 || strides[id] == stride)
                && size(&a["count"])?.checked_mul(stride) == Some(size(&v["byteLength"])?),
        )?;
        strides[id] = stride;
    }
    require(
        views
            .iter()
            .zip(&strides)
            .all(|(v, s)| v.is_object() && (*s != 0 || v.get("target").is_none())),
    )?;
    Ok(strides)
}
fn write(doc: Value, bytes: Vec<u8>) -> Result<Vec<u8>> {
    let mut glb = Vec::new();
    super::gltf::write_binary(doc, bytes, &mut glb)?;
    require(glb.len() <= MAX_BYTES)?;
    Ok(glb)
}
/// Encode an uncompressed Theo GLB. The returned GLB requires an EXT-capable reader.
pub fn pack(input: &[u8]) -> Result<Vec<u8>> {
    let (mut doc, bin) = parse(input)?;
    require(
        doc["buffers"].as_array().is_some_and(|b| b.len() == 1)
            && doc.get("extensionsRequired").is_none(),
    )?;
    let strides = layout(&doc)?;
    require(strides.iter().any(|s| *s != 0))?;
    let mut packed = Vec::new();
    let mut cursor = 0;
    for (view, stride) in doc["bufferViews"]
        .as_array_mut()
        .ok_or_else(invalid)?
        .iter_mut()
        .zip(strides)
    {
        let raw = part(view, bin, &mut cursor)?;
        require(view.get("extensions").is_none())?;
        if stride == 0 {
            view["byteOffset"] = json!(packed.len());
            packed.extend_from_slice(raw);
        } else {
            let encoded = codec::encode(raw, stride)?;
            let mode = if stride <= 4 { "INDICES" } else { "ATTRIBUTES" };
            view["buffer"] = json!(1);
            // Omit the default NONE filter. Blender 5.3 treats an explicit
            // NONE as a function name, even though both spellings are valid.
            view["extensions"] = json!({(EXT):{"buffer":0,"byteOffset":packed.len(),"byteLength":encoded.len(),
                "byteStride":stride,"count":raw.len()/stride,"mode":mode}});
            packed.extend_from_slice(&encoded);
        }
        packed.resize(packed.len().next_multiple_of(4), 0);
    }
    require(cursor == bin.len())?;
    let mut used = match doc.get("extensionsUsed") {
        None => vec![],
        Some(v) => v.as_array().cloned().ok_or_else(invalid)?,
    };
    require(!used.iter().any(|v| v == EXT))?;
    used.push(json!(EXT));
    doc["extensionsUsed"] = Value::Array(used);
    doc["extensionsRequired"] = json!([EXT]);
    doc["buffers"] = json!([{"byteLength":packed.len()},{"byteLength":bin.len(),
        "extensions":{(EXT):{"fallback":true}},"extras":{"theo_crc32":crc32fast::hash(input)}}]);
    write(doc, packed)
}

/// Restore a Theo-packed GLB, verifying the original file checksum before publication.
/// This is intentionally not an importer for arbitrary glTF assets.
pub fn unpack(input: &[u8]) -> Result<Vec<u8>> {
    let (mut doc, bin) = parse(input)?;
    require(
        doc["extensionsRequired"] == json!([EXT])
            && doc["buffers"].as_array().is_some_and(|a| a.len() == 2)
            && doc["buffers"][1]["extensions"][EXT]["fallback"] == true,
    )?;
    let length = size(&doc["buffers"][1]["byteLength"])?;
    let crc = doc["buffers"][1]["extras"]["theo_crc32"]
        .as_u64()
        .ok_or_else(invalid)?;
    let strides = layout(&doc)?;
    let mut out = Vec::new();
    let mut cursor = 0;
    for (view, stride) in doc["bufferViews"]
        .as_array_mut()
        .ok_or_else(invalid)?
        .iter_mut()
        .zip(strides)
    {
        let off = out.len();
        let size_bytes = size(&view["byteLength"])?;
        require(size_bytes > 0 && off + size_bytes <= length)?;
        if stride == 0 {
            require(view.get("extensions").is_none())?;
            out.extend_from_slice(part(view, bin, &mut cursor)?);
        } else {
            let ext = &view["extensions"][EXT];
            let count = size(&ext["count"])?;
            require(
                view["buffer"] == 1
                    && size(&view["byteOffset"])? == off
                    && ext.get("filter").is_none_or(|f| f == "NONE")
                    && size(&ext["byteStride"])? == stride
                    && count.checked_mul(stride) == Some(size_bytes)
                    && ext["mode"] == if stride <= 4 { "INDICES" } else { "ATTRIBUTES" },
            )?;
            let src = part(ext, bin, &mut cursor)?;
            require(src.len() >= size_bytes / 128)?;
            codec::decode(src, stride, count, &mut out)?;
            view.as_object_mut()
                .ok_or_else(invalid)?
                .remove("extensions");
            view["buffer"] = json!(0);
        }
        view["byteOffset"] = json!(off);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    require(cursor == bin.len() && out.len() == length)?;
    let used = doc["extensionsUsed"].as_array_mut().ok_or_else(invalid)?;
    require(used.pop() == Some(json!(EXT)))?;
    if used.is_empty() {
        doc.as_object_mut().unwrap().remove("extensionsUsed");
    }
    doc.as_object_mut().unwrap().remove("extensionsRequired");
    doc["buffers"] = json!([{"byteLength":length}]);
    let raw = write(doc, out)?;
    require(u64::from(crc32fast::hash(&raw)) == crc)?;
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_streams_multiple_blocks_both_index_widths() {
        for stride in [12, 24, 32, 40, 48, 64] {
            for n in [1, 15, 16, 17, 255, 256, 257, 813] {
                let bytes = (0..stride * n)
                    .map(|k| ((k * 131 + 17) ^ (k >> 4)) as u8)
                    .collect::<Vec<_>>();
                let encoded = codec::encode(&bytes, stride).unwrap();
                let mut raw = vec![];
                codec::decode(&encoded, stride, n, &mut raw).unwrap();
                assert_eq!(raw, bytes);
            }
        }
        for stride in [2, 4] {
            let top = if stride == 2 { 65534u32 } else { 16424591 };
            let ids = [3, 0, 2, 2, 0, 1, 1, 2, 3, top, 0, top - 1];
            let mut input = vec![];
            for id in ids {
                input.extend(&id.to_le_bytes()[..stride]);
            }
            let encoded = codec::encode(&input, stride).unwrap();
            let mut out = vec![];
            codec::decode(&encoded, stride, ids.len(), &mut out).unwrap();
            assert_eq!(input, out)
        }
    }

    fn sample() -> Vec<u8> {
        let doc = json!({"asset":{"version":"2.0","generator":concat!("Theo ", env!("CARGO_PKG_VERSION"))},
          "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},
             {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}],
          "bufferViews":[{"buffer":0,"target":34962,"byteOffset":0,"byteLength":36},
             {"buffer":0,"target":34963,"byteOffset":36,"byteLength":6}],
          "buffers":[{"byteLength":44}]});
        let mut bytes = vec![0; 36];
        bytes.extend([2, 0, 0, 0, 1, 0, 0, 0]);
        write(doc, bytes).unwrap()
    }
    #[test]
    fn default_filter_omitted_and_alterations_rejected() {
        let plain = sample();
        let compressed = pack(&plain).unwrap();
        assert_eq!(unpack(&compressed).unwrap(), plain);
        assert!(pack(&compressed).is_err());
        assert!(unpack(&plain).is_err());
        for len in 0..compressed.len() {
            assert!(unpack(&compressed[..len]).is_err());
        }
        let (doc, bin) = parse(&compressed).unwrap();
        let e = &doc["bufferViews"][0]["extensions"][EXT];
        assert!(e.get("filter").is_none());
        for (k, v) in [
            ("count", json!(0)),
            ("byteStride", json!(8)),
            ("count", json!(usize::MAX)),
            ("byteOffset", json!(5)),
            ("mode", json!("TRIANGLES")),
            ("filter", json!("QUATERNION")),
        ] {
            let mut broken = doc.clone();
            broken["bufferViews"][0]["extensions"][EXT][k] = v;
            let file = write(broken, bin.to_vec()).unwrap();
            assert!(unpack(&file).is_err());
        }
        let mut corrupt = bin.to_vec();
        let byte = doc["bufferViews"][1]["extensions"][EXT]["byteOffset"]
            .as_u64()
            .unwrap() as usize;
        corrupt[byte + 1] ^= 4;
        assert!(unpack(&write(doc, corrupt).unwrap()).is_err());
    }
}
