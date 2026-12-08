# glisr offline plan

This plan moves the data of the Routes tab from web services to local files. The Weather tab
and the Transport tab stay online, because their data must be current. The plan covers Germany
and the Czech Republic (the maintainer, 2026-12-08). Austria, Switzerland, Poland and other
regions come later through the same pipeline.

The goal is "offline first": glisr reads the local data first. A request to a web service goes
out only for a part of a track outside the local data. The configuration can forbid that
request too.

## Facts (measured on 2026-12-08)

- The public Overpass instances failed for German data on 2026-12-08:
  - `overpass-api.de` answered 502 ("the request queue is full").
  - `overpass.private.coffee` and `overpass.kumi.systems` share one backend
    (`PC-Overpass-Worker: h3`). It answered 200 with an HTML page:
    `runtime error: open64: 2 No such file or directory /opt/osm/db//osm3s_osm_base`.
  - `maps.mail.ru` answered 504.
  - `overpass.osm.ch` answered, but it holds Swiss data only. It gives 0 POIs for Germany.
- Geofabrik extracts:

  | File | Size |
  |---|---|
  | `europe/germany-latest.osm.pbf` | 4.90 GB |
  | `europe/czech-republic-latest.osm.pbf` | 0.96 GB |
  | `europe/germany.poly` | 46 kB |
  | `europe/czech-republic.poly` | 13 kB |

  Each `.pbf` has a `.md5` file next to it. Geofabrik updates the extracts once a day.
- One Copernicus DEM GLO-90 tile (1° × 1°, N50 E010) is a GeoTIFF of 3.66 MB on
  `copernicus-dem-90m.s3.amazonaws.com`. Open-Meteo uses the same DEM for its Elevation API.
  Germany and the Czech Republic touch about 80 tiles, so the DEM takes about 0.3 GB.
- The tile N50 E010 is 800 × 1200 pixels: float32, Deflate (compression 8), the floating-point
  predictor (predictor 3) and one internal tile of 2048 × 2048. The width of a tile shrinks
  north of 50° N.
- The crate `tiff` 0.11.3 (MIT) is already in `Cargo.lock` as the dependency of another crate.
  Milestone O2c makes sure that it decodes the predictor 3 of the real tile.
- `libsqlite3-sys` 0.40.0 in `Cargo.lock` compiles the bundled SQLite with
  `SQLITE_ENABLE_RTREE`. glisr can use an R*Tree index without a new crate.
- osmium-tool 1.19.1 is installed through Homebrew. The pmtiles CLI is not installed.

### The spike O0 on 2026-12-08

- The downloads: the Czech extract took 452 s at about 2.1 MB/s, Germany took 93 s at about
  53 MB/s. The MD5 sums matched.
- The filter of the plan (`osmium tags-filter`, see below) took 6.6 s for the Czech Republic
  and 34 s for Germany. The filtered files are 10 MB and 72 MB.
- `osmium merge` of the two filtered files took 0.8 s. The merged file is 83 MB.
- `osmium export -f geojsonseq -a type,id` of the merged file took 5.3 s. The GeoJSON sequence
  is 562 MB with 1 091 609 features:

  | Kind | Features | Size |
  |---|---|---|
  | POIs as ways and relations | 396 289 | 212 MB |
  | POIs as nodes | 478 321 | 150 MB |
  | protected areas | 33 145 | 123 MB |
  | places | 101 447 | 25 MB |
  | other (member ways and nodes without a glisr tag) | 82 407 | 51 MB |

  The build keeps only the centroid of a POI shape, so the offline file stays below the size
  of the GeoJSON sequence.
- A filter on `admin_level=4` failed: a Czech state relation holds its districts as `subarea`
  members, and osmium follows them down to the cadastral areas. That filter added 375 MB to the
  Czech export alone. The plan takes the states from Natural Earth instead (decision 11).
- The BfN WFS answers a bulk read. It refuses `OUTPUTFORMAT=application/json` and accepts
  `OUTPUTFORMAT=GEOJSON` with `SRSNAME=urn:ogc:def:crs:EPSG::4326`, as glisr sends today:
  - `Nationalparke`: 16 features, 2.1 MB in one request.
  - `Naturschutzgebiete`: 9035 features. One page of 500 is 7.8 MB and takes 3 s. The whole
    layer is about 19 pages, 140 MB and 1 minute.
  - `COUNT` and `STARTINDEX` page through the layer. The answer has no `numberMatched`. The
    first page with fewer features than `COUNT` is the last page.

### The milestone O1 on 2026-12-08

- O1 is merged as `a9e6667`. The live run on the spike extracts took 72 s. The MD5 check of the
  kept extracts took 6.5 s for Germany and 1.5 s for the Czech Republic.
- The offline file is 156 MB, with 523 512 POIs, 13 124 areas (30 national parks and 13 094
  nature reserves) and 101 107 places.
- The export holds 138 858 closed ways with a POI tag twice, as a `LineString` and as an area.
  The build keeps the first POI of an id.
- The rules of glisr drop features that the spike counted: a peak without a wiki tag, a
  viewpoint without a name, the shelter of a bus stop and `boundary=protected_area` without
  `protect_class=2`.
- O1 keeps the `.md5` text in memory and writes no `.md5` file.

## What goes offline

| Feature | Today | Offline source | Fallback |
|---|---|---|---|
| POIs along a track | Overpass | the OSM extracts | Overpass, outside the coverage only |
| OSM protected areas (abroad) | Overpass | the OSM extracts | Overpass, outside the coverage only |
| BfN protected areas | the WFS of the BfN | a bulk copy of the two WFS layers | the WFS, without the copy |
| Elevation of a GPX without `ele` | the Elevation API of Open-Meteo | the Copernicus DEM tiles | the API, outside the coverage only |
| Region of a track (`glisr route regions`, the import) | Nominatim | the places and the states of the OSM extracts | Nominatim, outside the coverage only |
| Place search of `ob` | the geocoder of Open-Meteo | the places of the OSM extracts | the geocoder, without a local hit |
| Map tiles of the Routes tab and the sheet | OSM, basemap.de, CyclOSM | none, stays online (O5 dropped) | the tile cache |
| Weather, the forecast of an adventure | Open-Meteo | none, stays online | none |
| Transport | Transitous | none, stays online | none |

## Decisions

1. **osmium-tool is a requirement of `glisr data update` only.** The TUI and the other commands
   run without it. osmium builds the multipolygons of the areas and of the boundaries, and it
   keeps a location index on disk. A pure-Rust reader (the `osmpbf` crate) needs three passes
   over 4.9 GB and its own assembly of the multipolygons. glisr keeps that as a later option.
   If osmium is missing, `glisr data update` stops with the error and the fix:
   `brew install osmium-tool`.
2. **glisr makes the osmium filter from its own tables.** The tag rules of
   `pois::categories`, the filters of `areas::overpass`, the places and the state boundaries give
   one expression file. The filter holds every category of `PoiCategory::ALL`, so a change of
   `pois.categories` needs no new build.
3. **The offline data is a separate SQLite file:** `~/.local/share/glisr/offline/osm.sqlite3`.
   The store `glisr.sqlite3` stays the only copy of the data of the user. glisr can rebuild the
   offline file at any time, so `glisr backup` does not copy it. Only the module `offline` opens
   this file. The rule "No other module opens the database" stays true for the store.
4. **The build writes a new file and then renames it.** A failed or stopped update keeps the old
   offline data. The build deletes the downloaded `.pbf` files after a successful build. The next
   update downloads the current extracts again.
5. **The fetch flow of the session stays.** The POIs and the areas still go through
   `Msg::PoisFetched` and `Msg::AreasFetched`, `Store::replace_pois`, `Store::replace_areas`,
   the `Stamp` checks and the fetch marks. Only the source behind `pois::fetch` and
   `areas::fetch` changes. The local query runs in `spawn_blocking`.
6. **The coverage comes from the `.poly` files of Geofabrik.** A part of a track inside the
   coverage uses the local data only. A part outside uses the web service, as today. The rule
   for Germany stays: the areas in Germany come from the BfN, the areas abroad from OSM.
7. **The configuration gets one section `[offline]`** with one key:
   `regions = ["germany", "czech-republic"]`, the Geofabrik paths below `europe/`. The offline
   data answers first, and the web always answers the rest. The network is always there, but a
   service can be down (the maintainer, 2026-12-08). O3 removed the key `network` and its value
   `"never"`.
8. **The DEM is Copernicus GLO-90.** It gives the same values as the Elevation API of today.
   The tiles go to `~/.local/share/glisr/offline/dem/`. The credit goes to the sources page of
   the help. It is the notice of article 6 (b) of the licence for modified data:
   `produced using Copernicus WorldDEM™-90 © DLR e.V. 2010-2014 and © Airbus Defence and Space
   GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved`.
9. **The BfN copy comes from the same WFS.** `glisr data update` asks the two layers
   `Nationalparke` and `Naturschutzgebiete` page by page as GeoJSON in EPSG:4326. The existing
   reader `areas::bfn::geojson` reads the pages. If the WFS refuses a bulk read, phase O0 picks
   the shapefile download of the BfN and a reprojection from EPSG:25832.
10. **There is no Overpass instance on the Mac.** The maintainer decided against a Docker
    instance on 2026-12-08.
11. **The states come from Natural Earth, not from OSM.** The module `areas::germany` already
    uses Natural Earth. A new pure module holds the simplified states of Germany and of the
    Czech Republic from Natural Earth 1:10m Admin 1, with the English names. Natural Earth is in
    the public domain. The OSM filter has no `admin_level` line.

## The pipeline of `glisr data update`

`glisr data update` runs these steps in order. Each step prints one line with its result. A
failed step stops the update and keeps the old offline data.

1. Make sure that `osmium` is on `PATH`.
2. For each region of `offline.regions`, download the `.pbf`, its `.md5` and the `.poly` into
   `offline/download/`. Make sure that the MD5 sum matches. The client sends
   `http::USER_AGENT`.
3. Write the filter file from the tables of glisr (decision 2). The filter of the spike O0:

   ```text
   nwr/shop=supermarket,bakery,convenience,kiosk
   nwr/amenity=fuel,restaurant,cafe,drinking_water,water_point,grave_yard,shelter
   nwr/man_made=water_tap
   nwr/natural=spring,peak
   nwr/landuse=cemetery
   nwr/tourism=viewpoint,attraction,wilderness_hut,camp_site
   nwr/historic=castle,ruins,monument
   nwr/denotation=natural_monument
   nwr/railway=station,halt
   wr/boundary=national_park,protected_area
   wr/leisure=nature_reserve
   n/place=city,town,village,hamlet
   ```
4. For each region, run `osmium tags-filter <region>.osm.pbf --expressions=<filter> -o
   <region>-glisr.osm.pbf`. The filter keeps the nodes of the ways and the members of the
   relations.
5. Run `osmium merge` over the filtered files. An object on a border is in both extracts, and
   the merge keeps one copy.
6. Run `osmium export -f geojsonseq` with the type and the id of each object, and with the tags.
7. Read the GeoJSON sequence line by line into `osm.sqlite3.new`:
   - The POIs: `pois::categories::category_of` gives the category. A way or a relation gives the
     centroid of its shape.
   - The OSM areas: the class of `areas::overpass::class`, the name, the shape and its box.
   - The places: `place=city|town|village|hamlet` with the name, the point and the population.
   - The coverage: the polygons of the `.poly` files.
8. Read the two BfN layers page by page into the same file (decision 9).
9. Download the missing DEM tiles that touch the coverage.
10. Write the date of each extract and of the BfN copy into the table `meta`. Rename
    `osm.sqlite3.new` to `osm.sqlite3`. Delete the downloads.

`glisr data status` shows the date of each source, the size of each file and the count of the
POIs, the areas and the places.

## The offline file

The schema of `osm.sqlite3`:

| Table | Columns |
|---|---|
| `meta` | `key`, `value`: `schema_version` and `source.osm.<region>`, the date of each extract |
| `pois` | `id`, `osm_id`, `category`, `name`, `latitude`, `longitude`, `opening_hours`, `tags` (JSON) |
| `pois_index` | R*Tree over the point of each POI |
| `areas` | `id`, `source` (`osm` or `bfn`, with a `CHECK`), `class`, `name`, `area_id`, `shape` (GeoJSON) |
| `areas_index` | R*Tree over the box of each shape |
| `places` | `id`, `name`, `kind`, `latitude`, `longitude`, `population` |
| `places_index` | R*Tree over the point of each place |
| `coverage` | `region`, `shape` (GeoJSON) |

The `tags` column keeps only the tags of `pois::facts::KEPT`, as the store does today.

## The queries

- **POIs:** the corridor of the track (`pois.corridor_m`) gives one box per part
  (`areas::corridor`). The R*Tree gives the POIs in the boxes. `pois::along` then measures the
  km and the distance, as for an Overpass answer. The result is a `pois::Fetched` without a
  note.
- **Areas:** the R*Tree gives the shapes whose box touches the track. `areas::sections` then
  computes the sections, as today.
- **Elevation:** a bilinear read of the DEM tile under each asked point. The spacing of
  `SPACING_M` and the linear values between the asked points stay.
- **Region:** the closest place within 10 km gives the name. The state of Natural Earth that
  holds the point gives the region (decision 11). The text follows `model::with_region`, as the Nominatim answer does today.
- **Place search of `ob`:** a match on the start of the name, the largest population first,
  at most 10 hits.

## Milestones

Each milestone ends with `just check` green and a coverage report of the changed files. A pure
module reaches 90 % line coverage.

### O0: the spike (orchestrator, no worker, done on 2026-12-08)

The results are in the section "The spike O0 on 2026-12-08". Both later tasks are done:

- Done on 2026-12-08: the capabilities of the BfN WFS name the GeoNutzV as the terms
  (`Fees`) and "Nicht für Planungszwecke geeignet" (`AccessConstraints`). The terms set no
  limit for a bulk read, and the WFS pages by 500 features (`CountDefault`, `ImplementsResultPaging`).
  The GeoNutzV asks for a note of the source and of a change, so the credit of the sources page
  says "GeoNutzV, modified". The service answers 403 to a client without a User-Agent of its own.
- Done in O3: the licence of the Copernicus DEM GLO-90 gives the credit of decision 8.

### O1: the offline file and `glisr data update` (one worker, done on 2026-12-08)

The module `src/offline/` with the paths, the configuration, the download, the osmium steps, the
schema, the read of the GeoJSON sequence, the R*Tree queries and `glisr data update` and
`glisr data status`. The steps of later milestones plug into one list of steps in
`src/offline/update.rs`.

### O2: the users of the offline file (four workers in parallel)

- **O2a POIs (done on 2026-12-08, `86a8612`):** `pois::fetch` asks the offline file first.
  Only the parts outside the coverage go to Overpass. The boxes along the track are at most
  0.1° wide, padded by the corridor. The offline POIs always win: when the part outside fails,
  they stay with a note, and the fetch mark stays unset. A test track near Leipzig gives 310
  POIs in 57 ms.
- **O2b areas (done on 2026-12-08, `d626e30`):** the OSM areas and the BfN areas come from the
  offline file. The BfN copy is a step of `glisr data update`. The live copy took 25.5 s for
  16 national parks and 9035 nature reserves, and it adds 84 MB to the offline file, because
  the shapes keep the full `f64` text. Later: round the positions to 6 decimals in
  `shape::text`, and filter the areas by source in the SQL of `offline::read`. The offline
  areas always win over a failed web part, as the POIs do.
- **O2c elevation (done on 2026-12-08, `94cf7f4`):** the DEM download is a step of
  `glisr data update`. `tracks::elevation` reads the DEM first. `tiff` 0.11.3 decodes the
  predictor 3. The 83 tiles of the coverage are 332 MB and took 13.8 s. A second run takes
  0.2 s. The DEM differs from the API by 0.3 m to 1.3 m at points in valleys and by 16.7 m at
  one steep point in the Alps.
- **O2d places (done on 2026-12-08, `3efa15f`, `a425afb`):** `geo::reverse` and the place
  search of `ob` ask the offline file first. The names are local (decision of the maintainer):
  München, Sachsen, Praha. The state outlines are off by about 1 km.

### O3: the network policy and the texts (orchestrator, done on 2026-12-08)

- The rule is "offline first, then the web". glisr has no setting that turns the web off. When
  the offline file is missing, old or fails to read, the web services answer the whole track.
  A failed offline read of the POIs now also goes to Overpass. Before O3, it ended the fetch.
- The sources page of Routes shows the day of the oldest OSM extract and of the BfN copy
  (`offline::Source::dates`, read once at the start). It also shows the DEM notice
  (`offline::dem::CREDIT`) and the credit of Natural Earth.
- The DEM notice is the text of article 6 (b) of the licence of the WorldDEM-90, for modified
  data, because glisr interpolates between the pixels. Decision 8 holds the same text.
- `Offline::areas` takes the source and filters in SQL. `shape::text` rounds each position to
  6 decimals. The next `glisr data update` writes the shorter shapes.

### O4: the docs and the handoff (orchestrator, done on 2026-12-08)

`AGENTS.md` (layout, gotchas, the list of pure modules), `docs/HUB-PLAN.md` (decisions, the
milestone), the README (the requirement of osmium for the update).

Done: the README names the offline copy, osmium-tool, `glisr data update`, `glisr data status`
and the section `[offline]`. AGENTS.md has the gotchas of O3. The layout and the list of pure
modules in AGENTS.md came with O1 and O2.

### O4b: the protected areas on the map from the offline copy (orchestrator, done on 2026-12-08)

The map draws the shapes of the offline file in the box of the picture: the BfN areas, and the
OSM areas whose centroid lies outside Germany, the same split as the Areas box. The render fills
them in the area colour with an outline. The overlay then covers the Czech Republic too and needs
no WMS. Without an offline file, the WMS of the BfN answers as before, for Germany only.

### O5: the offline map (dropped on 2026-12-08)

The maintainer dropped O5: a reader of PMTiles and a render of a whole map style are too large
for one case, a tile server that does not answer for an area outside the tile cache. The
maintainer never had a problem with the tile servers. The map tiles stay online.

## The worker split (herdr-worktrees)

The workers branch from the last commit. The maintainer commits the open changes and this plan
before the first spawn. The shared files stay with the orchestrator: `Cargo.toml` (except for
the worker that adds a crate), `Cargo.lock`, `src/main.rs`, `src/model/`, `src/config/`,
`src/paths.rs`, `src/msg.rs`, `AGENTS.md`, `README.md` and `docs/`. A worker writes the change
that it needs in a shared file into its report.

| Batch | Branch | Scope | Tier | Goal |
|---|---|---|---|---|
| 1 | `offline-core` | `src/offline/**`, `src/cli/**`, `Cargo.toml`, `Cargo.lock`, `src/config/**`, `src/paths.rs` | heavy | O1: the offline file, the pipeline, `glisr data update` and `status` |
| 2 | `offline-pois` | `src/pois/**`, `src/tui/session/routes/pois.rs`, `src/tui/session/routes/tests/pois/**` | normal | O2a |
| 2 | `offline-areas` | `src/areas/**`, `src/offline/bfn.rs`, `src/tui/session/routes/areas.rs`, `src/tui/session/routes/tests/areas/**` | normal | O2b |
| 2 | `offline-elevation` | `src/tracks/elevation.rs`, `src/tracks/import/load.rs`, `src/offline/dem/**`, `Cargo.toml`, `Cargo.lock` | normal | O2c, with the `tiff` crate |
| 2 | `offline-places` | `src/geo/**`, `src/offline/places.rs`, `src/tui/session/routes/places.rs`, `src/tracks/regions.rs` | normal | O2d |
| 3 | `offline-policy` | `src/tui/sources.rs`, `src/tui/routes/draw/**`, `src/tui/routes/app/fetches.rs` | cheap | O3 |

- Batch 1 runs alone, because every later worker uses its module.
- The four workers of batch 2 run in parallel. Each adds its step of `glisr data update` as a
  new file. The orchestrator adds the line of each step to the list in `src/offline/update.rs`
  after the merge.
- Only `offline-elevation` changes `Cargo.toml` in batch 2.
- Merge order of batch 2: `offline-elevation` first (the crate), then `offline-pois`,
  `offline-areas` and `offline-places`.
- Batch 3 starts after batch 2 is merged.
- The review mode of all batches is `auto` (the maintainer, 2026-12-08). Each `spawn.sh` gets
  `--review auto`.
- The briefs go to `/tmp/glisr-brief-offline-<topic>.md`. Each brief names this plan, its
  milestone, its scope and the checks.

## Risks

- **Disk:** the downloads of Germany and the Czech Republic take 5.9 GB during the update. The
  offline file and the DEM take less than 1 GB after it. Phase O0 measures the real size.
- **The time of an update:** osmium needs minutes for Germany. glisr runs the update only on
  request, never at the start of the TUI.
- **Old data:** the local POIs and areas are as old as the last update. `glisr data status` and
  the sources page show the date.
- **The BfN bulk read:** the BfN can refuse a read of a whole layer. Decision 9 names the
  alternative.

## Later

These changes make a new region a pure change of the configuration. They wait until O1 to O4
are merged (the maintainer, 2026-12-08).

1. **The states of every configured region.** Decision 11 embeds the states of Germany and of
   the Czech Republic only. Later, `glisr data update` downloads Natural Earth 1:10m Admin 1
   once (public domain, a few MB). It keeps the states of the countries in `offline.regions`
   and stores them in the offline file. Then Switzerland, Austria or Poland need no code
   change.
2. **Full Geofabrik paths in `offline.regions`.** O1 reads the names below `europe/`, for
   example `germany`. Later, the key takes the full path, for example `europe/switzerland`.
   Then regions outside Europe work too.

With both changes, a new region needs three steps:

1. Add the region to `offline.regions`, for example `"europe/switzerland"`.
2. Run `glisr data update`.
3. Read `glisr data status` for the new counts and the size.

## Open questions

1. Must `glisr data update` run on a schedule, for example once a week through `launchd`?
