use std::{fs, path::Path};

use plzdiagram_core::{DiagramSpec, ResolvedLayout};
use plzdiagram_domains::electrical::{
    DOMAIN, ENDPOINT_PATTERN, ID_PATTERN,
    catalog::{Argument, CATALOG},
};
use schemars::{
    Schema, schema_for,
    transform::{RecursiveTransform, Transform},
};
use serde_json::{Value, json};

fn argument(arg: Argument) -> Value {
    match arg {
        Argument::Number => json!({"type": "number"}),
        Argument::Positive => json!({"type": "number", "exclusiveMinimum": 0}),
        Argument::NonNegative => json!({"type": "number", "minimum": 0}),
        Argument::Count => json!({"type": "integer", "minimum": 1}),
        Argument::Fraction => json!({"type": "number", "minimum": 0, "maximum": 1}),
        Argument::Choice(choices) => json!({"type": "string", "enum": choices}),
        Argument::Across | Argument::Pins => json!({
            "type": "array", "uniqueItems": true, "minItems": 1,
            "description": if matches!(arg, Argument::Across) {
                "Component IDs along the measured path, ordered from positive to negative probe."
            } else {
                "Names of the exposed pins on this IC."
            },
            "items": {"type": "string", "pattern": ID_PATTERN}
        }),
    }
}

fn input_schema() -> Schema {
    let mut schema = schema_for!(DiagramSpec);
    let spec = schema.as_object_mut().unwrap();
    let mut electrical = spec["properties"].clone();
    electrical["domain"] = json!({"enum": [DOMAIN.id]});
    electrical["nodes"]["items"] = json!({"$ref": "#/$defs/ElectricalNode"});
    electrical["edges"]["items"] = spec["$defs"]["Edge"].clone();
    for key in ["from", "to"] {
        electrical["edges"]["items"]["properties"][key]["pattern"] = json!(ENDPOINT_PATTERN);
    }
    let mut variants = Vec::new();
    for part in CATALOG {
        let mut node = spec["$defs"]["Node"].clone();
        let ports = part.ports().collect::<Vec<_>>();
        node["description"] = if ports.is_empty() {
            json!("Pins declared in props.pins.")
        } else {
            json!(format!("Pins: {}.", ports.join(", ")))
        };
        node["properties"]["id"]["pattern"] = json!(ID_PATTERN);
        node["properties"]["type"]["enum"] = json!(part.kinds);
        let mut props = json!({"type": "object", "additionalProperties": false, "properties": {}});
        let mut required = Vec::new();
        for &(name, arg) in part.props {
            props["properties"][name] = argument(arg);
            if arg.required() {
                required.push(name);
            }
        }
        if !required.is_empty() {
            node["required"]
                .as_array_mut()
                .unwrap()
                .push(json!("props"));
            props["required"] = json!(required);
        }
        node["properties"]["props"] = props;
        variants.push(node);
    }
    spec["$defs"]["ElectricalNode"] = json!({"oneOf": variants});
    spec["$defs"]["ElectricalSpec"] = json!({
        "type": "object", "properties": electrical, "additionalProperties": false,
        "required": spec["required"]
    });
    spec.insert(
        "if".into(),
        json!({"properties": {"domain": {"const": DOMAIN.id}}}),
    );
    spec.insert("then".into(), json!({"$ref": "#/$defs/ElectricalSpec"}));
    schema
}

fn component_reference() -> String {
    let mut text = String::from(
        "# Electrical component reference\n\n\
         Generated from the [Rust catalog](../crates/domains/src/electrical/catalog.rs). \
         See the [input guide](electrical.md) for units and wiring examples.\n\n\
         Each line in the pins column is a separate section. A measurement can cross \
         between two pins in the same section. All properties are optional unless marked required.\n\n\
         | Node type | Pins | Properties and accepted values |\n\
         | --- | --- | --- |\n",
    );
    for part in CATALOG {
        let types = part.kinds.join(", ");
        let mut pins = part
            .sections
            .iter()
            .map(|s| s.join(", "))
            .collect::<Vec<_>>()
            .join("<br>");
        if pins.is_empty() {
            pins = "Declared in `pins`".into();
        }
        let mut properties = Vec::new();
        for &(name, arg) in part.props {
            let values = match arg {
                Argument::Number => "number".into(),
                Argument::Positive => "number > 0".into(),
                Argument::NonNegative => "number ≥ 0".into(),
                Argument::Count => "integer ≥ 1".into(),
                Argument::Fraction => "0 to 1".into(),
                Argument::Choice(choices) => choices.join(", "),
                Argument::Across => "ordered list of component IDs".into(),
                Argument::Pins => "list of pin names".into(),
            };
            let required = if arg.required() { " **required**" } else { "" };
            properties.push(format!("`{name}`{required} ({values})"));
        }
        let props = if properties.is_empty() {
            "None".into()
        } else {
            properties.join("<br>")
        };
        text.push_str(&format!("| {types} | {pins} | {props} |\n"));
    }
    text
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    fs::create_dir_all(&out)?;
    for (name, mut schema) in [
        ("spec", input_schema()),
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
    fs::write(out.join("electrical-components.md"), component_reference())?;
    Ok(())
}
