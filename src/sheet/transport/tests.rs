use super::*;
use crate::{
    model::{Leg, Neighbours, TransitStop},
    sheet::{
        layout::{Mark, Text},
        pdf,
    },
    tui::transport::app::tests::{found, itinerary, list_search, ridge_transport},
};

/// The advance of Menlo.
const ADVANCE: f64 = 0.6;

/// The texts of `page`.
fn texts(page: &Page) -> Vec<&Text> {
    page.marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

/// The strings of `page`.
fn strings(page: &Page) -> Vec<&str> {
    texts(page)
        .into_iter()
        .map(|text| text.string.as_str())
        .collect()
}

#[test]
fn the_results_show_each_connection_with_its_legs() {
    let search = list_search();
    let found = [
        found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
        found("2026-05-18T07:12:00Z", "2026-05-18T09:00:00Z"),
    ];
    let shown = Shown::Results {
        search: &search,
        found: &found,
    };
    let written = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap();
    assert_eq!(written.len(), 1);
    let lines = strings(&written[0]);
    assert_eq!(
        lines[..4],
        [
            "Ashford → Example Village",
            "search of Mon 18 May · 2 results",
            // The search asks for 07:00, so the first connection is the earlier one.
            "1 · earlier · Mon 18 May 06:12 → 08:00 · 1:48 h · direct",
            "06:12–08:00",
        ]
    );
    assert!(lines.contains(&"RE 9"), "{lines:?}");
    assert!(lines.contains(&"Ashford Hbf → Fernhill"), "{lines:?}");
    assert!(
        lines.contains(&"2 · Mon 18 May 07:12 → 09:00 · 1:48 h · direct"),
        "{lines:?}"
    );
    let one = [found[0].clone()];
    let shown = Shown::Results {
        search: &search,
        found: &one,
    };
    let written = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap();
    assert!(strings(&written[0]).contains(&"search of Mon 18 May · 1 result"));
}

#[test]
fn a_saved_transport_shows_the_way_there_and_the_way_back() {
    let transport = ridge_transport(true);
    let shown = Shown::Transport {
        transport: &transport,
        adventure: Some("Ridge Trail"),
    };
    let written = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap();
    let lines = strings(&written[0]);
    assert_eq!(lines[1], "saved transport of Ridge Trail");
    let there = lines.iter().position(|text| text.starts_with("There · "));
    let back = lines.iter().position(|text| text.starts_with("Back · "));
    assert!(there.unwrap() < back.unwrap(), "{lines:?}");
    assert!(lines.contains(&"Fernhill → Ashford Hbf"), "{lines:?}");
    let alone = ridge_transport(false);
    let shown = Shown::Transport {
        transport: &alone,
        adventure: None,
    };
    let written = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap();
    let lines = strings(&written[0]);
    assert_eq!(lines[1], "saved transport");
    assert!(!lines.iter().any(|text| text.starts_with("Back")));
}

#[test]
fn a_saved_way_shows_the_connections_before_and_after_it_in_the_order_of_the_time() {
    let mut transport = ridge_transport(false);
    transport.there.neighbours = Neighbours {
        earlier: Some(itinerary("2026-05-18T05:12:00Z", "2026-05-18T07:00:00Z")),
        later: Some(itinerary("2026-05-18T07:12:00Z", "2026-05-18T09:00:00Z")),
    };
    let shown = Shown::Transport {
        transport: &transport,
        adventure: None,
    };
    let written = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap();
    let lines = strings(&written[0]);
    let at = |start: &str| lines.iter().position(|text| text.starts_with(start));
    let (earlier, way, later) = (
        at("There · earlier · "),
        at("There · Ashford"),
        at("There · later · "),
    );
    assert!(
        earlier.unwrap() < way.unwrap() && way.unwrap() < later.unwrap(),
        "{lines:?}"
    );
    // Each neighbour shows its legs too.
    assert!(lines.contains(&"05:12–07:00"), "{lines:?}");
    assert!(lines.contains(&"07:12–09:00"), "{lines:?}");
}

#[test]
fn an_empty_pane_or_a_search_without_a_result_is_an_error() {
    let error = pages(None, &TimeZone::UTC, ADVANCE).unwrap_err();
    assert!(
        error.to_string().contains("The right pane is empty"),
        "{error}"
    );
    let search = list_search();
    let shown = Shown::Results {
        search: &search,
        found: &[],
    };
    let error = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap_err();
    assert_eq!(error.to_string(), "The search found no trip.");
}

#[test]
fn a_connection_that_does_not_fit_the_page_starts_the_next_page() {
    let search = list_search();
    let mut long = found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z");
    let leg = long.itinerary.legs[0].clone();
    long.itinerary.legs = vec![leg; 30];
    let found = vec![long; 3];
    let shown = Shown::Results {
        search: &search,
        found: &found,
    };
    let written = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap();
    assert_eq!(written.len(), 2);
    // The first page holds the head and two blocks, the second page the third block at the top.
    let second = texts(&written[1]);
    assert!(second[0].string.starts_with("3 · "), "{:?}", second[0]);
    assert!((second[0].y - (MARGIN_MM + 0.8 * LINE_MM)).abs() < 1e-9);
    for page in &written {
        let last = texts(page).iter().map(|text| text.y).fold(0.0, f64::max);
        assert!(last <= MARGIN_MM + PAGE_MM, "{last}");
    }
}

#[test]
fn a_leg_shows_the_platform_and_the_walk_and_a_long_stop_name_ends_with_an_ellipsis() {
    let search = list_search();
    let mut connection = found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z");
    let ride = &mut connection.itinerary.legs[0];
    ride.from.platform = Some("4".to_owned());
    ride.to.name = "A".repeat(200);
    let walk = Leg {
        mode: "WALK".to_owned(),
        line: None,
        from: TransitStop {
            name: "START".to_owned(),
            platform: None,
            point: None,
        },
        ..ride.clone()
    };
    connection.itinerary.legs.insert(0, walk);
    let found = [connection];
    let shown = Shown::Results {
        search: &search,
        found: &found,
    };
    let written = pages(Some(shown), &TimeZone::UTC, ADVANCE).unwrap();
    let lines = strings(&written[0]);
    assert!(lines.contains(&"pl. 4"), "{lines:?}");
    assert!(
        lines.iter().any(|text| text.starts_with("walk ")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|text| text.starts_with("Ashford → AAA") && text.ends_with('…')),
        "{lines:?}"
    );
}

#[test]
fn write_transport_puts_the_pdf_into_the_directory() {
    if pdf::tests::menlo().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let transport = ridge_transport(true);
    let shown = Shown::Transport {
        transport: &transport,
        adventure: None,
    };
    let sheets = dir.path().join("sheets");
    let path = crate::sheet::write_transport(Some(shown), &TimeZone::UTC, &sheets).unwrap();
    assert_eq!(path, sheets.join("transport-1-ashford-example-village.pdf"));
    let pdf = std::fs::read(&path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(pdf::tests::page_count(&pdf), 1);
    let error = crate::sheet::write_transport(None, &TimeZone::UTC, &sheets).unwrap_err();
    assert!(
        error.to_string().contains("The right pane is empty"),
        "{error}"
    );
}
