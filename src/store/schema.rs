//! The schema version and the migrations. `PRAGMA user_version` holds the version. One function
//! per version builds the schema step by step.

use anyhow::Result;
use rusqlite::Connection;

use super::lists::is_template_name;

/// The schema version that this release writes. A change adds a migration step. Never change an
/// old step.
pub(super) const SCHEMA_VERSION: u32 = 20;

/// Makes sure that SQLite finds no damage in the file, so glisr never writes into a broken copy.
pub(super) fn integrity_check(connection: &Connection) -> Result<()> {
    let status: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    anyhow::ensure!(status == "ok", "SQLite integrity check: {status}");
    Ok(())
}

/// Reads the schema version of the file, so the caller can compare it with this release.
pub(super) fn version(connection: &Connection) -> Result<u32> {
    Ok(connection.query_row("PRAGMA user_version", [], |row| row.get(0))?)
}

/// Brings the schema to `SCHEMA_VERSION`. The migration refuses a file from a newer release and
/// leaves it untouched.
pub(super) fn migrate(connection: &mut Connection) -> Result<()> {
    let current = version(connection)?;
    anyhow::ensure!(
        current <= SCHEMA_VERSION,
        "database schema version {current} is newer than this glisr release (supports up to {SCHEMA_VERSION}); update glisr before you open this database"
    );
    connection.execute_batch("PRAGMA journal_mode=WAL;")?;
    if current < 1 {
        migrate_to_v1(connection)?;
    }
    if current < 2 {
        migrate_to_v2(connection)?;
    }
    if current < 3 {
        migrate_to_v3(connection)?;
    }
    if current < 4 {
        migrate_to_v4(connection)?;
    }
    if current < 5 {
        migrate_to_v5(connection)?;
    }
    if current < 6 {
        migrate_to_v6(connection)?;
    }
    if current < 7 {
        migrate_to_v7(connection)?;
    }
    if current < 8 {
        migrate_to_v8(connection)?;
    }
    if current < 9 {
        migrate_to_v9(connection)?;
    }
    if current < 10 {
        migrate_to_v10(connection)?;
    }
    if current < 11 {
        migrate_to_v11(connection)?;
    }
    if current < 12 {
        migrate_to_v12(connection)?;
    }
    if current < 13 {
        migrate_to_v13(connection)?;
    }
    if current < 14 {
        migrate_to_v14(connection)?;
    }
    if current < 15 {
        migrate_to_v15(connection)?;
    }
    if current < 16 {
        migrate_to_v16(connection)?;
    }
    if current < 17 {
        migrate_to_v17(connection)?;
    }
    if current < 18 {
        migrate_to_v18(connection)?;
    }
    if current < 19 {
        migrate_to_v19(connection)?;
    }
    if current < 20 {
        migrate_to_v20(connection)?;
    }
    Ok(())
}

/// Creates the closet, the lists, their categories and their rows.
fn migrate_to_v1(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE closet_categories (
             id INTEGER PRIMARY KEY,
             name TEXT NOT NULL UNIQUE COLLATE NOCASE,
             position INTEGER NOT NULL
         );
         CREATE TABLE items (
             id INTEGER PRIMARY KEY,
             name TEXT NOT NULL,
             description TEXT NOT NULL DEFAULT '',
             weight_g INTEGER NOT NULL,
             closet_category_id INTEGER NOT NULL REFERENCES closet_categories(id),
             created_at TEXT NOT NULL,
             updated_at TEXT NOT NULL
         );
         CREATE TABLE lists (
             id INTEGER PRIMARY KEY,
             name TEXT NOT NULL,
             description TEXT NOT NULL DEFAULT '',
             starred INTEGER NOT NULL DEFAULT 0,
             position INTEGER NOT NULL,
             created_at TEXT NOT NULL,
             updated_at TEXT NOT NULL
         );
         CREATE TABLE categories (
             id INTEGER PRIMARY KEY,
             list_id INTEGER NOT NULL REFERENCES lists(id) ON DELETE CASCADE,
             name TEXT NOT NULL,
             position INTEGER NOT NULL
         );
         CREATE TABLE rows (
             id INTEGER PRIMARY KEY,
             category_id INTEGER NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
             item_id INTEGER NOT NULL REFERENCES items(id),
             position INTEGER NOT NULL,
             qty INTEGER NOT NULL DEFAULT 1,
             worn INTEGER NOT NULL DEFAULT 0,
             consumable INTEGER NOT NULL DEFAULT 0,
             partner INTEGER NOT NULL DEFAULT 0,
             undecided INTEGER NOT NULL DEFAULT 0,
             reweigh INTEGER NOT NULL DEFAULT 0,
             luxury INTEGER NOT NULL DEFAULT 0
         );
         CREATE INDEX rows_item_idx ON rows(item_id);
         CREATE INDEX rows_category_idx ON rows(category_id);
         PRAGMA user_version=1;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Gives each item a place inside its closet category, so `J` and `K` can order the closet. The
/// order by id of version 1 becomes the first order.
fn migrate_to_v2(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE items ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
         UPDATE items SET position = (
             SELECT COUNT(*) FROM items AS earlier
             WHERE earlier.closet_category_id = items.closet_category_id
               AND earlier.id < items.id
         );
         PRAGMA user_version=2;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the flag `review`, so the user can mark a row to look at again. Every old row starts
/// without the mark.
fn migrate_to_v3(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE rows ADD COLUMN review INTEGER NOT NULL DEFAULT 0;
         PRAGMA user_version=3;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the kind of a list, so a list shows its icon. Every old list starts as `gear`.
fn migrate_to_v4(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE lists ADD COLUMN kind TEXT NOT NULL DEFAULT 'gear';
         PRAGMA user_version=4;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the links of a list to the pages of other services. Every old list starts without links.
fn migrate_to_v5(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE list_links (
             id INTEGER PRIMARY KEY,
             list_id INTEGER NOT NULL REFERENCES lists(id) ON DELETE CASCADE,
             position INTEGER NOT NULL,
             label TEXT NOT NULL DEFAULT '',
             url TEXT NOT NULL
         );
         CREATE INDEX list_links_list_idx ON list_links(list_id);
         PRAGMA user_version=5;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the places of the Weather tab. The coordinates are rounded to 4 decimals, so they are the
/// id of a place.
fn migrate_to_v6(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE places (
             id INTEGER PRIMARY KEY,
             latitude REAL NOT NULL,
             longitude REAL NOT NULL,
             name TEXT,
             country TEXT,
             starred INTEGER NOT NULL DEFAULT 0,
             position INTEGER NOT NULL,
             UNIQUE (latitude, longitude)
         );
         PRAGMA user_version=6;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the adventures of the Routes tab, their tracks with the GPX file and the stats, and
/// their links. An adventure has at most one track of each kind.
fn migrate_to_v7(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE adventures (
             id INTEGER PRIMARY KEY,
             name TEXT NOT NULL,
             status TEXT NOT NULL CHECK (status IN ('planned', 'done')),
             start_date TEXT,
             end_date TEXT,
             region TEXT,
             notes TEXT NOT NULL DEFAULT '',
             post_notes TEXT NOT NULL DEFAULT '',
             outdooractive_url TEXT,
             map_layer TEXT NOT NULL DEFAULT 'opentopomap',
             list_id INTEGER REFERENCES lists(id) ON DELETE SET NULL,
             created_at TEXT NOT NULL,
             updated_at TEXT NOT NULL
         );
         CREATE TABLE tracks (
             id INTEGER PRIMARY KEY,
             adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
             kind TEXT NOT NULL CHECK (kind IN ('planned', 'tracked')),
             source TEXT NOT NULL CHECK (source IN ('brouter', 'outdooractive', 'other')),
             file_names TEXT NOT NULL,
             gpx BLOB NOT NULL,
             distance_m INTEGER NOT NULL,
             ascent_m INTEGER NOT NULL,
             descent_m INTEGER NOT NULL,
             min_ele_m INTEGER,
             max_ele_m INTEGER,
             total_s INTEGER,
             moving_s INTEGER,
             start_lat REAL NOT NULL,
             start_lon REAL NOT NULL,
             end_lat REAL NOT NULL,
             end_lon REAL NOT NULL,
             min_lat REAL NOT NULL,
             min_lon REAL NOT NULL,
             max_lat REAL NOT NULL,
             max_lon REAL NOT NULL,
             imported_at TEXT NOT NULL,
             UNIQUE (adventure_id, kind)
         );
         CREATE TABLE adventure_links (
             id INTEGER PRIMARY KEY,
             adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
             label TEXT NOT NULL DEFAULT '',
             url TEXT NOT NULL,
             position INTEGER NOT NULL
         );
         CREATE INDEX adventures_list_idx ON adventures(list_id);
         CREATE INDEX adventure_links_adventure_idx ON adventure_links(adventure_id);
         PRAGMA user_version=7;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the trips of the Transport tab: at most one outbound trip and one return trip per
/// adventure. `itinerary` holds the itinerary of Transitous as the received JSON.
fn migrate_to_v8(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE trips (
             id INTEGER PRIMARY KEY,
             adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
             direction TEXT NOT NULL CHECK (direction IN ('outbound', 'return')),
             origin TEXT NOT NULL,
             destination TEXT NOT NULL,
             departure TEXT NOT NULL,
             arrival TEXT NOT NULL,
             transfers INTEGER NOT NULL,
             itinerary TEXT NOT NULL,
             fetched_at TEXT NOT NULL,
             UNIQUE (adventure_id, direction)
         );
         PRAGMA user_version=8;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the protected areas along a track, one row per section, and the POIs of H7. A new
/// import of a track removes its rows through the cascade.
fn migrate_to_v9(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE areas (
             id INTEGER PRIMARY KEY,
             track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
             source TEXT NOT NULL CHECK (source IN ('bfn', 'osm')),
             class TEXT NOT NULL,
             name TEXT NOT NULL,
             from_m INTEGER NOT NULL,
             to_m INTEGER NOT NULL,
             fetched_at TEXT NOT NULL
         );
         CREATE TABLE pois (
             id INTEGER PRIMARY KEY,
             track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
             osm_id TEXT NOT NULL,
             category TEXT NOT NULL,
             name TEXT,
             latitude REAL NOT NULL,
             longitude REAL NOT NULL,
             at_m INTEGER NOT NULL,
             off_m INTEGER NOT NULL,
             opening_hours TEXT,
             fetched_at TEXT NOT NULL
         );
         CREATE INDEX areas_track_idx ON areas(track_id);
         CREATE INDEX pois_track_idx ON pois(track_id);
         PRAGMA user_version=9;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the id of each area at its source, so the header counts two areas with one name two
/// times. A row of version 9 gets an empty id, and the count falls back to the name.
fn migrate_to_v10(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE areas ADD COLUMN area_id TEXT NOT NULL DEFAULT '';
         PRAGMA user_version=10;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the mark of each source whose sections of a track are complete, so a failed source does
/// not make the next start ask the other source again. Version 10 stored only complete results,
/// so a track with a row in `areas` gets both marks. A mark of a source that the track does not
/// need does no harm. A track without a row gets no mark and fetches one time.
fn migrate_to_v11(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE area_fetches (
             track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
             source TEXT NOT NULL CHECK (source IN ('bfn', 'osm')),
             fetched_at TEXT NOT NULL,
             PRIMARY KEY (track_id, source)
         );
         INSERT INTO area_fetches (track_id, source, fetched_at)
             SELECT track_id, sources.source, MAX(fetched_at)
             FROM areas, (SELECT 'bfn' AS source UNION ALL SELECT 'osm') AS sources
             GROUP BY track_id, sources.source;
         PRAGMA user_version=11;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Makes a trip a transport that stands alone: the adventure and the direction become optional,
/// and the removal of an adventure keeps its transports without the link. A unique index keeps at
/// most one outbound and one return transport per adventure. SQLite changes no column constraint,
/// so the table gets a new copy, and every row of version 11 keeps its id and its link.
fn migrate_to_v12(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE trips_v12 (
             id INTEGER PRIMARY KEY,
             adventure_id INTEGER REFERENCES adventures(id) ON DELETE SET NULL,
             direction TEXT CHECK (direction IN ('outbound', 'return')),
             origin TEXT NOT NULL,
             destination TEXT NOT NULL,
             departure TEXT NOT NULL,
             arrival TEXT NOT NULL,
             transfers INTEGER NOT NULL,
             itinerary TEXT NOT NULL,
             fetched_at TEXT NOT NULL,
             CHECK (adventure_id IS NULL OR direction IS NOT NULL)
         );
         INSERT INTO trips_v12 (id, adventure_id, direction, origin, destination, departure,
                 arrival, transfers, itinerary, fetched_at)
             SELECT id, adventure_id, direction, origin, destination, departure, arrival,
                 transfers, itinerary, fetched_at
             FROM trips;
         DROP TABLE trips;
         ALTER TABLE trips_v12 RENAME TO trips;
         CREATE UNIQUE INDEX trips_attachment_idx ON trips(adventure_id, direction);
         PRAGMA user_version=12;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the mark `packed`, so the user checks off the rows of a list while packing, and the mark
/// `template` of a list. Every old row starts unpacked. Each list gets the mark of
/// `is_template_name`, the rule of a new list.
fn migrate_to_v13(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE rows ADD COLUMN packed INTEGER NOT NULL DEFAULT 0;
         ALTER TABLE lists ADD COLUMN template INTEGER NOT NULL DEFAULT 0;",
    )?;
    let names = transaction
        .prepare("SELECT id, name FROM lists")?
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, name) in names {
        transaction.execute(
            "UPDATE lists SET template = ?1 WHERE id = ?2",
            (is_template_name(&name), id),
        )?;
    }
    transaction.execute_batch("PRAGMA user_version=13;")?;
    transaction.commit()?;
    Ok(())
}

/// Adds the activity and the group of an adventure. An old adventure gets `bike` one time when
/// its name names a bike, or when its tracked track has an average moving speed above 12 km/h.
/// `rad` counts only at the start of a word (`Radtour`), so `Konrad` and `Paradise` stay `hike`.
/// Each other adventure stays `hike`. Nothing guesses `fastpack` or a group.
fn migrate_to_v14(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE adventures ADD COLUMN activity TEXT NOT NULL DEFAULT 'hike'
             CHECK (activity IN ('hike', 'bike', 'fastpack'));
         ALTER TABLE adventures ADD COLUMN group_trip INTEGER NOT NULL DEFAULT 0;
         UPDATE adventures SET activity = 'bike'
             WHERE name LIKE '%bike%' OR name LIKE '%gravel%' OR name LIKE '%cycling%'
                 OR name LIKE '%cycle%' OR name LIKE '%bikepacking%'
                 OR (' ' || lower(name)) GLOB '*[^a-z0-9]rad*'
                 OR id IN (SELECT adventure_id FROM tracks
                     WHERE kind = 'tracked' AND moving_s > 0
                         AND distance_m * 3.6 / moving_s > 12);
         PRAGMA user_version=14;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Makes the way there and the way back one transport. A new table holds the transports with
/// their adventure, and each trip belongs to one transport as its way there or its way back.
/// The outbound row and the return row of an adventure become one transport. A lone return row
/// becomes the way there of a one-way transport, and so does each row without an adventure.
/// Every trip keeps its id.
fn migrate_to_v15(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE transports (
             id INTEGER PRIMARY KEY,
             adventure_id INTEGER UNIQUE REFERENCES adventures(id) ON DELETE SET NULL
         );
         CREATE TABLE trips_v15 (
             id INTEGER PRIMARY KEY,
             transport_id INTEGER NOT NULL REFERENCES transports(id) ON DELETE CASCADE,
             direction TEXT NOT NULL CHECK (direction IN ('outbound', 'return')),
             origin TEXT NOT NULL,
             destination TEXT NOT NULL,
             departure TEXT NOT NULL,
             arrival TEXT NOT NULL,
             transfers INTEGER NOT NULL,
             itinerary TEXT NOT NULL,
             fetched_at TEXT NOT NULL,
             UNIQUE (transport_id, direction)
         );
         INSERT INTO transports (adventure_id)
             SELECT DISTINCT adventure_id FROM trips WHERE adventure_id IS NOT NULL
             ORDER BY adventure_id;
         INSERT INTO trips_v15 (id, transport_id, direction, origin, destination, departure,
                 arrival, transfers, itinerary, fetched_at)
             SELECT trip.id, transports.id,
                 CASE WHEN trip.direction = 'return' AND EXISTS (SELECT 1 FROM trips AS other
                         WHERE other.adventure_id = trip.adventure_id
                             AND other.direction = 'outbound')
                     THEN 'return' ELSE 'outbound' END,
                 trip.origin, trip.destination, trip.departure, trip.arrival, trip.transfers,
                 trip.itinerary, trip.fetched_at
             FROM trips AS trip JOIN transports ON transports.adventure_id = trip.adventure_id;",
    )?;
    let alone = transaction
        .prepare("SELECT id FROM trips WHERE adventure_id IS NULL ORDER BY id")?
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in alone {
        transaction.execute("INSERT INTO transports (adventure_id) VALUES (NULL)", [])?;
        transaction.execute(
            "INSERT INTO trips_v15 (id, transport_id, direction, origin, destination, departure,
                     arrival, transfers, itinerary, fetched_at)
                 SELECT id, ?2, 'outbound', origin, destination, departure, arrival, transfers,
                     itinerary, fetched_at
                 FROM trips WHERE id = ?1",
            (id, transaction.last_insert_rowid()),
        )?;
    }
    transaction.execute_batch(
        "DROP TABLE trips;
         ALTER TABLE trips_v15 RENAME TO trips;
         PRAGMA user_version=15;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the date ranges of an adventure in parts. Only an adventure with 2 or more ranges has
/// rows here. `adventures.start_date` and `end_date` keep the span of all ranges.
fn migrate_to_v16(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE adventure_parts (
             adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
             start_date TEXT NOT NULL,
             end_date TEXT NOT NULL,
             PRIMARY KEY (adventure_id, start_date)
         );
         PRAGMA user_version=16;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Removes the areas of the classes that glisr no longer fetches. Only the Nationalparke and the
/// Naturschutzgebiete of the BfN and the national parks and nature reserves of OSM stay.
fn migrate_to_v17(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "DELETE FROM areas WHERE class NOT IN
             ('nationalpark', 'naturschutzgebiet', 'national_park', 'nature_reserve');
         PRAGMA user_version=17;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the OSM tags of a POI that its popup shows, as a JSON object. The POIs of an older fetch
/// get them with the next fetch.
fn migrate_to_v18(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE pois ADD COLUMN tags TEXT;
         PRAGMA user_version=18;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the mark of each track whose POI fetch is complete, so a track with 0 POIs does not ask
/// Overpass again at each start. A track with a row in `pois` gets the mark, because only a
/// complete fetch writes rows.
fn migrate_to_v19(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE poi_fetches (
             track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
             fetched_at TEXT NOT NULL
         );
         INSERT INTO poi_fetches (track_id, fetched_at)
             SELECT track_id, MAX(fetched_at) FROM pois GROUP BY track_id;
         PRAGMA user_version=19;",
    )?;
    transaction.commit()?;
    Ok(())
}

/// Adds the connections before and after each saved way, as the JSON of Transitous. A way of an
/// older save has none.
fn migrate_to_v20(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "ALTER TABLE trips ADD COLUMN earlier TEXT;
         ALTER TABLE trips ADD COLUMN later TEXT;
         PRAGMA user_version=20;",
    )?;
    transaction.commit()?;
    Ok(())
}
