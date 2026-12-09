# glisr hub plan

glisr is an outdoor planning hub with four tabs: Weather, Routes, Transport and Gear. The Weather
tab is wettr, folded into glisr. The Routes tab lists the adventures of the maintainer, each with
a planned track and a tracked track. The Transport tab holds the trips by train and tram to the
start and back. The Gear tab is the glisr of `PLAN.md`. The four tabs link to each other.

`PLAN.md` is the plan of the Gear tab. This file is the plan of the hub and the other three tabs.

## Handoff

- Date: 2026-12-09
- Commit: e54ac2d
- Done: the PDF sheets in every tab, the Waymarked Trails overlay, `cargo update` (`e54ac2d`).
- Done (uncommitted): the POIs that a trip shows (`facts::shows`, decision 18 of
  `SHEET-PLAN.md`): every water source, named shops, sights and stations, restaurants only on a
  group trip, shelters only on foot, and sights of a bike trip only with `wikipedia`. The store
  keeps every POI and filters at the load. A bike trip groups rows within 1000 m.
- Done (uncommitted), decisions 20 to 23: the packing list at 7 pt in one column, whole
  categories per page and `turn over →`. The profile is as wide as the map and 1.75× higher.
  The water gaps keep the last stretch and use 15 km on a bike trip, in aligned columns. When
  no stretch reaches the minimum, the longest stays. The POI dots are larger. Every row gives
  the distance from the track, and the number and km columns are narrow.
- Done (uncommitted): TopPlusOpen of the BKG as the third layer of `zm`, online with the tile
  cache, zoom 0 to 18. The sheet prints the layer of the adventure. Decision 24: long notes go
  on on pages of their own.
- Done (uncommitted): the connection before and after: three pages per search, `earlier` on
  top, and a saved way keeps the same connection before and after (schema v20). The `DT` and
  `abroad` marks, and `[transport]` with the BahnCard and the Deutschlandticket for `od`.
- Done (uncommitted): the match takes a recording whose first point is within 5 km of the
  planned line, not of its start. Thus a later day of a tour finds its plan.
- Open (agent): nothing planned. No worker is live.
- Open (user): commit. Print a sheet with TopPlusOpen. Open one `od` link in a browser.
- Health: `just check` passes (2270 tests, 3 skipped), without a warning.

## The workflow of the maintainer

1. The maintainer plans a route in brouter-web or on Outdooractive.
2. The maintainer looks at the protected areas on the BfN map. The rules forbid a night in a
   protected area.
3. The maintainer looks for food, water and stations along the route, today in Google Maps.
4. The maintainer saves the route on Outdooractive and uses it on the phone outdoors.
5. The maintainer plans the trip to the start and back on bahn.de and l.de.
6. The maintainer records a track while outdoors, often one recording per day.
7. Both tracks go into glisr as GPX files: the planned track and the tracked track.
8. After the trip, the maintainer writes post-trip notes into the adventure.

The planned track and the tracked track differ. glisr keeps both and shows both on one map.
glisr replaces steps 2, 3 and 5 with its own data. It keeps links to the websites.

## Facts that the plan rests on

### Routes and elevations

- The Outdooractive Data API needs a project key and an API key. The project managers of
  Outdooractive issue them. The API terms address businesses. The API returns only the
  published objects of a project, not the own tours of a user. glisr does not use the API.
- Outdooractive and BRouter export standard GPX 1.1. The maintainer exports both the planned
  tracks and the tracked tracks from these two services. glisr needs no FIT parser.
- BRouter has an HTTP API: `brouter.de/brouter?lonlats=<lon,lat|lon,lat>&profile=<p>&format=gpx`.
  Its GPX output has the elevation of each point. brouter.de is a hobby server.
- brouter-web reads the map position, the waypoints and the profile from the URL fragment (its
  source, read on 2026-11-26):
  `https://brouter.de/brouter-web/#map=<zoom>/<lat>/<lon>/standard&lonlats=<lon>,<lat>;<lon>,<lat>&profile=<profile>`.
- The Open-Meteo Elevation API returns the elevation for a list of coordinates. It needs no key.
  One request takes up to 100 coordinates (the docs on 2026-11-25). The answer is
  `{"elevation": [...]}` in the order of the request.
- Open-Meteo forecasts reach 16 days ahead. `forecast_days` goes from 1 to 16.
- `tuilibr::terminal` reads the RGB values of the terminal palette at the start.

### Map tiles

- OSM Standard serves `https://tile.openstreetmap.org/{z}/{x}/{y}.png`, one host without
  subdomains. The attribution is `© OpenStreetMap contributors`.
- The BKG serves basemap.de Web Raster grey at
  `https://sgx.geodatenzentrum.de/wmts_basemapde/tile/1.0.0/de_basemapde_web_raster_grau/default/GLOBAL_WEBMERCATOR/{z}/{y}/{x}.png`,
  with `{y}` before `{x}`. It covers Germany only and sends transparent tiles outside. The
  licence is CC BY 4.0. The terms ask for a visible source note and a note of the change:
  `© GeoBasis-DE / BKG (<year>) CC BY 4.0, modified` (read on 2026-11-26).
- The BKG serves TopPlusOpen at
  `https://sgx.geodatenzentrum.de/wmts_topplus_open/tile/1.0.0/web/default/WEBMERCATOR/{z}/{y}/{x}.png`,
  with `{y}` before `{x}`, zoom 0 to 18 (zoom 19 answers 400), `max-age=259200`. It covers
  Europe. The licence is the Datenlizenz Deutschland Namensnennung 2.0. The source note is
  `© BKG (<year of the last fetch>) dl-de/by-2-0` with the link to the data sources, and glisr
  adds `modified`, because the render softens the tiles (capabilities read on 2026-12-09).
- CyclOSM serves `https://{a|b|c}.tile-cyclosm.openstreetmap.fr/cyclosm/{z}/{x}/{y}.png`.
  OpenStreetMap France runs it under the tile usage policy of the OSMF. The attribution is
  `© OpenStreetMap contributors · CyclOSM & OSM-FR`.
- Waymarked Trails serves the marked routes at
  `https://tile.waymarkedtrails.org/{hiking|cycling|mtb}/{z}/{x}/{y}.png`. Each tile is a
  transparent PNG of 256 px with a palette. A tile has an `ETag` and expires after 3 hours
  (2026-12-09). The terms of the site (read on 2026-12-09) allow the overlay in other sites at a
  moderate rate. They ask for a cache, a correct referrer and no bulk download. The tiles are
  CC BY-SA 3.0 DE, and the credit names OpenStreetMap and the site.
- The tile usage policy of the OSMF (read on 2026-11-26) applies to OSM Standard and CyclOSM.
  glisr asks TopPlusOpen in the same way. The rules of the policy:
  - An app sends a User-Agent that names it and no `no-cache` header.
  - It honours `Cache-Control`, `Expires` and `ETag`. If a tile has none of them, the app keeps
    the tile 7 days at least.
  - For an expired tile, the app asks again with `If-None-Match` or `If-Modified-Since`.
  - A local cache makes sure that a repeat view downloads nothing.
  - The policy allows no bulk download and no prefetch. The app fetches only the tiles of the
    box on the screen.
  - The attribution shows on the map, not behind a key.

### Protected areas

- The BfN serves the protected areas of Germany as OGC services. The licence is the GeoNutzV.
  The attribution is "© Bundesamt für Naturschutz (BfN) <year>". The BfN says that the data is
  not suitable for planning purposes. The legal borders are in the portals of the states.
- WMS 1.3.0 `geodienste.bfn.de/ogc/wms/schutzgebiet` has the layers `Nationalparke`,
  `Naturschutzgebiete`, `Nationale_Naturmonumente`, `Biosphaerenreservate`,
  `Biosphaerenreservate_Zonierung`, `Fauna_Flora_Habitat_Gebiete`, `Vogelschutzgebiete`,
  `Landschaftsschutzgebiete` and `Naturparke`. EPSG:3857 and a transparent PNG work. The BfN
  wants the parameter order `SERVICE`, `REQUEST`, `VERSION`.
- WFS 2.0.0 `geodienste.bfn.de/ogc/wfs/schutzgebiet` uses EPSG:25832 by default. The facts of
  6 requests on 2026-11-27:
  - The type names are `schutzgebiet:` plus the layer names of the WMS.
  - `OUTPUTFORMAT=GEOJSON` with `SRSNAME=urn:ogc:def:crs:EPSG::4326` works, although the
    capabilities list only EPSG:25832.
  - The bounding box takes lat,lon. The GeoJSON gives lon,lat.
  - The name is `NAME`. The zone of a biosphere reserve is `ZONIERUNG`: `Kernzone`,
    `Pflegezone` or `Entwicklungszone`.
  - The id of an area is `BFN_ID`, then `GmlID`, then the feature id.
- The facts of the live tests on 2026-11-27:
  - The WFS takes a `FILTER` parameter in a GET, FES 2.0. A POST answers 302 to the
    capabilities. The geometry property is `shape`. `Intersects` works with a `gml:LineString`,
    a `gml:Polygon` and a `gml:MultiCurve`, with `gml:posList` in latitude longitude.
    `DWithin` and `fes:Or` answer 400.
  - A URL of 7244 bytes works, 7904 bytes answers 400, 9444 bytes answers 414.
  - A WMS tile with the five layers of the overlay takes 7.5 s to 15 s at zoom 5. It takes 6.0 s
    at zoom 6, 3.3 s at zoom 7, 1.0 s at zoom 8, 0.5 s at zoom 9 and 0.2 s at zoom 12.
  - The planned track of 3192 km of the maintainer gives 21 filters of 6577 bytes at most,
    168 requests in 56 s, 465 areas and 833 sections.
- OSM marks protected areas with `boundary=protected_area` and `leisure=nature_reserve`. The
  Overpass API returns them and the POIs.

### Overpass and the POIs

- An `around:<m>` filter with a list of coordinates selects a corridor along a line.
- glisr sends a query as the form field `data` of a POST request, for the areas and the POIs.
  The form-encoded query has a limit of 32 KiB (`QUERY_LIMIT`).
- The usage policy of `overpass-api.de` asks for light use. The rules of glisr:
  - `areas::overpass::ask` holds one static slot. One request of the areas or of the POIs runs
    at a time.
  - The timeout is 120 s on the client and 60 s in the query. A busy server sent the remark of a
    query that ran out of time after 94 s.
  - `ask` asks overpass-api.de, then overpass.private.coffee, then overpass.kumi.systems
    (`overpass::INTERPRETERS`). No answer, 429, a 5xx or a body that is no JSON passes the query
    to the next instance. A broken instance sends an HTML error page with the status 200.
    After a round with 429, 502 or 504, `ask` waits 15 s, then 45 s. Then the status of the last
    instance is the error (2026-12-08).
  - When the simplified line is too far from the track, the track splits into several queries:
    more than 250 m for the areas (`corridor::WIDEST_DEVIATION_M`), more than the corridor for
    the POIs. When the corridor of a POI query is larger than 150 km², the query also splits. A
    query of 139 km² took 40 s, and queries of 556 km² and 893 km² ran past the 60 s. The
    queries go one after the other. A fetch with more than 16 queries
    (`overpass::MOST_QUERIES`) sends no request and shows a note.
  - The live run on 2026-11-28: each query took 30 s to 50 s. Leipzig–Bern (677 km) needs 2 area
    queries. A track of 3192 km needs more than 16 POI queries and gets the note.
  - On 2026-11-28, overpass-api.de answered 502 with "the request queue is full" for many
    minutes. The answer asks automated clients to run their own instance.
- The query of the POIs is
  `[out:json][timeout:60];(nwr["shop"~"^(supermarket|bakery)$"](around:R,<line>);nwr[…](around:R,<line>);…);out center;`.
  - Each tag statement carries its own `around`, so Overpass looks only into the corridor (the
    decision of the orchestrator on 2026-11-27).
  - glisr groups the tags by key. The default categories give six statements.
  - A way or a relation, for example a cemetery, gives its centre.
- With the default categories, a line keeps about 300 points. Each segment of the track gets
  its own `around` in each tag statement, so the gap between two days is no corridor. A segment
  that starts closer than the corridor to the end of the segment before joins it. If the
  separate lines do not fit the limit, one joined line is the fallback.
- The simplification of the line:
  - glisr uses Visvalingam-Whyatt of `geo` (`SimplifyVwIdx`) in a plane in metres.
  - The tolerance starts at 10 m and grows by √2 until the query fits, in 40 steps at most.
  - The radius of `around` is the corridor + 1.05 × the largest distance of a track point from
    the simplified line + 5 m. The 5 m cover the rounding.
  - `along` then measures the exact distance from the full track and drops a POI outside the
    corridor.
  - glisr does not use Douglas-Peucker of `geo`. It recurses, and it overflowed the stack in a
    test with a zigzag of 4000 points.
- The categories and their OSM tags:

  | Category | Group | OSM tags |
  |---|---|---|
  | supermarket | Food | `shop=supermarket` |
  | bakery | Food | `shop=bakery` |
  | fuel | Water | `amenity=fuel` |
  | late_shop | Food | `shop=convenience`, `shop=kiosk` |
  | restaurant | Food | `amenity=restaurant` |
  | cafe | Food | `amenity=cafe` |
  | drinking_water | Water | `amenity=drinking_water` |
  | water_tap | Water | `man_made=water_tap`, `amenity=water_point` |
  | spring | Water | `natural=spring`, drinkable or not |
  | cemetery | Water | `landuse=cemetery`, `amenity=grave_yard` |
  | viewpoint | Sights | `tourism=viewpoint` |
  | castle | Sights | `historic=castle` |
  | ruins | Sights | `historic=ruins` |
  | monument | Sights | `historic=monument` |
  | old_tree | Sights | `denotation=natural_monument` with `natural=tree` |
  | peak | Sights | `natural=peak` |
  | attraction | Sights | `tourism=attraction` |
  | train_station | Stay & go | `railway=station`, `railway=halt` |
  | shelter | Stay & go | `amenity=shelter` without `shelter_type=public_transport`, `tourism=wilderness_hut` |
  | trekking_site | Stay & go | `tourism=camp_site` with `backcountry=yes` or `camp_site=basic` |

  The groups have their own colours (2026-12-06): ANSI slots of the terminal theme, as agendr
  gives each calendar a slot. Water is light blue, Food light yellow, Sights light cyan and
  Stay & go white. Green and magenta belong to the tracks, red to the protected areas and the
  marker (since 2026-12-08). The dots on the tile map have a radius of 4 px and a dark ring.
  The maintainer carries a water filter, so every spring counts as water. The list has no
  `historic=memorial` and no wayside crosses, because OSM has very many of them. The query asks
  for `denotation=natural_monument`, not for every tree. A supermarket is Food, a fuel station
  with a shop is Water, and a shelter with a viewpoint is a viewpoint.

  If an element matches more than one category, the first category of the config gets it.
- The crate `opening-hours` gets maintenance: version 2.1.6 came out on 2026-11-14, under MIT
  OR Apache-2.0. It needs `chrono`, and `cargo deny` rejects `chrono` as unmaintained
  (RUSTSEC-2026-0543, all versions, no safe upgrade). It also adds 6 crates on macOS.
- Google Maps: the official Maps URLs page shows
  `https://www.google.com/maps/search/?api=1&query=47.5951518%2C-122.3316393`. glisr writes 6
  decimals and the comma as `%2C`.

### Transitous, bahn.de and l.de

- Transitous runs the MOTIS 2 API at `api.transitous.org/api/v1/plan`. It needs no key.
  - The conditions are an open source project, no commercial use and light use.
  - Every request needs a User-Agent with the app, the version and a contact. Transitous
    rejects generic User-Agents. `http::USER_AGENT` names glisr, the version and the URL of the
    repository.
  - The app must show a link to `transitous.org/sources/`.
  - Other clients cite more than 720 route requests a day as heavy use.
- Transitous imports the DELFI GTFS feed of Germany. The LVB (l.de, Leipzig) publishes its
  timetable as GTFS on `opendata.leipzig.de`. One search covers the DB trip and the tram in
  Leipzig. The search from Leipzig Hbf (51.3455, 12.3821) to Connewitzer Kreuz gives tram 11.
  The tram of the `Leipziger Verkehrsbetriebe` starts at `Leipzig, Hauptbahnhof (Tram/Bus)`.
- The facts of 5 requests by hand on 2026-11-27:
  - `GET https://api.transitous.org/api/v1/plan` takes `fromPlace=<lat>,<lon>`,
    `toPlace=<lat>,<lon>`, `time=<RFC 3339>` (an offset such as `+01:00` works) and
    `arriveBy=true|false`.
  - The answer has `itineraries`. An itinerary has `startTime`, `endTime`, `duration`,
    `transfers` and `legs`. The times are UTC. The place of the search is `START` or `END`.
  - A leg has `mode`, `from`, `to`, `startTime`, `endTime`, `displayName`, `routeShortName`,
    `headsign` and `agencyName`. The modes are `WALK`, `TRAM`, `BUS`, `REGIONAL_RAIL`,
    `HIGHSPEED_RAIL` and others. `from` and `to` have `name`, `lat`, `lon`, `track` and
    `description`.
  - The DELFI feed has no `track` for most stations. The bay of a bus or a tram is in
    `description`, for example `Steig 02` or `Eisenach, ZOB Steig 3B`.
  - The default walk at each end is 15 minutes. A trail start near Hörschel gave no result.
    With `maxPostTransitTime=1800`, it gave 6 itineraries.
  - One itinerary as JSON has 50 to 100 KB, because of `legGeometry`, `steps`,
    `intermediateStops` and `alternatives`.
  - An arrival search (`arriveBy=true`) can give night itineraries with a long wait.
- bahn.de: a forum thread on ice-treff.de and an agent skill on browserless.io give the format.
  No official documentation exists.
  - `https://www.bahn.de/buchung/fahrplan/suche#...` reads a prefilled search from the fragment.
  - `soid=O%3D<name>` and `zoid=O%3D<name>` find the stations by name.
  - `hd=<local date and time>` and `hza=D` search by the departure (`A` by the arrival).
- l.de answers an automated read with HTTP 403. No source gives a current format for a
  prefilled trip. A search result from 2016 shows
  `l.de/verkehrsbetriebe/fahrplan/5,2,<base64 of a PHP array>`. That format is old and not documented, so glisr does not use it.

## Decisions

The maintainer made these decisions on 2026-11-21, unless a decision gives another date. They
replace two decisions of the first Gear plan: "No tokio, no `Msg`" and "No pictures".

### The hub

- **One app.** wettr folds into glisr. glisr has a tokio loop with `Msg`, `reqwest` and the
  feature `pictures` of tuilibr. The wettr repository becomes an archive with a note in its
  README. The SQLite writes stay synchronous in the loop, before the next draw.
- **Tabs.** The tabs are Weather, Routes, Transport and Gear, in this order. They are the first
  group of the status bar, as in schnattr. `H` and `L` change the tab. A click on a tab selects
  it. Each tab has its own two panes and remembers its selection. The TUI does not save the tab
  state. glisr starts on the Weather tab. Each tab shows as one Nerd Font glyph, as in
  schnattr (2026-11-27): Weather `md-weather_partly_cloudy` (U+F0595), Routes `md-hiking`
  (U+F0D7F), Transport `md-train` (U+F052C), Gear `md-bag_personal` (U+F0E10). The screen
  sketches below show the names in their place.
- **Words.** An "adventure" is one entry of the Routes tab. A "track" is the GPX line of an
  adventure. An adventure has at most one "planned track" and at most one "tracked track". A
  "place" is one entry of the Weather tab. A "trip" is a journey by public transport. An "area"
  is a protected area. A "POI" is a point of interest along a track. The code uses `Adventure`,
  `Track`, `TrackKind`, `Place`, `Trip`, `Area` and `Poi`.
- **Offline data.** The areas, the POIs and the trips of an adventure go into SQLite. Outdoors,
  glisr shows them without a network. `r` fetches the areas and the POIs again.
- **Open keys.** `o` and a second letter open an external website: `ob` brouter-web, `oa`
  Outdooractive, `og` Google Maps, `oo` OpenStreetMap, `ow` the website of a POI, `od` bahn.de,
  `ol` l.de.

### The Weather tab

- **The places live in SQLite.** The table `places` holds them. A place keeps its `PlaceId` from
  the coordinates. With one store, the CLI and the TUI do not lose a place. A place edit saves
  the whole list of places in one transaction. A place that `glisr weather add` writes while
  the TUI runs stays in the list.
- **Weather keys.** The Weather tab takes the keys of glisr: `s` stars a place, `J` and `K` move
  it.
- **Gaps in the forecast** (2026-11-27). A `null` of Open-Meteo drops only its value. An hour or
  a day with a `null` drops out. A `null` in the current weather takes the value of the current
  hour or shows no value. A place without a new forecast keeps its old one, and the message row
  says `No new forecast for <place>: <reason>. The forecast stays as it was.` A place without
  an old forecast says `No forecast for <place>: <reason>.`

### The tracks and the import

- **The tracks live in SQLite.** The GPX file of a track goes into a BLOB column. The SQLite
  file stays the only copy of the data. `glisr route export` writes the GPX file again. The TUI
  loads the BLOB only for the selected adventure.
- **GPX only.** The import reads GPX 1.1 through the crate `gpx`. The crate drops the
  `<extensions>` of a file. If the import fills no elevations and appends no segments, it keeps
  the original bytes.
- **Status.** An adventure is `planned` or `done`. The import of a tracked track sets `done`.
  The user can also set `done` by hand, for a trip without a recording.
- **A second planned file.** A second planned file for one adventure asks `y` and replaces the
  first.
- **Several days, one track** (2026-11-27). If an adventure has a tracked track, the import of a
  second tracked GPX file asks `y` to append it. The rules of the append:
  - The append adds the tracks of the file as new segments and sorts the segments by their
    first timestamp.
  - The stats cover all segments. The header shows one day per segment.
  - Without `y`, the import replaces nothing.
  - The append skips each segment with the first timestamp of a stored segment. When the track
    has the file name, the append skips a segment without a time.
  - If no segment is new, the import refuses the file.
  - The question and the text after the save name the skipped and the added days.
- **Suggest a planned adventure.** The import of a tracked track without `--to` looks for a
  planned adventure with a planned track. Its status does not count since 2026-12-09, because the
  import of day 1 sets `done`, and day 2 must still match. The match needs three conditions
  (2026-11-27):
  - The start date is within 3 days of the first timestamp.
  - The first point of the recording is within 5 km of the planned line.
  - 50 % of the points of the recording are within 200 m of the plan. The merged "Tharandt v2"
    (18.8 km) and a tracked tour (24.2 km) shared only 26 to 30 %.

  The line, not the start of the plan, counts since 2026-12-09. In a survey of the 66
  recordings and 38 plans of the maintainer, 21 of the 35 recordings on a plan started more
  than 5 km from its start. They were later days of a tour and starts at another station. Of the
  pairs with starts within 5 km, 61 shared less than 10 % and 3 shared 40 to 50 %. The share of
  the plan does not count, because one day of a plan of several days covers only a part of it.
  One match asks `y` to attach the track. No match or no `y` creates a new adventure. Only the
  CLI suggests an adventure: `i` of the Routes tab imports into the selected adventure.
- **The split** (2026-11-27). `S` and `glisr route split` move a track into a new adventure in one
  transaction. The name comes from the file name without the id `t<6+ digits>_`. The status and the
  dates come from the kind (a tracked track: done with the days of the file). The region comes from
  the old adventure. The POIs, the areas and their marks move with the track, and so do the links
  with the label of the kind. When the `<link>` of the moved file or the id in its name names the
  page, the page moves.
- **Stats at the import.** The import calculates the stats of a track one time and stores them.
  - The stats are the distance, the ascent, the descent, the lowest point, the highest point,
    the bounding box, the start point and the end point.
  - A tracked track with timestamps also gets the total time and the moving time. A step counts
    as moving from 1 km/h on. The two times sum the segments, so a night does not count.
  - A planned track has no times, because komoot writes invented times into it.
- **The climb** (2026-11-25). Outdooractive is the reference for the climb. The climb takes the
  mean elevation within 200 m along the track. Then a change counts from 3 m. For the
  Outdooractive tour of the maintainer, this gives 3537 m up and 3666 m down. Outdooractive
  shows 3576 m and 3705 m. A raw threshold of 5 m gave 4299 m and 4429 m. The lowest point and
  the highest point use the raw elevations, and they match Outdooractive exactly.
- **Missing elevation.** If a GPX file has no `ele`, the import asks the Open-Meteo Elevation
  API. The import writes the elevations into the stored GPX file and logs this.
- **The name of the start.** The import asks Nominatim one time for the closest name of the
  start point. The adventure stores it as `region`.
- **A network failure does not stop an import.** The track saves without the missing elevations
  or the region, and the message row adds the note of Open-Meteo.
- **The merge of two adventures.** `glisr route merge <from> <into>` and `M` of the Routes tab
  join two adventures in one transaction (`Store::merge_adventures`). If both have a planned
  track, the user picks one. The trips of `from` move into the missing directions of `into`.
  - The merge drops each segment of `from` that `into` already has, by its first time. When
    `into` has every file name of `from`, a segment without a time counts as known too. Else it
    stays.
  - The Outdooractive page follows the planned track that the merge keeps. A split moves or keeps
    the link of the page with the page (2026-11-29).
  - A merge or a CLI import that finds changed rows stops and changes nothing. After a failed
    merge, the Routes tab loads the adventures again, so the next `M` reads the new rows.

### The links of an adventure

- **The packing list link.** An adventure has an optional packing list (`adventures.list_id`).
  The link works in both directions from this one column. A list shows every adventure that
  links to it, because one packing list can serve several trips. A link to a list that the Gear
  tab removed counts as no link. The last choice of the picker of `p`, `No packing list`,
  removes the link.
- **The Outdooractive link** (2026-11-26). An adventure has an optional Outdooractive URL. It is
  the archive of the planned tour on the phone. glisr does not read data from it.
  - The import takes the link from the `<link>` of an Outdooractive file. glisr takes only an
    `http` or `https` page on `outdooractive.com`.
  - The link of a planned file is the Outdooractive URL of the adventure.
  - Each link also joins the links of the adventure as `Outdooractive planned` or
    `Outdooractive tracked`, one time per URL.
  - `oA` and `oa` store a URL and add the link `Outdooractive planned`, one time per URL. The
    empty text removes the URL, and the old links stay.
- **`gw`.** `gw` takes the start of the planned track first. It looks for a place with the
  `PlaceId` of the start point. If no place exists, `gw` adds one with the region of the
  adventure as its name. A start without a region gets its name from Nominatim. If the forecast
  includes the start date of a planned adventure, the Weather tab scrolls to that date. For a
  new place, the scroll waits for its forecast.
- **`ob`.** The planned track gives the start and the end. Without it, the tracked track gives
  the start. The rules of the URL:
  - The zoom fits the box of the track into 1280×800 px less 10 % on each side, from 5 to 17.
  - The centre is the middle of the box. One point gives zoom 12 and no `lonlats`.
  - Without a track, the prompt takes a place name or coordinates. The Open-Meteo search gives
    the hits, and they open in the picker.
  - The profile is the config key `routes.brouter_profile`, `hiking-mountain` by default.

### The map

- **Map layers** (2026-11-26, basemap.de gone and TopPlusOpen added on 2026-12-09). Three tile
  layers, in the order of `zm`: OSM Standard (the default), CyclOSM and TopPlusOpen of the BKG.
  basemap.de grey (Germany only) was a layer until the maintainer removed it. Its stored key
  reads as OSM Standard. The adventure stores its layer. The maintainer compared 12 styles and
  removed OpenTopoMap. The stored key `opentopomap` reads as OSM Standard, and the trim of the
  tile cache erases its directory. Another unknown key also reads as OSM Standard, with a
  warning.
- **Marked routes** (2026-12-09). `zt`, and `t` inside the Map box, show the marked routes of
  Waymarked Trails over the tile map. The overlay is off at the start, and glisr does not store
  it. A hike and a fastpack trip show the hiking routes. A bike trip shows the cycling routes
  and the MTB routes, because the maintainer rides gravel and easy single trails. The tiles
  keep their colours at 0.8 of their alpha, over the BfN overlay and under the tracks. Each
  kind asks for its first tile alone. When that tile fails, the kind stops. The credit row names
  `routes © waymarkedtrails.org`, and the legend names each kind. glisr sends its User-Agent
  and, as the terms ask, the `Referer` `https://github.com/vibegefrickel/glisr`
  (`layer::WAYMARKED_REFERER`, the maintainer, 2026-12-09).
- **Map colours.** The planned track and the tracked track have two colours from the terminal
  palette, blue and red by default. The selected track draws on top and the other track dim.
  Before the tracks draw, the render lowers the saturation of the tiles and blends them toward
  white, so the tracks stand out. The defaults are saturation 0.45 and fade 0.35. The config
  keys `map.saturation` and `map.fade` change them.
- **The fit.** The map uses Web Mercator with one scale on both axes and one box around both
  tracks. The tile map and the braille map put the tracks at the same place, with one cell of
  padding (2026-11-27). The highest zoom is 17. A tile pixel grows to 2 pixels at most, so a
  very short track does not blur (2026-11-27).
- **The tile cache.** The cache has a cap of 500 MiB. Above the cap, glisr erases the tiles with
  the oldest access time. The config key `map.cache_mib` changes the cap. The rules of the
  fetch:
  - A failed touch of a cached tile keeps the tile.
  - After a 403, 418 or 429, every layer of that server uses only its cache for 10 minutes. The
    server is the host without its subdomain. A failing overlay of the BfN also pauses for 10
    minutes.
  - A picture asks for each tile one time.
  - An answer without the PNG signature does not go into the cache. An `Expires` that does not
    parse means "already expired".
- **The picture.** The picture store holds one map picture, and a new map replaces it.
  - A missing tile leaves a plain gap. A picture with no tile keeps the braille map with the
    error in the attribution row. A failed picture and a picture with gaps load again after 60 s.
  - On a dense screen (a cell height of 28 px or more), the picture takes half the pixels.
  - The map picture does not dim with the inactive pane.
  - On a narrow row, the attribution takes a shorter form, and the names and the licence stay.
  - The attribution and the legend of `gl` are the last line of the right pane, after a free
    row, not directly under the map (2026-12-04). The line scrolls with the column.
- **The braille map.** It is the fallback for a terminal without Kitty graphics and for a
  missing network. While the picture of a zoom or a pan loads, the braille map shows the
  same box (`zoomed_box`, 2026-12-04).

### The protected areas and the POIs

- **Protected areas in Routes** (2026-11-27). In Germany, the BfN is the source. The WMS gives
  the overlay of the map. The WFS gives the polygons for the sections of a track inside an
  area. Outside Germany, OSM through Overpass gives the polygons for the sections. The map draws
  no OSM area. glisr asks Overpass only for a track with a point outside Germany. A simplified
  outline of Germany from Natural Earth (public domain) decides that. glisr shows the class of
  each area. The maintainer decides where a night is allowed.
- **Only two classes** (2026-12-06). The maintainer plans only around the Nationalparke and the
  Naturschutzgebiete. glisr asks the WFS of the BfN only for these two layers. Abroad, it asks
  Overpass only for `boundary=national_park`, `boundary=protected_area` with `protect_class=2`
  and `leisure=nature_reserve`. Schema 17 deletes the stored areas of the other classes.
- **No "no night" mark** (2026-12-06). The box and the sheet list each area with its km, its
  class and its name, and no mark. The maintainer knows the rules of the classes.
- **The overlay of the map** (2026-12-05, one colour since 2026-12-06). The overlay of the BfN
  shows only the Naturschutzgebiete and the Nationalparke, both in red (purple until 2026-12-08),
  apart from the green and the magenta of the tracks. The legend names one entry,
  `Protected area`. The WMS has only its default style, and the hatchings and the dots of the
  other classes hid the map.
- **No band along the track** (2026-11-27). The map draws no section of an area along the
  track, in no view. `ga` shows or hides the overlay of the BfN only. The section list below the
  map and the header count stay.
- **The elevation profile** (2026-11-27). The profile gets its rows before the map: the legend,
  10 curve rows and the x axis. The map takes the rest, two thirds of the pane at most. When the
  map has fewer than 12 rows, the profile gives rows back, down to 4 curve rows. A y axis at the
  left gives the elevation at the top, the middle and the bottom, as round numbers. The weather
  curve and the profile share the rounding, each with its own steps. An x axis under the curve
  gives the km at steps of 1, 2, 5, 10, 20, 50 or 100 km. It shows `0` at the start and the
  length at the end. The legend gives the track with its colour, the ascent and the descent, and the
  lowest and the highest point. When the pane is narrow, the numbers take a second line.
- **The count of the areas.** The header counts the areas by `areas.area_id`, the OSM id or the
  BfN id.
- **The areas by corridor** (2026-11-27). glisr asks along the line of the track, not in its
  box: the box of a long track holds all areas of Germany. The BfN gets the parts near Germany,
  simplified to 50 m with a distance bound, as `Intersects` filters of 7000 bytes of URL at
  most. A failed request gets one retry after 2 s, only after a network error, a 5xx or 429.
  Overpass gets the parts abroad as `around` lines, and at most 8 `is_in` statements find a
  park that holds the whole track. The query asks with `wr` and two filters, so each line
  repeats twice. The WMS overlay shows from zoom 8, because a tile below that
  zoom takes longer than the timeout of 10 s.
- **The areas per source** (2026-11-27). The store keeps one mark per track and source in
  `area_fetches`. A complete source replaces its rows and gets its mark. A failed layer, a
  failed service or a `remark` of Overpass keeps the rows of that source and shows the note.
  The automatic fetch asks only the unmarked sources, so a failed Overpass does not make the
  next start ask the BfN again. `r` asks all. A BfN feature that does not read drops alone.
- **POIs in Routes.** Overpass gives the POIs in a corridor along the track, sorted by the km of
  the track. The default categories are supermarket, bakery, drinking water, water tap,
  cemetery, train station, shelter and trekking site. The config key `pois.categories` changes
  the list. `pois.corridor_m` changes the corridor: 500 m by default (1000 m until 2026-12-06),
  from 100 to 2000. A fetch starts with the removal of the stored POIs of its track and of its
  mark (2026-12-08). A failed fetch and an answer with a `remark` store no POIs and show the
  error or the note. A long track with several queries keeps no partial result: when one query
  fails, the track has no POIs, and `r` fetches all again.
- **Opening hours** (2026-11-27). `cargo deny` rejects `chrono`, so glisr cannot use the crate
  `opening-hours`. glisr shows the tag `opening_hours` as OSM gives it, with the spaces joined,
  cut to 18 cells with `…`. glisr does not show `open` or `closed`. On 2026-11-29 the
  maintainer kept the raw tag: no own parser and no deny exception for `chrono`. On 2026-12-05
  the box of the POIs dropped the tag, because the narrow grid column left the names only
  2 or 3 cells. The store keeps the tag. The distance from the track shows as `400m`.
- **The A4 sheet** (2026-12-06). `glisr route sheet <name>` and `:sheet` write one HTML file
  with two A4 pages for a duplex print, and open it in the browser. The sheet is for the time
  before the trip: the planned track, no post-trip notes, no links. Front: the overview map on
  basemap.de grey with a wide black track, the head, the stats, the sun, the profile with the
  water points as blue ticks, the notes. Back: the transport there and back with each ride, the
  water gaps, the water, the food, the places to stay and go, the protected areas, the sights.
  Each list has a cap, and each page hides what does not fit. The font is Berkeley Mono.
- **Fewer POIs** (2026-12-06). The stored POIs had up to 13 per km on a track. A peak needs a
  `wikipedia` or `wikidata` tag, because a rock region maps every rock tower. A viewpoint needs
  a name. A field shelter, a sun shelter and a changing room are no shelter. The boxes group the
  POIs of one category within 300 m of each other into one row. The corridor is 500 m. A track of
  3193 km still needs more than 16 queries, and the limit stays.
- **Water gaps** (2026-12-06). A box next to Protected areas lists each stretch of 5 km or more
  without a water point, in the order of the track, the longest in bold. The start and the end
  of the track count as water points.
- **The sun in the Forecast box** (2026-12-06). The first line of the Forecast box gives the
  sunrise, the sunset and the daylight of the first day at the start of the track. It needs no
  forecast, so a trip months ahead shows it too.
- **A click on a POI** (2026-12-06). A click on a POI of the tile map does what Enter on that POI
  in its box does. A drag that starts on a POI only pans. The braille map takes no click.
- **The map takes the keys after a POI** (2026-12-08). Enter on a POI row and a click on a POI
  give the Map box the focus. The reason: the column scrolls to the map, and the POI box leaves
  the view. Esc on the map closes only the popup, and the map keeps the keys and its zoom. `og`,
  `oo` and `ow` work on the map while the popup shows. `j` and `k` do not move the popup.
- **The map follows the marker** (2026-12-08). Each step of the marker centres the map on it at
  its zoom. The profile keeps its cut meanwhile.
- **No pause after an offline fetch** (2026-12-08). `r` waits 30 s only after a fetch that asked
  a web service.
- **The marker of the profile** (2026-12-06). The box is `Elevation profile`. `i` there starts a
  red marker at the first full km in view, and `h` and `l` move it one km. The profile shows a
  red line at its km and the km with the elevation under the legend. The map shows a red dot at
  its point, so a peak of the profile shows on the map.
- **The map inside its box** (2026-12-06). `i` on the Map box gives the map every row of the
  pane below the header. Esc gives the map its normal rows again. The header stays, because
  Kitty cannot clip its picture.
- **A POI on the map.** `Enter` on a POI shows the box of ±1.5 km around the POI, through the
  shared fit of `chart::fit`. The normal view keeps the fit of the tracks. After a reload of the
  areas or the POIs, the inner cursor of the box keeps its line. On a POI, the cursor keeps the
  POI by its OSM id.
- **The popup of a POI.** `Enter` also opens a popup next to the POI in the centre of the map.
  The popup shows the category, the km, the distance from the track, the opening hours and the
  kept OSM tags in words. It also shows the elevation of the track at the POI and the km to the
  next water point. The tile map lies under the cells, so the popup covers only its own cells.
  The keys of the popup stand in the message row. A POI without a name lists too, because most
  taps, springs and shelters in OSM have no name.

### The edits of the Routes tab

- **The boxes of the details** (2026-12-05). Below the header, the details are framed boxes with a
  focus: the map, the elevation and a grid of two columns. The grid rows are Water and Food, Sights
  and Stay & go, Protected areas and Water gaps, Transport and Forecast, Packing list and Links,
  Notes and Post-trip notes (the order of 2026-12-06). Below 44 cells per column, the grid has one
  column, Notes before Post-trip notes. `h` `j` `k` `l` move the focus, `i` enters a box, and Esc
  leaves it. The Map, the four POI boxes, Protected areas and Links have an inner mode. Transport,
  Forecast, Packing list and the notes act at once on `i`. On the notes, `e` opens the editor too.
  The POI boxes list every POI of their group, also a POI without a name. One box per group keeps
  each list short. The cursor of a POI box that gets the focus starts at the top. The Links box
  shows only the URLs. The box frame replaces the rule under the map. The boxes replace the cursor
  below the map and the side by side layout of the notes.
- **One track view** (2026-12-05). The view of `Tab` is gone. The tracked track is on top, else the
  planned track, and the POIs and the areas follow it. With a tracked track, the planned track is
  dim under the green tracked track (red until 2026-12-08). The green has an alpha of 0.75, so the
  magenta (blue until 2026-12-08) shows through where the tracks overlap. The profile shows both
  curves on one scale, without the label "Elevation of the … track". `x` asks `y`, `p` or `t`.
  `:split` and `:import` ask `p` or `t`.
- **The profile follows the map** (2026-12-05). After a zoom or a pan, the profile shows the part of
  each track inside the box of the map. The axis shows the real km, and the legend shows the range.
  The legend keeps the numbers of the whole track. The cut stays while the map is out of view. At
  the fit, the profile shows the whole track.
- **The credits in the help** (2026-12-05). On the help, `?` or Tab shows a second page with the
  full credit of each data source of the tab (Weather, Routes, Transport). The details column
  of Routes ends with the short credit of the map layer and `? sources`, because the rules of
  OSM ask for a credit at the map. The BfN line and the credit lines of the areas and the POIs
  are gone. The Transport bar keeps `transitous.org/sources`.
- **Keymap rule (three tiers)** (2026-12-05). Single keys act on the focused item, with the same
  verb in every tab and box: `a` adds, `x` removes, `e` edits, `J`/`K` move, `r` loads again. In
  the Routes details, a key of one box works only in that box. Inside a box, a key that the box
  does not use does nothing. Inside the Map box, `m` and `a` change the layer and the areas, and
  `h` `j` `k` `l` pan. The prefixes have one meaning each:
  - `g` goes: `gg`, `gp`, `gw`, `gt`, Gear `gr`.
  - `o` opens outside glisr: `oa`, `oA`, `ob`, `og`, Routes `oo` and `ow`, `od`, `ol`, Weather
    `oo`.
  - `z` changes the view: `zm`, `za`, `zl`, Gear `zo`.

  Rare, destructive or parameterized actions are commands with completion (`:merge`, `:split`,
  `:group`, `:rename`, `:import`, `:delete`, Gear `:merge` and `:template`). A command has no
  focus. One table per tab feeds the key handler and the hint of a pending prefix in the status
  bar. The help builds its prefix rows from the same table. `B` stays a key in every tab. `i`
  and Enter enter a box of the Routes details (Enter since 2026-12-08). `e` never enters a box,
  and it only edits. Inside a box, only the `z` prefix, `gg` of the inner cursors and `og` of the
  POIs start. The rule is item 14 of the decisions in `../tuilibr/docs/plan.md`, and the other
  apps follow it.
- **The region is the village** (2026-12-05). The reverse lookup of Nominatim takes the village,
  else the town, else the city, else the hamlet. A village of a town keeps its own name:
  Hopfgarten, not Frohburg. Stored regions stay. `glisr route regions` looks them up again,
  asks `y` and writes a backup of the database first.
- **The import has no key** (2026-12-05). `:import` and `glisr route import` import a GPX file.
  `i` enters a box.
- **The forecast of an adventure** (2026-12-05). The Forecast box shows the daily forecast of
  Open-Meteo at the first point of the planned track, else of the tracked track. It covers the
  days of the adventure in the next 16 days. The forecast stays in memory only. It stays fresh for 1
  hour, and an error for 30 s. An adventure without a track shows "No track for a forecast".
  A trip in the last 70 days gets the weather that was, through `past_days` of the same request
  (2026-12-05). An older trip shows "No weather data".
- **Links.** On the heading `Links` and on a link, `a` `e` `x` `J` `K` and Enter work on the
  links. On the heading, only `a` acts, so a stray `x` there cannot remove the adventure. On
  every other line and in the list, the adventure keys work. `R`, `d`, `D`, `oa` and `ob` work
  on every line.
- **Notes.** `e` on the heading `Notes` drafts the notes, and on `Post-trip notes` the post-trip
  notes. In the list, the view decides: "tracked" drafts the post-trip notes.
- **Dates.** One day stores the same start and end date. A reversed range is an error, because
  one of the two dates can hold a typo. A year needs 4 digits. The empty text removes the dates.
  `d` also takes 8 digits (`20260901`).
- **Trips in parts** (2026-12-05). Commas separate the ranges of a trip in parts:
  `2.5.-3.5., 16.5.-17.5.`. glisr sorts them, and two ranges that share a day are an error. Two
  ranges that touch join. A first day without a year stays on or before the last day, so
  `2.5.-3.5.2026` works after May 2026. The prompt of `d` shows the ranges. A tracked track gives
  one range per segment, so a rest day without a recording gives two parts, and `d` joins them.
  When all ranges share the year, the header, the list entry and the picker of `A` write it
  once. The facet shows `overnighter ×2` for equal parts and `2 parts`
  for mixed parts. A done trip counts the days of the parts. The forecast, `gw` and the transport
  use the first range that ends today or later, else the last range. A tracked import and a merge
  join the ranges that overlap or touch. A gap of one free day or more gives a new part, also for
  an adventure with one range. The save of a transport does not change the dates of a trip in
  parts. The matching proposes an adventure only near the start of a part (3 days), so the import
  of a new weekend asks the user for the adventure.
- **Status and removal.** `D` writes at once, without a question. After a removal, the cursor
  stays on the same row.
- **`:import`.** The path takes `~`, quotes and backslashes, as Finder pastes it. A question of
  `:import` that another key closes opens again. The save refuses a track that a removal or a merge
  changed during the import.
- **Hints.** When the row has room, the Routes hints name `p` and `g p`.

### The Transport tab

- **Transport.** glisr searches trips with Transitous and keeps the transports that the user
  saves. glisr stores an itinerary as received.
- **The connection before and after** (the maintainer, 2026-12-09). A search shows one connection
  before the requested departure, or after the requested arrival, and asks MOTIS for the page before
  and after. A saved way keeps the same connection before and after it, in case the traveller misses
  the chosen one. The same connection has the same trains between the same stations, else the same
  kinds of rides. Another connection, as an ICE for a regional train, never stands in. The sheet and
  the boxes of a saved way show these connections with all legs. A way of an older save has none.
- **The Deutschlandticket and the BahnCard** (the maintainer, 2026-12-09). The maintainer has
  a BahnCard 50. When possible, the maintainer pays nothing for a trip under 2 hours. glisr
  marks each connection that the Deutschlandticket covers with `DT`. It marks each ride abroad
  with `abroad`, and it filters nothing. MOTIS can filter with `transitModes`, and bahn.de with
  `dlt=true`. The bahn.de link takes the BahnCard and the Deutschlandticket from `[transport]`
  of the config. `od` opens bahn.de to book a ticket. `ol` opens the trip planner of l.de.
- **Independence** (2026-11-27, H10 on 2026-12-04). A transport, an adventure, a place and a
  packing list stand alone and only link each other. A transport is one unit: the way there and
  an optional way back. Each way is one itinerary of Transitous with any number of legs. A
  transport links to at most one adventure, and an adventure has at most one transport. The
  removal of an adventure keeps its transport without the link.
- **The kind** (H10). glisr stores no kind. The kind comes from the two ways:
  - Without a way back, the transport is one-way.
  - When the way back starts at the stop where the way there ends, it is "there and back".
  - When the way back starts at another stop, it is "back from another place". The hike or the
    ride connects the two stops.
  - The stops are the end of the last ride of the way there and the start of the first ride of
    the way back. glisr compares their names exactly. Without a ride, the destination and the
    origin texts count.
- **The list** (2026-11-27, H10). The search sits at the top of the left pane and does not
  scroll. Under it, the saved transports scroll, one entry of two rows per transport. Row 1
  shows `A → B` for one-way, `A ⇄ B` for there and back, and `A → B · C → A` for back from
  another place. Row 2 shows `Mon 18 May 06:12 · 2:30 h · 1 transfer` for one way, and
  `Mon 18 May 06:12 · back Wed 20 May` with a way back. The adventure stands at the right edge.
  The coming transports come first by the departure of the way there, then the past ones, the
  latest first.
- **The search fields.** The search has two fields. `from` is the start, and a `from` without a
  place is home, the first starred Weather place. `to` is the destination. Each field can hold a
  spoken time, as `Bern tomorrow around 11` or `Berlin, tomorrow at 9`, and
  `tuilibr::time::Spoken` parses it. A comma after the place is no part of its name. A date in
  one field and a time in the other make one moment. When both fields hold a date or both hold a
  time, `from` is the way there and `to` the way back (2026-12-05). Enter searches the way there,
  and `a` saves it and searches the way back at once. Tab changes the field. `gt` fills both
  fields, and the user can change both. Each field takes one of these:
  - The name of a Weather place, with completion. The starred places come first.
  - A name of the geocoder of Transitous (2026-12-05). The stops come first, a place near a stop
    drops, and several hits open the picker of `PLAN.md`.
  - `lat, lon`.

  `in 2 days` is a date.
- **The right pane.** The results and a saved transport have the header of the other tabs. The
  header holds the icon box, the places in bold, 3 rows of facts and the rule under them. The icon
  shows the kind of vehicle that takes more than half of the minutes of both ways: train, bus or
  walk, else a path. Each saved transport in the list shows the same icon.
  - The header of a transport shows `<kind> · "<adventure>"` (or `no adventure`), then the
    facts of the way there, then the facts of the way back or `R searches the way back`.
  - Under the header, each way has its box of legs: "Way there" and "Way back". Each box takes
    only the rows of its legs, and one free row stands between the boxes.
  - `j` and `k` select a box, and the selected box has the accent. `od` books the selected way.
- **The time words.** `around` departs 30 minutes before the time, `at` departs at the time, and
  `by` arrives by the time. A line without a time departs now. A date without a time departs at
  7:00. A time without a date that is more than 30 minutes before the clock is tomorrow. A dim
  row shows the read moment or the parse error before Enter. `↑` and `↓` move the day of the
  field with the time, else of `to`, because `+` and `-` are characters of place names.
- **Saving and linking** (H10). A search stores nothing.
  - Outside `R` and `gt`, `a` saves the result as a new one-way transport without an adventure.
  - `a` of a `gt` search saves the way there of a new linked transport. If the adventure got a
    transport in the meantime, `a` asks with `y`, and the old transport stays without the link.
  - `a` of an `R` search saves the way back. If the transport has a way back, `a` asks with `y`
    before it replaces it. The save of the way back ends the target of `R`. The removal of the
    transport ends the target too, also for the shown results. After that, `a` saves a new
    one-way transport.
  - `a` refuses a result that equals the way there or the way back of a saved transport.
  - `A` links the transport to an adventure through the picker. If the adventure has a
    transport, `A` asks with `y`, and the old transport stays without the link. `A` on a linked
    transport removes the link. `x` removes the transport with both ways after `y`.
- **`R`** (H10). `R` fills `from` with the destination of the way there and `to` with its
  origin. The fields use the stop points of the stored itinerary: the end of its last leg and
  the start of its first leg. A stop without a point asks the place search. The user can change
  both fields, so the way back can start at another place. The search of `R` runs no stop
  lookup.
  - With an adventure, the search arrives home by 18:00 on the last day: the end date, else the
    day after the start date.
  - Without an adventure, the search departs on the day of the arrival, at the first full hour
    after the arrival (`when::hour_after`).
- **`gt` of the Routes tab** (H10). Without a transport, `gt` fills the search of the way there:
  from home at 7:00 on the start date to a stop near the start of the track. The save makes a
  linked transport and fills the `R` search of its way back. With a transport without a way
  back, `gt` does what `R` does. With both ways, `gt` selects the transport. An adventure
  without a track and without a transport shows an error.
  - The start of the track goes on a stop. glisr asks the reverse geocode of Transitous
    (`/api/v1/reverse-geocode?type=STOP`) for the stops near it. One stop fills the field.
    Several open the picker "Stops of Transitous", the nearest first, at most 8. A stop fills
    the field and runs no search, so the day can change before Enter. If the request fails or
    finds no stop, the field keeps the point of the track.
  - A save sets the dates of the adventure. The way there of an adventure without dates sets the
    start to its day and the end to the next day. The way back of an adventure with a start sets
    the end to its day.
- **Home.** Home is the first starred place of the Weather tab. If no place has a star, the
  search of `gt` asks for home: the name of a place of the Weather tab or `lat, lon`. glisr
  does not store the typed home.
- **The request.** glisr sends `maxPreTransitTime=1800` and `maxPostTransitTime=1800`. One
  search runs at a time.
- **The results.** An itinerary that does not read drops out with a warning. If no itinerary
  reads, the search fails. Results that arrive while a question or the help is open wait until
  it closes.
- **A leg.** glisr shows the `track` of a stop, else its description without the stop name.
- **`od`.** `od` sends
  `sts=true&so=<from>&zo=<to>&kl=2&r=13:16:KLASSENLOS:1&soid=O%3D<from>&zoid=O%3D<to>&sot=ST&zot=ST&hd=<YYYY-MM-DDTHH:MM:SS>&hza=D&ar=false&s=true&d=false&hz=%5B%5D&fm=false&bp=false`.
  The origin is the first train of the trip, and the destination is the end of the last train.
  If the trip has no train, the other rides count. Without a trip, `od` opens the empty search.
- **`ol`.** `ol` opens `https://www.l.de/verkehrsbetriebe/fahren/`, the page with the trip
  planner.
- **Links.** `gr` opens the linked adventure in Routes, and `gp` its packing list in Gear. The
  transports load again at each tab change. The Routes header shows no trips: only `gt` and its
  hint read the transport. `gt` closes the search and keeps an open question or
  picker.

## Data model

Schema version 6 adds `places`. Schema version 7 adds `adventures`, `tracks` and
`adventure_links`. Schema version 8 adds `trips`. Schema version 9 adds `areas` and `pois`.
Schema version 10 adds `areas.area_id`. Schema version 11 adds `area_fetches`. Schema version 12
makes a transport stand alone. Schema version 13 adds `rows.packed` and `lists.template`, and
version 14 the activity and the group of an adventure. Schema version 15 adds `transports`: a
transport holds the way there and an optional way back. Schema version 16 adds `adventure_parts`:
the ranges of a trip in parts. Schema version 17 deletes the areas of every class except
`nationalpark`, `naturschutzgebiet`, `national_park` and `nature_reserve`. Schema version 18
adds `pois.tags`: the OSM tags that the popup of a POI shows. Every id is an
`INTEGER PRIMARY KEY`.

```sql
CREATE TABLE places (                      -- schema v6
    id INTEGER PRIMARY KEY,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    name TEXT,
    country TEXT,
    starred INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL,
    UNIQUE (latitude, longitude)           -- rounded to 4 decimals, the PlaceId
);
CREATE TABLE adventures (                  -- schema v7
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('planned', 'done')),
    start_date TEXT,                       -- ISO date, optional, the first start of the parts
    end_date TEXT,                         -- ISO date, optional, the last end of the parts
    region TEXT,                           -- the closest name of the start, from Nominatim
    notes TEXT NOT NULL DEFAULT '',        -- before the trip
    post_notes TEXT NOT NULL DEFAULT '',   -- after the trip
    outdooractive_url TEXT,
    map_layer TEXT NOT NULL DEFAULT 'opentopomap',  -- the load reads this key as OSM Standard
    list_id INTEGER REFERENCES lists(id) ON DELETE SET NULL,
    activity TEXT NOT NULL DEFAULT 'hike',  -- hike, bike, fastpack (schema 14)
    group_trip INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE TABLE adventure_parts (             -- schema v16, only for 2 or more ranges
    adventure_id INTEGER NOT NULL REFERENCES adventures(id) ON DELETE CASCADE,
    start_date TEXT NOT NULL,              -- ISO date
    end_date TEXT NOT NULL,                -- ISO date
    PRIMARY KEY (adventure_id, start_date)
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
CREATE TABLE area_fetches (                -- schema v11, one mark per complete source
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    source TEXT NOT NULL CHECK (source IN ('bfn', 'osm')),
    fetched_at TEXT NOT NULL,
    PRIMARY KEY (track_id, source)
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
    fetched_at TEXT NOT NULL,
    tags TEXT                              -- schema v18: the kept OSM tags, a JSON object
);
CREATE TABLE transports (                  -- schema v15: one unit per adventure
    id INTEGER PRIMARY KEY,
    adventure_id INTEGER UNIQUE REFERENCES adventures(id) ON DELETE SET NULL  -- the optional link
);
CREATE TABLE trips (                       -- schema v8, v12, v15: one way of a transport
    id INTEGER PRIMARY KEY,
    transport_id INTEGER NOT NULL REFERENCES transports(id) ON DELETE CASCADE,
    direction TEXT NOT NULL CHECK (direction IN ('outbound', 'return')),  -- there, back
    origin TEXT NOT NULL,
    destination TEXT NOT NULL,
    departure TEXT NOT NULL,               -- RFC 3339
    arrival TEXT NOT NULL,
    transfers INTEGER NOT NULL,
    itinerary TEXT NOT NULL,               -- the itinerary of Transitous, as received JSON
    fetched_at TEXT NOT NULL,
    UNIQUE (transport_id, direction)
);
```

The migration to version 15 makes one transport per linked adventure from its outbound and
return rows. A lone return row becomes the way there of a one-way transport. Each row without
an adventure becomes a one-way transport. The trips keep their ids.

## Files

```
~/.config/glisr/config.toml          layout, forecast_days, pictures, map, routes, pois
~/.local/share/glisr/glisr.sqlite3   the closet, the lists, the places, the adventures
~/.cache/glisr/forecast/             the last forecast of each place, <id>.json
~/.cache/glisr/tiles/<layer>/        the map tiles and the BfN overlay, <z>/<x>/<y>.png
~/.local/state/glisr/glisr.log       the log, capped at 10 MiB
```

## The screen of the Routes tab

Each entry of the list and the details header show the Phosphor icon of the activity, in the
picture and the colour of the matching list kind (2026-11-29). The header holds these rows
(2026-12-05):

- the name with the dates and the region,
- the facets (`hike · overnighter · solo`) with the base weight, the time of the transport
  there and back and the weather of the trip,
- one row per track, without the areas.

The header shows no status, because the list groups the adventures by it. It shows nothing at
the right edge, and it does not scroll. A low pane gets a short header with the name line, and
the facets and the rows of the tracks move into the column. The migration to schema 14 guessed
the activity once from the name (`rad` only at a word start) and the speed of the tracked track.

The adventure `Rennsteig, May 2026` is selected. The right pane shows both tracks: the tracked
track in green on top of the planned track.

```
 Planned                      2 ⎸ Rennsteig, May 2026 · 18–20 May 2026 · Hörschel
   Frankenweg · 14 Jun          ⎸ hike · multi-day · solo
   Kelten II · no date          ⎸ ━ planned 169.3 km ↑3420 m ↓3180 m
────────────────────────────────⎸ ━ tracked 174.8 km ↑3611 m ↓3390 m · 41:20 h, moving 33:05 h
 Done                        11 ⎸──────────────────────────────────────────────────────────
 ▸ Rennsteig, May 2026          ⎸
   174.8 km · ↑3611 m · 3 days  ⎸      the map with both tracks and the BfN overlay
   Kelten, April 2026           ⎸
   62.1 km · ↑980 m · 3 days    ⎸──────────────────────────────────────────────────────────
                                ⎸ ━━ Elevation of the tracked track · ↑ 3611 m ↓ 3390 m · 280–980 m
                                ⎸ 1000 m ┤⠀⠀⠀⠀⢀⣀⠤⠒⠉⠉⠒⠢⢄⡀⠀⠀⠀⣀⠤⠒⠉⠑⠢⣀
                                ⎸        │⠀⢀⠤⠊⠀⠀⠀⠀⠀⠀⠀⠀⠀⠈⠒⠒⠊⠀⠀⠀⠀⠀⠀⠈⠢⡀
                                ⎸  600 m ┤⡠⠃      (10 rows of braille)
                                ⎸  200 m ┤
                                ⎸        └┬────┬────┬────┬────┬───┬
                                ⎸         0    50   100  150      174.8 km
                                ⎸ Water                        │ Food
                                ⎸ km  12.4  tap  Friedhof Ruhla │ km  38.9  bakery  Bakery Ruhla
                                ⎸ Sights                       │ Stay & go
                                ⎸ Protected areas: km 41.2–44.0 NSG Schwarz, km 102.7–106.0 NP Hainich
                                ⎸ Notes · Post-trip notes · Links
                                ⎸ © OpenStreetMap contributors · © BfN 2025
 glisr                           Weather  Routes  Transport  Gear                    20:14
 ob brouter-web · oa outdooractive · gm layer · gw weather · gt transport · ? help
```

- **Left pane.** Two groups with a heading each. `Planned` comes first, sorted by the start
  date, the earliest first, then the adventures without a date. `Done` follows under a rule,
  sorted by the start date, the latest first. Row 1 shows the name. Row 2 shows the distance,
  the ascent and the days of a done adventure. For a planned adventure, row 2 shows the date
  and the distance of its planned track. The pill shows the number of adventures in a group.
  `/` filters both groups.
- **Header** (2026-12-04). Row 1: the name, the facets and the status. Row 2: the dates, the
  region and the view of `Tab`. Then one row of stats per track, with the protected sections of
  the track. The mark `━` in the colour of the track on the map starts each row, so the header
  needs no legend row. The header shows no packing list and no trips: `gp` and `gt` open them.
  The map follows the rule of the header directly.
- **`Tab`.** It works in both panes (the decision of the maintainer on 2026-11-26), because the
  map shows beside the list. It cycles the view: both, planned, tracked, then both again.
  - The view selects the track that the map draws on top. The elevation profile, the areas and
    the POIs also use the track of the view.
  - If a tracked track exists, the view "both" uses it. A view without its track shows a note.
  - The view "both" is the default. When the selected adventure changes, the view goes back to
    "both" (the decision of the maintainer on 2026-11-27).
  - `Tab` changes the view of the current adventure only.
- **`M`.** In the list, `M` marks the selected adventure with `» ` and shows the mode `MERGE`.
  `j` and `k` pick the target, and Enter asks in the message row. If both have a planned track,
  `y` keeps the one of the target and `o` the other one.
- **Map.** The map is the box below the header. The profile below the map gets its rows first. The
  map takes the rest, two thirds of the pane at most, and 12 rows before the profile shrinks. The
  header, the map and the sections scroll as one column. The map scrolls row by row: the picture
  shows its rows in view with a crop. A short pane drops the map before it drops the header. `ga`
  toggles the overlay of the protected areas. `=`, `-` and `0` zoom and fit the tile map in the
  details pane, Ctrl+wheel zooms at the pointer, and a left drag pans it (2026-11-29).
- **Below the map.** The elevation profile, the protected areas, the POIs, the notes, the
  post-trip notes and the links.
  - When each column gets 44 cells or more, the areas and the POIs stand side by side
    (2026-12-04), and so do the notes and the post-trip notes. A narrower pane stacks them. The
    cursor on a line of two columns marks only its column.
  - The legend of the profile takes the ascent, the descent and the heights from the stats,
    because the samples of the curve can miss a peak.
  - When the right pane has the focus, `j` and `k` move the cursor in this part. The cursor
    stops on each area, on each POI, on the headings `Notes`, `Post-trip notes` and `Links` and
    on each link.
  - `Ctrl-d`, `Ctrl-u` and the wheel scroll the column and do not move the cursor.
  - On a POI, `Enter` centres the map on the POI, opens its popup next to the centre and gives
    the map the keys. `og` opens the POI in Google Maps, `oo` on OpenStreetMap and `ow` on its
    website. Esc closes the popup, and the map keeps the keys, its zoom and its view. `0` or
    another adventure shows the whole track again.

## The screen of the Transport tab

- **Left pane.** The search takes three pinned rows (from, to, then the read time) and a line
  under them. Under the line, the saved transports follow, one entry of two rows each.
- **Right pane.** The pane shows the results of the search, or the selected transport with one
  box of legs per way: the departure, the arrival, the transfers and one row per leg. The row of
  a leg shows the time, the line, the stop of the start, the stop of the end and the platform. A
  walk shows its minutes.
- **Attribution.** The bar of the tab shows `transitous.org/sources`.

## Keys

The keymap follows the rule of three tiers (2026-12-05, see the decision "Keymap rule"). `g`
holds the jumps, `o` the external websites and `z` the view. Rare actions are commands.

| Key | Where | What |
|---|---|---|
| `H` `L` | all tabs | the previous or the next tab |
| `:` | all tabs | the command line (2026-11-27): `:delete`, `:delete!`, `:reload` (Weather, Routes), `:weather`, `:routes`, `:transport`, `:gear`, `:help`, `:quit`. Routes adds `:import`, `:merge`, `:split`, `:group` and `:rename [name]`. Gear adds `:merge` and `:template`. The line shows the matching names while the user types |
| `s` `J` `K` | Weather | stars a place, moves it one step |
| `Tab` | Transport | the other pane. In the search, the other field: from or to |
| `h` `j` `k` `l` | Routes, the right pane | the focus of the boxes. `h` in the left column gives the focus to the list |
| `i` `e` Esc | Routes, a box | enter the box, leave it. Inside the Map box, `h` `j` `k` `l` pan, and `m`, `a` and `t` change the layer, the areas and the routes |
| `zm` | Routes | the next tile layer |
| `za` | Routes | toggles the overlay of the protected areas |
| `zl` | Routes | hides or shows the legend of the map colours in the bottom border of the Map box, off at the start |
| `zt` | Routes | toggles the marked routes of Waymarked Trails on the tile map, off at the start |
| `=` `-` | Routes, the Map box | the tile map zooms one level, between zoom 0 and zoom 19 |
| `0` | Routes, the Map box | the tile map fits the tracks again and leaves the POI box |
| Ctrl+wheel | Routes, the map | zooms at the pointer |
| left drag | Routes, the map | pans the map. The release loads the picture at the new centre |
| `gp` | Routes, Transport | opens the packing list of the adventure in the Gear tab |
| `gw` | Routes | opens the start point of the adventure in the Weather tab |
| `gt` | Routes | without a transport, fills the search of the way there. Without a way back, does what `R` does. With both ways, selects the transport |
| `gr` | Transport, a list in Gear | opens the adventure in the Routes tab. From a list with several adventures, it opens a picker. In Gear, it also works on a row of the lists table. Enter on an adventure line of the details opens it too |
| `:merge` | Routes | merges the selected adventure into another: `j` `k` pick, Enter asks, `y` or `o` answers, Esc cancels. The question shows the share of the recording on each planned track that the merge can keep |
| `:split` | Routes | asks `p` or `t`, then moves that track into a new adventure after `y`. Esc keeps all |
| `i` `e` | Routes, the Packing list box | the picker of the templates. Enter links a fresh copy `<adventure>, <d.m.yyyy>`, and `No packing list` removes the link |
| `a` | Routes | a name prompt for a new adventure |
| `R` | Routes | renames the adventure. `:rename new name` renames at once |
| `d` | Routes | a prompt for the dates in spoken words: `18.5.2026`, `next sat`, `sat to mon`, `18.5.-20.5.`, `20260518`, and parts with commas: `2.5.-3.5., 16.5.-17.5.` |
| `e` | Routes | the draft of the notes. In the view "tracked", the draft of the post-trip notes |
| `D` | Routes | toggles `planned` and `done` |
| `t` | Routes | the next activity: hike, bike, fastpack |
| `:group` | Routes | toggles a solo trip and a group trip |
| `:kind` | Routes | makes the only track tracked or planned (2026-12-05). With both tracks, `:split` one first |
| `:import` | Routes | the file picker (yazi, `routes.file_picker`) for one GPX file, in the folder of the last import. Without a picker or after a failed picker, a path prompt. It always asks for the kind: `p` or `t`, Esc cancels. A question of the import waits for `y` or `n` |
| `r` | Routes, the boxes of the POIs and the areas | fetches the areas and the POIs of the track again. `:reload` does the same from everywhere |
| `s` | Transport | focuses the search. Enter on the search does the same. Enter in the search runs it, Esc leaves it, `→` takes the completion |
| `a` | Transport, a result | saves the result: a new transport, the way there of `gt`, or the way back of `R`. It asks before a replace. Enter does the same. An equal saved way refuses it |
| `R` | Transport, a transport | searches the way back, from the end of the way there |
| `A` | Transport, a transport | links it to an adventure through the picker. If the adventure has a transport, it asks first. On a linked transport, removes the link |
| `x` | Routes | asks: `y` removes the adventure, `p` the planned track, `t` the tracked track. Only the keys of the tracks that exist show |
| `x` | Transport | removes the selected transport with both ways after `y` |
| `j` `k` | Transport, the right pane | on a transport: the box of the way there or of the way back |
| `ob` | Routes | opens brouter-web at the whole track. Without a track, a prompt for a place name or coordinates |
| `oA` | Routes | the prompt with the stored Outdooractive URL. Enter stores a new URL. The empty text removes it |
| `oa` | Routes | opens the Outdooractive URL. Without a URL, a prompt for it |
| `og` | Routes, a POI | opens the POI in Google Maps |
| `oo` | Routes, a POI | opens the POI on openstreetmap.org |
| `ow` | Routes, a POI | opens the website that OSM gives for the POI |
| `Enter` | Routes, a POI | centres the map on the POI and opens its popup. Esc closes the popup. `0` or another adventure shows the whole track |
| `zo` | Gear | the next order of the rows |
| `oo` | Weather | opens the place in the browser: OSM in the places pane, Open-Meteo in the weather pane |
| `od` | Transport | opens bahn.de with the result under the cursor or the selected way |
| `ol` | Transport | opens the trip planner of l.de |

## Milestones

Each milestone ends with `just check` green and a coverage report of the changed files. A pure
module reaches 90 % line coverage. The milestone that needs a crate adds it to `Cargo.toml`.

The milestones H0 to H10 are done:

- H0: the tabs and the Weather tab (2026-11-21).
- H1: the adventures, the GPX import and `glisr route` (2026-11-25).
- H2: the Routes tab with the braille map and the profile (2026-11-25).
- H3: the tile map (2026-11-26).
- H4: the links between the tabs (2026-11-26).
- H5: the edits and the planning links of the Routes tab (2026-11-26).
- H6: the protected areas (2026-11-27).
- H7: the POIs along the track (2026-11-27).
- H8: the Transport tab (2026-11-27).
- H9: the legend of `gl` and the polish of the Gear tab (2026-11-29).
- H10: one transport per adventure, after the trip in the Colditz forest (2026-12-04).

H11 is open: the offline data of the Routes tab for Germany and the Czech Republic. The plan,
its milestones and its worker split are in `docs/OFFLINE-PLAN.md`. O0 to O4 are done
(2026-12-08), and O4b draws the protected areas on the map from the offline copy. The
maintainer dropped O5, the offline map. The open task of O0, the BfN terms of use, waits for
the maintainer.

## Later

These items have no milestone yet.

- **Full DACH support.** The offline copy covers Germany and the Czech Republic today. A later
  coverage adds Austria and Switzerland, and maybe Poland. The work:
  - Add the Geofabrik extracts of the new countries to `offline.regions`.
  - Add the states of the new countries to `offline::states`: 9 states of Austria, 26 cantons
    of Switzerland and 16 voivodeships of Poland.
  - The BfN covers Germany only. The protected areas of the new countries come from the OSM
    data of the offline copy. Make sure that their classes match the OSM tags there.
  - The step `dem` loads the tiles of the new cells.
  - TopPlusOpen of the BKG is a topographic map of Europe with detail up to z16. As an offline
    map, zoom 0 to 14 takes about 4 GiB for Germany and the Czech Republic, and about 8 GiB with
    Poland, Austria and Switzerland. Each further zoom level takes about 3 times more. The
    numbers come from a sample of 2026-12-09, with an error of about 30 %. The BKG gives no
    file download, so a copy needs millions of WMTS requests. Ask the BKG before a copy. The
    online layer exists since 2026-12-09.
- **swisstopo Pixelkarte.** A map layer for trips in Switzerland. The URL is
  `https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.pixelkarte-farbe/default/current/3857/{z}/{x}/{y}.jpeg`.
  The server sends JPEG only, about 20 KiB per tile at z12, with `max-age=3600` (2026-12-09).
  The tile cache and the render accept only PNG today (`map::fetch::is_png`,
  `ImageFormat::Png`), so the layer needs a JPEG decode. Outside Switzerland, the layer has no
  tiles. Read the terms of swisstopo before the work. The credit is `© swisstopo`.

## Open questions

1. **The format of bahn.de.** Nobody opened the URL of `od` in a browser. The maintainer must
   make sure that bahn.de finds the DELFI names, for example `Leipzig Hbf`. An agent cannot do
   it: on 2026-12-09, bahn.de answered a headless browser with the access error 751.
2. **The 3 days of the match.** The survey of 2026-12-09 tested the line, the 200 m and the
   50 %, but the plan files hold no dates. The 3 days need a test at the next import of a
   recording. The values of the BfN (50 m, 7000 bytes, the retry after 2 s) passed one live run
   on 2026-11-27. The bounds of Overpass (250 m for the areas, 150 km² for the POIs, 16
   queries) passed the live run on 2026-11-28. The POIs of Leipzig–Bern passed on 2026-11-29:
   14 queries, 2496 POIs, no remark, in 15.5 minutes.
