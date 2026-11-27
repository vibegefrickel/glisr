//! `i` on a temporary store with the invented GPX fixtures. The test server answers for
//! Open-Meteo and Nominatim.

use crate::{
    http::server::{Reply, Server},
    model::Status,
    tui::{
        routes::app::{Overlay, View},
        session::routes::import::ImportSites,
    },
};

use super::*;

const VILLAGE: &str = include_str!("../../../../geo/fixtures/reverse_weissenbach.json");
const ELEVATIONS: &str = r#"{"elevation":[700.0,740.0,720.0]}"#;

/// The path of a fixture of `src/tracks/fixtures/`.
fn fixture(name: &str) -> String {
    format!("{}/src/tracks/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// A session with the one adventure "Coast" without tracks, and a test server for the
/// elevations and the names.
struct Bench {
    session: Session,
    messages: mpsc::UnboundedReceiver<Msg>,
    server: Server,
    dir: tempfile::TempDir,
}

impl Bench {
    async fn new(elevation: Reply, reverse: Reply) -> Self {
        let server = Server::start(vec![("/v1/elevation", elevation), ("/reverse", reverse)]).await;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(Paths::below(dir.path()).database_file()).unwrap();
        store.add_adventure("Coast").unwrap();
        let adventures = store.adventures().unwrap();
        let (tx, messages) = mpsc::unbounded_channel();
        let mut session = Session::new(
            &Config::default(),
            store,
            adventures,
            tx,
            dir.path().join("tiles"),
        );
        session.import_sites = ImportSites {
            elevation: server.base().to_owned(),
            reverse: server.base().to_owned(),
        };
        session.zone = TimeZone::UTC;
        Self {
            session,
            messages,
            server,
            dir,
        }
    }

    async fn plain() -> Self {
        Self::new(Reply::ok(ELEVATIONS), Reply::ok(VILLAGE)).await
    }

    fn press(&mut self, character: char) {
        self.session.on_event(&key(KeyCode::Char(character)));
    }

    /// `i` in the current view, the answer to the kind question if the view asks, then the path
    /// and Enter.
    fn start(&mut self, kind: Option<char>, path: &str) {
        self.press('i');
        if let Some(kind) = kind {
            self.press(kind);
        }
        for character in path.chars() {
            self.press(character);
        }
        self.session.on_event(&key(KeyCode::Enter));
    }

    /// Hands the messages of the tasks to the session until the import ends or asks.
    async fn settle(&mut self) {
        while self.session.import.is_some() && self.session.app.mode() != Mode::Confirm {
            settle(&mut self.session, &mut self.messages).await;
        }
    }

    /// Imports a fixture in the view "both" and waits for the end or the question.
    async fn import(&mut self, kind: char, name: &str) {
        self.start(Some(kind), &fixture(name));
        self.settle().await;
    }

    /// Answers the question of the import and waits for the end.
    async fn answer(&mut self, answer: KeyCode) {
        assert_eq!(self.session.app.mode(), Mode::Confirm);
        self.session.on_event(&key(answer));
        self.settle().await;
    }

    /// Hands the messages of the tasks to the session up to the end of the read of the file.
    async fn settle_the_read(&mut self) {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(20), self.messages.recv())
                .await
                .unwrap()
                .unwrap();
            let read = matches!(message, Msg::ImportLoaded(_));
            self.session.on_message(message);
            if read {
                return;
            }
        }
    }

    fn coast(&self) -> Adventure {
        self.session.store.adventures().unwrap().remove(0)
    }

    fn file_names(&self, kind: TrackKind) -> Vec<String> {
        self.coast().track(kind).unwrap().file_names.clone()
    }

    fn error(&self) -> &str {
        self.session.app.status.error.as_deref().unwrap_or_default()
    }

    fn question(&self) -> String {
        match &self.session.app.overlay {
            Some(Overlay::Question(question)) => question.text.clone(),
            overlay => panic!("no question: {overlay:?}"),
        }
    }
}

#[tokio::test]
async fn the_kind_question_imports_a_planned_and_a_tracked_file() {
    let mut bench = Bench::plain().await;
    bench.start(Some('p'), &fixture("planned.gpx"));
    assert_eq!(bench.session.app.importing.as_deref(), Some("planned.gpx"));
    bench.press('i');
    assert_eq!(
        bench.session.app.status.text,
        "The import of planned.gpx runs. Wait until it ends."
    );
    assert_eq!(bench.session.app.overlay, None);
    bench.settle().await;
    let coast = bench.coast();
    assert_eq!(coast.status, Status::Planned);
    assert_eq!(coast.region.as_deref(), Some("Weißenbach am Lech"));
    assert_eq!(bench.file_names(TrackKind::Planned), ["planned.gpx"]);
    assert_eq!(bench.session.app.importing, None);
    assert_eq!(
        bench.session.app.adventures,
        bench.session.store.adventures().unwrap()
    );
    let text = &bench.session.app.status.text;
    assert!(
        text.starts_with("imported the planned track into \"Coast\": "),
        "{text}"
    );
    assert!(text.contains(" km · ↑"), "{text}");
    bench.import('t', "tracked_day1.gpx").await;
    let coast = bench.coast();
    assert_eq!(coast.status, Status::Done);
    assert_eq!(bench.file_names(TrackKind::Tracked), ["tracked_day1.gpx"]);
    assert!(
        bench.session.app.status.text.contains("moving"),
        "{}",
        bench.session.app.status.text
    );
    let requests = bench.server.requests();
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.contains("/reverse"))
            .count(),
        1,
        "the second import keeps the region: {requests:?}"
    );
}

#[tokio::test]
async fn esc_on_the_kind_question_imports_nothing() {
    let mut bench = Bench::plain().await;
    bench.press('i');
    assert_eq!(bench.session.app.mode(), Mode::Confirm);
    bench.session.on_event(&key(KeyCode::Esc));
    assert_eq!(bench.session.app.overlay, None);
    assert!(bench.session.import.is_none());
}

#[tokio::test]
async fn a_second_planned_file_replaces_the_first_after_y_with_its_outdooractive_link() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    bench.session.app.view = View::Planned;
    bench.start(None, &fixture("no_elevation.gpx"));
    bench.settle().await;
    assert_eq!(
        bench.question(),
        "\"Coast\" has a planned track. Replace it?"
    );
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(bench.file_names(TrackKind::Planned), ["no_elevation.gpx"]);
    let coast = bench.coast();
    let url = "https://www.outdooractive.com/r/123456789";
    assert_eq!(coast.outdooractive_url.as_deref(), Some(url));
    assert_eq!(coast.links.len(), 1);
    assert_eq!(coast.links[0].label, "Outdooractive planned");
    assert_eq!(coast.links[0].url, url);
    let stats = coast.track(TrackKind::Planned).unwrap().stats;
    assert_eq!((stats.lowest_m, stats.highest_m), (Some(700), Some(740)));
    let text = &bench.session.app.status.text;
    assert!(
        text.ends_with(" · Open-Meteo gave 3 missing elevations."),
        "{text}"
    );
}

#[tokio::test]
async fn n_to_the_planned_question_keeps_the_first_file() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    let before = bench.coast();
    bench.import('p', "no_elevation.gpx").await;
    bench.answer(KeyCode::Char('n')).await;
    assert_eq!(bench.coast(), before);
    assert_eq!(bench.session.app.status.text, "Nothing imported.");
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_second_tracked_file_adds_its_segments_after_y() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    assert_eq!(
        bench.question(),
        "\"Coast\" has a tracked track. Add 2026-05-19 from tracked_day2.gpx?"
    );
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.file_names(TrackKind::Tracked),
        ["tracked_day1.gpx", "tracked_day2.gpx"]
    );
    let stored = bench
        .session
        .store
        .track_file(AdventureId(1), TrackKind::Tracked)
        .unwrap()
        .unwrap();
    assert_eq!(file::segments(&file::read(&stored).unwrap()).len(), 2);
}

#[tokio::test]
async fn n_and_esc_to_the_tracked_question_add_nothing() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    for answer in [KeyCode::Char('n'), KeyCode::Esc] {
        bench.import('t', "tracked_day2.gpx").await;
        bench.answer(answer).await;
        assert_eq!(bench.file_names(TrackKind::Tracked), ["tracked_day1.gpx"]);
        assert_eq!(bench.session.app.status.text, "Nothing imported.");
        assert!(bench.session.import.is_none());
    }
}

#[tokio::test]
async fn the_same_tracked_file_two_times_is_refused() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    let before = bench.coast();
    bench.import('t', "tracked_copy.gpx").await;
    assert_eq!(bench.session.app.overlay, None, "a duplicate asks nothing");
    assert_eq!(
        bench.error(),
        "\"Coast\" has the segments of tracked_copy.gpx already. Nothing imported."
    );
    assert_eq!(bench.coast(), before);
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_file_with_a_known_day_and_a_new_day_adds_the_new_day() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_days.gpx").await;
    assert_eq!(
        bench.question(),
        "\"Coast\" has 2026-05-18 already. Add 2026-05-19 from tracked_days.gpx?"
    );
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.file_names(TrackKind::Tracked),
        ["tracked_day1.gpx", "tracked_days.gpx"]
    );
    let stored = bench
        .session
        .store
        .track_file(AdventureId(1), TrackKind::Tracked)
        .unwrap()
        .unwrap();
    assert_eq!(file::segments(&file::read(&stored).unwrap()).len(), 2);
    let text = &bench.session.app.status.text;
    assert!(
        text.contains(" · Skipped 2026-05-18 (already in the track). Added 2026-05-19."),
        "{text}"
    );
}

#[tokio::test]
async fn a_file_with_only_known_days_is_refused() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    bench.answer(KeyCode::Char('y')).await;
    let before = bench.coast();
    bench.import('t', "tracked_days.gpx").await;
    assert_eq!(bench.session.app.overlay, None, "a duplicate asks nothing");
    assert_eq!(
        bench.error(),
        "\"Coast\" has the segments of tracked_days.gpx already. Nothing imported."
    );
    assert_eq!(bench.coast(), before);
}

#[tokio::test]
async fn a_bad_path_and_a_bad_file_show_an_error_and_change_nothing() {
    let mut bench = Bench::plain().await;
    bench.import('p', "missing.gpx").await;
    assert!(
        bench.error().starts_with("The import failed: cannot read "),
        "{}",
        bench.error()
    );
    assert!(bench.error().contains("missing.gpx"), "{}", bench.error());
    let text = bench.dir.path().join("My Notes.gpx");
    std::fs::write(&text, "not a gpx file").unwrap();
    let typed = text.display().to_string().replace(' ', "\\ ");
    bench.start(Some('t'), &typed);
    bench.settle().await;
    assert!(bench.error().contains("cannot import"), "{}", bench.error());
    assert!(bench.coast().tracks.is_empty());
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn without_the_network_the_import_goes_on_and_says_so() {
    let mut bench = Bench::new(Reply::status(500), Reply::status(503)).await;
    bench.import('p', "no_elevation.gpx").await;
    let coast = bench.coast();
    assert_eq!(coast.region, None);
    assert_eq!(
        coast.track(TrackKind::Planned).unwrap().stats.lowest_m,
        None
    );
    let text = &bench.session.app.status.text;
    assert!(
        text.contains(" · 3 points have no elevation, and Open-Meteo did not answer: "),
        "{text}"
    );
}

#[tokio::test]
async fn the_question_waits_until_no_other_dialog_is_open() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    bench.start(Some('p'), &fixture("planned.gpx"));
    bench.press('/');
    assert_eq!(bench.session.app.mode(), Mode::Filter);
    bench.settle_the_read().await;
    assert_eq!(bench.session.app.mode(), Mode::Filter);
    bench.session.on_event(&key(KeyCode::Esc));
    assert_eq!(
        bench.question(),
        "\"Coast\" has a planned track. Replace it?"
    );
}

#[tokio::test]
async fn an_adventure_that_goes_away_during_the_import_ends_it() {
    let mut bench = Bench::plain().await;
    bench.start(Some('p'), &fixture("planned.gpx"));
    bench
        .session
        .store
        .remove_adventure(AdventureId(1))
        .unwrap();
    bench.settle().await;
    assert_eq!(bench.error(), "The import failed: the adventure is gone");
    assert!(bench.session.store.adventures().unwrap().is_empty());
}

#[tokio::test]
async fn a_late_message_without_an_import_changes_nothing() {
    let mut bench = Bench::plain().await;
    assert!(
        !bench
            .session
            .on_message(Msg::ImportLoaded(Err("late".to_owned())))
    );
    assert!(
        !bench
            .session
            .on_message(Msg::ImportDrafted(Err("late".to_owned())))
    );
    bench.session.import_answer(true);
    assert_eq!(bench.session.app.status.error, None);
}

#[tokio::test]
async fn a_question_that_g_r_closed_opens_again() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    let question = bench.question();
    // `gr` of the Gear tab closes every dialog of the Routes tab.
    bench.session.open_adventure(AdventureId(1));
    assert_eq!(bench.question(), question);
    // Another way to close the overlay: the next key opens the question again.
    bench.session.app.overlay = None;
    bench.session.on_event(&key(KeyCode::Char('j')));
    assert_eq!(bench.question(), question);
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.file_names(TrackKind::Tracked),
        ["tracked_day1.gpx", "tracked_day2.gpx"]
    );
    assert_eq!(bench.session.app.importing, None);
    assert_eq!(bench.session.app.overlay, None);
}

#[tokio::test]
async fn a_track_that_a_removal_changed_during_the_import_stays_as_it_is() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.session.app.view = View::Tracked;
    bench.start(None, &fixture("tracked_day2.gpx"));
    // The removal question of `x` is open when the file arrives, so the import question waits.
    bench.press('x');
    bench.settle_the_read().await;
    assert!(bench.question().starts_with("remove the tracked track"));
    bench.press('y');
    assert!(bench.coast().track(TrackKind::Tracked).is_none());
    assert_eq!(
        bench.question(),
        "\"Coast\" has a tracked track. Add 2026-05-19 from tracked_day2.gpx?"
    );
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.error(),
        "The tracked track of \"Coast\" changed during the import. Nothing imported."
    );
    assert!(bench.coast().track(TrackKind::Tracked).is_none());
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_second_import_with_the_same_file_names_during_the_question_stops_the_save() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    assert!(bench.question().contains("Add 2026-05-19"));
    // A second import in another terminal changes the GPX file, but not the file names.
    let copy = std::fs::read(fixture("tracked_copy.gpx")).unwrap();
    let mut other = draft(TrackKind::Tracked, &copy);
    other.file_names = vec!["tracked_day1.gpx".to_owned()];
    let target = AdventureTarget::Existing(AdventureId(1));
    bench.session.store.save_track(&target, &other).unwrap();
    bench.answer(KeyCode::Char('y')).await;
    assert_eq!(
        bench.error(),
        "The tracked track of \"Coast\" changed during the import. Nothing imported."
    );
    let stored = bench
        .session
        .store
        .track_file(AdventureId(1), TrackKind::Tracked)
        .unwrap()
        .unwrap();
    assert_eq!(stored, copy);
}

/// The error of an import whose adventure went away.
const GONE: &str = "The import failed: the adventure is gone. Nothing imported.";

#[tokio::test]
async fn a_removal_and_a_new_adventure_with_the_same_id_during_the_read_end_the_import() {
    let mut bench = Bench::plain().await;
    bench.start(Some('p'), &fixture("planned.gpx"));
    let remove = crate::tui::routes::app::Edit::RemoveAdventure(AdventureId(1));
    bench.session.edit(&remove);
    let add = crate::tui::routes::app::Edit::AddAdventure("Ridge".to_owned());
    bench.session.edit(&add);
    // SQLite gives the id of the removed newest adventure to the new one.
    assert_eq!(bench.coast().id, AdventureId(1));
    bench.settle().await;
    assert_eq!(bench.error(), GONE);
    let adventure = bench.coast();
    assert_eq!(adventure.name, "Ridge");
    assert!(adventure.tracks.is_empty());
    assert!(bench.session.import.is_none());
    assert_eq!(bench.session.app.importing, None);
}

#[tokio::test]
async fn a_removal_during_the_question_ends_the_import_at_once() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_day1.gpx").await;
    bench.import('t', "tracked_day2.gpx").await;
    assert!(bench.question().contains("Add 2026-05-19"));
    bench.session.app.overlay = None;
    let remove = crate::tui::routes::app::Edit::RemoveAdventure(AdventureId(1));
    bench.session.edit(&remove);
    assert!(bench.session.import.is_none());
    assert_eq!(bench.error(), GONE);
    assert_eq!(bench.session.app.importing, None);
    assert!(bench.session.store.adventures().unwrap().is_empty());
}

#[tokio::test]
async fn a_merge_of_the_adventure_of_the_import_into_another_ends_the_import() {
    let mut bench = Bench::plain().await;
    let add = |name: &str| crate::tui::routes::app::Edit::AddAdventure(name.to_owned());
    bench.session.edit(&add("Ridge"));
    assert_eq!(bench.session.app.selected().unwrap().id, AdventureId(2));
    bench.start(Some('p'), &fixture("planned.gpx"));
    bench
        .session
        .merge(AdventureId(2), AdventureId(1), KeepPlanned::Into);
    bench.session.edit(&add("Lake"));
    bench.settle().await;
    assert_eq!(bench.error(), GONE);
    let adventures = bench.session.store.adventures().unwrap();
    assert_eq!(adventures.len(), 2);
    assert!(
        adventures
            .iter()
            .all(|adventure| adventure.tracks.is_empty())
    );
}

#[tokio::test]
async fn a_removal_of_another_adventure_keeps_the_import() {
    let mut bench = Bench::plain().await;
    let add = crate::tui::routes::app::Edit::AddAdventure("Ridge".to_owned());
    bench.session.edit(&add);
    for index in 0..2 {
        bench.session.app.select(index);
        if bench.session.app.selected().unwrap().id == AdventureId(1) {
            break;
        }
    }
    assert_eq!(bench.session.app.selected().unwrap().id, AdventureId(1));
    bench.start(Some('p'), &fixture("planned.gpx"));
    let remove = crate::tui::routes::app::Edit::RemoveAdventure(AdventureId(2));
    bench.session.edit(&remove);
    bench.settle().await;
    assert_eq!(bench.error(), "");
    assert!(bench.coast().track(TrackKind::Planned).is_some());
}
