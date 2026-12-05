//! The picture of the tiles in the map box, and the attribution of the layer and of the areas,
//! which the last row of the details pane shows.

use ratatui::{Frame, layout::Rect, widgets::Paragraph};
use tuilibr::pictures::kitty::protocol::Crop;

use super::legend::Legend;
use crate::{
    areas::{bfn, overpass},
    map::{
        MapSpec,
        layer::{self, OVERLAY_MIN_ZOOM},
    },
    model::{Adventure, AreaSource, MapLayer},
    tui::{
        frame::{self, display_width},
        pictures::PictureCache,
        routes::app::App,
    },
};

/// The sources of the areas that the map shows, for the attribution, and if the zoom of the
/// map is below the overlay of the BfN.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Sources {
    bfn: bool,
    osm: bool,
    low_zoom: bool,
}

impl Sources {
    /// The BfN with its overlay or its sections in the box of the protected areas, OSM with its
    /// sections in the list. `low_zoom` is `true` when `ga` wants the overlay and the zoom of
    /// the map is below `OVERLAY_MIN_ZOOM`.
    pub(super) fn of(app: &App, adventure: &Adventure, overlay: bool, low_zoom: bool) -> Self {
        let shown = app
            .shown_areas(adventure)
            .map_or(&[][..], |(_, areas)| areas);
        let has = |source: AreaSource| shown.iter().any(|area| area.source == source);
        Self {
            bfn: overlay || has(AreaSource::Bfn),
            osm: has(AreaSource::Osm),
            low_zoom,
        }
    }
}

/// The attribution of the layer and of the areas that fits `width` columns: the full forms,
/// else the short forms. The OSM areas need no own text on a layer of OSM. Below the zoom of
/// the overlay, the row says from which zoom the areas show.
fn credit(layer: MapLayer, sources: Sources, width: usize, year: i16) -> String {
    let osm = sources.osm && layer == MapLayer::BasemapDe;
    let forms = [
        (
            bfn::attribution(),
            overpass::ATTRIBUTION.to_owned(),
            format!("BfN areas from zoom {OVERLAY_MIN_ZOOM}"),
        ),
        (
            bfn::short_attribution(),
            "© OSM contributors".to_owned(),
            format!("areas from z{OVERLAY_MIN_ZOOM}"),
        ),
    ];
    let mut text = String::new();
    for (bfn_text, osm_text, zoom_text) in forms {
        let tail: String = [
            (sources.bfn, bfn_text),
            (osm, osm_text),
            (sources.low_zoom, zoom_text),
        ]
        .into_iter()
        .filter(|(shown, _)| *shown)
        .flat_map(|(_, text)| [" · ".to_owned(), text])
        .collect();
        let room = width.saturating_sub(display_width(&tail));
        text = format!("{}{tail}", layer::attribution(layer, room, year));
        if display_width(&text) <= width {
            break;
        }
    }
    text
}

/// The text of the attribution row, or why the picture does not show, and the legend.
pub(in crate::tui::routes::draw) struct Credit {
    text: String,
    /// The legend shows only beside the attribution of a picture in view.
    legend: Option<Legend>,
}

impl Credit {
    /// Draws the text into `row` with one cell of margin, and the legend right of it.
    pub(in crate::tui::routes::draw) fn draw(&self, frame: &mut Frame<'_>, row: Rect) {
        let used = u16::try_from(display_width(&self.text)).unwrap_or(u16::MAX);
        frame.render_widget(
            Paragraph::new(self.text.as_str()).style(frame::note()),
            Rect {
                x: row.x + 1,
                width: row.width.saturating_sub(1),
                ..row
            },
        );
        if let Some(legend) = &self.legend {
            // The legend takes only the cells right of the attribution, with one cell between.
            let gap = used.saturating_add(2);
            legend.draw(
                frame,
                Rect {
                    x: row.x.saturating_add(gap),
                    width: row.width.saturating_sub(gap),
                    ..row
                },
            );
        }
    }
}

/// Places the picture of `spec` on the box and gives the attribution row of `width` cells.
/// Without the picture, the row says why. The app keeps `spec` as the wanted picture. `true`
/// when the picture shows.
pub(super) fn draw_tiles(
    app: &mut App,
    pictures: &mut PictureCache,
    spec: MapSpec,
    (width, year, sources, legend): (u16, i16, Sources, Legend),
) -> (bool, Credit) {
    let layer = spec.layer;
    let shown = place(app, pictures, &spec);
    let error = app.map.error_of(&spec).map(str::to_owned);
    let text = if let Some(error) = &error {
        format!("The {} tiles do not load: {error}", layer.name())
    } else if shown {
        credit(layer, sources, usize::from(width.saturating_sub(1)), year)
    } else {
        format!("Loading the {} tiles…", layer.name())
    };
    let legend = (shown && error.is_none()).then_some(legend);
    // The session decides if the picture needs a task: a picture with gaps loads again later.
    app.map.wanted = Some(spec);
    (shown, Credit { text, legend })
}

/// Places the rows of the box in view with a crop of the picture in the store. Until the
/// picture of `spec` comes, a picture that differs only in its frame stands in, when it covers
/// the box. `true` when a picture shows, also when only the attribution row is in view.
fn place(app: &App, pictures: &mut PictureCache, spec: &MapSpec) -> bool {
    let (Some(shown), Some(drawn)) = (app.map.shown.as_ref(), app.map_view.drawn.as_ref()) else {
        return false;
    };
    if !shown.same_scene(spec) {
        return false;
    }
    let Some(part) = drawn.part(app.map_view.pan) else {
        return true;
    };
    shown
        .frame
        .crop(&drawn.frame, part)
        .is_some_and(|[x, y, width, height]| {
            let crop = Crop {
                x,
                y,
                width,
                height,
            };
            pictures.place_map(drawn.visible, crop)
        })
}
