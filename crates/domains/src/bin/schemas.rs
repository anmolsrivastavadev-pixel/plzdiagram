use std::{fs, path::Path};

use plzdiagram_domains::schema::{input_schema, layout_schema};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    fs::create_dir_all(&out)?;
    for (name, schema) in [("spec", input_schema()), ("layout", layout_schema())] {
        fs::write(
            out.join(format!("{name}.schema.json")),
            format!("{}\n", serde_json::to_string_pretty(&schema)?),
        )?;
    }
    Ok(())
}
