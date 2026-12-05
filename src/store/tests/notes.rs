//! The notes of an adventure: the write needs the stored text that the edit started from.

use super::Bench;
use crate::model::NoteKind;

/// The notes of the only adventure as the store gives them.
fn notes(bench: &Bench, kind: NoteKind) -> String {
    let adventure = bench.store.adventures().unwrap().remove(0);
    match kind {
        NoteKind::Before => adventure.notes,
        NoteKind::After => adventure.post_notes,
    }
}

#[test]
fn a_changed_stored_text_refuses_the_write_and_stays() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Coast walk").unwrap();
    for kind in [NoteKind::Before, NoteKind::After] {
        bench
            .store
            .set_notes(id, kind, "", "Water at km 12.")
            .unwrap();
        // Another terminal appends to the notes, and the editor still holds the empty text.
        let error = bench
            .store
            .set_notes(id, kind, "", "Windy.")
            .unwrap_err()
            .to_string();
        assert!(error.contains("changed outside"), "{error}");
        assert_eq!(notes(&bench, kind), "Water at km 12.");
        bench
            .store
            .set_notes(id, kind, "Water at km 12.", "Windy.")
            .unwrap();
        assert_eq!(notes(&bench, kind), "Windy.");
    }
}

#[test]
fn the_notes_of_a_removed_adventure_are_an_error() {
    let bench = Bench::new();
    let id = bench.store.add_adventure("Coast walk").unwrap();
    bench.store.remove_adventure(id).unwrap();
    let error = bench
        .store
        .set_notes(id, NoteKind::Before, "", "Windy.")
        .unwrap_err()
        .to_string();
    assert!(error.contains("does not exist"), "{error}");
}
