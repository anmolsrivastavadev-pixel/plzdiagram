use std::{fs, path::Path};

use plzdiagram_export::{Document, ExportError, ExportFormat::*, ExportOptions, Exporter};

fn example(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn codes(path: &Path) -> Vec<&'static str> {
    let issues = Document::open(path).err().expect("the file is broken");
    assert!(
        issues
            .iter()
            .all(|i| !i.message.is_empty() && !i.hint.is_empty())
    );
    issues.iter().map(|issue| issue.code).collect()
}

#[test]
fn opens_examples_with_the_same_drawing_as_the_cli() {
    for name in ["series-loop", "parallel"] {
        let document = Document::open(&example(&format!("electrical/{name}.json"))).unwrap();
        let golden = fs::read_to_string(example(&format!("electrical/{name}.svg"))).unwrap();
        assert_eq!(document.svg, golden.replace("\r\n", "\n"));
    }
}

#[test]
fn reports_file_json_validation_and_layout_problems() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("spec.json");
    assert_eq!(codes(&file), ["unreadable_file"]);
    for (json, expected) in [
        ("{\n  \"domain\": ", "invalid_json"),
        (r#"{"domain":"electrical"}"#, "invalid_json"),
        (r#"{"domain":"math","nodes":[]}"#, "unsupported_domain"),
        (
            r#"{"domain":"electrical","nodes":[{"id":"R1","type":"resistor"}]}"#,
            "unsupported_topology",
        ),
    ] {
        fs::write(&file, json).unwrap();
        assert_eq!(codes(&file)[0], expected, "{json}");
    }
    fs::write(&file, "{\n  \"domain\": ").unwrap();
    let issue = &Document::open(&file).err().unwrap()[0];
    assert!(issue.message.contains("line 2 column"), "{}", issue.message);

    let broken = Document::open(&example("broken/series_bulbs.json"))
        .err()
        .unwrap();
    assert!(broken[0].path.starts_with('/'));
    // The same path opens once the file is repaired.
    fs::copy(example("electrical/parallel.json"), &file).unwrap();
    assert!(Document::open(&file).is_ok());
}

#[test]
fn saves_every_format_exactly_as_the_exporter_encodes_it() {
    let dir = tempfile::tempdir().unwrap();
    let document = Document::open(&example("electrical/parallel.json")).unwrap();
    for (format, name) in [(Svg, "out.svg"), (Png, "out.PNG"), (Pdf, "out.pdf")] {
        let path = dir.path().join(name);
        fs::write(&path, "an earlier export").unwrap();
        assert_eq!(document.save(&path, format).unwrap(), path);
        let expected = ExportOptions::default()
            .export(&document.layout, format)
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), expected);
    }
    assert!(
        fs::read(dir.path().join("out.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );
}

#[test]
fn a_missing_extension_is_added_without_replacing_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let document = Document::open(&example("electrical/parallel.json")).unwrap();
    let saved = dir.path().join("drawing.v2.svg");
    assert_eq!(
        document.save(&dir.path().join("drawing.v2"), Svg).unwrap(),
        saved
    );
    fs::write(&saved, "keep me").unwrap();
    let error = document
        .save(&dir.path().join("drawing.v2"), Svg)
        .unwrap_err();
    assert!(error.to_string().contains("already exists"), "{error}");
    assert_eq!(fs::read_to_string(&saved).unwrap(), "keep me");
}

#[test]
fn failed_saves_keep_the_input_and_the_open_document() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("circuit.json");
    let json = fs::read(example("electrical/parallel.json")).unwrap();
    fs::write(&input, &json).unwrap();
    let document = Document::open(&input).unwrap();

    let alias = dir.path().join("alias.svg");
    fs::hard_link(&input, &alias).unwrap();
    assert!(matches!(
        document.save(&alias, Svg),
        Err(ExportError::SameFile)
    ));

    // An editor can replace the input while the drawing is open.
    fs::write(dir.path().join("new"), &json).unwrap();
    fs::rename(dir.path().join("new"), &input).unwrap();
    fs::remove_file(&alias).unwrap();
    fs::hard_link(&input, &alias).unwrap();
    assert!(matches!(
        document.save(&alias, Svg),
        Err(ExportError::SameFile)
    ));
    assert_eq!(fs::read(&input).unwrap(), json);

    let folder = dir.path().join("folder.svg");
    fs::create_dir(&folder).unwrap();
    assert!(matches!(
        document.save(&folder, Svg),
        Err(ExportError::Io(_))
    ));
    let error = document
        .save(&dir.path().join("missing/out.svg"), Svg)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("missing: ") && error.contains("Choose a folder"),
        "{error}"
    );

    // The drawing outlives its input file and earlier failures.
    fs::remove_file(&input).unwrap();
    document.save(&dir.path().join("out.svg"), Svg).unwrap();
}
