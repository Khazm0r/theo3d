//! Grounds of several soils for soils.wgsl. Everything goes behind the
//! texels of the scene, each tile and each ground once.
use super::pack::Packed;
use crate::ground::Ground;
use std::sync::Arc;

/// Places of what was sent already, by its address.
#[derive(Default)]
pub(crate) struct Sent(Vec<(usize, u32)>);

impl Packed {
    fn once(&mut self, key: usize, words: impl FnOnce() -> Vec<u32>) -> u32 {
        if let Some((_, at)) = self.sent.0.iter().find(|(k, _)| *k == key) {
            return *at;
        }
        let at = self.texels.len() as u32;
        self.texels.extend(words());
        self.sent.0.push((key, at));
        at
    }
    fn soil_tile(&mut self, tile: &'static [[u8; 4]]) -> u32 {
        self.once(tile.as_ptr() as usize, || {
            tile.iter().map(|t| u32::from_le_bytes(*t)).collect()
        })
    }
    /// Offset of the numbers of a ground, in the order of soils.wgsl.
    pub(super) fn ground(&mut self, ground: &Arc<Ground>) -> u32 {
        let layers = ground.layers();
        let tiles: Vec<_> = layers.iter().map(|(_, t)| self.soil_tile(t)).collect();
        let broad = self.soil_tile(crate::ground::broad_tile());
        let bits = |v: f64| (v as f32).to_bits();
        let mut head = vec![0; 14];
        head[0] = layers.len() as u32;
        if let Some(map) = ground.map() {
            head[1] = 1;
            let key = map.weights.as_ptr() as usize;
            head[2] = self.once(key, || {
                map.weights.iter().map(|w| u32::from_le_bytes(*w)).collect()
            });
            [head[3], head[4]] = map.size.map(|n| n as u32);
            [head[5], head[6]] = map.origin.map(bits);
            head[7] = bits(map.texel);
            if let Some(tall) = ground.blade() {
                let key = map.heights.as_ptr() as usize;
                head[8] = self.once(key, || map.heights.iter().map(|h| h.to_bits()).collect());
                head[9] = bits(tall);
            }
        }
        head[10] = bits(ground.patches());
        head[11] = broad;
        [head[12], head[13]] = ground.shift().map(bits);
        for ((l, _), tile) in layers.iter().zip(tiles) {
            head.push(tile);
            head.extend([l.metres, l.relief, l.rough[0], l.rough[1], l.drifting].map(bits));
            head.push(u32::from(l.soil.laid()));
            let [low, high] = crate::ground::blade_colors(l);
            for c in [l.low, l.high, l.accent, l.drift, low, high] {
                head.extend(c.to_array().map(bits));
            }
        }
        self.once(Arc::as_ptr(ground) as usize, || head)
    }
}
