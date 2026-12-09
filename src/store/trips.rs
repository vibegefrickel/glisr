//! The saved transports of the Transport tab. A transport holds the way there and an optional
//! way back, and links to at most one adventure. An adventure has at most one transport. The
//! itinerary stays the JSON of Transitous, and the load reads its legs again.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use jiff::Timestamp;
use rusqlite::{Connection, Row};

use super::{Shown, Store, adventures::shown_adventure, ensure_exists, expect_changed, now};
use crate::{
    model::{
        AdventureId, Direction, Itinerary, Neighbours, Transport, TransportId, Trip, TripDraft,
    },
    transit::itinerary,
};

/// The columns of a trip as SQLite gives them, before the parse.
struct TripRow {
    id: i64,
    transport: i64,
    adventure: Option<i64>,
    direction: String,
    origin: String,
    destination: String,
    departure: String,
    arrival: String,
    transfers: i64,
    itinerary: String,
    fetched_at: String,
    earlier: Option<String>,
    later: Option<String>,
}

impl TripRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            transport: row.get(1)?,
            adventure: row.get(2)?,
            direction: row.get(3)?,
            origin: row.get(4)?,
            destination: row.get(5)?,
            departure: row.get(6)?,
            arrival: row.get(7)?,
            transfers: row.get(8)?,
            itinerary: row.get(9)?,
            fetched_at: row.get(10)?,
            earlier: row.get(11)?,
            later: row.get(12)?,
        })
    }

    /// The times and the transfers come from their columns. A JSON that does not parse gives a
    /// trip without legs, so the departure and the arrival still show.
    fn into_trip(self) -> Result<(Direction, Trip)> {
        let direction = Direction::from_key(&self.direction)
            .with_context(|| format!("unknown trip direction {}", self.direction))?;
        let time = |text: &str| -> Result<Timestamp> {
            text.parse()
                .with_context(|| format!("read the trip time {text}"))
        };
        let legs = itinerary::from_text(&self.itinerary).map_or_else(
            |error| {
                tracing::warn!("the trip {} has no legs: {error:#}", self.id);
                Vec::new()
            },
            |read| read.legs,
        );
        let neighbour = |json: Option<String>| {
            let json = json?;
            itinerary::from_text(&json)
                .inspect_err(|error| {
                    tracing::warn!("a neighbour of the trip {}: {error:#}", self.id);
                })
                .ok()
        };
        let neighbours = Neighbours {
            earlier: neighbour(self.earlier),
            later: neighbour(self.later),
        };
        let trip = Trip {
            origin: self.origin,
            destination: self.destination,
            itinerary: Itinerary {
                departure: time(&self.departure)?,
                arrival: time(&self.arrival)?,
                transfers: u32::try_from(self.transfers).unwrap_or_default(),
                legs,
            },
            fetched_at: time(&self.fetched_at)?,
            neighbours,
        };
        Ok((direction, trip))
    }
}

/// The ways of one transport while the load collects them.
struct Ways {
    adventure: Option<AdventureId>,
    there: Option<Trip>,
    back: Option<Trip>,
}

impl Store {
    /// The saved transports, by the id. A transport without a way there cannot exist, so a load
    /// that finds one fails.
    pub(crate) fn transports(&self) -> Result<Vec<Transport>> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT trips.id, transport_id, adventure_id, direction, origin, destination,
                    departure, arrival, transfers, itinerary, fetched_at, earlier, later
             FROM trips JOIN transports ON transports.id = trips.transport_id
             ORDER BY transport_id",
        )?;
        let rows = statement
            .query_map([], TripRow::read)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut transports: BTreeMap<i64, Ways> = BTreeMap::new();
        for row in rows {
            let (id, adventure) = (row.transport, row.adventure.map(AdventureId));
            let (direction, trip) = row.into_trip()?;
            let ways = transports.entry(id).or_insert(Ways {
                adventure,
                there: None,
                back: None,
            });
            match direction {
                Direction::Outbound => ways.there = Some(trip),
                Direction::Return => ways.back = Some(trip),
            }
        }
        transports
            .into_iter()
            .map(|(id, ways)| {
                Ok(Transport {
                    id: TransportId(id),
                    adventure: ways.adventure,
                    there: ways
                        .there
                        .with_context(|| format!("the transport {id} has no way there"))?,
                    back: ways.back,
                })
            })
            .collect()
    }

    /// `a` on a result: saves it as the way there of a new transport. With an adventure, the
    /// transport links to it, and the old transport of the adventure stays without a link.
    pub(crate) fn save_transport(
        &self,
        draft: &TripDraft,
        adventure: Option<Shown>,
    ) -> Result<TransportId> {
        self.edit(|connection| {
            let adventure = adventure
                .map(|shown| shown_adventure(connection, shown))
                .transpose()?;
            if let Some(adventure) = adventure {
                detach_all(connection, adventure)?;
            }
            connection.execute(
                "INSERT INTO transports (adventure_id) VALUES (?1)",
                [adventure.map(|adventure| adventure.0)],
            )?;
            let id = TransportId(connection.last_insert_rowid());
            insert_trip(connection, id, Direction::Outbound, draft)?;
            Ok(id)
        })
    }

    /// `a` on a result of `R`: saves it as the way back of the transport `id`, in place of the
    /// old way back.
    pub(crate) fn save_way_back(&self, id: TransportId, draft: &TripDraft) -> Result<()> {
        self.edit(|connection| {
            ensure_exists(connection, "transports", id.0, "the transport")?;
            connection.execute(
                "DELETE FROM trips WHERE transport_id = ?1 AND direction = 'return'",
                [id.0],
            )?;
            insert_trip(connection, id, Direction::Return, draft)
        })
    }

    /// `A`: links the transport `id` to the adventure. The old transport of the adventure stays
    /// without a link.
    pub(crate) fn link_transport(
        &self,
        id: TransportId,
        adventure: impl Into<Shown>,
    ) -> Result<()> {
        self.edit(|connection| {
            let adventure = shown_adventure(connection, adventure.into())?;
            detach_all(connection, adventure)?;
            let changed = connection.execute(
                "UPDATE transports SET adventure_id = ?2 WHERE id = ?1",
                (id.0, adventure.0),
            )?;
            expect_changed(changed, &format!("the transport {}", id.0))
        })
    }

    /// `A` on a linked transport: the transport stays, without its adventure.
    pub(crate) fn unlink_transport(&self, id: TransportId) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute(
                "UPDATE transports SET adventure_id = NULL WHERE id = ?1",
                [id.0],
            )?;
            expect_changed(changed, &format!("the transport {}", id.0))
        })
    }

    /// `x`: removes the transport with both ways. Its adventure keeps everything else.
    pub(crate) fn remove_transport(&self, id: TransportId) -> Result<()> {
        self.edit(|connection| {
            let changed = connection.execute("DELETE FROM transports WHERE id = ?1", [id.0])?;
            expect_changed(changed, &format!("the transport {}", id.0))
        })
    }
}

/// Writes `draft` as the way of `direction` of the transport `id`.
fn insert_trip(
    connection: &Connection,
    id: TransportId,
    direction: Direction,
    draft: &TripDraft,
) -> Result<()> {
    connection.execute(
        "INSERT INTO trips (transport_id, direction, origin, destination, departure, arrival,
             transfers, itinerary, fetched_at, earlier, later)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        (
            id.0,
            direction.key(),
            &draft.origin,
            &draft.destination,
            draft.itinerary.departure.to_string(),
            draft.itinerary.arrival.to_string(),
            i64::from(draft.itinerary.transfers),
            &draft.json,
            now(),
            &draft.neighbours.earlier,
            &draft.neighbours.later,
        ),
    )?;
    Ok(())
}

/// Unlinks the transport of the adventure `id`, so another transport can take the adventure,
/// or the adventure can go. The foreign key does the same for the adventure alone.
pub(super) fn detach_all(connection: &Connection, id: AdventureId) -> Result<()> {
    connection.execute(
        "UPDATE transports SET adventure_id = NULL WHERE adventure_id = ?1",
        [id.0],
    )?;
    Ok(())
}
