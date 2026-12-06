//! `:import` without the store: the kind question, the file picker, the prompt of the path, the
//! wait for a running import and the state after it.

use std::path::Path;

use super::*;
use crate::tui::routes::app::{
    dialog::{PromptKind, QuestionKind},
    import::FilePick,
};

fn press(app: &mut App, code: KeyCode) -> Option<Command> {
    app.dialog_key(&KeyEvent::from(code))
}

fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        press(app, KeyCode::Char(character));
    }
}

#[test]
fn the_view_both_asks_for_the_kind_and_esc_cancels() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    assert_eq!(app.apply(Action::Import), None);
    let Some(Overlay::Question(question)) = &app.overlay else {
        panic!("no question: {:?}", app.overlay);
    };
    assert_eq!(question.kind, QuestionKind::ImportKind(id));
    let view = question.view();
    assert_eq!(view.answers, [('p', "planned"), ('t', "tracked")]);
    assert_eq!(view.cancel, "cancel");
    assert_eq!(app.mode(), Mode::Confirm);
    assert_eq!(press(&mut app, KeyCode::Char('x')), None);
    assert_eq!(app.mode(), Mode::Confirm, "another key keeps the question");
    assert_eq!(press(&mut app, KeyCode::Esc), None);
    assert_eq!(app.overlay, None);
    for (answer, kind) in [('p', TrackKind::Planned), ('t', TrackKind::Tracked)] {
        app.apply(Action::Import);
        assert_eq!(press(&mut app, KeyCode::Char(answer)), None);
        let Some(Overlay::Prompt(prompt)) = &app.overlay else {
            panic!("no prompt: {:?}", app.overlay);
        };
        assert_eq!(prompt.kind, PromptKind::Import(id, kind));
        press(&mut app, KeyCode::Esc);
    }
}

#[test]
fn the_answer_of_the_kind_opens_the_prompt_of_its_kind() {
    let mut app = app();
    app.home = Some(PathBuf::from("/Users/example"));
    let id = app.selected().unwrap().id;
    for (answer, kind, label) in [
        ('p', TrackKind::Planned, "planned gpx file: "),
        ('t', TrackKind::Tracked, "tracked gpx file: "),
    ] {
        app.apply(Action::Import);
        press(&mut app, KeyCode::Char(answer));
        let Some(Overlay::Prompt(prompt)) = &app.overlay else {
            panic!("no prompt: {:?}", app.overlay);
        };
        assert_eq!(prompt.kind.label(), label);
        assert!(!prompt.kind.multi_line());
        type_text(&mut app, "~/My\\ Tours/day.gpx");
        assert_eq!(
            press(&mut app, KeyCode::Enter),
            Some(Command::Import {
                id,
                kind,
                file: PathBuf::from("/Users/example/My Tours/day.gpx"),
            })
        );
        assert_eq!(app.overlay, None);
    }
}

#[test]
fn an_empty_path_keeps_the_prompt_with_an_error() {
    let mut app = app();
    app.apply(Action::Import);
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert_eq!(app.status.error.as_deref(), Some("the path is empty"));
    assert!(matches!(app.overlay, Some(Overlay::Prompt(_))));
}

#[test]
fn without_an_adventure_i_names_the_key_a() {
    let mut app = App::new(Vec::new(), Layout::Maximal);
    assert_eq!(app.apply(Action::Import), None);
    assert_eq!(app.overlay, None);
    assert!(app.status.text.contains("Press a"), "{}", app.status.text);
}

#[test]
fn a_second_i_waits_until_the_import_ends() {
    let mut app = app();
    app.import_started(Path::new("/tmp/Day 1.gpx"));
    assert_eq!(app.importing.as_deref(), Some("Day 1.gpx"));
    app.apply(Action::Import);
    assert_eq!(app.overlay, None);
    assert_eq!(
        app.status.text,
        "The import of Day 1.gpx runs. Wait until it ends."
    );
    app.import_ended(Err("The import failed: no file".to_owned()));
    assert_eq!(app.importing, None);
    assert_eq!(
        app.status.error.as_deref(),
        Some("The import failed: no file")
    );
    app.import_started(Path::new("day.gpx"));
    app.import_ended(Ok("Nothing imported.".to_owned()));
    assert_eq!(app.importing, None);
    assert_eq!(app.status.text, "Nothing imported.");
}

#[test]
fn the_question_of_the_import_answers_with_y_n_and_esc() {
    let mut app = app();
    for (code, answer) in [
        (KeyCode::Char('y'), true),
        (KeyCode::Char('n'), false),
        (KeyCode::Esc, false),
    ] {
        app.ask_import("\"Ridge\" has a planned track. Replace it?".to_owned());
        let Some(Overlay::Question(question)) = &app.overlay else {
            panic!("no question: {:?}", app.overlay);
        };
        assert_eq!(question.view().answers, [('y', "yes"), ('n', "no")]);
        assert_eq!(press(&mut app, KeyCode::Char('o')), None);
        assert_eq!(press(&mut app, code), Some(Command::ImportAnswer(answer)));
        assert_eq!(app.overlay, None);
    }
}

#[test]
fn the_import_drops_the_shapes_and_the_map_and_keeps_the_cursor() {
    let mut app = app();
    app.select(2);
    let selected = app.selected().unwrap().id;
    app.import_started(Path::new("day.gpx"));
    app.loading.insert(AdventureId(1));
    let mut adventures = adventures();
    adventures[1].status = Status::Done;
    app.imported(adventures, AdventureId(1), "imported".to_owned());
    assert!(!app.shapes.contains_key(&AdventureId(1)));
    assert!(app.stale.contains(&AdventureId(1)));
    assert_eq!(app.map.shown, None);
    assert_eq!(app.selected().unwrap().id, selected);
    assert_eq!(app.importing, None);
    assert_eq!(app.status.text, "imported");
}

/// Two invented POIs for the tracked track of Ridge Trail.
pub(super) fn ridge_pois() -> Vec<crate::model::Poi> {
    ["node/1", "node/2"]
        .into_iter()
        .map(|osm_id| crate::model::Poi {
            osm_id: osm_id.to_owned(),
            category: crate::model::PoiCategory::DrinkingWater,
            name: Some(format!("Invented Spring {osm_id}")),
            at: Coordinate {
                latitude: 50.05,
                longitude: 10.05,
            },
            at_m: 1200,
            off_m: 90,
            opening_hours: None,
            tags: std::collections::BTreeMap::new(),
        })
        .collect()
}

/// The app on Ridge Trail with two POIs on its tracked track, and the cursor of the details
/// on the heading of the notes, below the POIs.
pub(super) fn on_ridge_notes() -> App {
    let mut app = app();
    app.adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap()
        .pois = ridge_pois();
    app.select(2);
    app.follow_selection();
    app.pane = Pane::Details;
    app.focus(DetailBox::Notes);
    app.poi_cursor = 1;
    app
}

#[test]
fn an_import_that_replaces_a_track_with_pois_keeps_the_focused_box() {
    let mut app = on_ridge_notes();
    // The replaced track loses its POIs through the cascade.
    app.imported(adventures(), AdventureId(1), "imported".to_owned());
    assert_eq!(app.selected().unwrap().id, AdventureId(1));
    assert_eq!(app.focused_box(), Some(DetailBox::Notes));
    assert_eq!(app.poi_cursor, 0);
}

#[test]
fn with_a_picker_i_asks_the_loop_and_starts_in_the_folder_of_the_last_import() {
    let mut app = app();
    app.home = Some(PathBuf::from("/Users/example"));
    let id = app.selected().unwrap().id;
    app.apply(Action::Import);
    press(&mut app, KeyCode::Char('p'));
    assert!(app.file_pick.is_none(), "no picker opens the prompt");
    assert!(matches!(app.overlay, Some(Overlay::Prompt(_))));
    app.overlay = None;
    app.file_picker = true;
    app.apply(Action::Import);
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(app.overlay, None);
    let pick = |dir: &str| FilePick {
        id,
        kind: TrackKind::Planned,
        dir: PathBuf::from(dir),
    };
    assert_eq!(app.file_pick.take(), Some(pick("/Users/example")));
    app.import_started(Path::new("/tours/alps/day.gpx"));
    app.importing = None;
    app.apply(Action::Import);
    assert_eq!(press(&mut app, KeyCode::Char('p')), None);
    assert_eq!(
        app.overlay, None,
        "the answer asks the picker, not the prompt"
    );
    assert_eq!(app.file_pick.take(), Some(pick("/tours/alps")));
    app.import_started(Path::new("day.gpx"));
    app.importing = None;
    app.apply(Action::Import);
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(
        app.file_pick.take(),
        Some(pick("/tours/alps")),
        "a relative path keeps the old folder"
    );
}

#[test]
fn one_picked_file_starts_the_import() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    let file = PathBuf::from("/tours/day.gpx");
    assert_eq!(
        app.picked(id, TrackKind::Tracked, Ok(vec![file.clone()])),
        Some(Command::Import {
            id,
            kind: TrackKind::Tracked,
            file,
        })
    );
    assert_eq!(app.status.error, None);
}

#[test]
fn no_picked_file_imports_nothing() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    assert_eq!(app.picked(id, TrackKind::Planned, Ok(Vec::new())), None);
    assert_eq!(app.status.text, "No file picked.");
    assert_eq!(app.status.error, None);
    assert_eq!(app.overlay, None);
}

#[test]
fn several_picked_files_show_an_error_and_import_nothing() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    let files = vec![PathBuf::from("/tours/a.gpx"), PathBuf::from("/tours/b.gpx")];
    assert_eq!(app.picked(id, TrackKind::Planned, Ok(files)), None);
    assert_eq!(
        app.status.error.as_deref(),
        Some("The picker gave 2 files. Pick one GPX file.")
    );
    assert_eq!(app.overlay, None);
}

#[test]
fn a_failed_picker_shows_the_error_and_opens_the_prompt() {
    let mut app = app();
    let id = app.selected().unwrap().id;
    let failed = Err("yazi: exit status 1".to_owned());
    assert_eq!(app.picked(id, TrackKind::Tracked, failed), None);
    assert_eq!(app.status.error.as_deref(), Some("yazi: exit status 1"));
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt: {:?}", app.overlay);
    };
    assert_eq!(prompt.kind, PromptKind::Import(id, TrackKind::Tracked));
}
