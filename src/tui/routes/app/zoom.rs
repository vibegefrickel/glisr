//! The zoom and the pan of the tile map. `=` and `-` zoom one tile level, Ctrl and the wheel zoom
//! at the pointer, and `0` fits the tracks again. A left drag moves the picture with the pointer,
//! and `h` `j` `k` `l` inside the map box move it a quarter of the box. The picture has a margin
//! around the box, so a drag moves only the crop. When the drag ends or the crop reaches the
//! margin, the map takes the new centre and the next picture draws around it. The braille map
//! ignores the zoom and the pan. The profile shows the part of the track inside the box.

use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use crate::{
    map::tiles::{MAX_ZOOM, MapFrame, zoom_at},
    model::Coordinate,
    tracks::shape::Shape,
    tui::routes::{
        app::{App, Pane},
        keys::Action,
    },
};

/// The zoom and the centre of the map of the adventure in view. `follow_selection` resets them.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct MapView {
    /// The tile levels above the fit of the tracks, or below it when negative. The fit after
    /// Enter on a POI is a small box, so `-` must go below it.
    pub(crate) steps: i8,
    /// The centre in shares of the world after a pan or a zoom at the pointer. `None` keeps the
    /// centre of the fit.
    pub(crate) centre: Option<(f64, f64)>,
    /// The cells that the drag moved the picture since the last centre, to the right and down.
    pub(crate) pan: (i32, i32),
    /// The left button went down on the map, at this cell.
    pub(crate) drag: Option<Position>,
    /// The drag moved since the press. A release without a move is a click on the map.
    pub(crate) moved: bool,
    /// The tile map of the last draw. `None` while the tile map does not show.
    pub(crate) drawn: Option<Drawn>,
    /// The frame of the fit of the tracks at the last draw of the tile map. It stays when the
    /// map leaves the view, so the profile keeps the cut of the zoom and the pan.
    pub(crate) fit: Option<MapFrame>,
    /// The POI of Enter in the centre of the fit. It stays after Esc closes the popup, so the
    /// map keeps its view. `0` and another adventure end it.
    pub(crate) around: Option<Coordinate>,
    /// The cut of the profile at the start of the marker. While the marker moves the map, the
    /// profile keeps this cut, so the curve stays still under it.
    pub(crate) held: Option<Cut>,
}

/// The cut of the profile: the whole track at the fit, else the part inside a box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Cut {
    Whole,
    Inside(MapFrame),
}

/// The place of the tile map in the last draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drawn {
    /// The frame of the box at the zoom and the centre of the view, without the pan.
    pub(crate) frame: MapFrame,
    /// The zoom of the fit of the tracks, the base of the steps of the view.
    pub(crate) fit_zoom: u8,
    /// The screen column and row of the top left cell of the box. The row lies above the pane
    /// when the column scrolls into the map.
    pub(crate) origin: (i32, i32),
    /// The cells of the box across and down.
    pub(crate) cells: (u16, u16),
    /// The cells of the box on the screen.
    pub(crate) visible: Rect,
    /// The cells of the margin of the picture on each side of the box.
    pub(crate) margin: (u16, u16),
}

impl Drawn {
    /// The pixels of the picture in one cell.
    fn cell_pixels(&self) -> (f64, f64) {
        (
            f64::from(self.frame.width) / f64::from(self.cells.0.max(1)),
            f64::from(self.frame.height) / f64::from(self.cells.1.max(1)),
        )
    }

    /// The rectangle of the box frame that shows, moved by `pan` cells. `None` when no row of
    /// the box shows.
    pub(crate) fn part(&self, pan: (i32, i32)) -> Option<[f64; 4]> {
        if self.visible.is_empty() {
            return None;
        }
        let (across, down) = self.cell_pixels();
        let cut = i32::from(self.visible.y) - self.origin.1;
        Some([
            -f64::from(pan.0) * across,
            f64::from(cut - pan.1) * down,
            f64::from(self.frame.width),
            f64::from(self.visible.height) * down,
        ])
    }

    /// The point under the centre of the cell `position`, in shares of the world.
    pub(crate) fn share_at(&self, position: Position) -> (f64, f64) {
        let (across, down) = self.cell_pixels();
        let column = i32::from(position.x) - self.origin.0;
        let row = i32::from(position.y) - self.origin.1;
        self.frame.share_at((
            (f64::from(column) + 0.5) * across,
            (f64::from(row) + 0.5) * down,
        ))
    }

    /// The centre after a pan of `pan` cells.
    fn panned_centre(&self, pan: (i32, i32)) -> (f64, f64) {
        let (across, down) = self.cell_pixels();
        self.frame.share_at((
            f64::from(self.frame.width) / 2.0 - f64::from(pan.0) * across,
            f64::from(self.frame.height) / 2.0 - f64::from(pan.1) * down,
        ))
    }
}

impl MapView {
    /// The frame of the box at the steps and the centre of the view over `fit`, the frame of
    /// the fit of the tracks. The tile map and the profile share it, so both show one box.
    pub(crate) fn boxed(&self, fit: &MapFrame) -> MapFrame {
        let zoom = (i16::from(fit.zoom) + i16::from(self.steps)).clamp(0, i16::from(MAX_ZOOM));
        let zoom = u8::try_from(zoom).unwrap_or(fit.zoom);
        let centre = self.centre.unwrap_or_else(|| fit.centre_share());
        MapFrame::around(centre, zoom, fit.scale, (fit.width, fit.height))
    }

    /// The frame of the box after a zoom or a pan, from the steps and the centre of now, so the
    /// profile follows a key before the next draw. It also holds while the map is out of view.
    /// `None` for the fit of the tracks and before the first tile map. The pan of a drag moves
    /// only the crop and counts after the release.
    pub(crate) fn zoomed_frame(&self) -> Option<MapFrame> {
        if self.steps == 0 && self.centre.is_none() {
            return None;
        }
        Some(self.boxed(self.fit.as_ref()?))
    }

    /// The distances of the part of `shape` inside the box after a zoom or a pan, for the
    /// profile. `None` for the fit, without a tile map and without a point inside.
    pub(crate) fn track_span(&self, shape: &Shape) -> Option<(f64, f64)> {
        shown_span(shape, &self.zoomed_frame()?)
    }

    /// The pan ends: the map takes the place under the box as its new centre, so the next
    /// picture draws around it.
    fn settle(&mut self) {
        if self.pan == (0, 0) {
            return;
        }
        if let Some(drawn) = &self.drawn {
            self.centre = Some(drawn.panned_centre(self.pan));
        }
        self.pan = (0, 0);
    }

    /// Zooms by `delta` levels between zoom 0 and `most_zoom`, the highest zoom of the layer.
    /// With `pointer`, the place under the pointer stays under it.
    fn zoom(&mut self, delta: i32, pointer: Option<Position>, most_zoom: u8) {
        self.settle();
        let Some(drawn) = self.drawn else {
            return;
        };
        let least = -i32::from(drawn.fit_zoom);
        let most = i32::from(most_zoom.saturating_sub(drawn.fit_zoom));
        let steps = (i32::from(self.steps) + delta).clamp(least, most);
        let Ok(steps) = i8::try_from(steps) else {
            return;
        };
        if steps == self.steps {
            return;
        }
        if let Some(pointer) = pointer {
            let centre = self.centre.unwrap_or_else(|| drawn.frame.centre_share());
            let levels = i32::from(steps) - i32::from(self.steps);
            self.centre = Some(zoom_at(centre, drawn.share_at(pointer), levels));
        }
        self.steps = steps;
    }

    /// Lowers the zoom to `most_zoom`, the highest zoom of a new layer, so its picture gets
    /// tiles.
    pub(crate) fn cap(&mut self, most_zoom: u8) {
        // The fit stays while the map is out of view, so a layer change there caps the zoom too.
        let Some(fit_zoom) = self.fit.map(|fit| fit.zoom) else {
            return;
        };
        let most = i8::try_from(most_zoom.saturating_sub(fit_zoom)).unwrap_or(i8::MAX);
        self.steps = self.steps.min(most);
    }

    /// A drag to `position`: the picture moves with the pointer. At the margin, the map takes
    /// the new centre.
    fn drag_to(&mut self, position: Position) {
        let Some(last) = self.drag.replace(position) else {
            return;
        };
        self.moved |= position != last;
        self.pan.0 += i32::from(position.x) - i32::from(last.x);
        self.pan.1 += i32::from(position.y) - i32::from(last.y);
        let margin = self.drawn.map_or((0, 0), |drawn| drawn.margin);
        // An axis counts only when it moved, so a margin of 0 cells on the other axis waits.
        let reaches = |pan: i32, margin: u16| pan != 0 && pan.unsigned_abs() >= u32::from(margin);
        if reaches(self.pan.0, margin.0) || reaches(self.pan.1, margin.1) {
            self.settle();
        }
    }
}

impl App {
    /// `=`, `-` and `0` in the Map box. `0` also works without the tile map, so it always
    /// leaves the box of a POI.
    pub(super) fn zoom_key(&mut self, action: Action) {
        if action == Action::FitMap {
            self.end_poi_focus();
            return;
        }
        if self.map_view.drawn.is_none() {
            self.status.error = Some("The zoom needs the tile map in view.".to_owned());
            return;
        }
        match action {
            Action::ZoomIn => self.map_view.zoom(1, None, self.most_zoom()),
            _ => self.map_view.zoom(-1, None, self.most_zoom()),
        }
    }

    /// `h` `j` `k` `l` inside the map box: the view moves a quarter of the box in that
    /// direction, and the next picture draws around the new centre.
    pub(super) fn pan_key(&mut self, action: Action) {
        let Some(drawn) = self.map_view.drawn else {
            self.status.error = Some("The pan needs the tile map in view.".to_owned());
            return;
        };
        let (across, down) = (
            i32::from(drawn.cells.0 / 4).max(1),
            i32::from(drawn.cells.1 / 4).max(1),
        );
        // The picture moves against the view, as under a drag.
        let step = match action {
            Action::Left => (across, 0),
            Action::Right => (-across, 0),
            Action::Up => (0, down),
            _ => (0, -down),
        };
        self.map_view.pan.0 += step.0;
        self.map_view.pan.1 += step.1;
        self.map_view.settle();
    }

    /// The highest zoom of the layer of the selected adventure.
    fn most_zoom(&self) -> u8 {
        self.selected()
            .map_or(MAX_ZOOM, |adventure| adventure.map_layer.max_zoom())
    }

    /// The map shows the fit of the tracks again, without a zoom or a pan.
    pub(crate) fn reset_map_view(&mut self) {
        let drawn = self.map_view.drawn.take();
        self.map_view = MapView {
            drawn,
            ..MapView::default()
        };
    }

    /// `true` when `position` is a cell of the tile map in view.
    pub(crate) fn on_map(&self, position: Position) -> bool {
        self.map_view
            .drawn
            .is_some_and(|drawn| drawn.visible.contains(position))
    }

    /// The mouse on the tile map: Ctrl and the wheel zoom at the pointer, and a left drag pans.
    /// `true` when the map took the event. A press on the map starts a drag and leaves the click
    /// to the pane. A release without a move on a POI opens it, as Enter in its box does. Ctrl
    /// and the wheel keep the focus, as the plain wheel does. A drag gives the details the focus,
    /// except during the pick of a merge.
    pub(in crate::tui::routes) fn map_mouse(&mut self, event: MouseEvent) -> bool {
        let position = Position::new(event.column, event.row);
        let on_map = self.on_map(position);
        let control = event.modifiers.contains(KeyModifiers::CONTROL);
        match event.kind {
            MouseEventKind::ScrollUp if on_map && control => {
                self.map_view.zoom(1, Some(position), self.most_zoom());
                return true;
            }
            MouseEventKind::ScrollDown if on_map && control => {
                self.map_view.zoom(-1, Some(position), self.most_zoom());
                return true;
            }
            MouseEventKind::Down(MouseButton::Left) if on_map => {
                self.map_view.drag = Some(position);
                self.map_view.moved = false;
                return false;
            }
            MouseEventKind::Drag(MouseButton::Left) if self.map_view.drag.is_some() => {
                self.map_view.drag_to(position);
            }
            MouseEventKind::Up(MouseButton::Left) if self.map_view.drag.is_some() => {
                self.map_view.drag = None;
                self.map_view.settle();
                let poi = self.poi_at(position).filter(|_| !self.map_view.moved);
                if let Some(osm_id) = poi.filter(|_| !self.merging()) {
                    self.click_poi(&osm_id);
                    return true;
                }
                // A click beside the POIs closes the popup, and the map keeps its view.
                if !self.map_view.moved {
                    self.close_popup();
                }
            }
            _ => return false,
        }
        if !self.merging() {
            self.pane = Pane::Details;
        }
        true
    }
}

/// The distance from the start of `shape` to the first and to the last point inside `frame`,
/// in metres, from `Shape::metres`. A track that leaves the box and comes back spans both parts.
/// `None` without a point inside.
pub(super) fn shown_span(shape: &Shape, frame: &MapFrame) -> Option<(f64, f64)> {
    let (width, height) = (f64::from(frame.width), f64::from(frame.height));
    let mut span: Option<(f64, f64)> = None;
    for (&point, &along) in shape.lines.iter().flatten().zip(&shape.metres) {
        let (x, y) = frame.pixel(point);
        if (0.0..=width).contains(&x) && (0.0..=height).contains(&y) {
            span = Some(span.map_or((along, along), |(first, _)| (first, along)));
        }
    }
    span
}
