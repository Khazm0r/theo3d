//! Shelf, chest, barrel and crate.
use super::*;

pub(super) fn shelf(g: &mut Good) {
    simple(g);
}
pub(super) fn chest(g: &mut Good) {
    simple(g);
}
pub(super) fn barrel(g: &mut Good) {
    simple(g);
}
pub(super) fn crate_(g: &mut Good) {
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
