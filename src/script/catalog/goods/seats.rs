//! Table, chair, bench and bed.
use super::*;

pub(super) fn table(g: &mut Good) {
    simple(g);
}
pub(super) fn chair(g: &mut Good) {
    simple(g);
}
pub(super) fn bench(g: &mut Good) {
    simple(g);
}
pub(super) fn bed(g: &mut Good) {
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
