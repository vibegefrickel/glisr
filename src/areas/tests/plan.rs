//! The plan of a fetch: which source gets which request.

use super::*;

#[test]
fn a_track_in_germany_needs_no_overpass_query() {
    let lines = in_germany();
    let local = Local::read(None, &lines, &[]);
    let plan = Plan::of("http://bfn.test", &lines, &[], &local).unwrap();
    assert!(matches!(plan.osm, Ask::Needless));
    let Ask::Send(filters) = &plan.bfn else {
        panic!("the BfN gets requests");
    };
    assert!(!filters.is_empty());
}

#[test]
fn a_marked_source_is_left_out_of_the_plan() {
    let lines = into_czechia();
    let marked = [AreaSource::Bfn, AreaSource::Osm];
    let local = Local::read(None, &lines, &marked);
    let plan = Plan::of("http://bfn.test", &lines, &marked, &local).unwrap();
    assert!(matches!(plan.bfn, Ask::Marked));
    assert!(matches!(plan.osm, Ask::Marked));
}
