//! Jug, candle, tent and fence.
use super::*;

pub(super) fn jug(g: &mut Good) {
    simple(g);
}
pub(super) fn candle(g: &mut Good) {
    simple(g);
}
pub(super) fn tent(g: &mut Good) {
    simple(g);
}
pub(super) fn fence(g: &mut Good) {
    simple(g);
}
fn simple(g: &mut Good) {
    let [w, d, h] = g.size;
    let s = block(
        &g.mat("Wood"),
        [-0.5 * w, -0.5 * d, 0.],
        [0.5 * w, 0.5 * d, h],
    );
    g.add(&s);
}
