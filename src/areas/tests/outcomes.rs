//! The outcomes of a fetch: the default sites, the stored sections, the notes and the marks.

use super::*;

#[test]
fn the_default_sites_are_the_real_services() {
    let sites = AreaSites::default();
    assert!(sites.bfn.starts_with("https://geodienste.bfn.de/"));
    assert_eq!(sites.bfn_retry, bfn::RETRY_WAIT);
    assert!(sites.overpass.urls[0].starts_with("https://overpass-api.de/"));
    assert_eq!(sites.overpass.waits.len(), 2);
}

#[test]
fn a_new_osm_result_drops_against_the_stored_bfn_sections() {
    let moor = section(AreaSource::Bfn, "Moor", (100, 900));
    let same = section(AreaSource::Osm, "Moor (OSM)", (120, 880));
    let marsh = section(AreaSource::Osm, "Marsh", (2000, 2500));
    let fetched = Fetched {
        web: true,
        bfn: None,
        osm: Some(complete_with(vec![same, marsh.clone()])),
    };
    assert_eq!(
        fetched.writes(std::slice::from_ref(&moor)),
        [AreaWrite {
            source: AreaSource::Osm,
            sections: vec![marsh],
            mark: AreaMark::Set,
        }]
    );
    assert!(!fetched.failed());
    assert_eq!(fetched.note(), None);
}

#[test]
fn a_new_bfn_result_drops_the_stored_osm_sections_that_it_covers_without_an_osm_mark() {
    let moor = section(AreaSource::Bfn, "Moor", (100, 900));
    let same = section(AreaSource::Osm, "Moor (OSM)", (120, 880));
    let marsh = section(AreaSource::Osm, "Marsh", (2000, 2500));
    let failed = Some(Outcome::Failed("Overpass does not answer.".to_owned()));
    let fetched = Fetched {
        web: true,
        bfn: Some(complete_with(vec![moor.clone()])),
        osm: failed,
    };
    assert_eq!(
        fetched.writes(&[same.clone(), marsh.clone()]),
        [
            AreaWrite {
                source: AreaSource::Bfn,
                sections: vec![moor.clone()],
                mark: AreaMark::Set,
            },
            AreaWrite {
                source: AreaSource::Osm,
                sections: vec![marsh.clone()],
                mark: AreaMark::Keep,
            }
        ]
    );
    // Without a covered OSM section, the OSM rows stay as they are.
    assert_eq!(fetched.writes(std::slice::from_ref(&marsh)).len(), 1);
    assert!(fetched.failed());
    // A failed BfN writes nothing for the BfN.
    let only_osm = Fetched {
        web: true,
        bfn: Some(Outcome::Failed(
            "The BfN layer Naturparke does not answer.".to_owned(),
        )),
        osm: Some(complete_with(Vec::new())),
    };
    let writes = only_osm.writes(&[moor, same]);
    assert_eq!(
        writes,
        [AreaWrite {
            source: AreaSource::Osm,
            sections: Vec::new(),
            mark: AreaMark::Set,
        }]
    );
    assert_eq!(Fetched::default().writes(&[marsh]), []);
}

#[test]
fn the_note_names_the_failed_sources_first_and_then_the_full_layers() {
    let fetched = Fetched {
        web: true,
        bfn: Some(Outcome::Complete {
            sections: Vec::new(),
            note: Some("The BfN layer Naturparke has 1000 areas or more here.".to_owned()),
        }),
        osm: Some(Outcome::Failed("Overpass does not answer: 502.".to_owned())),
    };
    assert_eq!(
        fetched.note().unwrap(),
        "Overpass does not answer: 502. The stored areas stay. \
         The BfN layer Naturparke has 1000 areas or more here."
    );
}

#[tokio::test]
async fn a_marked_source_is_not_asked() {
    let server = Server::start(vec![
        ("/wfs", Reply::ok(wfs(&[]))),
        (
            "/overpass",
            Reply::ok(json!({ "elements": [] }).to_string()),
        ),
    ])
    .await;
    let sites = AreaSites::below(server.base());
    let fetched = fetch(&sites, into_czechia(), vec![AreaSource::Bfn], None)
        .await
        .unwrap();
    assert_eq!(fetched.bfn, None);
    assert_eq!(fetched.osm, Some(complete_with(Vec::new())));
    assert_eq!(server.requests(), ["/overpass"]);
    let none = fetch(&sites, into_czechia(), AreaSource::ALL.to_vec(), None)
        .await
        .unwrap();
    assert_eq!(none, Fetched::default());
    // A track in Germany does not need Overpass: OSM completes without a request.
    let inland = fetch(&sites, in_germany(), vec![AreaSource::Bfn], None)
        .await
        .unwrap();
    assert_eq!(inland.osm, Some(complete_with(Vec::new())));
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn a_refused_source_fails_with_its_cause_and_no_section() {
    let cause = "The Overpass query of the 3 parts abroad takes 40000 bytes, more than 32768.";
    assert_eq!(
        outcome(&in_germany(), Answer::refused(cause.to_owned())),
        Outcome::Failed(cause.to_owned())
    );
}

#[test]
fn a_new_bfn_result_keeps_the_mark_of_an_osm_source_that_the_fetch_did_not_ask() {
    let moor = section(AreaSource::Bfn, "Moor", (100, 900));
    let same = section(AreaSource::Osm, "Moor (OSM)", (120, 880));
    let marsh = section(AreaSource::Osm, "Marsh", (2000, 2500));
    let fetched = Fetched {
        web: true,
        bfn: Some(complete_with(vec![moor.clone()])),
        osm: None,
    };
    assert_eq!(
        fetched.writes(&[same, marsh.clone()]),
        [
            AreaWrite {
                source: AreaSource::Bfn,
                sections: vec![moor],
                mark: AreaMark::Set,
            },
            AreaWrite {
                source: AreaSource::Osm,
                sections: vec![marsh],
                mark: AreaMark::Keep,
            }
        ]
    );
}
