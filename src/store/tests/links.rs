//! The edits of the links of a list.

use super::{Bench, dense};
use crate::model::{Library, LinkId, ListId};

fn links(library: &Library, list: ListId) -> Vec<(LinkId, &str, &str, u32)> {
    library
        .list(list)
        .unwrap()
        .links
        .iter()
        .map(|link| {
            (
                link.id,
                link.label.as_str(),
                link.url.as_str(),
                link.position,
            )
        })
        .collect()
}

fn link_positions(library: &Library, list: ListId) -> Vec<u32> {
    links(library, list)
        .into_iter()
        .map(|(_, _, _, position)| position)
        .collect()
}

#[test]
fn add_puts_each_link_at_the_end_of_its_own_list() {
    let bench = Bench::new();
    let weekend = bench.store.add_list("Weekend").unwrap();
    let trip = bench.store.add_list("Trip").unwrap();
    let route = bench
        .store
        .add_link(weekend, "Route", "https://example.org/route")
        .unwrap();
    let map = bench
        .store
        .add_link(weekend, "", "https://example.org/map")
        .unwrap();
    let other = bench
        .store
        .add_link(trip, "Hut", "https://example.org/hut")
        .unwrap();
    let library = bench.library();
    assert_eq!(
        links(&library, weekend),
        [
            (route, "Route", "https://example.org/route", 0),
            (map, "", "https://example.org/map", 1),
        ]
    );
    assert_eq!(
        links(&library, trip),
        [(other, "Hut", "https://example.org/hut", 0)]
    );
}

#[test]
fn add_to_a_missing_list_is_an_error() {
    let bench = Bench::new();
    let error = bench
        .store
        .add_link(ListId(99), "Route", "https://example.org")
        .unwrap_err();
    assert!(error.to_string().contains("list 99"), "{error}");
    assert_eq!(bench.count("list_links"), 0);
}

#[test]
fn update_sets_the_label_and_the_url() {
    let bench = Bench::new();
    let list = bench.store.add_list("Weekend").unwrap();
    let link = bench
        .store
        .add_link(list, "Rout", "https://old.example.org")
        .unwrap();
    bench
        .store
        .update_link(link, "Route", "https://example.org")
        .unwrap();
    assert_eq!(
        links(&bench.library(), list),
        [(link, "Route", "https://example.org", 0)]
    );
    let error = bench.store.update_link(LinkId(99), "x", "y").unwrap_err();
    assert!(error.to_string().contains("link 99"), "{error}");
}

#[test]
fn reorder_and_remove_keep_the_positions_dense() {
    let bench = Bench::new();
    let list = bench.store.add_list("Weekend").unwrap();
    let ids: Vec<LinkId> = ["a", "b", "c"]
        .iter()
        .map(|label| {
            bench
                .store
                .add_link(list, label, "https://example.org")
                .unwrap()
        })
        .collect();
    bench.store.reorder_link(ids[2], 0).unwrap();
    let order: Vec<LinkId> = links(&bench.library(), list)
        .into_iter()
        .map(|(id, ..)| id)
        .collect();
    assert_eq!(order, [ids[2], ids[0], ids[1]]);
    bench.store.remove_link(ids[0]).unwrap();
    let library = bench.library();
    assert_eq!(link_positions(&library, list), dense(2));
    assert_eq!(links(&library, list)[1].0, ids[1]);
    assert!(bench.store.remove_link(ids[0]).is_err());
    assert!(bench.store.reorder_link(ids[0], 0).is_err());
}

#[test]
fn removing_a_list_removes_its_links() {
    let bench = Bench::new();
    let list = bench.store.add_list("Weekend").unwrap();
    bench
        .store
        .add_link(list, "Route", "https://example.org")
        .unwrap();
    bench.store.remove_list(list).unwrap();
    assert_eq!(bench.count("list_links"), 0);
}
