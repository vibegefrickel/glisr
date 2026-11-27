//! The plan of a fetch: which source gets which request.

use super::*;

#[test]
fn a_track_in_germany_needs_no_overpass_query() {
    let plan = Plan::of("http://bfn.test", &in_germany(), &[]).unwrap();
    assert!(matches!(plan.osm, Ask::Needless));
    let Ask::Send(filters) = &plan.bfn else {
        panic!("the BfN gets requests");
    };
    assert!(!filters.is_empty());
}

#[test]
fn a_marked_source_is_left_out_of_the_plan() {
    let plan = Plan::of(
        "http://bfn.test",
        &into_czechia(),
        &[AreaSource::Bfn, AreaSource::Osm],
    )
    .unwrap();
    assert!(matches!(plan.bfn, Ask::Marked));
    assert!(matches!(plan.osm, Ask::Marked));
}
