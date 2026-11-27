//! The saved transports of the Transport tab. A transport stands alone and links to at most one
//! adventure, as its outbound trip or its return trip. An adventure has at most one transport of
//! each direction. The itinerary stays the JSON of Transitous, and the load reads its legs again.

use anyhow::{Context, Result};
use jiff::Timestamp;
use rusqlite::{Connection, Row};

use super::{Store, adventures::ensure_adventure, expect_changed, now};
use crate::{
    model::{AdventureId, Attachment, Direction, Itinerary, Trip, TripDraft, TripId},
    transit::itinerary,
};

/// The columns of a trip as SQLite gives them, before the parse.
struct TripRow {
    id: i64,
    adventure: Option<i64>,
    direction: Option<String>,
    origin: String,
    destination: String,
    departure: String,
    arrival: String,
    transfers: i64,
    itinerary: String,
    fetched_at: String,
}

impl TripRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            adventure: row.get(1)?,
            direction: row.get(2)?,
            origin: row.get(3)?,
            destination: row.get(4)?,
            departure: row.get(5)?,
            arrival: row.get(6)?,
            transfers: row.get(7)?,
            itinerary: row.get(8)?,
            fetched_at: row.get(9)?,
        })
    }

    /// The times and the transfers come from their columns. A JSON that does not parse gives a
    /// trip without legs, so the departure and the arrival still show. A row without an
    /// adventure has no link, whatever its direction says.
    fn into_trip(self) -> Result<Trip> {
        let direction = self
            .direction
            .as_deref()
            .map(|key| {
                Direction::from_key(key).with_context(|| format!("unknown trip direction {key}"))
            })
            .transpose()?;
        let attachment = self
            .adventure
            .zip(direction)
            .map(|(adventure, direction)| Attachment {
                adventure: AdventureId(adventure),
                direction,
            });
        let time = |text: &str| -> Result<Timestamp> {
            text.parse()
                .with_context(|| format!("read the trip time {text}"))
        };
        let legs = itinerary::from_text(&self.itinerary).map_or_else(
            |error| {
                tracing::warn!("the transport {} has no legs: {error:#}", self.id);
                Vec::new()
            },
            |read| read.legs,
        );
        Ok(Trip {
            id: TripId(self.id),
            attachment,
            origin: self.origin,
            destination: self.destination,
            itinerary: Itinerary {
                departure: time(&self.departure)?,
                arrival: time(&self.arrival)?,
                transfers: u32::try_from(self.transfers).unwrap_or_default(),
                legs,
            },
            fetched_at: time(&self.fetched_at)?,
        })
    }
}

impl Store {
    /// The saved transports, by the departure.
    pub(crate) fn trips(&self) -> Result<Vec<Trip>> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT id, adventure_id, direction, origin, destination, departure, arrival,
                    transfers, itinerary, fetched_at
             FROM trips ORDER BY departure, id",
        )?;
        let rows = statement
            .query_map([], TripRow::read)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(TripRow::into_trip).collect()
    }

    /// `a` on a result: saves it as a new transport. With an attachment, the transport takes
    /// that direction of the adventure, and the old transport of that direction stays without
    /// a link.
    pub(crate) fn save_trip(
        &self,
        draft: &TripDraft,
        attachment: Option<Attachment>,
    ) -> Result<TripId> {
        self.edit(|connection| {
            if let Some(attachment) = attachment {
                ensure_adventure(connection, attachment.adventure)?;
                free_direction(connection, attachment)?;
            }
            connection.execute(
                "INSERT INTO trips (adventure_id, direction, origin, destination, departure,
                     arrival, transfers, itinerary, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                (
                    attachment.map(|attachment| attachment.adventure.0),
                    attachment.map(|attachment| attachment.direction.key()),
                    &draft.origin,
                    &draft.destination,
                    draft.itinerary.departure.to_string(),
                    draft.itinerary.arrival.to_string(),
                    i64::from(draft.itinerary.transfers),
                    &draft.json,
                    now(),
                ),
            )?;
            Ok(TripId(connection.last_insert_rowid()))
        })
    }

    /// `A`: links the transport `id` to one direction of an adventure. The old transport of
    /// that direction stays without a link.
    pub(crate) fn attach_trip(&self, id: TripId, attachment: Attachment) -> Result<()> {
        self.edit(|connection| {
            ensure_adventure(connection, attachment.adventure)?;
            free_direction(connection, attachment)?;
            let changed = connection.execute(
                "UPDATE trips SET adventure_id = ?2, direction = ?3 WHERE id = ?1",
                (id.0, attachment.adventure.0, attachment.direction.key()),
            )?;
            expect_changed(changed, &format!("the transport {}", id.0))
        })
    }

    /// `A` on a linked transport: the transport stays, without its adventure.
    pub(crate) fn detach_trip(&self, id: TripId) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE trips SET adventure_id = NULL, direction = NULL WHERE id = ?1",
                [id.0],
            )?;
            expect_changed(changed, &format!("the transport {}", id.0))
        })
    }

    /// `x`: removes the transport. Its adventure keeps everything else.
    pub(crate) fn remove_trip(&self, id: TripId) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute("DELETE FROM trips WHERE id = ?1", [id.0])?;
            expect_changed(changed, &format!("the transport {}", id.0))
        })
    }
}

/// Unlinks the transport that holds `attachment`, so another transport can take it.
fn free_direction(connection: &Connection, attachment: Attachment) -> Result<()> {
    connection.execute(
        "UPDATE trips SET adventure_id = NULL, direction = NULL
         WHERE adventure_id = ?1 AND direction = ?2",
        (attachment.adventure.0, attachment.direction.key()),
    )?;
    Ok(())
}

/// Unlinks every transport of the adventure `id` before the adventure goes, so a kept row has
/// neither an adventure nor a direction. The foreign key does the same for the adventure alone.
pub(super) fn detach_all(connection: &Connection, id: AdventureId) -> Result<()> {
    connection.execute(
        "UPDATE trips SET adventure_id = NULL, direction = NULL WHERE adventure_id = ?1",
        [id.0],
    )?;
    Ok(())
}
