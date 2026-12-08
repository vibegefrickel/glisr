//! The fetch with an offline file: the file answers inside its coverage, the web services answer
//! the rest, and a file without a BfN copy leaves the BfN to the WFS.

use geo::MultiPolygon;

use super::*;
use crate::{config::Network, offline::bfn::fixture};

/// A square area of `source` with the box `(west, south, east, north)`.
fn area(source: AreaSource, id: &str, [west, south, east, north]: [f64; 4]) -> sections::Area {
    sections::Area {
        source,
        class: AreaClass::Naturschutzgebiet,
        name: id.to_owned(),
        id: id.to_owned(),
        shape: MultiPolygon(vec![Rect::new((west, south), (east, north)).to_polygon()]),
    }
}

/// A server that answers both services with no area.
async fn quiet() -> Server {
    Server::start(vec![
        ("/wfs", Reply::ok(wfs(&[]))),
        (
            "/overpass",
            Reply::ok(json!({ "elements": [] }).to_string()),
        ),
    ])
    .await
}

fn names(outcome: Option<&Outcome>) -> Vec<String> {
    match outcome {
        Some(Outcome::Complete { sections, .. }) => sections
            .iter()
            .map(|section| section.area_id.clone())
            .collect(),
        other => panic!("not complete: {other:?}"),
    }
}

const THURINGIA: [f64; 4] = [10.05, 50.05, 10.1, 50.1];
const CZECH: [f64; 4] = [14.26, 50.84, 14.3, 50.9];
const ALL_OF_CZECHIA: [f64; 4] = [14.0, 50.7, 14.6, 51.0];

#[tokio::test]
async fn the_bfn_copy_answers_a_track_in_germany_without_a_request() {
    let directory = tempfile::tempdir().unwrap();
    let source = fixture(
        directory.path(),
        Network::Fallback,
        vec![
            area(AreaSource::Bfn, "NSG01", THURINGIA),
            area(AreaSource::Osm, "way/1", THURINGIA),
            area(AreaSource::Bfn, "NSG02", [11.0, 50.05, 11.1, 50.1]),
        ],
        (None, true),
    );
    let server = quiet().await;
    let sites = AreaSites::below(server.base());
    let fetched = fetch(&sites, in_germany(), Vec::new(), Some(&source))
        .await
        .unwrap();
    assert_eq!(names(fetched.bfn.as_ref()), ["NSG01"]);
    assert_eq!(names(fetched.osm.as_ref()), Vec::<String>::new());
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_file_without_a_bfn_copy_leaves_the_bfn_to_the_wfs() {
    let directory = tempfile::tempdir().unwrap();
    let source = fixture(
        directory.path(),
        Network::Fallback,
        vec![area(AreaSource::Bfn, "NSG01", THURINGIA)],
        (None, false),
    );
    let server = quiet().await;
    let sites = AreaSites::below(server.base());
    let fetched = fetch(&sites, in_germany(), Vec::new(), Some(&source))
        .await
        .unwrap();
    assert_eq!(names(fetched.bfn.as_ref()), Vec::<String>::new());
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn a_file_without_a_bfn_copy_and_without_the_network_fails_the_bfn() {
    let directory = tempfile::tempdir().unwrap();
    let source = fixture(directory.path(), Network::Never, Vec::new(), (None, false));
    let server = quiet().await;
    let sites = AreaSites::below(server.base());
    let fetched = fetch(&sites, in_germany(), Vec::new(), Some(&source))
        .await
        .unwrap();
    assert!(partial(&fetched).contains("glisr data update"));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn the_osm_areas_of_the_coverage_answer_the_part_abroad_without_a_request() {
    let directory = tempfile::tempdir().unwrap();
    let source = fixture(
        directory.path(),
        Network::Fallback,
        vec![area(AreaSource::Osm, "way/1", CZECH)],
        (Some(ALL_OF_CZECHIA), true),
    );
    let server = quiet().await;
    let sites = AreaSites::below(server.base());
    let fetched = fetch(&sites, into_czechia(), Vec::new(), Some(&source))
        .await
        .unwrap();
    assert_eq!(names(fetched.osm.as_ref()), ["way/1"]);
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_part_outside_the_coverage_asks_overpass_and_without_the_network_gets_a_note() {
    let directory = tempfile::tempdir().unwrap();
    let source = fixture(
        directory.path(),
        Network::Fallback,
        Vec::new(),
        (Some([0.0, 0.0, 1.0, 1.0]), true),
    );
    let server = quiet().await;
    let sites = AreaSites::below(server.base());
    let fetched = fetch(&sites, into_czechia(), Vec::new(), Some(&source))
        .await
        .unwrap();
    assert_eq!(names(fetched.osm.as_ref()), Vec::<String>::new());
    assert_eq!(server.requests(), ["/overpass"]);

    let other = tempfile::tempdir().unwrap();
    let never = fixture(
        other.path(),
        Network::Never,
        Vec::new(),
        (Some([0.0, 0.0, 1.0, 1.0]), true),
    );
    let fetched = fetch(&sites, into_czechia(), Vec::new(), Some(&never))
        .await
        .unwrap();
    assert!(partial(&fetched).contains("outside the offline data"));
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_missing_file_leaves_everything_to_the_web_services() {
    let directory = tempfile::tempdir().unwrap();
    let paths = crate::paths::Paths::below(directory.path());
    let source = Source::new(&paths, &crate::config::OfflineConfig::default());
    let server = quiet().await;
    let sites = AreaSites::below(server.base());
    fetch(&sites, into_czechia(), Vec::new(), Some(&source))
        .await
        .unwrap();
    assert_eq!(server.requests().len(), 3);
}

#[test]
fn the_offline_areas_win_when_the_web_part_fails_or_cannot_be_asked() {
    let found = vec![area(AreaSource::Osm, "way/1", CZECH)];
    let failed = Answer::Failed {
        cause: "Overpass does not answer.".to_owned(),
        down: true,
    };
    let Answer::Partial { areas, note } = join_osm(failed, found.clone(), None) else {
        panic!("the offline areas stay");
    };
    assert_eq!((areas.len(), note.contains("Overpass")), (1, true));
    let none = || Answer::Areas {
        areas: Vec::new(),
        note: None,
    };
    let cause = Some("Outside.".to_owned());
    assert!(matches!(
        join_osm(none(), found.clone(), cause.clone()),
        Answer::Partial { .. }
    ));
    assert!(matches!(
        join_osm(none(), Vec::new(), cause),
        Answer::Failed { down: false, .. }
    ));
    assert!(matches!(
        join_osm(none(), found, None),
        Answer::Areas { .. }
    ));
}

#[test]
fn a_partial_osm_result_replaces_the_sections_and_writes_no_mark() {
    let fetched = Fetched {
        bfn: None,
        osm: Some(Outcome::Partial {
            sections: vec![section(AreaSource::Osm, "way/1", (0, 10))],
            note: "Outside.".to_owned(),
        }),
    };
    assert!(!fetched.failed());
    assert_eq!(fetched.note().as_deref(), Some("Outside."));
    let writes = fetched.writes(&[]);
    assert_eq!(writes.len(), 1);
    assert!(!writes[0].mark);
}
