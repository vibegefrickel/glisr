//! The results of a search in the picker: the filter, the choice, the errors and the wait
//! under a question.

use super::*;

/// The search of Ridge Trail, as `f` builds it.
fn ridge_search(app: &mut App) -> Search {
    let Some(Command::Search(search)) = search(app, "d 7:00") else {
        panic!("no search");
    };
    *search
}

#[test]
fn the_results_open_the_picker_and_enter_stores_the_choice() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.searching = Some(running.clone());
    app.select_adventure(AdventureId(3));
    let results = vec![
        found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"),
        found("2026-05-17T22:00:00Z", "2026-05-18T07:00:00Z"),
    ];
    app.found(running, Ok(results.clone()));
    assert_eq!(app.searching, None);
    assert_eq!(app.mode(), Mode::Pick);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    let picker = app.picker().unwrap();
    let labels: Vec<String> = app
        .picker_choices(picker)
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(
        labels,
        ["06:12–08:00  RE 9", "Sun 17 May 22:00–07:00  RE 9"]
    );
    assert_eq!(app.picker_key(&key(KeyCode::Down)), None);
    let Some(Command::Save(id, draft)) = app.picker_key(&key(KeyCode::Enter)) else {
        panic!("no save");
    };
    assert_eq!(id, AdventureId(1));
    assert_eq!(draft.direction, Direction::Outbound);
    assert_eq!(draft.origin, "Ashford");
    assert_eq!(draft.itinerary, results[1].itinerary);
    assert_eq!(draft.json, results[1].json);
    assert_eq!(app.overlay, None);
}

#[test]
fn the_filter_of_the_picker_narrows_the_results_and_esc_closes_it() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.found(
        running,
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")]),
    );
    for character in "xyz".chars() {
        assert_eq!(app.picker_key(&key(KeyCode::Char(character))), None);
    }
    let picker = app.picker().unwrap();
    assert!(app.picker_choices(picker).is_empty());
    assert_eq!(app.picker_key(&key(KeyCode::Enter)), None);
    assert!(app.picker().is_some());
    assert_eq!(app.picker_key(&key(KeyCode::Esc)), None);
    assert_eq!(app.overlay, None);
    assert_eq!(app.picker_key(&key(KeyCode::Enter)), None);
}

#[test]
fn an_error_or_no_result_shows_in_the_message_row() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.found(
        running.clone(),
        Err("request to example.org: HTTP status 500".to_owned()),
    );
    assert_eq!(app.overlay, None);
    assert!(
        app.status
            .error
            .as_deref()
            .unwrap()
            .contains("the search failed: request")
    );
    app.found(running, Ok(Vec::new()));
    assert!(
        app.status
            .error
            .as_deref()
            .unwrap()
            .contains("found no trip")
    );
}

#[test]
fn results_wait_under_a_question_and_open_when_it_closes() {
    let mut app = on_ridge();
    store_trip(&mut app, ridge_trip(Direction::Outbound));
    let running = ridge_search(&mut app);
    app.searching = Some(running.clone());
    app.apply(Action::Remove);
    app.select_adventure(AdventureId(3));
    app.found(
        running,
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")]),
    );
    assert_eq!(app.mode(), Mode::Confirm);
    assert!(app.ready.is_some());
    assert_eq!(app.dialog_key(&key(KeyCode::Esc)), None);
    app.open_ready();
    assert_eq!(app.mode(), Mode::Pick);
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert!(app.ready.is_none());
    app.open_ready();
    assert_eq!(app.mode(), Mode::Pick);
}

#[test]
fn the_picker_names_its_adventure_and_g_t_keeps_the_cursor_on_it() {
    let mut app = on_ridge();
    let running = ridge_search(&mut app);
    app.searching = Some(running.clone());
    let results = vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")];
    app.found(running, Ok(results));
    let picker = app.picker().unwrap();
    assert_eq!(
        app.picker_title(picker),
        format!("{} · outbound · Ridge Trail", search::TRIP_PICKER_TITLE)
    );
    // `gt` to another adventure keeps the picker and the cursor on Ridge Trail.
    app.open_adventure(AdventureId(3));
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert!(app.picker().is_some());
    assert!(app.status.text.contains("Esc closes the open dialog"));
    let Some(Command::Save(id, _)) = app.picker_key(&key(KeyCode::Enter)) else {
        panic!("no save");
    };
    assert_eq!(id, AdventureId(1));
    // Without the picker, `gt` moves the cursor again.
    app.open_adventure(AdventureId(3));
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
}
