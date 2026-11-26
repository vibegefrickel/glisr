//! The trips of the Transport tab: at most one outbound trip and one return trip per adventure.
//! The itinerary stays the JSON of Transitous, and the load reads its legs again.

use anyhow::{Context, Result};
use jiff::Timestamp;
use rusqlite::Row;

use super::{Store, adventures::ensure_adventure, expect_changed, now};
use crate::{
    model::{AdventureId, Direction, Itinerary, Trip, TripDraft},
    transit::itinerary,
};

/// The columns of a trip as SQLite gives them, before the parse.
struct TripRow {
    adventure: i64,
    direction: String,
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
            adventure: row.get(0)?,
            direction: row.get(1)?,
            origin: row.get(2)?,
            destination: row.get(3)?,
            departure: row.get(4)?,
            arrival: row.get(5)?,
            transfers: row.get(6)?,
            itinerary: row.get(7)?,
            fetched_at: row.get(8)?,
        })
    }

    /// The times and the transfers come from their columns. A JSON that does not parse gives a
    /// trip without legs, so the departure and the arrival still show.
    fn into_trip(self) -> Result<Trip> {
        let direction = Direction::from_key(&self.direction)
            .with_context(|| format!("unknown trip direction {}", self.direction))?;
        let time = |text: &str| -> Result<Timestamp> {
            text.parse()
                .with_context(|| format!("read the trip time {text}"))
        };
        let legs = itinerary::from_text(&self.itinerary).map_or_else(
            |error| {
                tracing::warn!(
                    "the trip of the adventure {} has no legs: {error:#}",
                    self.adventure
                );
                Vec::new()
            },
            |read| read.legs,
        );
        Ok(Trip {
            adventure: AdventureId(self.adventure),
            direction,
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
    /// The stored trips of every adventure, by the adventure, the outbound trip first.
    pub(crate) fn trips(&self) -> Result<Vec<Trip>> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT adventure_id, direction, origin, destination, departure, arrival, transfers,
                    itinerary, fetched_at
             FROM trips ORDER BY adventure_id, direction = 'return'",
        )?;
        let rows = statement
            .query_map([], TripRow::read)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(TripRow::into_trip).collect()
    }

    /// Enter in the picker: stores the trip and replaces the old trip of that direction.
    pub(crate) fn save_trip(&self, id: AdventureId, draft: &TripDraft) -> Result<()> {
        self.edit(|connection| {
            ensure_adventure(connection, id)?;
            connection.execute(
                "INSERT INTO trips (adventure_id, direction, origin, destination, departure,
                     arrival, transfers, itinerary, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT (adventure_id, direction) DO UPDATE SET
                     origin = excluded.origin, destination = excluded.destination,
                     departure = excluded.departure, arrival = excluded.arrival,
                     transfers = excluded.transfers, itinerary = excluded.itinerary,
                     fetched_at = excluded.fetched_at",
                (
                    id.0,
                    draft.direction.key(),
                    &draft.origin,
                    &draft.destination,
                    draft.itinerary.departure.to_string(),
                    draft.itinerary.arrival.to_string(),
                    i64::from(draft.itinerary.transfers),
                    &draft.json,
                    now(),
                ),
            )?;
            Ok(())
        })
    }

    /// `x`: removes the trip of one direction. A missing trip is an error.
    pub(crate) fn remove_trip(&self, id: AdventureId, direction: Direction) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "DELETE FROM trips WHERE adventure_id = ?1 AND direction = ?2",
                (id.0, direction.key()),
            )?;
            expect_changed(
                changed,
                &format!("the {} trip of the adventure {}", direction.key(), id.0),
            )
        })
    }
}
