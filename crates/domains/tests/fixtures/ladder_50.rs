use plzdiagram_core::DiagramSpec;
use serde_json::json;

/// Seven parallel strings with seven resistors each, plus one battery.
/// This exercises the reduction and ladder paths, including shared rails.
pub fn ladder() -> DiagramSpec {
    let mut nodes = vec![json!({"id": "B", "type": "battery"})];
    let mut edges = Vec::new();
    for branch in 0..7 {
        let mut from = "B.positive".to_string();
        for position in 0..7 {
            let id = format!("R{branch}_{position}");
            nodes.push(json!({"id": id, "type": "resistor"}));
            edges.push(json!({"from": from, "to": format!("{id}.a")}));
            from = format!("{id}.b");
        }
        edges.push(json!({"from": from, "to": "B.negative"}));
    }
    serde_json::from_value(json!({"domain": "electrical", "nodes": nodes, "edges": edges})).unwrap()
}
