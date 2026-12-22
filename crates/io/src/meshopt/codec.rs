//! EXT uses the v0 vertex bitstream. INDICES preserves the provoking vertex
//! and corner order too. A TRIANGLES encoder is allowed to rotate triangles.
use super::{Result, invalid};
use meshopt_rs::{
    index::{IndexEncodingVersion, sequence::*},
    vertex::{VertexEncodingVersion, buffer::*},
};

fn vertices<const N: usize>(data: &[u8]) -> Result<Vec<u8>> {
    let rows: Vec<[u8; N]> = data
        .chunks_exact(N)
        .map(|p| p.try_into().unwrap())
        .collect();
    let mut dst = vec![0; encode_vertex_buffer_bound(rows.len(), N)];
    let used =
        encode_vertex_buffer(&mut dst, &rows, VertexEncodingVersion::V0).ok_or_else(invalid)?;
    dst.truncate(used);
    Ok(dst)
}

fn restore<const N: usize>(data: &[u8], count: usize, dst: &mut Vec<u8>) -> Result<()> {
    let mut rows = vec![[0u8; N]; count];
    decode_vertex_buffer(&mut rows, data).map_err(|_| invalid())?;
    dst.extend_from_slice(rows.as_flattened());
    Ok(())
}

pub(super) fn encode(data: &[u8], stride: usize) -> Result<Vec<u8>> {
    match stride {
        12 => vertices::<12>(data),
        24 => vertices::<24>(data),
        40 => vertices::<40>(data),
        32 => vertices::<32>(data),
        48 => vertices::<48>(data),
        64 => vertices::<64>(data),
        2 | 4 => {
            let ids: Vec<u32> = data
                .chunks_exact(stride)
                .map(|s| {
                    if stride == 2 {
                        u16::from_le_bytes(s.try_into().unwrap()) as u32
                    } else {
                        u32::from_le_bytes(s.try_into().unwrap())
                    }
                })
                .collect();
            let top = ids.iter().copied().max().ok_or_else(invalid)?;
            // Index deltas have 30 payload bits. Theo meshes are much smaller.
            if top >= 1 << 30 {
                return Err(invalid());
            }
            let mut out = vec![0; encode_index_sequence_bound(ids.len(), top as usize + 1)];
            let used = encode_index_sequence(&mut out, &ids, IndexEncodingVersion::V1);
            if used == 0 {
                return Err(invalid());
            }
            out.truncate(used);
            Ok(out)
        }
        _ => Err(invalid()),
    }
}

pub(super) fn decode(data: &[u8], stride: usize, count: usize, dst: &mut Vec<u8>) -> Result<()> {
    match stride {
        12 => restore::<12>(data, count, dst),
        24 => restore::<24>(data, count, dst),
        40 => restore::<40>(data, count, dst),
        32 => restore::<32>(data, count, dst),
        48 => restore::<48>(data, count, dst),
        64 => restore::<64>(data, count, dst),
        2 | 4 => {
            if data.len() < count + 5 {
                return Err(invalid());
            }
            let mut indices = vec![0u32; count];
            decode_index_sequence(&mut indices, data).map_err(|_| invalid())?;
            for i in indices {
                if stride == 2 && i > u16::MAX as u32 {
                    return Err(invalid());
                }
                dst.extend_from_slice(&i.to_le_bytes()[..stride]);
            }
            Ok(())
        }
        _ => Err(invalid()),
    }
}
