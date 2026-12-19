use super::*;

const THREE: &str = r#"{"v":1,"parts":[{"id":"handle","shape":{"sweep":{"path":[[0,0,0,0.2],[0,0.1,1,0.18],[0,0,2,0.141]],"segments":8,"steps":2,"twist":17,"phase":0.7,"fluting":0.08,"limit_bends":true}},"ops":[{"move":[2,0,0]}]},{"id":"base","shape":{"loft":{"rings":[[[-1,-1,0],[1,-1,0],[1,1,0],[-1,1,0]],[[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]]],"caps":"strip"}}},{"id":"rim","shape":{"lathe":{"section":[[0.55,1],[0.75,1],[0.75,1.3],[0.55,1.3]],"segments":8}}}]}"#;
#[test]
fn profiles_have_an_exact_tessellation_budget_and_survive_transforms() {
    let dir = tempdir().unwrap();
    let report = reply(
        &["-s", "--max-tris", "152", "-o", "profiles.glb"],
        THREE.as_bytes(),
        dir.path(),
        0,
    );
    for (i, t) in [76, 12, 64].into_iter().enumerate() {
        assert_eq!(report["parts"][i]["triangles"], t);
    }
    assert_eq!(report["parts"][1]["volume"], 4.0);
    assert!(report["parts"][0]["bounds"][0][0].as_f64().unwrap() > 1.6);
    let mesh = fs::read(dir.path().join("profiles.glb")).unwrap();
    assert!(mesh.starts_with(b"glTF"));
    let err = reply(
        &["--max-tris", "151", "-o", "small.glb"],
        THREE.as_bytes(),
        dir.path(),
        2,
    );
    assert_eq!(err, json!({"err":"budget","part":2,"max":151,"need":152}));
    assert!(!dir.path().join("small.glb").exists());
    // Profiles have no lossless representation in the v3 primitive graph.
    reply(&["--plan"], THREE.as_bytes(), dir.path(), 2);
    let out = run(&["spec", "sweep", "loft", "lathe"], &[], dir.path());
    assert!(out.status.success());
}

#[test]
fn profile_boolean_drills_a_loft_with_a_swept_tool() {
    let cut = json!({"v":1,"parts":[
        {"id":"plate","shape":{"loft":{"rings":[[[-1,-1,0],[1,-1,0],[1,1,0],[-1,1,0]],[[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]]]}}},
        {"id":"tool","shape":{"sweep":{"path":[[0,0,-1,0.5],[0,0,2,0.5]],"segments":16}}}],
        "boolean":"difference"});
    let dir = tempdir().unwrap();
    let report = reply(&["-s"], cut.to_string().as_bytes(), dir.path(), 0);
    assert!(
        (report["parts"][0]["volume"].as_f64().unwrap()
            - (4. - 2. * (std::f64::consts::PI / 8.).sin()))
        .abs()
            < 1e-8
    );
}

#[test]
fn bad_profiles_never_leave_artifacts() {
    let dir = tempdir().unwrap();
    for shape in [
        json!({"sweep":{"path":[[0,0,0,0.5],[1,2,3,0]]}}),
        json!({"sweep":{"path":[[0,0,0,1],[0,0,0,0.1]]}}),
        json!({"sweep":{"path":[[0,0,0,1],[0,0,1,1]],"steps":null}}),
        json!({"sweep":{"path":[[0,0,0,1],[0,0,1,1]],"steps":65}}),
        json!({"sweep":{"path":[[0,0,0,1],[0,0,1,1]],"segments":2}}),
        json!({"sweep":{"path":[[0,0,0,1],[0,0,1,1]],"twisst":3}}),
        json!({"sweep":{"path":[[0,0,0,1],[1,0,0,1],[0,0,0,1]]}}),
        json!({"sweep":{"path":(0..4097).map(|i|[i,0,0,1]).collect::<Vec<_>>()}}),
        json!({"loft":{"rings":[[[0,0,0],[1,0,0],[0,1,0]],[[0,0,1],[1,0,1],[0,1,1],[0,1,2]]]}}),
        json!({"loft":{"rings":[[[0,0,0],[1,0,0],[0,1,0]],[[0,0,1],[1,0,1],[0,1,1]]],"caps":"closed"}}),
        json!({"lathe":{"section":[[0,0],[2,0],[1,2]]}}),
        json!({"lathe":{"section":[[1,0],[2,0],[2,1],[1,0]]}}),
        json!({"lathe":{"section":vec![[1,2];1025]}}),
    ] {
        let doc = json!({"v":1,"parts":[{"id":"a","shape":shape}]});
        reply(
            &["-o", "must-not-exist.glb"],
            doc.to_string().as_bytes(),
            dir.path(),
            2,
        );
        assert!(fs::read_dir(dir.path()).unwrap().next().is_none());
    }
}
