//! A fingerprint of numbers and texts, to tell whether something changed.
//! The same on every machine and in every run, but no protection against
//! somebody who wants two inputs to look the same.

/// Two independent sums of 64 bits each.
#[derive(Clone, Copy, Debug)]
pub struct Print {
    a: u64,
    b: u64,
    n: u64,
}
impl Default for Print {
    fn default() -> Self {
        Self {
            a: 0x243f_6a88_85a3_08d3,
            b: 0x1319_8a2e_0370_7344,
            n: 0,
        }
    }
}
fn stir(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
impl Print {
    #[inline]
    pub fn word(&mut self, w: u64) {
        self.a = (self.a ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.a ^= self.a >> 32;
        self.b = (self.b.rotate_left(29) ^ w).wrapping_mul(0xd6e8_feb8_6659_fd93);
        self.b ^= self.b >> 29;
        self.n = self.n.wrapping_add(1);
    }
    pub fn number(&mut self, v: f64) {
        self.word(v.to_bits());
    }
    pub fn numbers(&mut self, list: &[f64]) {
        list.iter().for_each(|v| self.number(*v));
    }
    /// With its length, so that two texts never run into each other.
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.word(bytes.len() as u64);
        let mut all = bytes.chunks_exact(8);
        for c in &mut all {
            self.word(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let mut last = [0; 8];
        let rest = all.remainder();
        last[..rest.len()].copy_from_slice(rest);
        self.word(u64::from_le_bytes(last));
    }
    pub fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }
    pub fn both(&mut self, other: u128) {
        self.word(other as u64);
        self.word((other >> 64) as u64);
    }
    pub fn finish(self) -> u128 {
        let a = stir(self.a ^ self.n);
        let b = stir(self.b.wrapping_add(a));
        u128::from(a) << 64 | u128::from(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_bit_and_every_boundary_counts() {
        let of = |list: &[&str]| {
            let mut p = Print::default();
            list.iter().for_each(|t| p.text(t));
            p.finish()
        };
        assert_eq!(of(&["wall", "door"]), of(&["wall", "door"]));
        assert_ne!(of(&["wall", "door"]), of(&["walld", "oor"]));
        assert_ne!(of(&["wall"]), of(&["wall", ""]));
        assert_ne!(of(&["a\0"]), of(&["a"]));
        let mut seen = std::collections::BTreeSet::new();
        for k in 0..64 {
            let mut p = Print::default();
            p.word(1 << k);
            p.word(0);
            assert!(seen.insert(p.finish()));
        }
    }
}
