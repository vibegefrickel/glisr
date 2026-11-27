# glisr hub plan

This plan turns glisr into an outdoor planning hub. glisr gets four tabs: Weather, Routes,
Transport and Gear. The Weather tab is wettr, folded into glisr. The Routes tab lists the
adventures of the maintainer, each with a planned track and a tracked track. The Transport tab
holds the trips by train and tram to the start and back. The Gear tab is the glisr of
`PLAN.md`. The four tabs link to each other.

`PLAN.md` stays the plan of the Gear tab. Its milestones 0 to 7 are done. This file adds the
milestones H0 to H8.

## Handoff

- Date: 2026-11-27
- Commit: 3b1ea0d
- Done: H4 to H8, the decided items of the maintainer, and three review rounds. 30 commits since
  `89ca23d`, every one with a pre-review and a merge check. The final review found 10 issues,
  14 suggestions and 5 notes. The second round found 4 points, the third 1 issue. The agents
  fixed all of them.
- Done: 41 merges in the real database, from 104 to 63 adventures. The backup from before is
  `~/.local/share/glisr/glisr-backup-before-merge-2026-11-26.sqlite3`.
- Open (user): back up `glisr.sqlite3`, run `just install` and start glisr. The real database
  migrates from version 7 to 10. In the review, a copy of it migrated to version 9 without an
  error.
- Open (user): try H3 to H8 in Ghostty. No test asked a real service. Overpass answered 502 the
  whole day. When it answers, test the POIs and the areas abroad, and tune `QUERY_LIMIT`.
- Open (user): the `od` format of bahn.de comes from a forum. l.de has no format, so `ol` opens
  its planner. `opening_hours` shows raw: decide between an own parser and a deny exception for
  `chrono`.
- Open (user): send a request to tuilibr for a picture with a source crop, so that the map
  scrolls smoothly. Also open: the request about wettr, the short tabs and the Gear items of
  `PLAN.md`.
- Open (user): decide on the doubtful merges 24/57, 39 + 90, 27 and 28, and on the removal of
  the two backups.
- Open (agent): no milestone is open. The next step is a test of Overpass against the real
  service.
- Health: `just check` is green with 1487 tests. No worker is live.

## The workflow of the maintainer

1. The maintainer plans a route in brouter-web or on Outdooractive.
2. The maintainer looks at the protected areas on the BfN map. A night in a protected area is
   not allowed.
3. The maintainer looks for food, water and stations along the route, today in Google Maps.
4. The maintainer saves the route on Outdooractive and uses it on the phone outdoors.
5. The maintainer plans the trip to the start and back on bahn.de and l.de.
6. The maintainer records a track while outdoors, often one recording per day.
7. Both tracks go into glisr as GPX files: the planned track and the tracked track.
8. After the trip, the maintainer writes post-trip notes into the adventure.

The planned track and the tracked track differ. glisr keeps both and shows both on one map.
glisr replaces steps 2, 3 and 5 with its own data. It keeps links to the websites.

## Facts that the plan rests on

- The Outdooractive Data API needs a project key and an API key. The project managers of
  Outdooractive issue them. The API terms address businesses. The API returns only the
  published objects of a project, not the own tours of a user. glisr does not use the API.
- Outdooractive and BRouter export standard GPX 1.1. The maintainer exports both the planned
  tracks and the tracked tracks from these two services. glisr needs no FIT parser.
- BRouter has an HTTP API: `brouter.de/brouter?lonlats=<lon,lat|lon,lat>&profile=<p>&format=gpx`.
  Its GPX output has the elevation of each point. brouter.de is a hobby server.
- brouter-web takes the map position, the waypoints and the profile from the URL fragment. H5
  makes sure that the exact format is correct before the code uses it.
- The Open-Meteo Elevation API returns the elevation for a list of coordinates. It needs no key.
  One request takes up to 100 coordinates (the docs on 2026-11-25). The answer is
  `{"elevation": [...]}` in the order of the request.
- Open-Meteo forecasts reach 16 days ahead. wettr uses `forecast_days` from 1 to 16.
- OSM Standard serves `https://tile.openstreetmap.org/{z}/{x}/{y}.png`, one host without
  subdomains. The attribution is `© OpenStreetMap contributors`.
- The BKG serves basemap.de Web Raster grey at
  `https://sgx.geodatenzentrum.de/wmts_basemapde/tile/1.0.0/de_basemapde_web_raster_grau/default/GLOBAL_WEBMERCATOR/{z}/{y}/{x}.png`,
  with `{y}` before `{x}`. It covers Germany only and sends transparent tiles outside. The
  licence is CC BY 4.0. The terms ask for a visible source note and a note of the change:
  `© GeoBasis-DE / BKG (<year>) CC BY 4.0, modified` (read on 2026-11-26).
- CyclOSM serves `https://{a|b|c}.tile-cyclosm.openstreetmap.fr/cyclosm/{z}/{x}/{y}.png`.
  OpenStreetMap France runs it under the tile usage policy of the OSMF. The attribution is
  `© OpenStreetMap contributors · CyclOSM & OSM-FR`.
- The tile usage policy of the OSMF (read on 2026-11-26) applies to OSM Standard and CyclOSM.
  glisr asks basemap.de in the same way. An app sends a User-Agent that names it and no
  `no-cache` header. It honours `Cache-Control`, `Expires` and `ETag`. If a tile has none of
  them, the app keeps the tile 7 days at least. For an expired tile, the app asks again with
  `If-None-Match` or `If-Modified-Since`. A local cache makes sure that a repeat view downloads
  nothing. The policy allows no bulk download and no prefetch. The app fetches only the tiles of
  the box on the screen. The attribution shows on the map, not behind a key.
- The BfN serves the protected areas of Germany as OGC services:
  - WMS 1.3.0: `geodienste.bfn.de/ogc/wms/schutzgebiet`, with EPSG:3857.
  - WFS 2.0.0: `geodienste.bfn.de/ogc/wfs/schutzgebiet`, with EPSG:25832 by default.
  - The layers are Naturschutzgebiete, Nationalparke, Nationale Naturmonumente,
    Biosphaerenreservate with their zones, FFH-Gebiete, Vogelschutzgebiete,
    Landschaftsschutzgebiete and Naturparke.
  - The licence is the GeoNutzV. The attribution is "© Bundesamt für Naturschutz (BfN) <year>".
  - The BfN says that the data is not suitable for planning purposes. The legal borders are in
    the portals of the states.
- OSM marks protected areas with `boundary=protected_area` and `leisure=nature_reserve`. The
  Overpass API returns them and the POIs. An `around:<m>` filter with a list of coordinates
  selects a corridor along a line. H7 reads the usage policy of `overpass-api.de`.
- Transitous runs the MOTIS 2 API at `api.transitous.org/api/v1/plan`. It needs no key.
  - The conditions are an open source project, no commercial use and light use.
  - Every request needs a User-Agent with the app, the version and a contact. Transitous
    rejects generic User-Agents.
  - The app must show a link to `transitous.org/sources/`.
  - Other clients cite more than 720 route requests a day as heavy use.
- Transitous imports the DELFI GTFS feed of Germany. The LVB (l.de, Leipzig) publishes its
  timetable as GTFS on `opendata.leipzig.de`. One Transitous search covers the DB trip and the
  tram in Leipzig. H8 makes sure that the trams of Leipzig show in the results.
- wettr has the tokio loop with `Msg`, `reqwest` with rustls, the Open-Meteo client
  (`src/meteo/`), the Nominatim client (`src/geo/`) and the braille chart
  (`src/chart/braille.rs`). wettr uses tuilibr with the feature `pictures`.
- schnattr shows its network tabs as the first group of the status bar through
  `frame::draw_bar` with `current`. `H` and `L` change the tab. A tab that does not fit scrolls
  out, and the current tab always shows. Each tab remembers its selection. The TUI does not save
  the tab state.
- `tuilibr::terminal` reads the RGB values of the terminal palette at the start.
- Of the sibling apps, only wettr and glisr have keys to star and to move an entry. wettr uses
  `f`, `gj` and `gk`. glisr uses `s`, `J` and `K`. agendr uses `J` and `K` for the length of an
  event.

## Decisions

The maintainer made these decisions on 2026-11-21. They replace two decisions of `PLAN.md`:
"No tokio, no `Msg`" and "No pictures".

- **One app.** wettr folds into glisr. glisr gets the tokio loop with `Msg`, `reqwest` and the
  feature `pictures` of tuilibr from wettr. The wettr repository becomes an archive with a note
  in its README. The SQLite writes stay synchronous in the loop, before the next draw.
- **Tabs.** The tabs are Weather, Routes, Transport and Gear, in this order. They are the first
  group of the status bar, as in schnattr. `H` and `L` change the tab. A click on a tab selects
  it. Each tab has its own two panes and remembers its selection. glisr starts on the Weather
  tab.
- **Words.** An "adventure" is one entry of the Routes tab. A "track" is the GPX line of an
  adventure. An adventure has at most one "planned track" and at most one "tracked track". A
  "place" is one entry of the Weather tab, as in wettr. A "trip" is a journey by public
  transport. An "area" is a protected area. A "POI" is a point of interest along a track. The
  code uses `Adventure`, `Track`, `TrackKind`, `Place`, `Trip`, `Area` and `Poi`.
- **Status.** An adventure is `planned` or `done`. The import of a tracked track sets `done`.
  The user can also set `done` by hand, for a trip without a recording.
- **The places move into SQLite.** H0 adds the table `places`. H0 imported
  `~/.config/wettr/places.toml` one time. The import went away with wettr on 2026-11-26. A
  place keeps its `PlaceId` from the coordinates. With one store, the CLI and the TUI do not
  lose a place, and H4 can add a place in a transaction.
- **Weather keys.** The Weather tab takes the keys of glisr: `s` stars a place, `J` and `K` move
  it. The keys `f`, `gj` and `gk` of wettr go away.
- **Gaps in the forecast.** A `null` of Open-Meteo drops only its value. An hour or a day with
  a `null` drops out. A `null` in the current weather takes the value of the current hour or
  shows no value. A place without a new forecast keeps its old one, and the message row
  says `No new forecast for <place>: <reason>. The forecast stays as it was.` A place without
  an old forecast says `No forecast for <place>: <reason>.` (2026-11-27)
- **The tracks live in SQLite.** The GPX file of a track goes into a BLOB column. The SQLite
  file stays the only copy of the data. `glisr route export` writes the GPX file again. The TUI
  loads the BLOB only for the selected adventure.
- **GPX only.** The import reads GPX 1.1 through the crate `gpx`.
- **Several days, one track.** If an adventure has a tracked track, the import of a second
  tracked GPX file asks `y` to append it. The append adds the tracks of the file as new segments
  and sorts the segments by their first timestamp. The stats cover all segments. The header
  shows one day per segment. Without `y`, the import replaces nothing. The append skips each
  segment with the first timestamp of a stored segment. When the track has the file name, the
  append skips a segment without a time. If no segment is new, the import refuses the file. The
  question and the text after the save name the skipped and the added days. (2026-11-27)
- **Suggest a planned adventure.** The import of a tracked track without `--to` looks for a
  planned adventure. The match needs a planned start point within 5 km and a start date within
  3 days of the first timestamp. One match asks `y` to attach the track. No match or no `y`
  creates a new adventure.
- **Stats at the import.** The import calculates the stats of a track one time and stores them.
  The stats are the distance, the ascent, the descent, the lowest point and the highest point.
  The bounding box, the start point and the end point are also stats. A tracked track with
  timestamps also gets the total time and the moving time. Outdooractive is the reference for
  the climb (the decision of the maintainer on 2026-11-25). The climb takes the mean elevation
  within 200 m along the track, and then a change counts from 3 m. For the Outdooractive tour
  of the maintainer, this gives 3537 m up and 3666 m down, and Outdooractive shows 3576 m and
  3705 m. A raw threshold of 5 m gave 4299 m and 4429 m. The lowest point and the highest point
  use the raw elevations, and they match Outdooractive exactly. A step counts as moving
  from 1 km/h on. The total time and the moving time sum the segments, so a night does not
  count. A planned track has no times, because komoot writes invented times into it.
- **Missing elevation.** If a GPX file has no `ele`, the import asks the Open-Meteo Elevation
  API. The import writes the elevations into the stored GPX file and logs this.
- **The name of the start.** The import asks Nominatim one time for the closest name of the
  start point, as wettr does for a place. The adventure stores it as `region`.
- **The packing list link.** An adventure has an optional packing list (`adventures.list_id`).
  The link works in both directions from this one column. A list shows every adventure that
  links to it, because one packing list can serve several trips.
- **The Outdooractive link.** An adventure has an optional Outdooractive URL. It is the archive
  of the planned tour on the phone. glisr does not read data from it. The import takes the link
  from the `<link>` of an Outdooractive file, only an `http` or `https` page on
  `outdooractive.com` (the decision of the maintainer on 2026-11-26). The link of a planned
  file is the Outdooractive URL of the adventure. Each link also joins the links of the
  adventure as `Outdooractive planned` or `Outdooractive tracked`, one time per URL.
- **Map layers.** Three tile layers, in the order of `gm`: OSM Standard (the default),
  basemap.de grey (Germany only) and CyclOSM. The adventure stores its layer. The maintainer
  compared 12 styles on 2026-11-26 and removed OpenTopoMap. The stored key `opentopomap` reads
  as OSM Standard, and the trim of the tile cache erases its directory.
- **Map colours.** The planned track and the tracked track have two colours from the terminal
  palette, blue and red by default. The view of the right pane draws the selected track on top
  and the other track dim. Before the tracks draw, the render lowers the saturation of the
  tiles and blends them toward white, so the tracks stand out. The defaults are saturation 0.45
  and fade 0.35. The config keys `map.saturation` and `map.fade` change them.
- **Tile cache.** The cache has a cap of 500 MiB. Above the cap, glisr erases the tiles with the
  oldest access time. The config key `map.cache_mib` changes the cap. A failed touch of a cached
  tile keeps the tile. After a 403, 418 or 429, every layer of that server (the host without
  its subdomain) uses only its cache for 10 minutes. A picture asks for each tile one time.
  The tiles grow by at most 2 at zoom 17, so a very short track does not blur (2026-11-27).
- **Protected areas in Routes.** In Germany, the BfN is the source. The WMS gives the overlay of
  the map. The WFS gives the polygons for the sections of a track inside an area. Outside
  Germany, OSM through Overpass gives the polygons, and glisr draws them over the map itself.
  glisr asks Overpass only for a track with a point outside Germany. A simplified outline of
  Germany from Natural Earth (public domain) decides that (2026-11-27).
  glisr shows the class of each area. The maintainer decides where a night is allowed.
- **The "no night" mark.** Four classes get the mark: Naturschutzgebiet, Nationalpark,
  Nationales Naturmonument and the core zone of a Biosphaerenreservat. The map draws them in a
  strong colour, and the list shows a mark. The other classes show without a mark. The mark is
  no legal advice.
- **POIs in Routes.** Overpass gives the POIs in a corridor along the track, sorted by the km of
  the track. The default categories are supermarket, bakery, drinking water, water tap,
  cemetery, train station, shelter and trekking site. The config key `pois.categories` changes
  the list, and `pois.corridor_m` the corridor (1000 m, from 100 to 5000). The crate
  `opening-hours` needs `chrono`, and `cargo deny` rejects `chrono` (RUSTSEC-2026-0543). Thus
  glisr shows the tag `opening_hours` as OSM gives it, cut to 18 cells. glisr does not show
  `open` or `closed` (2026-11-27).
- **Offline data.** The areas, the POIs and the trips of an adventure go into SQLite. Outdoors,
  glisr shows them without a network. `r` fetches them again.
- **Transport.** glisr searches trips with Transitous and stores the picked trips in the
  adventure. A key opens bahn.de to book a ticket. Another key opens l.de.
- **Two trips per adventure.** An adventure has at most one outbound trip and one return trip.
  The outbound trip goes from home to the start point of the track. The return trip goes from
  the end point of the track to home.
- **Home.** Home is the first starred place of the Weather tab. If no place has a star, the
  search asks for a place.
- **Open keys.** `o` and a second letter open an external website: `ob` brouter-web, `oa`
  Outdooractive, `og` Google Maps, `od` bahn.de, `ol` l.de.

## Data model

Schema version 6 adds `places`. Schema version 7 adds `adventures`, `tracks` and
`adventure_links`. Schema version 8 adds `trips`. Schema version 9 adds `areas` and `pois`.
Schema version 10 adds `areas.area_id`. Every id is an `INTEGER PRIMARY KEY`.

```sql
CREATE TABLE places (                      -- schema v6
    id INTEGER PRIMARY KEY,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    name TEXT,
    country TEXT,
    starred INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL,
    UNIQUE (latitude, longitude)           -- rounded to 4 decimals, the PlaceId of wettr
);
CREATE TABLE adventures (                  -- schema v7
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('planned', 'done')),
    start_date TEXT,                       -- ISO date, optional
    end_date TEXT,                         -- ISO date, optional
    region TEXT,                           -- the closest name of the start, from Nominatim
    notes TEXT NOT NULL DEFAULT '',        -- before the trip
    post_notes TEXT NOT NULL DEFAULT '',   -- after the trip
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
    source TEXT NOT NULL,                  -- brouter, outdooractive, other (a CHECK)
    file_names TEXT NOT NULL,              -- the names of the imported files, one per line
    gpx BLOB NOT NULL,
    distance_m INTEGER NOT NULL,
    ascent_m INTEGER NOT NULL,
    descent_m INTEGER NOT NULL,
    min_ele_m INTEGER,
    max_ele_m INTEGER,
    total_s INTEGER,                       -- tracked tracks with timestamps only
    moving_s INTEGER,
    start_lat REAL NOT NULL, start_lon REAL NOT NULL,
    end_lat REAL NOT NULL, end_lon REAL NOT NULL,
    min_lat REAL NOT NULL, min_lon REAL NOT NULL,
    max_lat REAL NOT NULL, max_lon REAL NOT NULL,
    imported_at TEXT NOT NULL,
    UNIQUE (adventure_id, kind)
);
CREATE TABLE adventure_links (             -- as list_links
    id INTEGER PRIMARY KEY,
    adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
    label TEXT NOT NULL DEFAULT '',
    url TEXT NOT NULL,
    position INTEGER NOT NULL
);
CREATE TABLE areas (                       -- schema v9, one row per section of a track
    id INTEGER PRIMARY KEY,
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    source TEXT NOT NULL CHECK (source IN ('bfn', 'osm')),
    class TEXT NOT NULL,                   -- naturschutzgebiet, nationalpark, ...
    name TEXT NOT NULL,
    area_id TEXT NOT NULL DEFAULT '',      -- schema v10: the OSM id or the BfN id
    from_m INTEGER NOT NULL,               -- the section, in metres from the start
    to_m INTEGER NOT NULL,
    fetched_at TEXT NOT NULL
);
CREATE TABLE pois (
    id INTEGER PRIMARY KEY,
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    osm_id TEXT NOT NULL,                  -- node/123, way/456
    category TEXT NOT NULL,
    name TEXT,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    at_m INTEGER NOT NULL,                 -- the closest point of the track, from the start
    off_m INTEGER NOT NULL,                -- the distance from the track
    opening_hours TEXT,                    -- the OSM tag, as received
    fetched_at TEXT NOT NULL
);
CREATE TABLE trips (                       -- schema v8
    id INTEGER PRIMARY KEY,
    adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
    direction TEXT NOT NULL CHECK (direction IN ('outbound', 'return')),
    origin TEXT NOT NULL,
    destination TEXT NOT NULL,
    departure TEXT NOT NULL,               -- RFC 3339
    arrival TEXT NOT NULL,
    transfers INTEGER NOT NULL,
    itinerary TEXT NOT NULL,               -- the itinerary of Transitous, as received JSON
    fetched_at TEXT NOT NULL,
    UNIQUE (adventure_id, direction)
);
```

## Files

```
~/.config/glisr/config.toml          layout, forecast_days, pictures, map, routes, pois
~/.local/share/glisr/glisr.sqlite3   the closet, the lists, the places, the adventures
~/.cache/glisr/forecast/             the last forecast of each place, <id>.json
~/.cache/glisr/tiles/<layer>/        the map tiles and the BfN overlay, <z>/<x>/<y>.png
~/.local/state/glisr/glisr.log       the log, capped at 10 MiB
```

H0 moved `~/.cache/wettr/forecast/` to `~/.cache/glisr/forecast/` one time, and the keys
`forecast_days` and `pictures` of the wettr config into the glisr config. wettr is gone, so
glisr has no code for this move now.

## The screen of the Routes tab

The adventure `Rennsteig, May 2026` is selected. The right pane shows both tracks.

```
 Planned                      2 ⎸ Rennsteig, May 2026                                 done
   Frankenweg · 14 Jun          ⎸ 18–20 May 2026 · Hörschel · gear: Rennsteig light 5310 g
   Kelten II · no date          ⎸ planned 169.3 km ↑3420 m ↓3180 m · 2 areas, 6.1 km
────────────────────────────────⎸ tracked 174.8 km ↑3611 m ↓3390 m · 41:20 h, moving 33:05 h
 Done                        11 ⎸ train out 06:12 Leipzig Hbf · back 16:48 Blankenstein
 ▸ Rennsteig, May 2026          ⎸ ━ planned  ━ tracked  ▒ protected        Tab: both ▸
   174.8 km · ↑3611 m · 3 days  ⎸┌──────────────────────────────────────────────────────────┐
   Kelten, April 2026           ⎸│                                                          │
   62.1 km · ↑980 m · 3 days    ⎸│      the map with both tracks and the BfN overlay        │
                                ⎸│                                                          │
                                ⎸└──────────────────────────────────────────────────────────┘
                                ⎸ © OpenStreetMap contributors · © BfN 2025
                                ⎸ ⣀⣠⣤⣶⣿⣷⣦⣤⣀⣀⣠⣤⣴⣶⣿⣿⣷⣦⣄⣀  the elevation profile, braille
                                ⎸ Protected areas
                                ⎸   km  41.2– 44.0  NSG  Schwarzatal
                                ⎸   km 102.7–106.0  NP   Hainich
                                ⎸ Along the track
                                ⎸   km  12.4  water tap   Friedhof Ruhla           80 m off
                                ⎸   km  38.9  supermarket Rewe Brotterode   open  400 m off
                                ⎸ Notes · Post-trip notes · Links
 glisr                           Weather  Routes  Transport  Gear                    20:14
 ob brouter-web · oa outdooractive · gm layer · gw weather · gt transport · ? help
```

- **Left pane.** Two groups with a heading each. `Planned` comes first, sorted by the start
  date, the earliest first, then the adventures without a date. `Done` follows under a rule,
  sorted by the start date, the latest first. Row 1 shows the name. Row 2 shows the distance,
  the ascent and the days of a done adventure, or the date of a planned one. The pill shows the
  number of adventures in a group. `/` filters both groups.
- **Header.** Row 1: the name and the status. Row 2: the dates, the region and the packing
  list with its base weight. Then one row of stats per track, with the protected sections of
  the track. Then the departures of the two trips. Then the legend and the view of `Tab`.
- **`Tab`.** It works in both panes (the decision of the maintainer on 2026-11-26), because the
  map shows beside the list. It cycles the view: both, planned, tracked, then both again. The
  view selects the track that the map draws on top. The elevation profile, the areas and the
  POIs also use the track of the view. If a tracked track exists, the view "both" uses it. A
  view without its track shows a note. The view "both" is the default. When the selected
  adventure changes, the view goes back to "both" (the decision of the maintainer on
  2026-11-27). `Tab` changes the view of the current adventure only.
- **`M`.** In the list, `M` marks the selected adventure with `» ` and shows the mode `MERGE`.
  `j` and `k` pick the target, and Enter asks in the message row. If both have a planned track,
  `y` keeps the one of the target and `o` the other one. The merge is the one of
  `glisr route merge`.
- **Map.** The box below the header. Its height is about two thirds of the pane, and the part
  below keeps at least 6 rows. The header, the map and the sections scroll as one column, and
  the map scrolls as one unit. The tile map and the braille map put the tracks at the same
  place, with one cell of padding (2026-11-27). A short pane drops the map before it drops the
  header. `ga` toggles the overlay of the protected areas.
- **Below the map.** The attribution, the elevation profile, the protected areas, the POIs, the
  notes, the post-trip notes and the links. When the right pane has the focus, `j` and `k` move
  the cursor in this part. Since H5, the cursor stops on the headings `Notes`, `Post-trip notes`
  and `Links` and on each link. H6 and H7 add the areas and the POIs as stops. `Ctrl-d`,
  `Ctrl-u` and the wheel scroll the lines and do not move the cursor. The header and the map
  stay. On a POI, `Enter` centres the map on the POI, and `og` opens it in Google Maps.

## The screen of the Transport tab

- **Left pane.** The same two groups as in Routes. Row 2 shows the departure of the outbound
  trip, or `no trip`.
- **Right pane.** Two boxes: the outbound trip and the return trip. Each box shows the
  departure, the arrival, the transfers and one row per leg. The row of a leg shows the time,
  the line, the stop of the start, the stop of the end and the platform. A walk shows its
  minutes.
- **Search.** `f` searches the trip of the box under the cursor. The prompt asks for the time:
  `d 7:00` departs at 7:00, `a 10:00` arrives by 10:00. The date is the start date of the
  adventure for the outbound trip and the end date for the return trip. The results open in
  the picker of `PLAN.md`. Enter stores the trip and replaces the old trip of that direction.
- **Attribution.** The bar of the tab shows `transitous.org/sources`.

## Keys

The keys of `PLAN.md` stay where they make sense. `g` holds the views and the jumps to the
other tabs. `o` holds the external websites.

| Key | Where | What |
|---|---|---|
| `H` `L` | all tabs | the previous or the next tab |
| `s` `J` `K` | Weather | stars a place, moves it one step |
| `Tab` | Routes, both panes | the next view: both, planned, tracked |
| `Tab` | Transport, the right pane | the other box: outbound, return |
| `j` `k` | Routes, the right pane | the cursor in the part below the map |
| `gm` | Routes | the next tile layer |
| `ga` | Routes | toggles the overlay of the protected areas |
| `gp` | Routes, Transport | opens the packing list of the adventure in the Gear tab |
| `gw` | Routes | opens the start point of the adventure in the Weather tab |
| `gt` | Routes | opens the adventure in the Transport tab |
| `gr` | Transport, a list in Gear | opens the adventure in the Routes tab. From a list with several adventures, it opens a picker. In Gear, it also works on a row of the lists table. Enter on an adventure line of the details opens it too |
| `M` | Routes, the list | merges the selected adventure into another: `j` `k` pick, Enter asks, `y` or `o` answers, Esc cancels |
| `p` | Routes | the list picker for the packing list of the adventure |
| `a` | Routes | a name prompt for a new adventure |
| `R` | Routes | renames the adventure |
| `d` | Routes | a prompt for the dates: `18.5.2026` or `18.5.2026-20.5.2026` |
| `e` | Routes | the draft of the notes. In the view "tracked", the draft of the post-trip notes |
| `D` | Routes | toggles `planned` and `done` |
| `i` | Routes | a path prompt for a GPX file. The view selects the kind. The view "both" asks for it: `p` or `t`, Esc cancels. A question of the import waits for `y` or `n` |
| `r` | Routes | fetches the areas and the POIs of the track again |
| `f` | Transport | searches the trip of the box under the cursor |
| `x` | Routes | removes the adventure after `y`. In the view "planned" or "tracked", removes only that track after `y` |
| `x` | Transport | removes the trip of the box under the cursor after `y` |
| `ob` | Routes | opens brouter-web at the whole track. Without a track, a prompt for a place name or coordinates |
| `oA` | Routes | the prompt with the stored Outdooractive URL. Enter stores a new URL. The empty text removes it |
| `oa` | Routes | opens the Outdooractive URL. Without a URL, a prompt for it |
| `og` | Routes, a POI | opens the POI in Google Maps |
| `Enter` | Routes, a POI | centres the map on the POI. Esc, `Tab` or another adventure shows the whole track |
| `od` | Transport | opens bahn.de with the trip under the cursor |
| `ol` | Transport | opens the trip planner of l.de |

## Milestones

Each milestone ends with `just check` green and a coverage report of the changed files. A pure
module reaches 90 % line coverage. The milestone that needs a crate adds it to `Cargo.toml`.

### H0: the tabs and the Weather tab

Status: done on 2026-11-21, except the request to tuilibr. glisr used the feature `pictures` of
tuilibr already, and `NoPictures` did not exist anymore. The code of wettr is in `src/tui/weather/`
and `src/tui/session/weather/`. The place edits save the whole list of places in one transaction.
A place that `glisr weather add` wrote while the TUI ran stays in the list, and the TUI shows it.
On 2026-11-26, after the maintainer deleted wettr, the one-time import of its places, its cache
and its config keys went away. The migration to version 6 still creates the table `places`.

- Move the tokio loop with `Msg` from wettr into glisr. The SQLite writes stay synchronous.
- Turn on the feature `pictures` of tuilibr. `NoPictures` goes away.
- Move `src/meteo/`, `src/geo/`, `src/chart/braille.rs` and the weather drawing of wettr into
  glisr, with their tests.
- Add the four tabs to the status bar as in schnattr. glisr starts on the Weather tab. The
  Weather tab shows the TUI of wettr. The Gear tab shows the TUI of `PLAN.md`. Routes and
  Transport show an empty pane.
- Add the schema version 6 with `places`. Import `~/.config/wettr/places.toml` one time. Move
  the forecast cache one time. Merge the wettr config keys.
- Change the weather keys to `s`, `J` and `K`.
- Move `wettr add` and the other CLI commands of wettr under `glisr weather`.
- Add a note to the wettr README. Remove wettr from `apps` and `lints-allow.toml` in tuilibr,
  as a request to tuilibr.

### H1: the adventures and the GPX import

Status: done on 2026-11-25. The code is in `src/tracks/`, `src/store/adventures.rs` and
`src/model/route.rs`. The crate `geo` has no default features. H1 has no command that sets the
dates of a planned adventure, so the match of a tracked track works only after H5 adds `d`.
A second planned file for one adventure asks `y` and replaces the first. The crate `gpx` drops
the `<extensions>` of a file. If the import fills no elevations and appends no segments, it
keeps the original bytes. After H1, `glisr route merge <from> <into>` joins two
adventures in one transaction (`src/tracks/merge/`, `Store::merge_adventures`), because the
first import made one adventure per file. H5 adds the key `M` for it.

- Add the schema version 7 with `adventures`, `tracks` and `adventure_links`.
- Add the crates `gpx` and `geo`.
- Add `glisr route import <file.gpx> --planned|--tracked [--to <adventure>] [--name NAME]`.
  - Without `--to`, a planned track creates an adventure.
  - Without `--to`, a tracked track looks for a planned adventure first.
  - The name is `--name`, else the GPX name, else the file stem.
  - A second tracked file asks `y` to append its segments.
  - The report on stdout names the adventure and the stats.
- Add `glisr route export <adventure> --planned|--tracked [--out FILE]` and `glisr route list`.
- Calculate the stats in a pure module (`src/tracks/stats.rs`). Test it with invented GPX
  fixtures: with and without `ele`, with and without timestamps, with several segments.
- Fill a missing `ele` from the Open-Meteo Elevation API. Ask Nominatim for the region.
- A test imports a fixture, exports it and compares the points.

### H2: the Routes tab, read only, no tiles

Status: done on 2026-11-25. The code is in `src/tui/routes/`, `src/tui/session/routes/`,
`src/chart/track.rs`, `src/chart/profile.rs` and `src/tracks/shape.rs`. The session loads the GPX
files of the selected adventure in `spawn_blocking`, one task at a time, and the task sends
`Msg::ShapesLoaded`. While the task runs, the tab shows `Loading the tracks…`. A file that does
not load shows its error. The cache keeps the shapes of the last 8 selected adventures. The map
uses Web Mercator with one scale on both axes and one box around both tracks. The view "both"
draws both tracks in their colours, and the other views draw the other track dim. The heading of
the profile takes the heights from the stats, because the samples of the curve can miss a peak. A
planned entry shows its date and the distance of its planned track. `j` and `k` scrolled the part
below the map until H5 added the cursor. The tab reads the adventures at the start, as the Gear
tab reads the lists.

- Add the left pane with the two groups.
- Add the right pane with the header, the views of `Tab` and the part below the map.
- Draw the tracks as braille in the map box, with the two colours. This is also the fallback of
  H3 for a terminal without Kitty graphics and for a missing network.
- Draw the elevation profile with `chart/braille.rs`.
- Show the notes, the post-trip notes and the links.

### H3: the tile map

Status: done on 2026-11-26. The code is in `src/map/`, `src/tui/routes/app/map.rs`,
`src/tui/routes/draw/map.rs` and `src/tui/session/routes/map.rs`. The picture store holds one map
picture, and a new map replaces it. One task runs at a time. It fetches the tiles of the box, draws
the picture, sends `Msg::MapRendered`, then trims the cache. A missing tile leaves a plain gap. A
picture with no tile keeps the braille map with the error under the box. A failed picture and a
picture with gaps load again after 60 s. An answer without the PNG signature does not go into the
cache. An `Expires` that does not parse means "already expired". On a dense screen (a cell
height of 28 px or more), the picture takes half the pixels. On a narrow row, the attribution
takes a shorter form, and the names and the license stay. The map picture does not dim with the
inactive pane. The config key `map` had only `cache_mib` at this step. `map.saturation` and
`map.fade` came on 2026-11-26. The maintainer must still run the map one time in Ghostty against
the real servers.

- Read the tile policies of the servers. Write the facts into this file. (Since 2026-11-26:
  OSM Standard, basemap.de grey and CyclOSM, with the softened tiles.)
- Calculate the pixel size of the map box from the cell size of the terminal.
- Fit the bounding box of both tracks into the box, with a margin, in Web Mercator. Pick the
  highest zoom level that fits, at most 17.
- Fetch the missing tiles as a tokio task, with a User-Agent that names glisr. Keep each tile in
  `~/.cache/glisr/tiles/`. A tile from the cache needs no request.
- When the cache grows above the cap, erase the tiles with the oldest access time.
- Stitch the tiles with `image`. Draw the two tracks with anti-aliasing, the selected track on
  top. Mark the start and the end. `tiny-skia` is the candidate crate for the lines.
- Show the image through the Kitty layer of tuilibr. Until the tiles arrive, show the braille
  map of H2.
- Add `gm` and the config key `map` with the two layers, the two colours and the cap.
- Show the attribution line below the map.

### H4: the links between the tabs

Status: done on 2026-11-26. The code is in `src/tui/links.rs` (the request `Navigate`),
`src/tui/picker.rs` (the picker of Gear and Routes), `src/tui/routes/app/links.rs`,
`src/tui/gear/app/routes.rs` and `src/tui/weather/app/open.rs`. A tab asks the loop for
another tab through `take_navigation()`. The loop shares the packing lists and the linked
adventures at each tab change. Decisions of the work:

- The last choice of the picker of `p`, `No packing list`, removes the link.
- A link to a list that the Gear tab removed counts as no link.
- In the Gear details, Enter on an adventure line opens it, and `gr` on such a line takes it.
  `gr` on a row of the lists table takes that list.
- `gw` takes the start of the planned track first. A start without a region gets its name from
  Nominatim. The scroll to the start day waits for the forecast of a new place.

- `p` links a packing list to the adventure through the picker of `PLAN.md`.
- The header shows the packing list with its base weight. `gp` opens it in the Gear tab.
- The details of a list in the Gear tab get a section `Routes` with the linked adventures.
  `gr` opens one in the Routes tab.
- `gw` looks for a place with the `PlaceId` of the start point. If no place exists, `gw` adds
  one with the region of the adventure as its name. Then glisr changes to the Weather tab and
  selects the place.
- If the forecast includes the start date of a planned adventure, scroll the Weather tab to
  that date.

### H5: the edits and the planning links

Status: done on 2026-11-26, by two workers. The code is in `src/store/adventure_edits.rs`,
`src/tracks/brouter.rs`, `src/tracks/import/`, `src/tui/web.rs`, `src/tui/routes/dates.rs`,
`src/tui/routes/path.rs`, `src/tui/routes/app/` (`dialog.rs`, `details.rs`, `edits.rs`,
`editor.rs`, `import.rs`) and `src/tui/session/routes/` (`edit.rs`, `editor.rs`, `import.rs`).
Decisions of the work:

- `i` imports only into the selected adventure. The suggestion of a planned adventure stays a
  feature of the CLI. The path takes `~`, quotes and backslashes, as Finder pastes it.
- A network failure does not stop `i`, as in the CLI. The track saves without the missing
  elevations or the region, and the message row adds the note of Open-Meteo.
- A question of `i` that another key closes opens again. The save refuses a track that a
  removal or a merge changed during the import.
- `oa` stores the URL and adds the link `Outdooractive planned`, one time per URL.

- On the heading `Links` and on a link, `a` `e` `x` `J` `K` and Enter work on the links. On the
  heading, only `a` acts, so a stray `x` there cannot remove the adventure. On every other line
  and in the list, the adventure keys work. `R`, `d`, `D`, `oa` and `ob` work on every line.
- `e` on the heading `Notes` drafts the notes, and on `Post-trip notes` the post-trip notes. In
  the list, the view decides: "tracked" drafts the post-trip notes.
- `d`: one day stores the same start and end date. A reversed range is an error, because one of
  the two dates can hold a typo. A year needs 4 digits. The empty text removes the dates.
- `D` writes at once, without a question. After a removal, the cursor stays on the same row.
- `ob` uses the format of brouter-web, read in its source on 2026-11-26:
  `https://brouter.de/brouter-web/#map=<zoom>/<lat>/<lon>/standard&lonlats=<lon>,<lat>;<lon>,<lat>&profile=<profile>`.
  The planned track gives the start and the end. Without it, the tracked track gives the start.
  The zoom fits the box of the track into 1280×800 px less 10 % on each side, from 5 to 17.
  The centre is the middle of the box. One point gives zoom 12 and no `lonlats`. Without a
  track, the prompt takes a place name (the Open-Meteo search, the hits in the picker) or
  coordinates. The profile is the config key `routes.brouter_profile`.
- `oA` opens the prompt with the stored Outdooractive URL. Enter stores a new URL and adds its
  link. The empty text removes the URL, and the old links stay.
- An unknown map layer key reads as OSM Standard with a warning, so an older build never stops
  the load of the adventures. When the row has room, the Routes hints name `p` and `g p`.

- Add the prompts and the drafts of the keys table: `a`, `R`, `d`, `e`, `D`, `x`.
- Add `i`, the GPX import in the TUI. It uses the code of H1 and reloads the adventure.
- Add `oa` and the prompt for the Outdooractive URL.
- Add `ob`. It opens brouter-web with the start point and the end point of the planned track.
  Without a planned track, it opens brouter-web at a place that the user picks. The profile
  comes from the config, `hiking-mountain` by default. Make sure that the URL format of
  brouter-web is correct first.
- Add the links of an adventure with the keys of the list links in `PLAN.md`.

### H6: the protected areas

Status: done on 2026-11-27. The code is in `src/areas/`, `src/store/areas.rs`,
`src/model/area.rs`, `src/tui/routes/app/areas.rs` and `src/tui/session/routes/areas.rs`.
Schema version 9 adds `areas` and `pois`, because H8 merged first with version 8.

Fixes of the final review (2026-11-27): schema version 10 adds `areas.area_id`, the OSM id or
the BfN id (`BFN_ID`, then `GmlID`, then the feature id). The header counts the areas by it. A
failed layer, a failed service or a `remark` of Overpass gives a partial result. A partial
result stores nothing, keeps the stored areas and shows the note. A BfN feature that does not
read drops alone. The braille map cuts the sections from the metres of the shape, one time.

The orchestrator made sure of the BfN services on 2026-11-27 with 6 requests:

- WFS `geodienste.bfn.de/ogc/wfs/schutzgebiet`: the type names are `schutzgebiet:` plus the
  layer names of the WMS. `OUTPUTFORMAT=GEOJSON` with `SRSNAME=urn:ogc:def:crs:EPSG::4326`
  works, although the capabilities list only EPSG:25832. The bounding box takes lat,lon, the
  GeoJSON gives lon,lat. The name is `NAME`. The zone of a biosphere reserve is `ZONIERUNG`:
  `Kernzone`, `Pflegezone` or `Entwicklungszone`.
- WMS 1.3.0 `geodienste.bfn.de/ogc/wms/schutzgebiet`: the layers `Nationalparke`,
  `Naturschutzgebiete`, `Nationale_Naturmonumente`, `Biosphaerenreservate`,
  `Biosphaerenreservate_Zonierung`, `Fauna_Flora_Habitat_Gebiete`, `Vogelschutzgebiete`,
  `Landschaftsschutzgebiete`, `Naturparke`. EPSG:3857 and a transparent PNG work.
- The BfN was under maintenance for some hours on 2026-11-27. Overpass answered 502 (at
  capacity) the whole day, so the tests ran the Overpass code only against the test server.

- Add the schema version 9 with `areas` and `pois` (H8 took version 8).
- Ask the BfN WFS for the areas in the bounding box of the track. Ask for EPSG:4326 and for
  GeoJSON. If the server refuses one of them, write the fact into this file and pick a crate.
- Calculate the sections of the track inside each area in a pure module
  (`src/areas/sections.rs`). Store them in `areas`.
- Outside Germany, ask Overpass for `boundary=protected_area` and `leisure=nature_reserve`.
- Fetch the WMS overlay for the box of the map in EPSG:3857 as a transparent PNG. Lay it over
  the tiles. Keep it in the tile cache.
- Add the section `Protected areas` below the map, the stats row of the header and `ga`.
- Show the attribution of the BfN with the year of the data.

### H7: the POIs along the track

Status: done on 2026-11-27. The code is in `src/pois/`, `src/store/pois.rs`,
`src/model/poi.rs`, `src/tui/routes/app/pois.rs`, `src/tui/routes/app/fetches.rs`,
`src/tui/routes/draw/pois.rs` and `src/tui/session/routes/pois.rs`. `Enter` on a POI centres
the map on it. The first Esc, `Tab` or another adventure shows the whole track again, and the
second Esc moves to the list. Overpass answered 502 the whole day, so the tests ran the query
only against the test server. Facts of the work:

**The query.**

- The query is `[out:json][timeout:60];(nwr["shop"~"^(supermarket|bakery)$"](around:R,<line>);nwr[…](around:R,<line>);…);out center;`.
- Each tag statement carries its own `around`, so Overpass looks only into the corridor (the
  decision of the orchestrator on 2026-11-27).
- glisr groups the tags by key. The default categories give six statements.
- A way or a relation, for example a cemetery, gives its centre.

**The limit: 32 KiB of the form-encoded query** (since the fixes of the final review).

- glisr sends the query as the form field `data` of a POST request, for the areas and the POIs.
- With the default categories, a line keeps about 300 points. Each segment of the track gets
  its own `around` in each tag statement, so the gap between two days is no corridor. A segment
  that starts closer than the corridor to the end of the one before joins it. If the separate
  lines do not fit the limit, one joined line is the fallback.
- The first version sent a GET parameter with a limit of 7000 bytes and kept 35 to 55 points.

**The simplification.**

- glisr uses Visvalingam-Whyatt of `geo` (`SimplifyVwIdx`) in a plane in metres.
- The tolerance starts at 10 m and grows by √2 until the query fits, in 40 steps at most.
- The radius of `around` is the corridor + 1.05 × the largest distance of a track point from
  the simplified line + 5 m (for the rounding).
- `along` then measures the exact distance from the full track and drops a POI outside the
  corridor.
- glisr does not use Douglas-Peucker of `geo`. It recurses, and it overflowed the stack in a test
  with a zigzag of 4000 points.

**The mapping of the categories to the OSM tags:**

| Category | OSM tags |
|---|---|
| supermarket | `shop=supermarket` |
| bakery | `shop=bakery` |
| drinking_water | `amenity=drinking_water` |
| water_tap | `man_made=water_tap`, `amenity=water_point` |
| cemetery | `landuse=cemetery`, `amenity=grave_yard` |
| train_station | `railway=station`, `railway=halt` |
| shelter | `amenity=shelter` without `shelter_type=public_transport`, `tourism=wilderness_hut` |
| trekking_site | `tourism=camp_site` with `backcountry=yes` or `camp_site=basic` |

If an element matches more than one category, the first category of the config gets it.

**The usage policy of Overpass.**

- `areas::overpass::ask` holds one static slot. One Overpass request of the areas or of the POIs
  runs at a time.
- The timeout is 90 s on the client and 60 s in the query.
- After 429 or 504, `ask` waits 15 s, then 45 s, then the status is the error.
- A failed fetch and an answer with a `remark` (a query that stopped early) keep the stored POIs
  and show the error or the note.

**`opening-hours` is not usable.**

- The crate gets maintenance: version 2.1.6 came out on 2026-11-14. Its licence is MIT OR
  Apache-2.0.
- It needs `chrono`. `cargo deny` rejects `chrono` as unmaintained (RUSTSEC-2026-0543, all
  versions, no safe upgrade).
- It also adds 6 crates on macOS.
- Thus glisr shows the raw tag, with the spaces joined, cut to 18 cells with `…`. It does this
  also without a start date. The orchestrator accepted this, and the decision is open for the
  maintainer.

**Other facts.**

- Google Maps: the official Maps URLs page shows
  `https://www.google.com/maps/search/?api=1&query=47.5951518%2C-122.3316393`. glisr writes 6
  decimals and the comma as `%2C`.
- `Enter` on a POI: the map shows the box of ±1.5 km around the POI, through the shared fit of
  `chart::fit`. The normal view keeps the fit of the tracks.
- After a reload of the areas or the POIs and after `Tab`, the cursor below the map keeps its
  line. On a POI, the cursor keeps the POI by its OSM id.

- Simplify the track with `geo` until the Overpass query stays short.
- Ask Overpass for the categories of `pois.categories` with `around:<m>` along the track. The
  corridor is 1 km by default.
- Calculate the km and the distance from the track of each POI. Store them in `pois`.
- Add the section `Along the track` below the map. Show `open` or `closed` on the start date
  from the tag `opening_hours`.
- Add `Enter` and `og` on a POI.

### H8: the Transport tab

Status: done on 2026-11-27. The departures in the Routes header and `gt` came with the worker
`routes-polish` after H6. The header row reads `out <day> <time> <origin> · back <day> <time>
<origin>`. `gt` to another adventure closes an open prompt of `f`. The code is in
`src/transit/`, `src/store/trips.rs`, `src/model/trip.rs`, `src/tui/transport/` and
`src/tui/session/transport/`. Schema version 8 adds `trips`, because H8 merged before H6. Decisions
of the work:

- If no place has a star, the prompt for home takes the name of a place of the Weather tab or
  `lat, lon`. glisr does not store the typed home.
- `Tab` changes the box in both panes. In the right pane, `j` selects the return box and `k`
  the outbound box.
- The prompt of `f` starts with the departure of the stored trip, else `d 7:00` (outbound) or
  `d 15:00` (return). A search needs a track and the date of the box. One search runs at a time.
- Results that arrive while a question or the help is open wait until it closes.
- `gp` opens the packing list in Gear. The trips load again at each tab change.
- `od` uses a format of bahn.de that comes from a forum and a third-party page, not from
  official docs. l.de answers an automated read with 403 and has no known format for a
  prefilled trip, so `ol` opens its trip planner page.

Fixes of the final review (2026-11-27): a merge moves the trips of `from` into the missing
directions of `into`. An itinerary that does not read drops out with a warning. If no
itinerary reads, the search fails. The picker title names the direction and the adventure.
While a picker or a question is open, `gt` keeps the cursor on its adventure.

Facts of the work (2026-11-27):

Transitous, tested on 2026-11-27 with 5 requests by hand and the User-Agent
`glisr/0.1.0 (https://github.com/vibegefrickel/glisr)`:

- `GET https://api.transitous.org/api/v1/plan` takes `fromPlace=<lat>,<lon>`,
  `toPlace=<lat>,<lon>`, `time=<RFC 3339>` (an offset such as `+01:00` works) and
  `arriveBy=true|false`.
- The answer has `itineraries`. An itinerary has `startTime`, `endTime`, `duration`, `transfers`
  and `legs`. A leg has `mode` (`WALK`, `TRAM`, `BUS`, `REGIONAL_RAIL`, `HIGHSPEED_RAIL` and
  others), `from` and `to` (`name`, `lat`, `lon`, `track`, `description`), `startTime`,
  `endTime`, `displayName`, `routeShortName`, `headsign` and `agencyName`. The times are UTC.
  The place of the search is `START` or `END`.
- The DELFI feed has no `track` for most stations. The bay of a bus or a tram is in
  `description`, for example `Steig 02` or `Eisenach, ZOB Steig 3B`. glisr shows `track`, else
  the description without the stop name.
- The LVB shows in the results: Leipzig Hbf (51.3455, 12.3821) to Connewitzer Kreuz gives tram
  11 of the `Leipziger Verkehrsbetriebe` from `Leipzig, Hauptbahnhof (Tram/Bus)`.
- The default walk at each end is 15 minutes. A trail start near Hörschel gave no result. With
  `maxPostTransitTime=1800` it gave 6 itineraries. glisr sends `maxPreTransitTime=1800` and
  `maxPostTransitTime=1800`.
- One itinerary as JSON has 50 to 100 KB, because of `legGeometry`, `steps`,
  `intermediateStops` and `alternatives`. glisr stores it as received.
- An arrival search (`arriveBy=true`) can give night itineraries with a long wait.

bahn.de (a forum thread on ice-treff.de and an agent skill on browserless.io, not official
documentation):

- `https://www.bahn.de/buchung/fahrplan/suche#...` reads a prefilled search from the fragment.
  `soid=O%3D<name>` and `zoid=O%3D<name>` find the stations by name. `hd=<local date and time>`
  and `hza=D` search by the departure (`A` by the arrival).
- `od` sends `sts=true&so=<from>&zo=<to>&kl=2&r=13:16:KLASSENLOS:1&soid=O%3D<from>&zoid=O%3D<to>&sot=ST&zot=ST&hd=<YYYY-MM-DDTHH:MM:SS>&hza=D&ar=false&s=true&d=false&hz=%5B%5D&fm=false&bp=false`.
  The origin is the first train of the trip, and the destination is the end of the last train.
  If the trip has no train, the other rides count. Without a trip, `od` opens the empty search.
- I did not open the URL in a browser. The maintainer must make sure that bahn.de finds the
  DELFI names, for example `Leipzig Hbf`.

l.de:

- l.de answers an automated read with HTTP 403. I found no current format for a prefilled trip.
  A search result from 2016 shows `l.de/verkehrsbetriebe/fahrplan/5,2,<base64 of a PHP array>`.
  That format is old and not documented, so glisr does not use it.
- `ol` opens `https://www.l.de/verkehrsbetriebe/fahren/`, the page with the trip planner.

- Add the schema version 8 with `trips`.
- Add the Transitous client with the User-Agent of glisr and a contact.
- Make sure that the results include the trams and the buses of the LVB in Leipzig.
- Add the left pane, the two boxes, `Tab`, `f`, the picker of the results and `x`.
- Add the departures of the two trips to the header of the Routes tab. Add `gt` and `gr`.
- Add `od` and `ol`. Make sure that the URL formats of bahn.de and l.de are correct first. If
  a site has no format for a prefilled trip, the key opens its start page.
- Show the link to `transitous.org/sources` in the bar of the tab.

## Open questions

None. H1 and H7 test the values of the match and of the corridor with the real tracks of the
maintainer.
