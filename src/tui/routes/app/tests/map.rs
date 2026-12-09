//! The state of the map picture: one task at a time, and the retry of a failed picture and of
//! a picture with gaps after `RETRY`.

use std::time::Instant;

use crate::{
    map::{MapSpec, tiles::MapFrame},
    model::{AdventureId, MapLayer},
    tui::routes::app::{MapState, map::RETRY},
};

fn spec(adventure: i64) -> MapSpec {
    MapSpec {
        adventure: AdventureId(adventure),
        layer: MapLayer::OsmStandard,
        frame: MapFrame {
            zoom: 12,
            left: 0.0,
            top: 0.0,
            scale: 1.0,
            width: 80,
            height: 48,
        },
        strokes: Vec::new(),
        overlay: false,
        routes: &[],
        pins: Vec::new(),
        marker: None,
    }
}

/// A state that wants the picture of `spec(1)`.
fn wanting() -> MapState {
    MapState {
        wanted: Some(spec(1)),
        ..MapState::default()
    }
}

#[test]
fn one_task_runs_at_a_time_and_a_whole_picture_needs_no_more() {
    let now = Instant::now();
    let mut state = wanting();
    assert_eq!(state.next_load(now), Some(&spec(1)));
    state.loading = Some(spec(1));
    assert_eq!(state.next_load(now), None);
    state.rendered(spec(1), Ok(0), now);
    assert_eq!(state.loading, None);
    assert_eq!(state.shown, Some(spec(1)));
    assert_eq!(state.next_load(now + RETRY * 10), None);
    state.wanted = Some(spec(2));
    assert_eq!(state.next_load(now), Some(&spec(2)));
}

#[test]
fn a_failed_picture_loads_again_after_the_retry_time() {
    let now = Instant::now();
    let mut state = wanting();
    state.rendered(spec(1), Err("no network".to_owned()), now);
    assert_eq!(state.error_of(&spec(1)), Some("no network"));
    assert_eq!(state.error_of(&spec(2)), None);
    assert_eq!(state.next_load(now + RETRY / 2), None);
    assert_eq!(state.next_load(now + RETRY), Some(&spec(1)));
    // The network came back: the picture shows and the error goes.
    state.rendered(spec(1), Ok(0), now + RETRY);
    assert_eq!(state.error_of(&spec(1)), None);
    assert_eq!(state.gaps_at, None);
}

#[test]
fn a_picture_with_gaps_loads_again_after_the_retry_time() {
    let now = Instant::now();
    let mut state = wanting();
    state.rendered(spec(1), Ok(3), now);
    assert_eq!(state.gaps_at, Some(now));
    assert_eq!(state.next_load(now + RETRY / 2), None);
    assert_eq!(state.next_load(now + RETRY), Some(&spec(1)));
    // A retry that fails keeps the picture with gaps and waits again.
    let later = now + RETRY;
    state.rendered(spec(1), Err("no network".to_owned()), later);
    assert_eq!(state.shown, Some(spec(1)));
    assert_eq!(state.next_load(later + RETRY / 2), None);
    assert_eq!(state.next_load(later + RETRY), Some(&spec(1)));
}
