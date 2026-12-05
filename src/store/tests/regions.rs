//! The regions of `glisr route regions` in one transaction.

use super::Bench;

#[test]
fn set_regions_writes_each_region_and_skips_an_adventure_that_is_gone() {
    let bench = Bench::new();
    let kept = bench.store.add_adventure("Ridge").unwrap();
    let gone = bench.store.add_adventure("Moor").unwrap();
    bench.store.remove_adventure(gone).unwrap();
    let written = bench
        .store
        .set_regions(&[(gone, "Moor", "Hopfgarten"), (kept, "Ridge", "Grimma")])
        .unwrap();
    assert_eq!(written, 1);
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures[0].region.as_deref(), Some("Grimma"));
}

#[test]
fn set_regions_skips_an_id_that_a_new_adventure_reused() {
    let bench = Bench::new();
    let gone = bench.store.add_adventure("Moor").unwrap();
    bench.store.remove_adventure(gone).unwrap();
    let reused = bench.store.add_adventure("Lake").unwrap();
    assert_eq!(reused, gone);
    let written = bench
        .store
        .set_regions(&[(gone, "Moor", "Hopfgarten")])
        .unwrap();
    assert_eq!(written, 0);
    let adventures = bench.store.adventures().unwrap();
    assert_eq!(adventures[0].region, None);
}
