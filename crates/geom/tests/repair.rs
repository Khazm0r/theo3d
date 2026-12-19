use theo_geom::{GeometryError as E, Mesh, Primitive, RepairOptions as Options, Vec3};

const ALL: Options = Options {
    orient: true,
    weld: true,
    dedup: true,
    unused: true,
};

fn cube() -> Mesh {
    Primitive::Cuboid {
        size: Vec3::splat(2.),
    }
    .mesh()
    .unwrap()
}

fn damaged() -> Mesh {
    let mut m = cube();
    m.vertices.push(Vec3::splat(123.));
    m.vertices.push(m.vertices[0]);
    m.triangles[0][0] = 9;
    let [a, b, c] = m.triangles[1];
    // An oppositely wound duplicate, visible only after exact welding.
    m.triangles.insert(2, [c, b, 9]);
    assert_eq!(a, 0);
    for f in [0, 4, 11] {
        m.triangles[f].swap(1, 2);
    }
    m
}

#[test]
fn permissions_are_independent_and_logged_in_original_index_space() {
    let raw = damaged();
    assert_eq!(
        raw.clone().repair(Options::default()).unwrap_err(),
        raw.inspect().unwrap_err()
    );
    for deny in [
        Options {
            orient: false,
            ..ALL
        },
        Options { weld: false, ..ALL },
        Options {
            unused: false,
            ..ALL
        },
        Options {
            dedup: false,
            ..ALL
        },
    ] {
        assert!(raw.clone().repair(deny).is_err(), "{deny:?}");
    }
    let (fixed, log) = raw.clone().repair(ALL).unwrap();
    assert_eq!(log.welded, [[9, 0]]);
    assert_eq!(log.duplicates, [[2, 1]]);
    assert_eq!(log.unused, [8]);
    assert_eq!(log.flipped, [0, 4, 11]);
    assert_eq!(log.changes(), 6);
    assert_eq!(log.volume_delta, None);
    assert_eq!(fixed.mesh(), &cube());
    assert_eq!(fixed.metrics().volume, 8.);
    let (again, repeat) = fixed.clone().into_mesh().repair(ALL).unwrap();
    assert_eq!(fixed, again);
    assert_eq!(repeat.changes(), 0);
    assert_eq!(repeat.volume_delta, Some(0.));
    assert_eq!(raw.repair(ALL).unwrap(), (fixed, log));
}

#[test]
fn all_4096_cube_windings_restore_the_same_outward_shell() {
    let reference = cube();
    let options = Options {
        orient: true,
        ..Default::default()
    };
    for mask in 0..(1 << 12) {
        let mut m = reference.clone();
        let mut flipped = vec![];
        for (i, t) in m.triangles.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                t.swap(1, 2);
                flipped.push(i as u32);
            }
        }
        let (fixed, log) = m.repair(options).unwrap();
        assert_eq!(fixed.mesh(), &reference);
        assert_eq!(log.flipped, flipped);
        assert_eq!(
            log.volume_delta,
            if mask == 0 || mask == 4095 {
                Some(0.)
            } else {
                None
            }
        );
    }
}

#[test]
fn exact_welding_respects_signed_zero_and_refuses_a_real_gap() {
    let m = Mesh {
        vertices: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, Vec3::splat(-0.)],
        triangles: vec![[4, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    };
    let weld = Options {
        weld: true,
        ..Default::default()
    };
    let (fixed, log) = m.clone().repair(weld).unwrap();
    assert_eq!(log.welded, [[4, 0]]);
    assert_eq!(fixed.mesh().vertices.len(), 4);
    assert_eq!(fixed.metrics().volume, 1. / 6.);
    assert_eq!(fixed.mesh().vertices[0].x.to_bits(), 0);
    let mut gap = m;
    gap.vertices[4].x = 1e-50;
    let Err(E::Topology(t)) = gap.repair(ALL) else {
        panic!("small gap must stay open")
    };
    assert_eq!(t.boundary_edges, 4);
}

#[test]
fn compaction_preserves_error_indices_and_cannot_hide_bad_data() {
    // Drop an unreferenced prefix before reporting a boundary.
    let mut m = cube();
    m.vertices.insert(0, Vec3::ZERO);
    for v in m.triangles.iter_mut().flatten() {
        *v += 1;
    }
    m.triangles.remove(1);
    let Err(E::Topology(t)) = m.clone().repair(ALL) else {
        panic!()
    };
    assert_eq!(t.first_bad_edge, Some([1, 2]));
    m.vertices[0].x = f64::INFINITY;
    assert_eq!(m.repair(ALL).unwrap_err(), E::Coordinate { vertex: 0 });
    let mut m = damaged();
    m.triangles[5][2] = u32::MAX;
    assert_eq!(
        m.repair(ALL).unwrap_err(),
        E::Index {
            face: 5,
            index: u32::MAX
        }
    );
    let mut m = damaged();
    m.triangles[5] = [0, 0, 1];
    assert_eq!(m.repair(ALL).unwrap_err(), E::Degenerate { face: 5 });
    let mut m = cube();
    m.vertices[6] = Vec3::new(0.1, 0., -2.);
    let Err(E::Intersection { faces }) = m.inspect() else {
        panic!()
    };
    let first = m.triangles[0];
    m.triangles.insert(1, first);
    let expected = faces.map(|i| if i == 0 { 0 } else { i + 1 });
    assert_eq!(
        m.repair(ALL).unwrap_err(),
        E::Intersection { faces: expected }
    );
}

#[test]
fn no_hole_filling_nonmanifold_reconstruction_or_component_pruning() {
    let mut open = cube();
    open.triangles.pop();
    let mut extra = cube();
    extra.triangles.push([0, 1, 6]);
    let mut disjoint = cube();
    disjoint
        .vertices
        .extend(cube().vertices.iter().map(|p| *p + Vec3::X * 4.));
    disjoint
        .triangles
        .extend(cube().triangles.iter().map(|&f| f.map(|i| i + 8)));
    for m in [open, extra, disjoint] {
        assert!(matches!(m.repair(ALL), Err(E::Topology(_))));
    }
}

#[test]
fn rejects_orientation_parity_contradiction_on_projective_plane() {
    // Six-vertex triangulation. Each edge has two owners, but no choice of
    // flips on the faces can satisfy all the dual cycles simultaneously.
    let mesh = Mesh {
        vertices: (0..6)
            .map(|i| {
                let x = i as f64;
                Vec3::new(x, x * x, x * x * x)
            })
            .collect(),
        triangles: vec![
            [0, 1, 2],
            [0, 1, 3],
            [0, 2, 4],
            [0, 3, 5],
            [0, 4, 5],
            [1, 2, 5],
            [1, 3, 4],
            [1, 4, 5],
            [2, 3, 4],
            [2, 3, 5],
        ],
    };
    let err = mesh.clone().repair(ALL).unwrap_err();
    assert!(matches!(err, E::NonOrientable { .. }));
    assert_eq!(mesh.repair(ALL).unwrap_err(), err);
}

#[test]
fn thin_walled_hollow_pipe_survives_seam_and_orientation_repair() {
    for scale in [1e-12, 1., 1e12] {
        let clean = Primitive::Pipe {
            outer: scale,
            inner: (1. - 2f64.powi(-30)) * scale,
            height: 2. * scale,
            segments: 12,
        }
        .mesh()
        .unwrap();
        let mut m = clean.clone();
        let old = m.triangles[1][0];
        let n = m.vertices.len() as u32;
        m.vertices.push(m.vertices[old as usize]);
        m.triangles[1][0] = n;
        for t in m.triangles.iter_mut().step_by(7) {
            t.swap(1, 2);
        }
        let (fixed, log) = m.repair(ALL).unwrap();
        assert_eq!(log.welded, [[n, old]]);
        assert_eq!(fixed.mesh(), &clean);
        assert_eq!(fixed.metrics().genus, 1);
        assert_eq!(fixed.metrics(), &clean.inspect().unwrap());
    }
}
