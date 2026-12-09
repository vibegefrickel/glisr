//! The picture of the tiles in the map box, and the short credit of the layer with the pointer
//! to the data sources of the help, which the last row of the details column shows.

use ratatui::{Frame, layout::Rect, widgets::Paragraph};
use tuilibr::pictures::kitty::protocol::Crop;

use crate::{
    map::{
        MapSpec,
        layer::{self, OVERLAY_MIN_ZOOM, ROUTES_CREDIT},
    },
    model::MapLayer,
    tui::{
        frame::{self, display_width},
        pictures::PictureCache,
        routes::app::App,
    },
};

/// The pointer from the credit row to the full credits in the help.
const SOURCES_POINTER: &str = "? sources";

/// The short credit of the layer and the pointer to the help, in `width` columns. With
/// `routes`, the credit of Waymarked Trails follows, because its licence asks for it on the map.
/// When `low_zoom` is `true`, `za` wants the overlay below `OVERLAY_MIN_ZOOM`, and the row says
/// from which zoom the areas show.
fn credit(layer: MapLayer, (low_zoom, routes): (bool, bool), width: usize) -> String {
    let mut short = layer::attribution(layer, 0);
    if routes {
        short = format!("{short} · {ROUTES_CREDIT}");
    }
    if !low_zoom {
        return format!("{short} · {SOURCES_POINTER}");
    }
    let long = format!("{short} · BfN areas from zoom {OVERLAY_MIN_ZOOM} · {SOURCES_POINTER}");
    if display_width(&long) <= width {
        return long;
    }
    format!("{short} · areas from z{OVERLAY_MIN_ZOOM} · {SOURCES_POINTER}")
}

/// The text of the attribution row, or why the picture does not show.
pub(in crate::tui::routes::draw) struct Credit {
    text: String,
}

impl Credit {
    /// Draws the text into `row` with one cell of margin.
    pub(in crate::tui::routes::draw) fn draw(&self, frame: &mut Frame<'_>, row: Rect) {
        frame.render_widget(
            Paragraph::new(self.text.as_str()).style(frame::note()),
            Rect {
                x: row.x + 1,
                width: row.width.saturating_sub(1),
                ..row
            },
        );
    }
}

/// Places the picture of `spec` on the box and gives the attribution row of `width` cells.
/// Without the picture, the row says why. The app keeps `spec` as the wanted picture. `true`
/// when the picture shows.
pub(super) fn draw_tiles(
    app: &mut App,
    pictures: &mut PictureCache,
    spec: MapSpec,
    (width, low_zoom): (u16, bool),
) -> (bool, Credit) {
    let layer = spec.layer;
    let shown = place(app, pictures, &spec);
    let error = app.map.error_of(&spec).map(str::to_owned);
    let text = if let Some(error) = &error {
        format!("The {} tiles do not load: {error}", layer.name())
    } else if shown {
        let routes = !spec.routes.is_empty();
        credit(
            layer,
            (low_zoom, routes),
            usize::from(width.saturating_sub(1)),
        )
    } else {
        format!("Loading the {} tiles…", layer.name())
    };
    // The session decides if the picture needs a task: a picture with gaps loads again later.
    app.map.wanted = Some(spec);
    (shown, Credit { text })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_credit_row_takes_the_short_form_of_the_zoom() {
        let wide = credit(MapLayer::OsmStandard, (true, false), 80);
        assert_eq!(
            wide,
            "© OSM contributors · BfN areas from zoom 8 · ? sources"
        );
        let narrow = credit(MapLayer::OsmStandard, (true, false), 40);
        assert_eq!(narrow, "© OSM contributors · areas from z8 · ? sources");
        let plain = credit(MapLayer::OsmStandard, (false, false), 10);
        assert_eq!(plain, "© OSM contributors · ? sources");
    }

    #[test]
    fn the_routes_add_their_credit_to_the_row() {
        assert_eq!(
            credit(MapLayer::OsmStandard, (false, true), 10),
            "© OSM contributors · routes © waymarkedtrails.org · ? sources"
        );
        assert!(credit(MapLayer::CyclOsm, (true, true), 40).contains("waymarkedtrails.org"));
    }
}
