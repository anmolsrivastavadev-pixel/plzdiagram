use std::collections::BTreeSet;

use crate::{DiagramSpec, Geometry, Issue, ResolvedLayout, Scene};

impl ResolvedLayout {
    /// Check scene integrity without recomputing layout or assuming a domain.
    pub fn check_geometry(&self) -> Result<(), Issue> {
        match &self.geometry {
            Geometry::Plane(scene) => check(&self.spec, scene),
            Geometry::Space(scene) => check(&self.spec, scene),
        }
    }
}

fn invalid(path: &str, message: &str) -> Issue {
    Issue {
        code: "invalid_geometry",
        path: format!("/geometry/scene/{path}"),
        message: message.into(),
        hint: "Resolve the spec again or correct the indicated placement or route.".into(),
    }
}

fn check<const N: usize>(spec: &DiagramSpec, scene: &Scene<[f64; N]>) -> Result<(), Issue> {
    let ids: BTreeSet<_> = spec.nodes.iter().map(|node| &node.id).collect();
    if ids.len() != spec.nodes.len() || !ids.into_iter().eq(scene.nodes.keys()) {
        return Err(invalid(
            "nodes",
            "Expected one placement per unique spec node.",
        ));
    }
    let finite = |p: &[f64; N]| p.iter().all(|v| v.is_finite());
    for (id, node) in &scene.nodes {
        if !finite(&node.min)
            || !finite(&node.max)
            || (0..N).any(|i| node.min[i] > node.max[i])
            || !node.ports.values().all(finite)
        {
            let key = id.replace('~', "~0").replace('/', "~1");
            return Err(invalid(
                &format!("nodes/{key}"),
                "Expected finite coordinates and min <= max on each axis.",
            ));
        }
    }
    if scene.routes.len() != spec.edges.len() {
        return Err(invalid(
            "routes",
            "Expected one route per edge in spec order.",
        ));
    }
    for (i, (route, edge)) in scene.routes.iter().zip(&spec.edges).enumerate() {
        if route.len() < 2 || !route.iter().all(finite) {
            return Err(invalid(
                &format!("routes/{i}"),
                "Expected at least two finite points.",
            ));
        }
        for (endpoint, index) in [(&edge.from, 0), (&edge.to, route.len() - 1)] {
            let matches = match endpoint.split_once('.') {
                None => scene.nodes.contains_key(endpoint),
                Some((id, port)) => {
                    scene.nodes.get(id).and_then(|p| p.ports.get(port)) == Some(&route[index])
                }
            };
            if !matches {
                return Err(invalid(
                    &format!("routes/{i}/{index}"),
                    &format!("Route does not connect to '{endpoint}'."),
                ));
            }
        }
    }
    Ok(())
}
