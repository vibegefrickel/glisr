//! The places of the Weather tab. The app keeps the places in memory and saves the whole list
//! after each edit. A list of a few dozen places costs one short transaction.

use std::collections::HashSet;

use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension};

use super::Store;
use super::positions::PLACES;
use crate::model::{Place, PlaceId};

impl Store {
    /// The places in the order of the list.
    pub(crate) fn places(&self) -> Result<Vec<Place>> {
        read(&self.connect()?)
    }

    /// Replaces all places with `places`, in their order. Two places with one id are an error,
    /// and the old places then stay.
    #[cfg(test)]
    pub(crate) fn save_places(&self, places: &[Place]) -> Result<()> {
        self.edit(|connection| write(connection, places))
    }

    /// Writes the places of the TUI over the places in `known`, the ids that the TUI read or
    /// wrote last. A place that `glisr weather add` added in the meantime stays, at the end.
    /// The result is the new list, so the TUI shows that place too.
    pub(crate) fn save_known_places(
        &self,
        places: &[Place],
        known: &HashSet<PlaceId>,
    ) -> Result<Vec<Place>> {
        self.edit(|connection| {
            let ids: HashSet<PlaceId> = places.iter().map(Place::id).collect();
            let mut list = places.to_vec();
            list.extend(
                read(connection)?
                    .into_iter()
                    .filter(|place| !known.contains(&place.id()) && !ids.contains(&place.id())),
            );
            write(connection, &list)?;
            Ok(list)
        })
    }

    /// Adds `place` at the end of the list. A place with the same id is an error.
    pub(crate) fn add_place(&self, place: &Place) -> Result<()> {
        self.edit(|connection| {
            let position = PLACES.next_position(connection, None)?;
            insert(connection, place, position)
        })
    }
}

/// The places in the order of the list, on one connection.
fn read(connection: &Connection) -> Result<Vec<Place>> {
    let mut statement = connection.prepare(
        "SELECT latitude, longitude, name, country, starred FROM places ORDER BY position",
    )?;
    let places = statement
        .query_map([], |row| {
            Ok(Place {
                latitude: row.get(0)?,
                longitude: row.get(1)?,
                name: row.get(2)?,
                country: row.get(3)?,
                starred: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(places)
}

/// Replaces all places with `places`, in their order.
fn write(connection: &Connection, places: &[Place]) -> Result<()> {
    connection.execute("DELETE FROM places", [])?;
    for (position, place) in places.iter().enumerate() {
        insert(connection, place, u32::try_from(position)?)?;
    }
    Ok(())
}

/// Inserts one place with its coordinates rounded to the 4 decimals of its id. The search, the
/// reverse lookup and the wettr import all write through here, so the range check sits here.
pub(super) fn insert(connection: &Connection, place: &Place, position: u32) -> Result<()> {
    place.validate()?;
    let (latitude, longitude) = place.rounded();
    let known: Option<i64> = connection
        .query_row(
            "SELECT id FROM places WHERE latitude = ?1 AND longitude = ?2",
            (latitude, longitude),
            |row| row.get(0),
        )
        .optional()?;
    if known.is_some() {
        bail!("{} is in the list already", place.title());
    }
    connection.execute(
        "INSERT INTO places (latitude, longitude, name, country, starred, position)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (
            latitude,
            longitude,
            &place.name,
            &place.country,
            place.starred,
            position,
        ),
    )?;
    Ok(())
}
