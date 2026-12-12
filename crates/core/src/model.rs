use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub enum Version {
    #[default]
    #[serde(rename = "0.1-draft")]
    Draft1,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiagramSpec {
    #[serde(default)]
    pub version: Version,
    pub domain: String,
    pub title: Option<String>,
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: Option<String>,
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResolvedLayout {
    pub version: Version,
    pub spec: DiagramSpec,
    pub geometry: Geometry,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "dimension", content = "scene", deny_unknown_fields)]
pub enum Geometry {
    #[serde(rename = "2d")]
    Plane(Scene<[f64; 2]>),
    #[serde(rename = "3d")]
    Space(Scene<[f64; 3]>),
}

/// Positions and port anchors are absolute. Routes follow spec edge order.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Scene<Point> {
    pub nodes: BTreeMap<String, Placement<Point>>,
    pub routes: Vec<Vec<Point>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Placement<Point> {
    pub min: Point,
    pub max: Point,
    pub ports: BTreeMap<String, Point>,
}
