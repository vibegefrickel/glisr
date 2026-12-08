//! The help screen of the Routes tab (`?`): every key in two columns of sections, grouped by the
//! keys, the prefixes and the commands. `?` or Tab shows the data sources, any other key or a
//! click closes it.

use ratatui::Frame;

use crate::{
    areas::{bfn, overpass},
    map::layer,
    model::MapLayer,
    offline::{Dates, dem},
    tui::{
        frame::{self, HelpView, Section},
        prefix,
        routes::keys::PREFIXES,
        sources::{self, Group},
    },
};

/// Two columns of sections in the three tiers: the keys, the prefixes and the commands. The
/// whole help fits the box that an 80x26 terminal gives it.
const COLUMNS: [&[Section<'static>]; 2] = [
    &[
        (
            "Keys: move",
            &[
                ("j k G", "next / previous / last"),
                ("l enter", "show the details"),
                ("ctrl+d u", "half a page down / up"),
                ("wheel", "scroll, with ctrl: zoom"),
                ("click", "select, drag: pan map"),
            ],
        ),
        (
            "Keys: details boxes",
            &[
                ("h j k l", "focus a box, h: the list"),
                ("i enter", "enter a box, esc/q leave"),
                ("hjkl =-0", "map: pan / zoom / fit"),
                ("m a", "in the map: layer / areas"),
                ("jk enter", "POIs, links: move/open"),
                ("a e x JK", "link add/edit/remove/move"),
                ("r", "POIs, areas: fetch again"),
            ],
        ),
        (
            "Keys: glisr",
            &[
                ("H L", "previous / next tab"),
                ("B ctrl+b", "layout / hide the list"),
                ("? : q", "help / commands / quit"),
            ],
        ),
    ],
    &[
        (
            "Keys: adventure",
            &[
                ("a R", "add / rename"),
                ("d e", "dates / notes, post-trip"),
                ("D t", "done / activity"),
                ("x", "remove adventure / track"),
                ("/ esc", "filter name, town / clear"),
            ],
        ),
        ("Prefixes", &[]),
        (
            "Commands",
            &[
                (":import", "GPX file, planned/tracked"),
                (":merge", "into another adventure"),
                (":split", "move a track out"),
                (":group", "solo / group trip"),
            ],
        ),
    ],
];
/// The column of the keys, then of the descriptions.
const KEY_WIDTH: u16 = 9;
const TEXT_WIDTH: u16 = 25;
/// The help box keeps a margin of 4 columns, so on 80 columns it has 76 cells.
const COLUMNS_ON_80X26: u16 = 80 - 4;
// Both columns, the gap, the padding and the border fit the box on 80 columns.
const _: () = assert!(frame::help_width(KEY_WIDTH, TEXT_WIDTH) <= COLUMNS_ON_80X26);

/// The keys of the help for the frame.
const VIEW: HelpView<'static> = HelpView {
    title: "Routes keys",
    hint: Some("? sources  any key closes"),
    columns: COLUMNS,
    key_width: KEY_WIDTH,
    text_width: TEXT_WIDTH,
};

/// The help box in the middle of the screen, over the panes.
pub(crate) fn draw(frame: &mut Frame<'_>) {
    prefix::with_help(&VIEW, &PREFIXES, |view| {
        frame::draw_help(frame, frame.area(), view);
    });
}

/// The title of the second page of the help.
const SOURCES_TITLE: &str = "Routes data sources";

/// The full credit of each source of the tab. `year` is the year of the data of basemap.de, and
/// `dates` are the days of the offline copies.
fn source_columns(year: i16, dates: &Dates) -> [Vec<Group>; 2] {
    let tiles = |layer| layer::attribution(layer, usize::MAX, year);
    let open_meteo = || "Open-Meteo.com, CC BY 4.0".to_owned();
    let copy = |date: &Option<String>| {
        date.as_ref()
            .map_or_else(String::new, |date| format!(", offline copy of {date}"))
    };
    [
        vec![
            (
                "Map tiles",
                vec![
                    ("OSM", tiles(MapLayer::OsmStandard)),
                    ("basemap", tiles(MapLayer::BasemapDe)),
                    ("CyclOSM", tiles(MapLayer::CyclOsm)),
                ],
            ),
            (
                "Protected areas in Germany",
                vec![(
                    "BfN",
                    format!(
                        "{}, GeoNutzV, modified{}",
                        bfn::attribution(),
                        copy(&dates.bfn)
                    ),
                )],
            ),
            (
                "Outlines of states",
                vec![("NE", "Natural Earth (public domain)".to_owned())],
            ),
        ],
        vec![
            (
                "POIs, places, areas abroad",
                vec![(
                    "OSM",
                    format!("{}, ODbL{}", overpass::ATTRIBUTION, copy(&dates.osm)),
                )],
            ),
            (
                "Elevations, forecast",
                vec![
                    ("DEM", dem::CREDIT.to_owned()),
                    ("heights", open_meteo()),
                    ("forecast", open_meteo()),
                ],
            ),
        ],
    ]
}

/// The second page of the help: the full credit of each source.
pub(crate) fn draw_sources(frame: &mut Frame<'_>, year: i16, dates: &Dates) {
    sources::draw(frame, SOURCES_TITLE, source_columns(year, dates));
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::*;

    fn dates() -> Dates {
        Dates {
            osm: Some("2026-12-05".to_owned()),
            bfn: Some("2026-12-08".to_owned()),
        }
    }

    /// The widths are fixed, so the draw cuts a longer key or description without a sign.
    #[test]
    fn every_entry_fits_its_column_and_the_box_fits_80x26() {
        let fits = prefix::with_help(&VIEW, &PREFIXES, |view| {
            view.first_misfit().is_none() && view.fits(Rect::new(0, 0, 80, 26))
        });
        assert!(fits);
    }

    #[test]
    fn the_data_sources_fit_80x26_with_every_credit() {
        let fits = sources::with_view(SOURCES_TITLE, source_columns(2026, &dates()), |view| {
            view.first_misfit().is_none() && view.fits(Rect::new(0, 0, 80, 26))
        });
        assert!(fits);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 26)).unwrap();
        terminal
            .draw(|frame| draw_sources(frame, 2026, &dates()))
            .unwrap();
        let text = frame::buffer::joined(terminal.backend().buffer());
        for line in [
            "Routes data sources",
            "© OpenStreetMap",
            "contributors",
            "© GeoBasis-DE / BKG",
            "(2026) CC BY 4.0,",
            "modified",
            "contributors · CyclOSM &",
            "OSM-FR",
            "© Bundesamt für",
            "Naturschutz (BfN) 2025,",
            "GeoNutzV, modified,",
            "offline copy of",
            "2026-12-08",
            "contributors, ODbL,",
            "offline copy of",
            "2026-12-05",
            "WorldDEM™-90 © DLR e.V.",
            "rights reserved",
            "Natural Earth (public",
            "Open-Meteo.com, CC BY 4.0",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
    }

    #[test]
    fn the_help_groups_the_keys_the_prefixes_and_the_commands() {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 26)).unwrap();
        terminal.draw(draw).unwrap();
        let text = frame::buffer::joined(terminal.backend().buffer());
        for line in [
            "Routes keys",
            "? sources  any key closes",
            "Keys: details boxes",
            "Prefixes",
            "Commands",
            "map: pan / zoom / fit",
            "in the map: layer / areas",
            "link add/edit/remove/move",
            "POIs, areas: fetch again",
            "gg gp gw top / list / weather",
            "gt oa    transport / outdooractive",
            "oA       change outdooractive",
            "ob og    brouter / google maps",
            "oo ow zm osm / website / map layer",
            "za zl    areas / legend",
            ":import",
            ":merge",
            ":split",
            ":group",
            "select, drag: pan map",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
        for old in ["g m", "M S", "D t T"] {
            assert!(!text.contains(old), "{old}: {text}");
        }
    }
}
