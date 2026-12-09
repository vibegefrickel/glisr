//! What the sheet of an adventure shows, pure: the grouped POI rows of the printed groups with
//! their numbers along the track, the water gaps, the transport, and the heights of the maps
//! that follow from them (`docs/SHEET-PLAN.md`).

use crate::{
    map::Pin,
    model::{Adventure, Poi, PoiGroup, Track, Trip},
    pois::facts,
};

/// The groups that the sheet lists and draws, in the order of the lists.
pub(crate) const PRINTED: [PoiGroup; 3] = [PoiGroup::Water, PoiGroup::Food, PoiGroup::StayAndGo];

/// The heights in millimetres: the content box of a page inside the margins, one line of 8 pt,
/// the head, the profile and the caption line under a map.
pub(crate) const PAGE_MM: f64 = 277.0;
pub(crate) const LINE_MM: f64 = 3.53;
pub(crate) const HEAD_MM: f64 = 9.0;
pub(crate) const PROFILE_MM: f64 = 52.5;
pub(crate) const CREDIT_MM: f64 = 3.0;

/// The least height of the map on the first page, under a long transport and long notes.
const FIRST_MAP_MIN_MM: f64 = 80.0;

/// The characters of one line of the notes across the page.
pub(crate) const NOTE_COLUMN: usize = 110;

/// One list row: the POIs of one category close together, with their number.
#[derive(Debug, Clone)]
pub(crate) struct Row<'a> {
    pub(crate) number: usize,
    pub(crate) pois: Vec<&'a Poi>,
}

impl Row<'_> {
    /// The km of the row: the km of its first POI.
    pub(crate) fn at_m(&self) -> u32 {
        self.pois.first().map_or(0, |poi| poi.at_m)
    }

    /// The group of the row, for its list.
    pub(crate) fn group(&self) -> Option<PoiGroup> {
        self.pois.first().map(|poi| poi.category.group())
    }
}

/// One stretch without water: from and to in metres, whether it runs to the first water, and
/// whether it runs from the last water to the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gap {
    pub(crate) from_m: u32,
    pub(crate) to_m: u32,
    pub(crate) first: bool,
    pub(crate) last: bool,
}

/// What the pages show, read once: the adventure, its rows, its water gaps and its transport.
pub(crate) struct Content<'a> {
    pub(crate) adventure: &'a Adventure,
    pub(crate) rows: Vec<Row<'a>>,
    pub(crate) gaps: Vec<Gap>,
    pub(crate) trips: (Option<&'a Trip>, Option<&'a Trip>),
}

impl<'a> Content<'a> {
    /// Reads the rows of the printed groups with their numbers along the track, and the water
    /// gaps. The POIs come from the track on top, as in the Routes tab.
    pub(crate) fn of(
        adventure: &'a Adventure,
        trips: (Option<&'a Trip>, Option<&'a Trip>),
    ) -> Self {
        let track = data_track(adventure);
        let all: Vec<&Poi> = track.map_or_else(Vec::new, |track| track.pois.iter().collect());
        let row_m = facts::row_m(adventure.activity);
        let numbers = facts::numbers(&all, row_m);
        let printed: Vec<&Poi> = all
            .iter()
            .copied()
            .filter(|poi| PRINTED.contains(&poi.category.group()))
            .collect();
        let rows = facts::rows(&printed, row_m)
            .into_iter()
            .map(|pois| Row {
                number: pois
                    .first()
                    .and_then(|poi| numbers.get(poi.osm_id.as_str()))
                    .copied()
                    .unwrap_or_default(),
                pois,
            })
            .collect();
        let length = track.map_or(0, |track| track.stats.distance_m);
        let water: Vec<&Poi> = all
            .iter()
            .copied()
            .filter(|poi| poi.category.group() == PoiGroup::Water)
            .collect();
        // Without POIs, the whole track would read as one gap.
        let gaps = if all.is_empty() {
            Vec::new()
        } else {
            facts::water_gaps(&water, length, facts::gap_min_m(adventure.activity))
                .into_iter()
                .map(|(from_m, to_m)| Gap {
                    from_m,
                    to_m,
                    first: from_m == 0 && to_m < length,
                    last: to_m == length && from_m > 0,
                })
                .collect()
        };
        Self {
            adventure,
            rows,
            gaps,
            trips,
        }
    }

    /// The lines of the transport block: the heading, the legs of the longer way and a free line.
    /// Nothing without a way.
    pub(crate) fn transport_lines(&self) -> usize {
        let (there, back) = self.trips;
        [there, back]
            .into_iter()
            .flatten()
            .map(|trip| trip.itinerary.legs.len() + 2)
            .max()
            .unwrap_or_default()
    }

    /// The lines of the notes, wrapped at `NOTE_COLUMN`. Nothing without notes.
    pub(crate) fn note_lines(&self) -> Vec<String> {
        wrap(self.adventure.notes.trim(), NOTE_COLUMN)
    }

    /// The height of the map on the first page in millimetres: the page without the head, the
    /// transport, the notes, the caption and the profile.
    pub(crate) fn first_map_mm(&self) -> f64 {
        let notes = self.note_lines().len();
        // The notes take a heading and a free line too.
        let notes = if notes == 0 { 0 } else { notes + 2 };
        let top = HEAD_MM + (self.transport_lines() + notes) as f64 * LINE_MM;
        (Self::map_mm() - top).max(FIRST_MAP_MIN_MM)
    }

    /// The note lines that fit above the first map at its least height, under the heading. The
    /// rest goes on pages of its own (`layout::note_pages`).
    pub(crate) fn first_note_lines(&self) -> usize {
        let room = Self::map_mm()
            - self.first_map_mm()
            - HEAD_MM
            - self.transport_lines() as f64 * LINE_MM;
        let lines = tuilibr::cells::trunc_to_usize((room + 1e-6) / LINE_MM).saturating_sub(1);
        lines.min(self.note_lines().len())
    }

    /// The height of the map on a page after the first in millimetres.
    pub(crate) fn map_mm() -> f64 {
        PAGE_MM - PROFILE_MM - CREDIT_MM - 2.0
    }

    /// The dots of the map: the POIs of the printed groups.
    pub(crate) fn pins(&self) -> Vec<Pin> {
        self.rows
            .iter()
            .flat_map(|row| &row.pois)
            .map(|poi| Pin {
                at: poi.at,
                focused: false,
                group: poi.category.group(),
            })
            .collect()
    }
}

/// `text` in lines of at most `column` characters, broken at a space where one is, else inside
/// a word. Each line of `text` starts a new line.
pub(crate) fn wrap(text: &str, column: usize) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let column = column.max(1);
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut rest: Vec<char> = paragraph.trim_end().chars().collect();
        while rest.len() > column {
            let cut = rest[..=column]
                .iter()
                .rposition(|&character| character == ' ')
                .filter(|&at| at > 0)
                .unwrap_or(column);
            lines.push(rest[..cut].iter().collect());
            let skip = usize::from(rest.get(cut) == Some(&' '));
            rest.drain(..cut + skip);
        }
        lines.push(rest.into_iter().collect());
    }
    lines
}

/// The track with the POIs and the areas: the fetch stores them on the track on top, the
/// tracked track when the adventure has both.
fn data_track(adventure: &Adventure) -> Option<&Track> {
    adventure.track(adventure.top_track()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_at_a_space_and_else_inside_a_word() {
        assert_eq!(wrap("", 10), Vec::<String>::new());
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("a\n\nb", 4), ["a", "", "b"]);
    }
}
