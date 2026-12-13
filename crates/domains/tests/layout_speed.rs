#[path = "fixtures/ladder_50.rs"]
mod fixture;

use plzdiagram_domains::electrical::layout::layout;
use std::time::{Duration, Instant};

#[test]
fn fifty_part_ladder_lays_out_in_under_one_second() {
    let spec = fixture::ladder();
    assert_eq!(spec.nodes.len(), 50);
    let start = Instant::now();
    let diagram = layout(&spec).unwrap();
    let elapsed = start.elapsed();
    diagram.check_geometry().unwrap();
    assert!(elapsed < Duration::from_secs(1), "layout took {elapsed:?}");
}
