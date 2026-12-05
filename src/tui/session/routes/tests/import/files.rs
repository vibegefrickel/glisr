//! The files of `:import`: the kind question, the file picker, the second planned file, the days of
//! a tracked file, a bad path and a missing network.

use ratatui::{
    Terminal,
    backend::{Backend, TestBackend},
};
use tuilibr::terminal::LendError;

use super::*;
use crate::tui::session::{Lend, gear::tests::InPlace};

#[tokio::test]
async fn the_kind_question_imports_a_planned_and_a_tracked_file() {
    let mut bench = Bench::plain().await;
    bench.start('p', &fixture("planned.gpx"));
    assert_eq!(bench.session.app.importing.as_deref(), Some("planned.gpx"));
    bench.import_command();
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
    bench.import_command();
    assert_eq!(bench.session.app.mode(), Mode::Confirm);
    bench.session.on_event(&key(KeyCode::Esc));
    assert_eq!(bench.session.app.overlay, None);
    assert!(bench.session.import.is_none());
}

#[tokio::test]
async fn a_second_planned_file_replaces_the_first_after_y_with_its_outdooractive_link() {
    let mut bench = Bench::plain().await;
    bench.import('p', "planned.gpx").await;
    bench.start('p', &fixture("no_elevation.gpx"));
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
async fn a_second_weekend_after_a_gap_keeps_two_parts() {
    let mut bench = Bench::plain().await;
    bench.import('t', "tracked_weekend1.gpx").await;
    bench.import('t', "tracked_weekend2.gpx").await;
    bench.answer(KeyCode::Char('y')).await;
    let may = |day| jiff::civil::date(2026, 5, day);
    assert_eq!(
        bench.coast().ranges(),
        [(may(2), may(3)), (may(16), may(17))]
    );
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
    bench.start('t', &typed);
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
async fn the_file_picker_imports_the_picked_file() {
    let mut bench = Bench::plain().await;
    let chooser = bench.dir.path().join("chooser.txt");
    bench.session.use_file_picker(Some(
        FilePicker::from_config("fake {out}", None, chooser).unwrap(),
    ));
    bench.session.pick_files = |_picker, _dir| Ok(vec![PathBuf::from(fixture("planned.gpx"))]);
    bench.import_command();
    bench.press('p');
    assert_eq!(bench.session.app.overlay, None, "no prompt opens");
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let mut lend = InPlace::default();
    assert!(bench.session.run_file_picker(&mut terminal, &mut lend));
    assert_eq!(lend.lent, 1);
    assert!(!bench.session.run_file_picker(&mut terminal, &mut lend));
    assert_eq!(bench.session.app.importing.as_deref(), Some("planned.gpx"));
    bench.settle().await;
    assert_eq!(bench.file_names(TrackKind::Planned), ["planned.gpx"]);
}

#[tokio::test]
async fn a_failed_take_back_after_the_file_picker_keeps_the_picked_file() {
    let mut bench = Bench::plain().await;
    let chooser = bench.dir.path().join("chooser.txt");
    bench.session.use_file_picker(Some(
        FilePicker::from_config("fake {out}", None, chooser).unwrap(),
    ));
    bench.session.pick_files = |_picker, _dir| Ok(vec![PathBuf::from(fixture("planned.gpx"))]);
    bench.import_command();
    bench.press('p');
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let mut lend = FailedLend { released: true };
    assert!(bench.session.run_file_picker(&mut terminal, &mut lend));
    assert_eq!(bench.session.app.importing.as_deref(), Some("planned.gpx"));
    bench.settle().await;
    assert_eq!(bench.file_names(TrackKind::Planned), ["planned.gpx"]);
}

#[tokio::test]
async fn a_failed_lend_of_the_file_picker_opens_the_prompt() {
    let mut bench = Bench::plain().await;
    let chooser = bench.dir.path().join("chooser.txt");
    bench.session.use_file_picker(Some(
        FilePicker::from_config("fake {out}", None, chooser).unwrap(),
    ));
    bench.import_command();
    bench.press('t');
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let mut lend = FailedLend { released: false };
    assert!(bench.session.run_file_picker(&mut terminal, &mut lend));
    assert_eq!(bench.error(), "raw mode");
    assert!(matches!(
        bench.session.app.overlay,
        Some(Overlay::Prompt(_))
    ));
}

/// A lend that fails: the release fails before the picker, or the take-back after it.
struct FailedLend {
    released: bool,
}

impl<B: Backend> Lend<B> for FailedLend {
    fn lend<T>(
        &mut self,
        _terminal: &mut Terminal<B>,
        run: impl FnOnce() -> T,
    ) -> Result<T, LendError<T>> {
        Err(LendError {
            error: io::Error::other("raw mode"),
            value: self.released.then(run),
        })
    }
}

#[tokio::test]
async fn a_pick_without_a_picker_of_the_session_opens_the_prompt() {
    let mut bench = Bench::plain().await;
    bench.session.app.file_picker = true;
    bench.import_command();
    bench.press('p');
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let mut lend = InPlace::default();
    assert!(bench.session.run_file_picker(&mut terminal, &mut lend));
    assert_eq!(lend.lent, 0);
    assert_eq!(bench.error(), "No file picker is set. Type the path.");
    assert!(matches!(
        bench.session.app.overlay,
        Some(Overlay::Prompt(_))
    ));
}
