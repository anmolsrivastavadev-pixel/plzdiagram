use plzdiagram_domains::{
    BUILTINS,
    electrical::catalog::{Argument, PARTS},
    math,
};
use serde_json::{Value, json};

fn property_rule(argument: Argument) -> Value {
    match argument {
        Argument::Number => json!("number"),
        Argument::Positive => json!("positive number"),
        Argument::NonNegative => json!("nonnegative number"),
        Argument::Count => json!("positive integer"),
        Argument::Fraction => json!("number from 0 to 1"),
        Argument::Choice(options) => json!(options),
        Argument::Across => json!("array of component IDs"),
    }
}

pub fn entries() -> Vec<Value> {
    let mut entries = Vec::new();
    for domain in BUILTINS {
        let Some(engine) = domain.engine else {
            continue;
        };
        for component in engine.catalog() {
            let properties = match domain.id {
                "electrical" => PARTS
                    .iter()
                    .find(|p| p.kind == component.kind)
                    .map(|part| {
                        part.props
                            .iter()
                            .map(|(key, rule)| (key.to_string(), property_rule(*rule)))
                            .collect::<Value>()
                    })
                    .unwrap_or_else(|| json!({})),
                id if id == math::DOMAIN.id => math::COORDINATES
                    .iter()
                    .map(|key| {
                        (
                            key.to_string(),
                            json!(format!(
                                "required number between -{0} and {0}",
                                math::MAX_COORDINATE
                            )),
                        )
                    })
                    .collect::<Value>(),
                _ => json!({}),
            };
            entries.push(json!({
                "domain": domain.id,
                "kind": component.kind,
                "ports": component.ports,
                "properties": properties,
            }));
        }
    }
    entries
}
