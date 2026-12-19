//! Independent analytic cases fixed in docs/plan-0.3.md.
use theo_geom::{
    BooleanOp::{self, *},
    BooleanResult as Set, Contact, FaceSource, Operand, Primitive, ResultKind, Transform, Vec3,
};

fn place(shape: Primitive, p: Vec3) -> Set {
    shape
        .mesh()
        .unwrap()
        .transformed(&[Transform::Translate(p)])
        .unwrap()
        .validate()
        .unwrap()
        .into()
}
fn cube(d: f64, x: f64) -> Set {
    place(
        Primitive::Cuboid {
            size: Vec3::splat(d),
        },
        x * Vec3::X,
    )
}
fn op(a: &Set, kind: BooleanOp, b: &Set) -> Set {
    let r = a.boolean(kind, b).unwrap();
    let mut total = 0;
    for (_, shell) in r.shells() {
        let s = shell.solid();
        assert_eq!(s.mesh().clone().validate().unwrap(), *s);
        assert_eq!(s.metrics().size.triangles, shell.sources().len());
        for &origin in shell.sources() {
            let (source, index) = match origin {
                FaceSource::Triangle(a, i) | FaceSource::Plane(a, i) => (a, i as usize),
            };
            let n = if source == Operand::A { a } else { b };
            assert!(index < n.size().triangles);
        }
        total += shell.sources().len();
    }
    assert_eq!(total, r.size().triangles);
    r
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-11 * b.abs().max(1.), "{a} vs {b}");
}
fn shell(outer: f64, inside: f64) -> Set {
    op(&cube(outer, 0.), Difference, &cube(inside, 0.))
}

#[test]
fn separate_voids_and_an_opening_into_a_chamber() {
    let a = op(&cube(8., 0.), Difference, &cube(2., -2.));
    let b = op(&a, Difference, &cube(2., 2.));
    assert_eq!(b.contact(), Contact::Inside);
    assert_eq!(b.components().len(), 1);
    assert_eq!(b.components()[0].cavities().len(), 2);
    near(b.volume(), 496.);
    near(b.area(), 432.);
    near(b.exterior_area(), 384.);
    let port = place(
        Primitive::Cuboid {
            size: Vec3::new(2., 2., 4.),
        },
        Vec3::Z * 3.,
    );
    let opened = op(&shell(6., 4.), Difference, &port);
    near(opened.volume(), 148.);
    near(opened.area(), 312.);
    assert_eq!(opened.single().unwrap().metrics().genus, 0);
}

#[test]
fn island_with_another_cavity_uses_the_immediate_parent() {
    let a = shell(10., 8.);
    let b = shell(6., 4.);
    for (a, b) in [(&a, &b), (&b, &a)] {
        let island = op(a, Union, b);
        assert_eq!(island.contact(), Contact::Disjoint);
        assert_eq!(island.kind(), ResultKind::Cavity);
        assert_eq!(island.components().len(), 2);
        for c in island.components() {
            assert_eq!(c.cavities().len(), 1);
            let d = c.outer().solid().metrics().bounds.max.x * 2.;
            near(c.cavities()[0].solid().metrics().volume, (d - 2.).powi(3));
        }
        near(island.volume(), 640.);
        let shifted = island
            .clone()
            .transformed(&[
                Transform::Scale(Vec3::new(-1., 2., 3.)),
                Transform::Rotate(Vec3::new(10., 45., 12.)),
                Transform::Translate(Vec3::splat(1.)),
            ])
            .unwrap();
        near(shifted.volume(), 3840.);
        let probe = cube(7., 0.);
        let inner = op(&island, Intersection, &probe);
        near(inner.volume(), 152.);
        assert_eq!(inner.components()[0].cavities().len(), 1);
        near(op(&island, Difference, &probe).volume(), 488.);
        near(op(&island, Union, &probe).volume(), 831.);
        assert_eq!(
            op(&inner, Intersection, &cube(2., 0.)).kind(),
            ResultKind::Empty
        );
    }
}

#[test]
fn empty_identical_and_coincident_walls() {
    let outer = cube(10., 0.);
    let hollow = shell(10., 8.);
    for (left, right) in [(&outer, &hollow), (&hollow, &outer)] {
        let d = op(left, Difference, right);
        assert_eq!(d.contact(), Contact::Overlap);
        near(d.volume(), left.volume() - 488.);
        near(op(left, Intersection, right).volume(), 488.);
        near(op(left, Union, right).volume(), 1000.);
    }
    let empty = op(&hollow, Difference, &hollow);
    assert_eq!(empty.kind(), ResultKind::Empty);
    for kind in [Union, Intersection, Difference] {
        assert_eq!(op(&empty, kind, &empty).contact(), Contact::Identical);
        assert_eq!(op(&empty, kind, &empty).kind(), ResultKind::Empty);
    }
    assert_eq!(op(&empty, Difference, &outer).kind(), ResultKind::Empty);
    near(op(&hollow, Difference, &empty).volume(), 488.);
    near(op(&empty, Union, &hollow).volume(), 488.);
    near(op(&hollow, Union, &empty).volume(), 488.);
    near(op(&empty, Intersection, &outer).volume(), 0.);
    let filled = op(&hollow, Union, &cube(8., 0.));
    assert_eq!(filled.contact(), Contact::Face);
    near(filled.area(), 600.);
    assert_eq!(filled.kind(), ResultKind::Single);
}

#[test]
fn join_two_components_touching_a_bridge_on_opposite_sides() {
    let sides = op(&cube(2., -2.), Union, &cube(2., 2.));
    assert_eq!(sides.kind(), ResultKind::Separate);
    let joined = op(&sides, Union, &cube(2., 0.));
    assert_eq!(joined.kind(), ResultKind::Single);
    assert_eq!(joined.contact(), Contact::Face);
    near(joined.volume(), 24.);
    near(joined.area(), 56.);
    assert_eq!(
        op(&sides, Intersection, &cube(2., 0.)).kind(),
        ResultKind::Empty
    );
}

#[test]
fn point_and_edge_contacts_do_not_poison_a_difference_or_hide_behind_cavities() {
    for z in [0., 2.] {
        let tool = place(
            Primitive::Cuboid {
                size: Vec3::splat(2.),
            },
            Vec3::new(2., 2., z),
        );
        for base in [op(&cube(2., 0.), Union, &cube(2., -4.)), shell(2., 1.)] {
            let u = op(&base, Union, &tool);
            assert_eq!(u.kind(), ResultKind::Touching);
            assert!(u.boolean(Difference, &tool).is_err());
            assert!(u.transformed(&[Transform::Translate(Vec3::X)]).is_err());
            let left = op(&base, Difference, &tool);
            assert_eq!(left.kind(), base.kind());
            near(left.volume(), base.volume());
        }
    }
}

#[test]
fn drill_four_real_through_holes() {
    let mut plate = place(
        Primitive::Cuboid {
            size: Vec3::new(12., 6., 1.),
        },
        Vec3::ZERO,
    );
    let drill = Primitive::Cylinder {
        radius: 0.5,
        height: 3.,
        segments: 8,
    };
    for (i, x) in [-4.5, -1.5, 1.5, 4.5].into_iter().enumerate() {
        plate = op(&plate, Difference, &place(drill, x * Vec3::X));
        assert_eq!(plate.single().unwrap().metrics().genus, i + 1);
    }
    near(plate.volume(), 72. - 2. * 2f64.sqrt());
}

#[test]
fn material_parent_indices_are_ordered_by_the_caller_and_alternate_roles() {
    let outer = cube(10., 0.);
    let void = cube(8., 0.);
    let island = cube(6., 0.);
    let inner = cube(4., 0.);
    let shells = [
        (true, inner.single().unwrap()),
        (false, outer.single().unwrap()),
        (false, island.single().unwrap()),
        (true, void.single().unwrap()),
    ];
    theo_geom::check_shell_separation(shells.iter().map(|(_, s)| *s)).unwrap();
    assert_eq!(
        theo_geom::material_parents(shells.into_iter()).unwrap(),
        [Some(2), None, Some(3), Some(1)]
    );
    assert!(theo_geom::material_parents(shells[..3].iter().copied()).is_err());
    assert!(theo_geom::material_parents(shells[..1].iter().copied()).is_err());
}
