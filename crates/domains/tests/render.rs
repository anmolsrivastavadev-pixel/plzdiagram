use std::{fs, process::Command};

#[test]
fn render_preserves_input_and_reports_failures() {
    let dir = std::env::temp_dir().join(format!("plzdiagram-render-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let input = dir.join("input.json");
    let svg = dir.join("out.svg");
    let run = |output: &str| {
        Command::new(env!("CARGO_BIN_EXE_render"))
            .current_dir(&dir)
            .args(["input.json", output])
            .output()
            .unwrap()
    };
    let example = include_str!("../../../examples/electrical/series-loop.json");
    fs::write(&input, example).unwrap();
    fs::hard_link(&input, dir.join("alias")).unwrap();
    for path in ["input.json", "alias", "missing/out.svg"] {
        let result = run(path);
        assert_eq!(result.status.code(), Some(2));
        assert!(!result.stderr.is_empty());
        assert_eq!(fs::read_to_string(&input).unwrap(), example);
    }
    assert!(run("out.svg").status.success());
    let original = fs::read_to_string(&svg).unwrap();
    assert!(original.starts_with("<svg "));
    for (text, code, path) in [
        (
            example.replace("electrical", "math"),
            "unsupported_domain",
            "/domain",
        ),
        (
            example.replace("Red", r"Red\u0000"),
            "invalid_xml_character",
            "/nodes/2/label",
        ),
    ] {
        fs::write(&input, text).unwrap();
        let result = run("out.svg");
        assert_eq!(result.status.code(), Some(1));
        let issues: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(issues[0]["code"], code);
        assert_eq!(issues[0]["path"], path);
    }
    fs::write(&input, "{").unwrap();
    assert_eq!(run("out.svg").status.code(), Some(2));
    assert_eq!(fs::read_to_string(&svg).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
