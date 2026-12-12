use std::{fs, path::Path};

use plzdiagram_core::{DiagramSpec, ResolvedLayout};
use schemars::{
    Schema, schema_for,
    transform::{RecursiveTransform, Transform},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    fs::create_dir_all(&out)?;
    for (name, mut schema) in [
        ("spec", schema_for!(DiagramSpec)),
        ("layout", schema_for!(ResolvedLayout)),
    ] {
        // "double" is an OpenAPI hint that strict JSON Schema validators reject.
        RecursiveTransform(|part: &mut Schema| {
            if part.get("format").and_then(|v| v.as_str()) == Some("double") {
                part.remove("format");
            }
        })
        .transform(&mut schema);
        fs::write(
            out.join(format!("{name}.schema.json")),
            format!("{}\n", serde_json::to_string_pretty(&schema)?),
        )?;
    }
    Ok(())
}
