use theo_geom::{Assembly, Assembly::*, Bounds, GeometryError, Metrics, Vec3};

fn parts(g: Assembly) -> Vec<Metrics> {
    g.expand()
        .unwrap()
        .into_iter()
        .map(|p| {
            p.shape
                .mesh()
                .unwrap()
                .transformed(&p.ops)
                .unwrap()
                .inspect()
                .unwrap()
        })
        .collect()
}

fn bounds(x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64) -> Bounds {
    let v = Vec3::new(x, y, z);
    let half = Vec3::new(dx, dy, dz) * 0.5;
    Bounds {
        min: v - half,
        max: v + half,
    }
}

#[test]
fn rectangular_deck_supports_are_inset_on_both_axes() {
    let p = parts(Deck {
        width: 6.,
        depth: 4.,
        height: 2.,
        thickness: 0.25,
        radius: 0.125,
        inset: 0.5,
        segments: 12,
    });
    assert_eq!(p.len(), 5);
    assert_eq!(p[0].bounds, bounds(0., 0., 2.125, 6., 4., 0.25));
    for (i, (x, y)) in [(2.5, 1.5), (-2.5, 1.5), (-2.5, -1.5), (2.5, -1.5)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(p[i + 1].bounds, bounds(x, y, 1., 0.25, 0.25, 2.));
        assert_eq!(p[i + 1].size.triangles, 48);
    }
}

#[test]
fn both_odd_and_even_rails_are_centred() {
    for n in 1..=6 {
        let p = parts(Rail {
            count: n,
            radius: 0.25,
            height: 2.,
            thickness: 0.5,
            pitch: 1.5,
            depth: 0.75,
            margin: 0.4,
            segments: 8,
        });
        let span = f64::from(n - 1) * 1.5;
        assert_eq!(p[0].bounds, bounds(0., 0., 0., span + 0.8, 0.75, 0.5));
        for (i, post) in p[1..].iter().enumerate() {
            assert_eq!(
                post.bounds,
                bounds(i as f64 * 1.5 - span * 0.5, 0., 1.25, 0.5, 0.5, 2.)
            );
        }
    }
}

#[test]
fn independently_sized_rim_hub_and_spokes() {
    let p = parts(Wheel {
        outer: 3.,
        inner: 2.,
        hub: 0.75,
        thickness: 1.,
        spokes: 4,
        width: 0.375,
        depth: 0.75,
        segments: 16,
    });
    assert_eq!(p.len(), 6);
    assert_eq!(p[0].genus, 1);
    assert_eq!(p[1].genus, 0);
    assert_eq!(p[2].bounds, bounds(1.375, 0., 0., 1.25, 0.375, 0.75));
    assert_eq!(p[3].bounds, bounds(0., 1.375, 0., 0.375, 1.25, 0.75));
    assert_eq!(p[4].bounds, bounds(-1.375, 0., 0., 1.25, 0.375, 0.75));
}

#[test]
fn symmetric_collars_share_the_shaft_radius() {
    let p = parts(Axle {
        radius: 0.25,
        length: 10.,
        outer: 0.75,
        thickness: 1.,
        inset: 1.5,
        segments: 24,
    });
    assert_eq!(p[0].bounds, bounds(0., 0., 0., 0.5, 0.5, 10.));
    assert_eq!(p[1].bounds, bounds(0., 0., -3., 1.5, 1.5, 1.));
    assert_eq!(p[2].bounds, bounds(0., 0., 3., 1.5, 1.5, 1.));
    assert_eq!(p[1].genus, 1);
    assert_eq!(p[1].volume, p[2].volume);
    assert!((p[1].volume / p[0].volume - 0.8).abs() < 1e-14);
}

#[test]
fn rejects_impossible_assembly_placements_before_meshing() {
    for generator in [
        Deck {
            width: 3.,
            depth: 1.,
            height: 1.,
            thickness: 1.,
            radius: 0.4,
            inset: 0.4,
            segments: 16,
        },
        Rail {
            count: u32::MAX,
            radius: 0.25,
            height: 2.,
            thickness: 0.5,
            pitch: 1.5,
            depth: 0.75,
            margin: 0.4,
            segments: 8,
        },
        Rail {
            count: 2,
            radius: 0.25,
            height: 2.,
            thickness: 0.5,
            pitch: 0.4,
            depth: 0.75,
            margin: 0.4,
            segments: 8,
        },
        Wheel {
            outer: 3.,
            inner: 1.,
            hub: 1.,
            thickness: 1.,
            spokes: 4,
            width: 0.5,
            depth: 1.,
            segments: 16,
        },
        Wheel {
            outer: 3.,
            inner: 2.,
            hub: 1.,
            thickness: 1.,
            spokes: 0,
            width: 0.5,
            depth: 1.,
            segments: 16,
        },
        Wheel {
            outer: 3.,
            inner: 2.,
            hub: 1.,
            thickness: 1.,
            spokes: 4,
            width: 0.5,
            depth: 2.,
            segments: 16,
        },
        Axle {
            radius: 0.25,
            length: 2.,
            outer: 0.75,
            thickness: 1.,
            inset: 0.1,
            segments: 24,
        },
        Axle {
            radius: 0.25,
            length: 2.,
            outer: 0.75,
            thickness: 0.5,
            inset: 0.,
            segments: 1,
        },
    ] {
        assert!(matches!(
            generator.expand(),
            Err(GeometryError::Parameter { .. })
        ));
    }
}
