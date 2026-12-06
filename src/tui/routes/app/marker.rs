//! The marker of the profile. Inside the box `Elevation profile`, `h` and `l` move a red marker
//! one km along the track on top. The profile draws a red line at its km, and the map a red dot
//! at its point, so a peak of the profile shows on the map.

use tuilibr::cells;

use crate::{
    model::Coordinate,
    tracks::shape::{Shape, point_at},
    tui::routes::{
        app::{App, DetailBox, top_track},
        keys::Action,
    },
};

/// The step of `h` and `l` in metres.
const MARKER_STEP_M: u32 = 1000;

impl App {
    /// `i` on the profile: the marker starts at the first full km of the profile in view.
    pub(super) fn start_marker(&mut self) {
        self.in_box = true;
        self.detail_follow = true;
        let from = self
            .marker_shape()
            .and_then(|shape| self.map_view.track_span(&shape.lines))
            .map_or(0.0, |(from, _)| from);
        let step = f64::from(MARKER_STEP_M);
        self.profile_marker = cells::round_to_u32((from / step).ceil() * step);
    }

    /// `h` and `l` inside the profile: the marker moves one step, within the track on top.
    pub(super) fn move_marker(&mut self, action: Action) {
        let length = self
            .selected()
            .and_then(|adventure| adventure.track(top_track(adventure)?))
            .map_or(0, |track| track.stats.distance_m);
        self.profile_marker = match action {
            Action::Left => self.profile_marker.saturating_sub(MARKER_STEP_M),
            _ => self
                .profile_marker
                .saturating_add(MARKER_STEP_M)
                .min(length),
        };
    }

    /// The metre of the marker while the user is inside the profile, else `None`.
    pub(crate) fn marker(&self) -> Option<u32> {
        (self.inside_box() == Some(DetailBox::Elevation)).then_some(self.profile_marker)
    }

    /// The point of the marker on the track on top, for the red dot on the map.
    pub(crate) fn marker_point(&self) -> Option<Coordinate> {
        point_at(&self.marker_shape()?.lines, f64::from(self.marker()?))
    }

    /// The shape of the track on top of the selected adventure.
    pub(crate) fn marker_shape(&self) -> Option<&Shape> {
        let adventure = self.selected()?;
        self.shapes.get(&adventure.id)?.get(top_track(adventure)?)
    }
}
