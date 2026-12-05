//! The view of `Tab`: the track that the map draws on top and that the profile shows.

use crate::{
    model::{Adventure, TrackKind},
    tui::routes::app::App,
};

/// The track that the map draws on top, and that the profile shows. `Tab` cycles the views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    /// Both tracks in their colours. The tracked track is on top, if there is one.
    Both,
    Planned,
    Tracked,
}

impl View {
    /// The word on the legend row.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Planned => "planned",
            Self::Tracked => "tracked",
        }
    }

    /// `Tab`: both, planned, tracked, then both again.
    const fn next(self) -> Self {
        match self {
            Self::Both => Self::Planned,
            Self::Planned => Self::Tracked,
            Self::Tracked => Self::Both,
        }
    }
}

impl App {
    /// The track that the map draws on top and that the profile shows. The view "both" takes
    /// the tracked track, if there is one. A view without its track has none.
    pub(crate) fn top_track(&self, adventure: &Adventure) -> Option<TrackKind> {
        let kind = match self.view {
            View::Both if adventure.track(TrackKind::Tracked).is_some() => TrackKind::Tracked,
            View::Both | View::Planned => TrackKind::Planned,
            View::Tracked => TrackKind::Tracked,
        };
        adventure.track(kind).map(|_| kind)
    }

    /// `Tab`: the next view. The map shows the whole track again, and the inner cursor stays on
    /// its line, also when the other track has other POIs.
    pub(super) fn next_view(&mut self) {
        let place = self.inner_place();
        self.view = self.view.next();
        self.poi_focus = None;
        self.reset_map_view();
        self.detail_scroll = 0;
        self.detail_follow = true;
        self.restore_inner(&place);
    }
}
