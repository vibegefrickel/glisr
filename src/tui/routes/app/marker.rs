//! The marker of the profile. Inside the box `Elevation profile`, `h` and `l` move a red marker
//! one km along the track on top. The profile draws a red line at its km, and the map a red dot
//! at its point, so a peak of the profile shows on the map. The map centres on the marker at
//! each step, and the profile keeps its cut meanwhile.

use tuilibr::cells;

use super::zoom::{Cut, shown_span};
use crate::{
    map::tiles,
    model::Coordinate,
    tracks::shape::{Shape, point_at},
    tui::routes::{
        app::{App, DetailBox},
        keys::Action,
    },
};

/// The step of `h` and `l` in metres.
const MARKER_STEP_M: u32 = 1000;

impl App {
    /// `i` on the profile: the marker starts at the first full km of the profile in view. The
    /// profile keeps its cut, and the map centres on the marker.
    pub(super) fn start_marker(&mut self) {
        self.in_box = true;
        self.detail_follow = true;
        let length = f64::from(self.top_length());
        let (from, to) = self
            .marker_shape()
            .and_then(|shape| self.map_view.track_span(shape))
            .unwrap_or((0.0, length));
        let step = f64::from(MARKER_STEP_M);
        // The next full km, unless the part in view or the track ends before it.
        let start = ((from / step).ceil() * step).min(to).min(length);
        self.profile_marker = cells::round_to_u32(start);
        self.map_view.held = Some(self.map_view.zoomed_frame().map_or(Cut::Whole, Cut::Inside));
        self.follow_marker();
    }

    /// The map centres on the marker at its zoom, so the point of the profile shows on the map.
    fn follow_marker(&mut self) {
        let Some(point) = self.marker_point() else {
            return;
        };
        self.map_view.pan = (0, 0);
        self.map_view.centre = Some(tiles::share_of(point));
    }

    /// The cut of `shape` in the profile. While the marker moves the map, the box at the start
    /// of the marker, else the box of the map now. `None` for the whole track.
    pub(crate) fn profile_span(&self, shape: &Shape) -> Option<(f64, f64)> {
        match self.map_view.held.filter(|_| self.marker().is_some()) {
            Some(Cut::Whole) => None,
            Some(Cut::Inside(frame)) => shown_span(shape, &frame),
            None => self.map_view.track_span(shape),
        }
    }

    /// The length of the track on top of the selected adventure in metres, the end of the marker.
    /// 0 without a track.
    pub(super) fn top_length(&self) -> u32 {
        self.selected()
            .and_then(|adventure| adventure.track(adventure.top_track()?))
            .map_or(0, |track| track.stats.distance_m)
    }

    /// `h` and `l` inside the profile: the marker moves one step, within the track on top, and
    /// the map follows it.
    pub(super) fn move_marker(&mut self, action: Action) {
        let length = self.top_length();
        self.profile_marker = match action {
            Action::Left => self.profile_marker.saturating_sub(MARKER_STEP_M),
            _ => self
                .profile_marker
                .saturating_add(MARKER_STEP_M)
                .min(length),
        };
        self.follow_marker();
    }

    /// The metre of the marker while the user is inside the profile, else `None`.
    pub(crate) fn marker(&self) -> Option<u32> {
        (self.inside_box() == Some(DetailBox::Elevation)).then_some(self.profile_marker)
    }

    /// The point of the marker on the track on top, for the red dot on the map.
    pub(crate) fn marker_point(&self) -> Option<Coordinate> {
        point_at(self.marker_shape()?, f64::from(self.marker()?))
    }

    /// The shape of the track on top of the selected adventure.
    pub(crate) fn marker_shape(&self) -> Option<&Shape> {
        let adventure = self.selected()?;
        self.shapes.get(&adventure.id)?.get(adventure.top_track()?)
    }
}
