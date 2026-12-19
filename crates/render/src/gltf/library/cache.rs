//! A bounded traversal. The score is a simulation, not a GPU benchmark.
//! Keep triangle winding, part boundaries (disjoint vertex ranges) and
//! material batches. Retain the old order on a tie or a regression.
use super::Group;

fn misses(indices: &[u32]) -> usize {
    let mut lru = [u32::MAX; 16];
    let mut count = 0;
    for &id in indices {
        let at = lru.iter().position(|&x| x == id).unwrap_or_else(|| {
            count += 1;
            15
        });
        lru[..=at].rotate_right(1);
        lru[0] = id;
    }
    count
}

fn proposed(indices: &[u32], vertices: usize) -> Vec<u32> {
    let mut end = vec![0usize; vertices + 1];
    for &x in indices {
        end[x as usize + 1] += 1;
    }
    for i in 1..end.len() {
        end[i] += end[i - 1];
    }
    let mut next = end[..vertices].to_vec();
    let mut adj = vec![0u32; indices.len()];
    for (i, &v) in indices.iter().enumerate() {
        let k = &mut next[v as usize];
        adj[*k] = (i / 3) as u32;
        *k += 1;
    }
    next.copy_from_slice(&end[..vertices]);
    let mut used = vec![false; indices.len() / 3];
    let mut first = 0;
    let mut face = 0;
    let mut out = Vec::with_capacity(indices.len());
    while out.len() < indices.len() {
        let current = &indices[3 * face..3 * face + 3];
        out.extend_from_slice(current);
        used[face] = true;
        let mut pick = None;
        for &v in current {
            let at = v as usize;
            let stop = end[at + 1];
            let cursor = &mut next[at];
            while *cursor < stop && used[adj[*cursor] as usize] {
                *cursor += 1;
            }
            for &f in &adj[*cursor..stop.min(*cursor + 6)] {
                let f = f as usize;
                if used[f] {
                    continue;
                }
                let shared = indices[3 * f..3 * f + 3]
                    .iter()
                    .filter(|x| current.contains(x))
                    .count();
                // Prefer the next edge, then the smaller remaining fan.
                let key = (3 - shared, stop - *cursor, f);
                pick = Some(pick.map_or(key, |best| key.min(best)));
            }
        }
        face = if let Some((_, _, f)) = pick {
            f
        } else {
            while first < used.len() && used[first] {
                first += 1;
            }
            first
        };
    }
    out
}

pub(super) fn optimize(group: &mut Group) -> [usize; 2] {
    let count = group.data.len() / group.stride;
    let before = misses(&group.indices);
    if before == count {
        return [before, before];
    }
    let mut trial = proposed(&group.indices, count);
    let after = misses(&trial);
    if after >= before {
        return [before, before];
    }
    // Place entire attribute records consecutively in first-use order.
    let mut map = vec![u32::MAX; count];
    let mut data = Vec::with_capacity(group.data.len());
    for id in &mut trial {
        let old = *id as usize;
        if map[old] == u32::MAX {
            map[old] = (data.len() / group.stride) as u32;
            data.extend_from_slice(&group.data[old * group.stride..(old + 1) * group.stride]);
        }
        *id = map[old];
    }
    debug_assert_eq!(data.len(), group.data.len());
    group.data = data;
    group.indices = trial;
    [before, after]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reordering_preserves_oriented_faces_and_complete_records() {
        let mut g = Group::new();
        g.stride = 8;
        for i in 0u32..80 {
            g.data.extend(i.to_le_bytes());
            g.data.extend((i + 257).to_le_bytes());
        }
        for step in [0, 1] {
            for i in (0..80).step_by(4) {
                g.indices.extend(if step == 0 {
                    [i, i + 1, i + 2]
                } else {
                    [i + 2, i + 3, i]
                });
            }
        }
        let faces = |g: &Group| {
            let mut rows = g
                .indices
                .chunks_exact(3)
                .map(|t| {
                    t.iter()
                        .flat_map(|&id| {
                            g.data[id as usize * 8..id as usize * 8 + 8].iter().copied()
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            rows.sort();
            rows
        };
        let input = faces(&g);
        let [a, b] = optimize(&mut g);
        assert!(b < a);
        assert_eq!(b, 80);
        assert_eq!(faces(&g), input);
        assert_eq!(optimize(&mut g), [80, 80]);
    }
}
