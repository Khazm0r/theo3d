//! Numerical consistency checks on the archived measurements. These constrain
//! counting and acceptance logic, never require a particular machine speed.
use serde_json::Value;

fn read(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn rank(samples: &[Value], key: &str, percent: usize) -> u64 {
    let mut values: Vec<_> = samples.iter().map(|r| r[key].as_u64().unwrap()).collect();
    values.sort_unstable();
    values[(values.len() * percent).div_ceil(100) - 1]
}

fn check_surface(r: &Value) {
    assert_eq!(r["ok"], true);
    for field in [
        "max_box_corner_m",
        "max_sample_m",
        "max_area_relative",
        "max_volume_relative",
    ] {
        assert!((0.0..=1e-5).contains(&r[field].as_f64().unwrap()), "{r}");
    }
    for field in ["max_expanded_sample_m", "max_example_sample_m"] {
        if let Some(distance) = r.get(field) {
            assert!(distance.as_f64().unwrap() <= 1e-12);
        }
    }
}

#[test]
fn raw_process_samples_support_the_published_statistics() {
    for (text, n, paired) in [
        (include_str!("../../../benchmarks/process.json"), 16, false),
        (include_str!("../../../benchmarks/paired.json"), 4, true),
        (
            include_str!("../../../benchmarks/wagon-paired.json"),
            1,
            true,
        ),
    ] {
        let data = read(text);
        let rows = data["cases"].as_array().unwrap();
        assert_eq!(rows.len(), n);
        for row in rows {
            for engine in if paired {
                &["theo", "blender"][..]
            } else {
                &["theo"][..]
            } {
                let r = &row[*engine];
                let trials = r["trials"].as_array().unwrap();
                assert_eq!(trials.len(), 21);
                assert_eq!(r["median_us"], rank(trials, "wall_us", 50));
                assert_eq!(r["p95_us"], rank(trials, "wall_us", 95));
                assert_eq!(r["median_peak_rss_bytes"], rank(trials, "rss_bytes", 50));
                let same = trials
                    .iter()
                    .filter(|v| v["same_as_warmup"] == true)
                    .count();
                assert_eq!(r["byte_identical"], same);
                if *engine == "theo" {
                    assert_eq!(same, 21);
                }
                for trial in trials {
                    assert_eq!(trial["same_as_warmup"], trial["file_index"] == 0);
                }
            }
            if paired {
                let checks = &data["reimport"]["checks"];
                let id = row["id"].as_str().unwrap();
                check_surface(&checks[id]);
                for i in 0..21 {
                    let ix = |k: &str| row[k]["trials"][i]["file_index"].as_u64().unwrap();
                    let pair = (ix("theo"), ix("blender"));
                    if pair != (0, 0) {
                        check_surface(&checks[format!("{id}_{}_{}", pair.0, pair.1)]);
                    }
                }
            }
        }
    }
}

#[test]
fn surface_results_cover_every_model_and_session() {
    for (quality, session, count, parts) in [
        (
            include_str!("../../../benchmarks/quality.json"),
            include_str!("../../../benchmarks/session.json"),
            16,
            49,
        ),
        (
            include_str!("../../../benchmarks/variant-quality.json"),
            include_str!("../../../benchmarks/variant-session.json"),
            8,
            33,
        ),
        (
            include_str!("../../../benchmarks/wagon-quality.json"),
            include_str!("../../../benchmarks/wagon-session.json"),
            1,
            106,
        ),
    ] {
        let q = read(quality);
        let s = read(session);
        let cases = q["cases"].as_array().unwrap();
        let requests = s["cases"].as_array().unwrap();
        assert_eq!(cases.len(), count);
        assert_eq!(requests.len(), count);
        assert_eq!(q["passed"], count);
        assert_eq!(
            cases
                .iter()
                .map(|c| c["parts"].as_u64().unwrap())
                .sum::<u64>(),
            parts
        );
        for (c, r) in cases.iter().zip(requests) {
            check_surface(c);
            assert_eq!(c["id"], r["id"]);
            assert_eq!(c["theo_triangles"], r["triangles"]);
            assert_eq!(r["actual_error"]["err"], "syntax");
        }
        for scenario in ["first_try", "one_retry"] {
            let total = s["start"].as_u64().unwrap()
                + requests
                    .iter()
                    .map(|r| r[scenario].as_u64().unwrap())
                    .sum::<u64>();
            assert_eq!(s[scenario]["stream"], total);
        }
    }
}

#[test]
fn validator_evidence_includes_both_index_widths_and_the_budget_boundary() {
    let report = read(include_str!("../../../benchmarks/khronos.json"));
    assert_eq!(report["files"], 62);
    let cases = report["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 62);
    for format in ["glb", "gltf"] {
        for id in ["cube", "sphere-u32", "handwagen-kurz.theo"] {
            assert!(cases.iter().any(|c| c["id"] == id && c["format"] == format));
        }
    }
    for c in cases {
        assert_eq!(c["numErrors"], 0);
        assert_eq!(c["numWarnings"], 0);
    }
    let million = read(include_str!("../../../benchmarks/million.json"));
    assert_eq!(million["info"]["totalTriangleCount"], 1_000_000);
    assert_eq!(million["info"]["totalVertexCount"], 500_002);
    assert_eq!(million["issues"]["numErrors"], 0);
    assert_eq!(million["issues"]["numWarnings"], 0);
    assert_eq!(million["preserved"], true);
    assert_eq!(million["rejection"]["err"], "limit");
}

#[test]
fn topology_samples_reproduce_the_report_without_a_speed_threshold() {
    for data in [
        include_str!("../../../benchmarks/v02a/topology.json"),
        include_str!("../../../benchmarks/v02a/topology-2.json"),
        include_str!("../../../benchmarks/v02a/topology-3.json"),
        include_str!("../../../benchmarks/v02a/topology-4.json"),
        include_str!("../../../benchmarks/v02a/topology-5.json"),
    ] {
        check_topology_samples(&read(data));
    }
}

fn check_topology_samples(report: &Value) {
    let check = |row: &Value| {
        let mut times: Vec<_> = row["samples_ns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_u64().unwrap())
            .collect();
        times.sort_unstable();
        assert_eq!(times.len(), 31);
        assert_eq!(row["median_ns"], times[15]);
        assert_eq!(row["p95_ns"], times[29]);
    };
    let cases = report["serial"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    for case in cases {
        let phases = case["phases"].as_array().unwrap();
        assert_eq!(phases.len(), 4);
        for p in phases {
            check(p);
        }
    }
    let parallel = report["parallel"].as_array().unwrap();
    assert_eq!(parallel[0]["workers"], 1);
    for row in parallel {
        check(&row["time"]);
        assert_eq!(row["jobs"], 64);
        assert_eq!(
            row["median_jobs_per_second"],
            64_000_000_000 / row["time"]["median_ns"].as_u64().unwrap()
        );
    }
}

#[test]
fn edited_and_repaired_examples_are_in_the_external_validation_set() {
    let report = read(include_str!("../../../benchmarks/v02a/khronos.json"));
    let cases = report["cases"].as_array().unwrap();
    assert_eq!(report["files"], cases.len());
    assert_eq!(cases.len(), 66);
    for format in ["glb", "gltf"] {
        for id in ["reparatur.json", "teilung.theo"] {
            assert!(cases.iter().any(|c| c["format"] == format && c["id"] == id));
        }
    }
    for c in cases {
        assert_eq!(c["numErrors"], 0);
        assert_eq!(c["numWarnings"], 0);
    }
    let large = read(include_str!("../../../benchmarks/v02a/million.json"));
    assert_eq!(large["info"]["totalTriangleCount"], 1_000_000);
    assert_eq!(large["issues"]["numErrors"], 0);
    assert_eq!(large["issues"]["numWarnings"], 0);
    assert_eq!(large["preserved"], true);
}
