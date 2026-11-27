//! `glisr weather list`: the places of the Weather tab, the starred places first.

use std::io::Write;

use anyhow::Result;

use crate::store::Store;

/// Writes one line per place: the star, the title and the coordinates. Each group keeps the order
/// of the list.
pub(crate) fn list(store: &Store, out: &mut impl Write) -> Result<()> {
    let places = store.places()?;
    if places.is_empty() {
        writeln!(
            out,
            "No places yet. Add one with `glisr weather add <name>`, or with `a` in the Weather tab."
        )?;
        return Ok(());
    }
    let (starred, others): (Vec<_>, Vec<_>) = places.iter().partition(|place| place.starred);
    for place in starred.into_iter().chain(others) {
        let star = if place.starred { '★' } else { ' ' };
        writeln!(out, "{star} {}  ({})", place.title(), place.coordinates())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Place;

    fn listed(places: &[Place]) -> String {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
        store.save_places(places).unwrap();
        let mut out = Vec::new();
        list(&store, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn the_starred_places_come_first() {
        let leipzig = Place {
            name: Some("Leipzig, Saxony".to_owned()),
            ..Place::at(51.33962, 12.37129)
        };
        let tromso = Place {
            name: Some("Tromsø".to_owned()),
            starred: true,
            ..Place::at(69.6496, 18.95508)
        };
        let text = listed(&[leipzig, tromso, Place::at(-33.8488, 151.1955)]);
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(
            lines,
            [
                "★ Tromsø  (69.6496, 18.9551)",
                "  Leipzig, Saxony  (51.3396, 12.3713)",
                "  -33.8488, 151.1955  (-33.8488, 151.1955)",
            ]
        );
    }

    #[test]
    fn without_places_the_list_shows_how_to_add_one() {
        assert!(listed(&[]).contains("glisr weather add"));
    }

    #[test]
    fn a_closed_output_is_an_error_with_and_without_places() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("glisr.sqlite3")).unwrap();
        list(&store, &mut crate::test_support::FailingWriter("")).unwrap_err();
        store.save_places(&[Place::at(51.33962, 12.37129)]).unwrap();
        list(&store, &mut crate::test_support::FailingWriter("")).unwrap_err();
    }
}
