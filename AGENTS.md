# AGENTS.md

This file is the entry point for each person and coding agent that works on glisr. Read it
first. Then read `docs/HUB-PLAN.md` for the hub, its decisions and its open questions, and
`docs/PLAN.md` for the design of the Gear tab.

## What this is

glisr is an outdoor planning hub in the terminal, written in Rust. It has four tabs: Weather,
Routes, Transport and Gear. The Weather tab is the app wettr inside glisr: the Open-Meteo
forecast of the places of the user. The Gear tab is lighterpack in the terminal. It holds a gear
closet and packing lists for hiking and bikepacking, with the weight totals and a bar chart per
category.
The Routes tab shows the adventures with their GPX tracks and edits them. The Transport tab
searches the trips to the start and back with Transitous and stores them in the adventure.

- The data lives in one SQLite file, `~/.local/share/glisr/glisr.sqlite3`. It is the only copy.
- glisr imports and exports the CSV format of lighterpack.
- glisr uses grams only and English texts only.
- The Weather tab asks Open-Meteo and Nominatim. Both need no API key and no login.
- The target is macOS on Apple Silicon, in Ghostty. The flag glyphs are Nerd Font symbols.
- The maintainer is the only user today. Write user-facing texts for other people anyway.
- glisr has no release. A user clones the repository and runs `just install`.

The stack is ratatui 0.30, crossterm 0.29, rusqlite with the bundled SQLite, clap, serde, toml,
jiff, tracing, tokio, reqwest with rustls and serde_json. The shared screen frame comes from the
library crate `tuilibr`, a path dependency on the sibling checkout `../tuilibr`, with its default
feature `pictures`. The TUI loop runs on tokio. The fetches run as tokio tasks and send a `Msg`
to the loop. The SQLite writes stay synchronous in the loop, before the next draw.

cargo denies a dependency that no target uses. A change that needs a new crate adds it to
`Cargo.toml` with a one-line comment.

## Build, test, run

```sh
just                 # = just check: fmt --check, clippy with denied warnings, nextest,
                     #   rustdoc, cargo deny, audit
just fix             # clippy --fix + cargo fmt
just test [FILTER]   # cargo nextest (falls back to cargo test)
just coverage        # line coverage summary (cargo-llvm-cov)
just build | run | install | uninstall
just fmt | lint | doc | deny | outdated   # the single steps
just audit           # TOML and justfile format, spelling, unused dev-dependencies
                     #   (taplo, typos, cargo-shear)
```

Plain cargo works too. Homebrew's rustup is keg-only. Before you run cargo, run
`export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`. The justfile does this itself.

The repository sets the toolchain channel, the formatter and the lints:

- `rust-toolchain.toml`: the current stable with rustfmt, clippy and rust-analyzer.
- `rustfmt.toml`: the 2024 style edition. Format on save.
- `Cargo.toml` `[lints]` and `clippy.toml`: the lint table and its thresholds.
- `deny.toml`: only permissive licenses, and only crates from crates.io.

glisr writes its log to `~/.local/state/glisr/glisr.log`. At 10 MiB, the log moves to
`glisr.log.1`. `GLISR_LOG=debug glisr` raises the level. `GLISR_HOME=/tmp/x glisr` moves the
config, data and state directories below one root.

## Rules

### Code style

- **Functions stay small.** The clippy thresholds are 150 lines and a cognitive complexity of
  25, as in the shared crate. Functions take fewer than 7 arguments. A dispatcher is a thin
  `match` over methods.
- **Pure code motion stays pure.** A refactor does not change behavior. A feature comes in
  a separate change.
- **Idiomatic, short Rust.** Use `let else`, `is_some_and`, iterators and small functions. Give
  each function a one-line doc comment that says why, not what.
- **Lints are configuration, not attributes.** The lint set is in `Cargo.toml`. A local
  exception is `#[expect(lint, reason = "...")]`, never a bare `#[allow]`.
- **No `unwrap` or `expect` outside tests.** clippy enforces this.
- **No `unsafe`.** `Cargo.toml` denies it.
- **Every item is `pub(crate)`, never `pub`.** glisr is a binary crate. `unreachable_pub` fails
  on a bare `pub`.
- **One formatter, one style.** rustfmt formats with `rustfmt.toml`. The hook runs
  `cargo fmt --check`.
- **No abbreviations** in names. Write `category`, not `cat`.
- **Language:** code, comments and docs are in English. Docs follow ASD-STE100 Simplified
  Technical English.
- **Every edit goes through `Store`.** The TUI reads the `Library` in memory. A key builds an
  `Edit`. The session writes it through a `Store` method, one SQLite transaction each, then loads
  the `Library` again. `App` has no disk access. No other module opens the database.
- **Shared types live in `src/model/`.** A module adds no second `Item` or `List` type.
- **A pure module without a caller** has `#![cfg_attr(not(test), expect(dead_code, reason =
  "..."))]` at the top of its module root. The reason names the milestone that adds the caller.

### Tests

- Unit tests sit next to the code in a `tests` module. A large `tests` module goes into its own
  file `tests.rs` (`#[cfg(test)] mod tests;`), and the module becomes a directory: `name/mod.rs`
  holds the code and `name/tests.rs` the tests. clippy (`self_named_module_files`) rejects a
  `name.rs` next to a `name/` directory. If the tests grow past about 300 lines, split them into
  a `tests/` directory: `mod.rs` holds the shared helpers, and each topic gets one file. Fixture
  files sit in a `fixtures/` directory of the module.
- A test writes files only below a `tempfile::tempdir()`. A test opens the store below that
  directory, never the database of the maintainer.
- The gear and the tracks in tests, fixtures and docs are invented. The exports of the
  maintainer in `lists/` and the GPX files in `_srcs/` are not fixtures and stay out of git.
- **Read the coverage before and after a change** (`just coverage`). New code needs tests. A pure
  module (`model`, `totals`, `store`, `import`, `chart`, `config`, `tracks/stats`, `map/tiles`,
  `map/layer`, `map/cache`, `map/render`, `tui/links`, `tracks/brouter`, `tui/routes/dates`,
  `tui/routes/format`, `tui/routes/path`, `tracks/import/days`, `transit/itinerary`,
  `transit/booking`, `tui/transport/when`, `areas/sections`, `areas/germany`, `areas/bfn`,
  `areas/overpass`, `areas/corridor`, `areas/bfn/filter`, `chart/fit`, `tui/command`,
  `tracks/matching`, `tracks/split/plan`, `pois/categories`, `pois/query`, `pois/along`,
  `pois/facts`, `sheet/content`, `sheet/layout`, `sheet/sections`, `sheet/packing`,
  `sheet/weather`, `sheet/transport`, `tui/prefix`, `tui/prompt`, `offline/filter`,
  `offline/feature`, `offline/poly`, `offline/shape`, `pois/local`, `offline/states`,
  `offline/dem/grid`, `geo/local`) reaches 90 % line coverage or more. The report of a worker gives
  the line coverage of each file that it changed.

## Layout

```
src/main.rs        the start: logging, the TLS provider, the tokio runtime, the open of the store
                   and the TUI
src/cli/           clap: `glisr` (the TUI), `glisr import`, `glisr export`, `glisr list`,
                   `glisr weather list`, `glisr weather add`, `glisr route import`,
                   `glisr route export`, `glisr route list`, `glisr route merge`,
                   `glisr route split`, `glisr route regions`, `glisr route sheet`, `glisr backup`,
                   `glisr paths`, `glisr data update`, `glisr data status`, and
                   the run of each
                   command (mod.rs),
                   tests.rs
src/paths.rs       the file names on the XDG directories of `tuilibr::dirs::AppDirs`
src/model/         mod.rs: the ids, Link and `host`. gear/: Grams, Library, Item, ClosetCategory,
                   List, Category, Row, Flags, Measure, Totals, and the edit targets RowPlace,
                   ClosetPlace, ItemDraft. weather.rs: PlaceId, Place, Forecast, Current (each value
                   optional), Hour, Day, and the fetch result Fetched with its Dropped places.
                   route.rs: AdventureId, Adventure, Status, Activity, Track, TrackKind,
                   TrackSource, Stats, Coordinate, and the import targets AdventureTarget,
                   TrackDraft. trip.rs: Direction, TransitStop (with its point), Leg, Itinerary,
                   Trip, TripDraft, Transport, TransportId, TransportKind, Way.
                   area.rs: AreaSource, AreaClass, AreaSection. poi.rs: Poi, PoiCategory,
                   PoiGroup
src/msg.rs         Msg: what the background tasks send to the TUI loop: the forecasts, the searches
                   and the names of the Weather tab, `ShapesLoaded`, `MapRendered`, `ImportLoaded`,
                   `ImportDrafted` and `PlacesFound` of the Routes tab, `TripsFound` and
                   `TransportPlacesFound` of the Transport tab, `AreasFetched`, `PoisFetched`,
                   `RouteForecastFetched`, `SheetWritten`, and `MergeOverlapRead` and `Merged`
                   of `:merge`
src/totals/        the weight totals of a list and of a category, pure (mod.rs), tests.rs
src/store/         the SQLite store: open and migration (mod.rs, schema.rs), the load into a Library
                   (load.rs), the edits (items.rs, rows.rs, lists.rs with the template rule, the
                   unpack and the copy of the Packing list box), the links of a list and of an adventure (links.rs),
                   the edits with a new category or closet category in one transaction (drafts.rs),
                   the places of the Weather tab (places.rs), the saved transports of the Transport
                   tab, the way there and the way back of each, with an optional link to an
                   adventure (trips.rs), the protected areas with
                   one mark per source in `area_fetches` and the POIs of a track with the mark of
                   a complete fetch in `poi_fetches`, and the partial save without a mark
                   (`replace_partial_pois`) (areas.rs, pois.rs), the read of the adventures and their tracks (adventures.rs), the save
                   of an imported track (tracks.rs), the merge of two adventures with the check of
                   the rows that it read (merge.rs), the edits of an adventure: the name, the dates,
                   the notes, the status, the activity and the group, the Outdooractive page, the
                   map layer, the packing list, the parts, the removal of an adventure or a track
                   (adventure_edits.rs), the dense positions (positions.rs), the import transaction
                   (import.rs), the split of an adventure (split.rs), the regions of
                   `glisr route regions` in one transaction (regions.rs), tests/
src/import/        `glisr import` (mod.rs), the CSV parse and the units (csv.rs), `glisr export` and
                   `glisr export --all` (export.rs), fixtures/example.csv, tests/
src/config/        config.toml (mod.rs): Config with a frame::Layout, `pictures`, `forecast_days`,
                   `map.cache_mib`, `map.saturation`, `map.fade`, `routes.brouter_profile` and
                   `routes.file_picker`,
                   `pois.categories`, `pois.corridor_m`, `offline.regions`,
                   `transport.bahncard`, `transport.deutschlandticket`,
                   the defaults for a missing file, tests.rs
src/http/          the reqwest client, the form POST with the backoff, and its test server
                   (server.rs) with JSON fixtures
src/geo/           the place search of Open-Meteo (search.rs), the reverse lookup of Nominatim
                   (reverse.rs), the coordinates parse (coordinates.rs), `glisr weather add`
                   (add.rs), `glisr weather list` (list.rs), the reverse lookup, the place search
                   and the merge of the hits from the offline file (local.rs, pure)
src/meteo/         the forecast request (forecast/mod.rs) and the parse of its answer
                   (forecast/answer.rs), the WMO code table (codes.rs), the Phosphor icon and tint
                   map (pictures.rs), the fetch with the cache (update.rs), the forecast cache files
                   (cache.rs), the daily forecast at the start of the track of an adventure with
                   its `Stamp`, the 16-day range and the fetch of one point (route.rs)
src/tracks/        the GPX file: the read, the points, the elevations, the append and the write
                   (file/), the stats (stats/, pure), the Elevation API of Open-Meteo
                   (elevation.rs), the match with a planned adventure and the share of the recording
                   on the plan (matching/, pure), the split of an adventure (split/, with the pure
                   plan in plan.rs), the merge of two adventures (merge/, with the pure plan in
                   plan.rs), `glisr route import` (import/mod.rs) and its steps `load`, `join` and
                   `draft`, one file each (import/load.rs, join.rs, draft.rs), which `:import` of the
                   Routes tab shares, the join outside the loop (import/loaded.rs), tests/ with one
                   file per topic, `glisr route export` (export.rs), `glisr route list` (list.rs),
                   `glisr route regions` with the backup of the store first (regions.rs),
                   the URL of brouter-web (brouter.rs, pure), the lines and the elevation series of
                   the Routes tab and their per-kind result `Shapes` (shape.rs), the adventure
                   lookup and the stats summary (mod.rs), the days of an append (import/days.rs,
                   pure), fixtures/ with invented GPX files
src/transit/       the plan request of Transitous (mod.rs), the read of an itinerary of MOTIS 2
                   (itinerary.rs, pure), the stops near a point for `gt` and the geocode of a name (stops.rs), the URLs of
                   bahn.de and l.de (booking.rs, pure), fixtures/
src/sky/           the sun times (sun.rs) and the moon phase (moon.rs), pure
src/offline/       the offline copy of the OSM data in `<data dir>/offline/osm.sqlite3`: the
                   paths and `glisr data status` (mod.rs), the download of the Geofabrik
                   extracts with the MD5 check (download.rs), the osmium filter from the tables
                   of glisr (filter.rs, pure), the seam of osmium-tool (osmium.rs), the read of
                   a GeoJSON line into a POI, an area or a place (feature/, pure), the `.poly`
                   read (poly.rs, pure), the shapes and the boxes (shape.rs, pure), the tables
                   and the writer (schema.rs), the R*Tree queries (read/), the pipeline of
                   `glisr data update` with the list `FURTHER_STEPS` and its `Environment`
                   (update.rs), the step of the BfN copy (bfn.rs), the DEM: the download step
                   (dem/mod.rs), the bilinear grid (dem/grid.rs, pure), the `tiff` decode
                   (dem/decode.rs), the cache of 4 tiles (dem/tiles.rs) and the test tile
                   (dem/fixture.rs), the 30 states of Germany and the Czech Republic from
                   Natural Earth (states.rs, pure),
                   `Source`: the offline file and the network setting (mod.rs), the test file
                   of `source(dir, network)` (testing.rs, tests only), fixtures/
src/map/           the tile map of the Routes tab: the tile math (tiles/, pure), the servers, the
                   URLs and the attribution of OSM Standard, CyclOSM and TopPlusOpen
                   (layer.rs, pure but the year of the BKG credit), the tile cache with the expiry and the cap (cache/), the fetch through the
                   cache (fetch/), the picture with the softened tiles, the WMS overlay of the BfN,
                   and the tracks (render/, pure, with the lines and the dots of the tracks and the
                   POIs in strokes.rs, the fills of the POIs and the colour of the areas from the
                   `Scene`). layer.rs also holds
                   the WMS of the BfN and the routes of Waymarked Trails (`TileLayer`, `Routes`)
src/areas/         the protected areas along a track: the WFS of the BfN (bfn/, with the read of the
                   GeoJSON answer in geojson.rs and the `Intersects` filters along the track in
                   filter.rs), Overpass (overpass/), the parts of a track near a region, the
                   simplification, the fit to a byte limit and the split of a long track into
                   several queries that `pois::query` shares (corridor/, pure), the outline of
                   Germany from Natural Earth (germany.rs, pure), the sections of a track inside
                   each area, the drop of OSM doubles and the stats (sections/, pure), the fetch
                   (mod.rs)
src/pois/          the POIs along a track: the OSM tags of each category (categories.rs, pure), the
                   Overpass query with `around` in each tag statement and the simplified track
                   (query/, pure), the km and the distance from the track (along.rs, pure), the
                   kept tags and the facts of the popup: the opening hours, the tags in words, the
                   elevation of the track, the next water and the water gaps (facts/, pure), the
                   read of the offline file along a track: the parts inside the coverage, the boxes
                   and the parts outside (local/, pure over an open file), the fetch (mod.rs)
src/sheet/         the A4 sheet of an adventure as a PDF: the read of the store (`prepare`) and
                   the write of the PDF into the cache (`write`, mod.rs), the rows, the water
                   gaps, the transport and the heights of the maps (content.rs, pure), the split
                   of the track into the sections of the map pages (sections/, pure), the pages
                   in millimetres: the map pages with the labels, the head, the transport and the
                   notes (layout/mod.rs), the profile (layout/profile.rs) and the list pages
                   (layout/lists.rs), pure, the font search and the krilla writer (pdf.rs), the
                   map of a section with the areas of the offline copy (map.rs), the checklist of
                   a packing list with the weight chart for `:sheet` of the Gear tab (packing/,
                   pure), the forecast of a place on one page in 3 rows of 4 days with the
                   icons by weather code (weather/, pure), the right pane of the Transport tab
                   (transport/, pure)
src/chart/         pure and without ratatui: the weight bars of a list (bars.rs), and the braille
                   curve and the rounding of a range that the profile shares (braille/), the rain
                   bars (rain.rs), the hour axis and the distance axis of the profile (axis.rs) and
                   the 256-color indexes (colors.rs) of the weather bands, the map of the tracks in
                   braille dots (track.rs), the samples, the scale and the chart with its axes of
                   the profile (profile/), and the fit of the tracks into the box that the braille
                   map and the tile map share (fit.rs)
src/tui/           mod.rs (the terminal setup, the pausable reader thread), tabs.rs (Tab with its
                   glyph, the tab group of the bar), links.rs (pure: the request `Navigate` of a tab
                   for another tab, and the packing lists and the linked adventures that the loop
                   shares at each tab change), picker.rs (the keys and the box of the picker of
                   `PLAN.md`, for Gear and Routes), prompt.rs (pure: the keys and the label of a
                   prompt for Gear and Routes, the question of a removal for Gear and Weather),
                   web.rs (the link prompt parse, the check of a
                   web URL and the open with `open`, for Gear and Routes), sources.rs (the second page of
                   the help: the data sources with their full credits), clock.rs, pictures/ (the
                   shared picture store: the icons and the one map picture, `PictureKey`), session/
                   (mod.rs: `H`, `L`, the tab clicks, `navigate`, `share_links` and the dispatch of
                   the events and the messages, command.rs: the run of the command line and the
                   trait `CommandTab`, event_loop.rs: the tokio loop over the events and the `Msg`,
                   the draw, and the trait `Lend` of the editors of Ctrl-G and the file picker of
                   `:import`, editor.rs: the shared Ctrl-G run and the web
                   open of the Gear, Weather and Routes sessions, task.rs: `caught` and `blocking`,
                   which turn a panic of a task into an `Err`, tests/ with one file per topic. gear/: the
                   edits through the store and the editor of Ctrl-G. weather/: the fetch, the
                   lookups, the commands and the messages. routes/: the reset of the view of `Tab`,
                   shapes.rs: `follow_selection` and the load of the track shapes in
                   `spawn_blocking`, one task at a time, map.rs: the task of the map with the fetch,
                   the render and the trim, edit.rs: the edits, the layer of `zm`, the packing list
                   of the Packing list box and the merge of `:merge` through the store, editor.rs: Ctrl-G, import.rs: the
                   two tasks of `:import` and the save, picker.rs: the file picker of `:import`
                   through the lend, places.rs: the place search of `ob`, pois.rs: the
                   task of the POIs and `r`, forecast.rs: the task of the forecast of the
                   selected adventure), gear/, weather/ and routes/ (one tab each)
src/tui/command/   the command line of `:`: one table of `frame::CommandSpec` per tab, the parse,
                   the completion and the live names through the helpers of tuilibr, the line and
                   its view (mod.rs, pure), the box of `:help` (help.rs), tests.rs
src/tui/prefix.rs  the `Pair` tables of the prefix keys `g`, `o` and `z`, which feed the key handler,
                   the hint in the status bar and the section `Prefixes` of each help, and the
                   shared `KeyMap<A>` with the start of each key (`step`), pure
src/tui/gear/      app/ (the state: the entries, the content lines, the navigation, the filter, the
                   status, dialog.rs, editor.rs (the text of Ctrl-G), picker.rs, form.rs, order.rs
                   (the `o` order of the rows), edit/ with the Edit type and the edit keys per view,
                   links.rs for the details, routes.rs for `gr`), draw/ (entries, closet, lists,
                   list, details (the chart, the note, the links and the section `Routes`), chart,
                   body, form, picker, status, icon), colors (the category colours), mouse/, keys,
                   format, help
src/tui/weather/   app/ (the state: the places, the navigation, the filter, the add dialog with
                   `push_place`, open.rs for the place of `gw` and the scroll to a day), draw/
                   (places, weather, bands/ for the bands of 3 to 5 days with the layout of the
                   rows, the line of the current time, the rows and the rules, the headings, the
                   curve and the bars, the icons, the wind and the hour axis, header/ with the sun
                   row, icon, status), mouse/, keys, format, help
src/tui/routes/    app/ (the state: the two groups and the cursor, status.rs for the message row,
                   the mode and the overlay,
                   shapes.rs for the cache of the shapes of the last 8 adventures, filter.rs for the
                   `/` filter, merge.rs for the pick and the question of `:merge`, map.rs for the state
                   of the map picture, links.rs for the picker of the Packing list box, `gp`, `gw` and the open of
                   `gr`, dialog.rs for the prompts, the draft of the notes and the questions,
                   details.rs for the boxes of the details (`DetailBox`, `GRID`), the focus, `i`
                   `e` Esc and the inner cursors of the POIs and the links, edits.rs for the
                   adventure keys and the reload after an edit, editor.rs for Ctrl-G, import.rs for
                   `:import`, forecast.rs for the forecasts of the adventures in memory and
                   `App::forecast`, places.rs for the place search and the picker of `ob`, fetches.rs for the
                   fetches of the areas and the POIs, pois.rs for the shown POIs, `Enter`, Esc,
                   `og`, `oo` and `ow`), zoom.rs for the zoom, the pan and the margin of the tile map (`MapView`,
                   `Drawn`) and the part of a track inside the box for the profile, draw/pois.rs for the four POI boxes, draw/ (list, details with the
                   header, map/ with the tiles and the attribution (tiles.rs), the popup of a POI
                   (popup.rs), the braille map
                   (braille.rs) and the legend of `zl` (legend.rs), below.rs with the contents of
                   the boxes: the profile, its legend and its reserve of rows, the areas, the
                   transport, the links, the packing list and the notes, boxes.rs with the layout
                   of the boxes, forecast.rs with the lines of the Forecast box, status),
                   mouse, keys/, format, help, dates.rs (the dates of `d`, pure), path.rs (the path
                   of `:import` with `~`, quotes and backslashes, pure)
src/tui/transport/ app/ (the state: the search at the top: the field of the start (no place:
                   home) and the line, both with spoken times, Tab, the completion and the keys (form.rs), the read of the
                   places, the place search and its picker (places.rs), the results, `a` with the
                   replace question and the refusal of a duplicate (results.rs), `x`, `A`, `od`,
                   `gr`, `gp`, the questions and the box of `j` `k` (saved.rs), `gt` and `R`
                   (open.rs),
                   the keys, the cursor, the scroll and the mouse (actions.rs), tests/ with one file
                   per topic), draw/ (list.rs: the pinned search and the transports, detail.rs: the
                   results or the boxes of the two ways, status.rs), format/, help, keys, when.rs
                   (the moment of the spoken times of both fields: the merge, the anchors, the roll-over to
                   tomorrow, the DST gap and the first full hour after an arrival, pure). The
                   session is src/tui/session/transport/
docs/HUB-PLAN.md   the hub: the tabs, the milestones H0 to H10 and the decisions
docs/PLAN.md       the design of the Gear tab, its milestones and its decisions
docs/SHEET-PLAN.md the PDF sheet of an adventure: the facts, the decisions and the milestones
lists/             the lighterpack exports of the maintainer, ignored by git
../tuilibr/        the shared screen frame, a sibling crate (path dependency)
```

A milestone that adds a module adds its line here.

## Gotchas

- `[lints.cargo] unused_dependencies` ignores `[dev-dependencies]`. `just audit` runs cargo-shear
  for those and for empty files.
- The TUI owns stdout. Never print in the TUI code. Use `tracing`. The commands `glisr list`,
  `glisr import`, `glisr export`, `glisr weather list`, `glisr route export`, `glisr route list` and
  `glisr backup` write to the `Write` that `run` takes from stdout, so the tests read their output.
  `glisr weather add`, `glisr route import` and `glisr route merge` ask on stdin and stdout. Only
  `glisr paths` prints, with `#[expect(clippy::print_stdout, reason = "...")]`.
- A background task never touches the app state. It sends a `Msg` to the loop. A test of the network
  points the base URL of the session at the test server of `src/http/server.rs`. A shape result of
  an adventure that a merge changed is old: the session drops it (`App::stale`) and loads the shapes
  again.
- A tab asks for another tab only through `take_navigation()`. `Navigate` has a variant for each
  tab. The loop owns the `TabBar` and calls `left_tab()` of the old tab. The adventures of the
  Routes tab can hold the id of a list that the Gear tab removed. The Routes tab and the Transport
  tab read a linked packing list only through `App::packing_list`.
- Overpass gets POST requests, and a test reads the form body with `Server::bodies()`. The areas go
  into the store per source. A complete source replaces its rows and gets a mark in `area_fetches`.
  A failed source (a failed layer, a failed service or a `remark`) keeps its rows and its old mark.
  A partial source (`Outcome::Partial`) loses its mark. `AreaWrite::mark` is an `AreaMark`: `Set`,
  `Keep` or `Drop`.
  The marks load into `Track::area_marks`, and the Areas box counts a track with both marks as
  fetched. The automatic fetch asks only the unmarked sources, and `r` asks all. After the start of
  a fetch that asked a web service (`Fetched::web` of the POIs and of the areas), `r` waits
  `fetches::PAUSE` (30 s). Else `Fetches::offline_only` ends the pause, also for a result that
  drops. A session test that stores invented areas and wants no fetch writes both marks and loads
  the adventures again. The status row shows the error or the note of a fetch only while its track
  is in view (`App::shows`). A fetch clears only the error that its own kind wrote
  (`Fetches::shown`).
- No test asks Overpass for the POIs. The session tests of Routes set `Session::poi_site` to `None`,
  and a POI test sets `Interpreter::below(server.base())`. `areas::overpass::ask` lets one Overpass
  request run at a time, for the areas and the POIs. It asks the instances of `INTERPRETERS` in
  order. Only the status 400 refuses the query. Each other failure passes the query to the next
  instance, also a 403 of a mirror. After a round with 429, 502 or 504, it waits and asks again. The session drops a `PoisFetched` of
  a changed track (`Stamp`). The start of a POI fetch removes the POIs and the mark of its track
  (`Store::clear_pois`). The first remark of Overpass ends the POI fetch and stores no POIs. A
  complete POI fetch marks its track in `poi_fetches`, also with 0 POIs. `follow_pois` reads the
  mark through `Store::pois_fetched` and does not ask again, but `r` still asks. A new import drops
  the mark through the cascade.
- A POI category gets its group from `PoiCategory::group`: Water, Food, Sights or Stay & go. The
  colour of a group comes only from `tui::routes::draw::poi_color`, for the tile map, the braille
  map, the legend and the box. All protected areas take `draw::AREA_COLOR`. Every colour of the map
  is a bright ANSI slot of the terminal theme (the maintainer, 2026-12-08). The tracked track is
  LightGreen, the planned track LightMagenta, and the areas and the marker LightRed. The POIs are
  Water LightBlue, Food LightYellow, Sights LightCyan and Stay & go White. `load_map` resolves all
  colours to RGB with the terminal palette into the `Scene` (`poi_colors`, `pin_ring`, `area_color`,
  `marker_color`). The BfN overlay mixes in the area colour at 0.38 of its alpha. The marker has a
  radius of 3.5 px.
- The order of `PoiCategory::ALL` decides the category of an element with two tags: supermarket,
  bakery and fuel come first. The tree rule asks for `denotation=natural_monument` with
  `also: natural=tree`, because a query for every `natural=tree` gets every street tree of a town.
  The query asks by key and value only, and `category_of` drops the rest of each rule. A peak needs
  `wikipedia` or `wikidata`, and a viewpoint needs a name (`Rule::needs`). A shelter is no bus stop,
  field, sun or changing shelter (`Rule::not`).
- A box of POIs lists rows (`App::poi_rows`, `facts::rows`). The POIs of one category within
  `facts::row_m` of the last POI of a row share that row, as a chain, `4× Linde, Post, …`. `facts::row_m` is
  1000 m on a bike trip, else 300 m. The inner cursor moves over the rows, and Enter takes the
  first POI of a row. A click on the map opens the popup of the clicked POI and gives the Map box
  the keys. The cursor row of a details box patches each span with the selection, because the
  colour of a span wins over the style of its line.
- A trail that passes a POI twice, as an out-and-back trail passes a spring, holds the POI twice:
  `pois::along::place` gives one copy per pass, with the km of that pass. Two passes lie more than
  twice the corridor apart along the track. A POI on its pass goes by `Poi::key`, the OSM id and
  the metre: the focus, the popup, the inner cursor and the numbers of `facts::numbers`.
- No test asks the BfN or Overpass. The session tests of Routes set `Session::area_sites` to `None`,
  and a test of the areas sets `AreaSites::below(server.base())`. The WMS overlay uses
  `Sources::below` with `<base>/wms`. The BfN wants the parameter order `SERVICE`, `REQUEST`,
  `VERSION`. The WFS gets one GET per layer and per filter. A filter is an `Intersects` on `shape`
  with a `gml:MultiCurve` of the track parts near Germany, and each URL has 7000 bytes or less. A
  POST answers with a redirect, and `DWithin` and `fes:Or` answer 400. A BfN request gets one retry
  after `RETRY_WAIT`, only after a network error, a 5xx or 429. `AreaSites::below` sets the wait to
  zero. When the retry fails again with a network error, a 5xx or 429, the BfN fetch stops and the
  BfN counts as down. A 400 or an answer that does not parse fails only its layer.
- Overpass gets only the parts abroad, with `around` and at most 8 `is_in` statements per query. A
  track splits into several queries (`corridor::split`) in two cases. For the areas, its simplified
  line is more than 250 m from the track. For the POIs, the line is more than the corridor from the
  track, or the corridor covers more than 150 km². A query over `QUERY_LIMIT` or more than
  `overpass::MOST_QUERIES` queries send no request. The simplification of a BfN filter is
  `corridor::within`, not the Douglas-Peucker of `geo`, because it measures in metres. A track fully
  inside Germany asks only the BfN, so a test of Overpass needs a point abroad. The session drops an
  `AreasFetched` of a changed track (`Stamp`).
- The overlay shows from zoom 8, offline and from the WMS. A half of the overlay that loaded stays,
  and only an overlay without any half pauses for 10 minutes. The tile client has a connect timeout
  of 3 s, and only a connect error sets `offline`.
- The map scrolls row by row. It draws whole into a buffer of its own (`draw_map`), and the picture
  shows its rows in view with `place_crop`. Each picture has a margin around the box
  (`map::capped_margin`) and asks for at most twice the tiles of its box. A drag inside the margin
  moves only the crop. The release, or the margin on an axis that moved, sets a new centre and a new
  spec. Until the new picture comes, a picture that differs only in its frame stands in with its
  crop (`MapSpec::same_scene`). A draw test reads the crop from the flush of `PictureCache`
  (`tests/zoom.rs`, `crop_of`).
- Each grouped POI row has one number along the track over all groups (`facts::numbers`, the index
  of `facts::rows` plus 1). The POI boxes start each row with it. The tile map draws it as a label
  of cells right of the first POI of the row (`draw/map/labels.rs`), black on white. When a label
  covers another label or leaves the box, the map leaves it out.
- A click on the tile map beside the POIs closes the popup (`map_mouse`). While a picker, a prompt
  or a question is open, a click on the map outside the picker box is Esc
  (`session::routes::Session::handle`, `ScreenLayout::picker` from `draw_picker`).
- `MapView::steps` is signed: `-` zooms out below the fit down to zoom 0 (since 2026-12-08), because
  the fit after Enter on a POI is the box of `FOCUS_M` around it.
- `App::map_view` belongs to the adventure in view. `follow_selection`, `0` and `Enter` on a POI
  reset it. Esc keeps it, and `MapView::around` keeps the POI in the centre of the fit. The draw
  writes `map_view.drawn`, and it is `None` while the tile map is not in view. Then `=` and `-` show
  an error, and `0` still leaves the POI box. `=`, `-` and `0` work only in the Map box.
- After a zoom or a pan, the profile shows the part of each track inside the box of the map
  (`MapView::track_span`). `MapView::boxed` is the one computation of the box for the tile map, the
  braille map and the profile. `view_frame` keeps the frame of the fit in `MapView::fit`. When
  `drawn` goes back to `None`, the frame stays. Thus the profile follows a key before the next draw
  and keeps the cut while the map is out of view. The legend keeps the numbers of the whole track
  and adds `km a–b`. The profile shows the whole track in three cases: at the fit, before the first
  tile map, and with no track point inside the box.
- The session passes the left drag and the left release only to the Routes tab
  (`session::mouse_drags`), and only there `changes_screen` draws for them. Ctrl+wheel keeps the
  focus, and a drag keeps the list focus during the pick of `:merge`.
- Each search of the Transport tab sends three requests: the first page of MOTIS, then the page
  before and the page after with `pageCursor` (`transit::plan`). `Plan::joined` shows the last
  earlier connection on top (the first later one for `arrive by`), and keeps every connection of the
  three pages in `Results::all`. `a` stores the same connection before and after the chosen one in
  `TripDraft::neighbours` and in the columns `earlier` and `later` of `trips`. `transit::neighbours`
  takes the closest in time with the same lines and stops, else with the same stops, else with the
  same kinds of rides, else none. MOTIS names a line with its train number, `RB25 (74660)`, so most
  matches come from the same stops. The sheet and the boxes of a saved way show them with their
  legs, in the order of the time. A failed further page only drops its neighbours. A test of a
  search counts three requests.
- When the Deutschlandticket covers each ride, a connection gets ` · DT`
  (`transit::booking::deutschlandticket`). The ticket covers a ride of the local or the regional
  transport with no stop more than `germany::MARGIN` outside the outline of Germany. A ride abroad
  gets ` · abroad` in its leg row. glisr marks only and filters nothing (the maintainer,
  2026-12-09). The bahn.de link of `od` takes `[transport]` of the config: the BahnCard in `r` and
  the Deutschlandticket in `dltv` (`booking::traveller`). The discount ids come from
  `bahn.de/web/api/angebote/stammdaten`. The link writes the departure in Europe/Berlin time,
  whatever zone the Mac uses, because bahn.de reads `hd` as German time.
- The legs and the trips show the times of the timetable: `scheduledStartTime` and
  `scheduledEndTime` of MOTIS, else `startTime` and `endTime`, which hold the delay
  (`transit::itinerary`). The bahn.de link and the check of a saved trip need the timetable.
- Transitous needs `http::USER_AGENT` and allows light use only. No test asks it. A test of the
  search sets `Session::site` to the test server and `App::zone` to UTC. The test server also serves
  the geocoder `/api/v1/geocode`. `gt` asks `/api/v1/reverse-geocode` of `Session::site` for the
  stops near the track end, so a test of `gt` serves it too. An app test of `gt` without the stops
  calls `tests::gt`. Transitous answers a search before today with HTTP status 400. `run_search`
  refuses such a moment of the way there or back with an error and sends nothing. On a past trip,
  `gt` and `R` leave the date out, so the search goes from today (`fill_way_there`, `search_back`).
  The bar of the Transport tab shows `transitous.org/sources`, so a test of it draws 140 cells or
  more. The Transport tab lists every saved transport. The search at the top is cursor 0. A test of
  the order sets `App::clock`.
- The search of the Transport tab has two fields. `SearchForm::from` is the start, and a start
  without a place is home (`App::home`). `SearchForm::line` is the destination. Both fields go
  through `when::parse` and can hold a spoken time. `when::read` merges a date in one field and a
  time in the other. When both fields hold a date or both hold a time, it gives the way back
  (`when::Back`). A way back before the way there is an error. `Search::back` carries it,
  `Command::Save` hands it to `App::saved`, and `saved` runs the search of the way back through
  `search_back(id, Some(back))`. `↑` and `↓` move the days that the merged read gives, and a search
  there and back moves both ways. `App::start_name` reads only the start. `gt` fills both fields,
  and Tab changes the field. `s` gives the keys to the line. When a start name is no Weather place,
  glisr asks the geocoder of Transitous, as for the destination. `transit::stops::geocode` puts the
  stops first and drops a place within 500 m of a stop and a stop of the same name within 500 m.
  `transit::stops` drops a hit without a name. A bare hour after a place is a word of the place:
  `Bern 18` searches the place `Bern 18`, and `Bern at 18` departs at 18:00. When the name of a `gt`
  search holds a date or a time, `fill_search` shows an error, and the save links no adventure
  (`App::attachment`). A test of the search keeps home starred.
- A test list without a year in its name is a template, from `add_list`, the import and a migration.
  Only template lists show in the picker of the Packing list box. Its copy takes the list kind of
  the adventure activity. `t` changes the kind of a linked trip list, never of a linked template.
  Both set `routes::Session::gear_stale`, and `share_links` then loads the library of the Gear tab
  again.
- Before a test rolls the schema back below a version, it undoes the newer steps. `undo_v20!` and
  `UNDO_V15` to `UNDO_V19` are in `store/tests/mod.rs`.
  - Below version 20: drop `trips.earlier` and `trips.later` (`undo_v20!`). `UNDO_V19` includes it.
  - Below version 19: run `UNDO_V19`. `UNDO_V18` includes it.
  - Below version 18: run `UNDO_V18`. `UNDO_V16` includes it.
  - Below version 16: run `UNDO_V16`. `UNDO_V15` includes it.
  - Below version 15: run `UNDO_V15`. `UNDO_V14` includes it. A test that drops `trips` without
    `UNDO_V14` also drops `transports`.
  - Below version 13: drop `rows.packed` and `lists.template`.
  - Below version 11: drop `area_fetches`.
  - A hand-written roll-back drops `poi_fetches` before `tracks`, and `adventure_parts` before
    `adventures`.
- A trip in parts keeps its span in `adventures.start_date` and `end_date`, and its ranges in
  `adventure_parts`, only for 2 or more ranges. Read the ranges only through `Adventure::ranges`,
  and the range of the forecast, `gw` and the transport through `Adventure::range_on(today)`.
  `meteo::route::Stamp::of`, `meteo::route::days` and `links::weather_request` take `today`.
  `model::joined` is the one rule for the join of ranges: the merge plan and the tracked import use
  it. The picker of `A` in the Transport tab uses `tui::routes::format::adventure_dates`. The days
  of a tracked track are one range per segment, joined with `model::joined`
  (`tracks::import::days`). A split carries the ranges of the moved track, the hash of its file
  and the status and the page that it read. `Store::split_adventure` refuses a track, a status
  or a page that changed after the plan. The sorted times of a segment split at each gap of more
  than 7 days, and only the largest group counts: the days and the duration of an import leave
  a stray time out (`stats::trusted_times`). The ranges of the
  remaining adventure that lie wholly inside the moved days go away in the same transaction
  (`drop_moved_days`).
- An adventure and its packing list share one icon set: `Activity::list_kind` gives the `ListKind`,
  and `kind_icon` and `kind_color` of the Gear tab give the picture. The nights of a trip are a pure
  function of `tui/routes/format`, and the store does not keep them.
- The details header of Routes does not scroll, because Kitty cannot clip its picture. Its 4 rows
  hold the name with the dates and the region, the facets with the base weight, the time of the
  transport there and back and the weather of the trip (`forecast::summary`), and one row per track
  without the areas. The status shows nowhere, because the list groups the adventures by it. The map
  follows the header without a second rule. The short header holds only the name line and moves the
  facets and the rows of the tracks into the column. A cut list entry shows no picture.
- The edits of the Routes tab give the shown name with the id (`store::Shown`). The store refuses a
  row with another name ("changed outside glisr"), because SQLite reuses ids. An edit of an
  adventure that the screen no longer shows is an error ("the adventure is gone"), never a write by
  a bare id. `zm` and a new link compare the name too. After each failed edit, the Routes tab loads
  the adventures again. A bare `AdventureId` writes without this check: only the CLI and the tests
  use it.
- `App::reloaded` drops the shapes of each adventure whose tracks changed (`areas::Stamp` per track)
  and resets the map of the selected one. When the selected adventure is gone, the details and the
  map view reset. When the POI left the track on top, `follow_selection` ends the POI focus. It
  keeps `profile_marker` within that track.
- `Shape::metres` holds the distance from the start of each point of `lines`. Build a `Shape` only
  with `Shape::new` or `Shape::of`. `point_at` and `MapView::track_span` take a `&Shape`. The
  details column draws only the rows in view. A box cut at the top or at the bottom draws into a
  piece with one extra border row on that side, and the copy leaves that row out (`draw_box`).
- Open-Meteo labels all hours with the offset of today. `answer::wall_clock` converts them to the
  zone of the forecast, so the day of a change of the summer time has 23 or 25 hours.
- The packing sheet is a PDF. Its first page holds the head and the weight chart: one bar per
  category in its Gear colour (`tui::gear::colors::category_color`), at most 30 bars. This colour is
  the reason why `tui::gear` is `pub(crate)`, as `tui::weather` and `tui::transport` are for their
  `format`. One column across the page at 7 pt follows, with lines of 3.2 mm. A page holds 85 lines,
  and each page before the last adds a last line for `turn over →`. The head and the chart lines
  come off the first page. No row is cut. A category that does not fit the rest of a page starts the
  next one. Only a category longer than a page goes on with its heading and `(cont.)`.
- An append and a merge move the routes of both GPX files into the sorted segments (`file::append`).
  `Store::adventures` reads in one read transaction, as `Store::load` does. A cached tile that is no
  PNG counts as missing (`map::fetch::is_png`). `Fetches::forget` also drops the error and the note
  of the id.
- The box `Water gaps` stands next to the box of the water. The grid rows below the profile are
  Water | Water gaps, Food | Stay & go, Sights | Protected areas (the order of the sheet). The box
  lists each stretch of `pois::facts::gap_min_m` (15 km on a bike trip, else 5 km) or more without a
  POI of the group Water. The stretches go from the start through each water point to the end of the
  track on top (`facts::water_gaps`). The longest is in bold. The first and the last stretch always
  stay, also below the minimum: they give the water to carry from the start and to the end. Water
  at the start or at the end leaves no such stretch. When no stretch between them reaches the
  minimum, the longest of them stays. `facts::Gap` carries the marks `first` and `last`: the box
  shows `first water` and `last water`, and the sheet `to the first water` and `after the last
  water`. The
  box shares the fetch state of the POI boxes (`draw::pois::fetch_state`) and waits while a fetch
  runs. A failed or noted POI fetch gives no water gap.
- The Forecast box starts with the sunrise, the sunset and the daylight of the first day at the
  start of the track (`forecast::sun_text`, `sky::sun_times`). The line needs no forecast, so it
  shows for every adventure with dates and a track. The forecast request asks for no sunrise and no
  sunset.
- The sheet is for the time before the trip: the track on top (`Adventure::top_track`), which holds
  the POIs and the areas, no post-trip notes and no links (`docs/SHEET-PLAN.md`). The map pages come first. `sheet::sections::plan`
  splits the track into sections of the same length, one page each, as few as give maps of 1:50,000
  or finer, at most `MAX_PAGES` (4). A map page holds the map of its section and its profile with
  both scales. The map shows the layer of the adventure, the rest of the track grey, the areas of
  the offline copy and the numbers of `facts::numbers` as labels. The sheet map takes
  `tracks::stats::bounds`. The map is one zoom level above the fit (`sheet::map::frame`), so the
  tiles shrink and print sharp. The render draws the track and the POI dots `render::WIDE` times as
  wide (`Scene::wide`). The first page starts with the head, the way there and back side by side and
  the notes, so its map is lower (`Content::first_map_mm`). The note lines that do not fit above the
  map at 80 mm (`Content::first_note_lines`) follow the map pages on pages of their own
  (`layout::note_pages`), so no note is cut.
- The list pages of the sheet follow with every row of the track: Water, Water gaps, Food and
  resupply, Stay and go. Each row gets one line, filled into two columns of 92 mm with 78 lines each
  at 8 pt by `list_pages` (`COLUMN_LINES`, `COLUMNS`), never cut. The number, the km and the
  distance never shrink, and only a long name ends in `…`. The km of a row has 6 characters, for a
  track of 1000 km or more. A list that goes on on a new page repeats its heading. Sights and areas
  print no list. The water gaps show only for a track with POIs.
- Each page of the sheet is A4, 210 × 297 mm, with a margin of 10 mm: a content box of 190 × 277 mm
  (`layout::MARGIN_MM`, `content::PAGE_MM`). `sheet::layout` is pure. It gives the texts, the lines,
  the boxes and the map pictures of each page in millimetres, and the baseline of a text is its `y`.
  `sheet::pdf` hands the layout to krilla. The font is Berkeley Mono from `~/Library/Fonts` or
  `/Library/Fonts`, else Menlo from `/System/Library/Fonts/Menlo.ttc`. skrifa finds the faces by
  their weight. The font is monospaced, so the width of a text is its character count times the
  advance of `0` (`Fonts::advance`). A test that needs the font reads Menlo through
  `sheet::pdf::tests::menlo()` and passes untested without it. krilla writes `/Type/Page` without a
  space, and `sheet::pdf::tests::page_count` counts these dictionaries. The sheet tests take the
  advance `ADVANCE` and the texts of a page `texts` from `sheet::layout::tests`.
- `glisr route sheet` and `:sheet` of the Routes tab share `prepare` and `write`. Only one `:sheet`
  task runs at a time (`Session::writing_sheet`), and `prepare` runs inside that task. A new sheet
  removes the older PDFs of its kind and id by their exact paths (`write_sheet`). `:sheet` of the Gear tab writes the PDF of the
  open list in the loop (`sheet::write_packing`), because it needs no network. `:sheet` of the
  Weather tab and of the Transport tab write in the loop too (`sheet::write_weather`,
  `sheet::write_transport`). The weather icon is the picture with the index of its WMO code
  (`sheet::weather`). It prints in a dark grey ink, because the white and the yellow tint do not
  show on paper. No test opens a browser: the CLI tests set `Sites::open`, and the session tests of
  each tab set `Session::open_sheet`. The CLI tests and the session tests of Routes point the tiles
  at the test server.
- Enter on a POI row and a click on a POI of the tile map (`App::click_poi`) open the popup and give
  the Map box the keys (since 2026-12-08). Esc on the map closes only the popup: the map keeps the
  keys, its zoom and its view. The second Esc leaves the map. `og`, `oo` and `ow` work on the map
  only while the popup shows (`keys::pairs` takes `popup`), and `App::cursor_poi` gives the POI of
  the popup there. `App::poi_at` finds the nearest POI within one cell from `map_view.drawn` and the
  pan. When the drag did not move, the release counts as a click (`MapView::moved`). Else the
  release is no click. The braille map takes no click.
- Inside the box `Elevation profile`, `h` and `l` move the marker one km along the track on top
  (`app/marker.rs`, `App::marker`). The profile draws a red `┃` at its km and a line with the km and
  the elevation under the legend. That line counts in the rows of the profile. The tile map draws
  the marker into its picture, a red dot in the dark ring of the POIs (`MapSpec::marker`,
  `Scene::marker`). `MapSpec::same_scene` ignores the marker, so the old picture stands in until the
  picture with the moved marker comes. The braille map draws a red `●` from the `Viewport`. The
  marker shows only while the user is inside the profile. The map centres on the marker at each step
  (`follow_marker`, `tiles::share_of`) and keeps its zoom. Meanwhile, the profile keeps the cut of
  the start of the marker (`MapView::held`, `App::profile_span`), so the curve stays still under the
  marker.
- Below the header, the details are framed boxes: Map, Elevation profile, then a grid of two
  columns. Its last row holds Notes left and Post-trip notes right. The draw and the moves of the
  focus read one table, `GRID`. When a grid column gets fewer than `SIDE_MIN_WIDTH` cells, the grid
  becomes one column in the order of `DetailBox::ALL`. The draw writes `App::detail_grid` for the
  moves of the focus and `ScreenLayout::boxes` for the clicks. A click focuses a box and keeps the
  scroll. The column draws into a buffer of its own, and the map then draws its rows in view into
  the frame of its box.
- The inner cursors of the POIs and the links keep their line after a reload through `inner_place`
  and `restore_inner`. A POI goes by `Poi::key`, a link by its id. Each POI group has a box,
  `DetailBox::Pois(PoiGroup)`. A box lists and counts every loaded POI of its group on the track on
  top (`App::listed_pois`). `Store::adventures` loads only the POIs that the activity and the group
  of the trip show (`pois::facts::shows`). These are every water source, named shops, sights and
  stations, restaurants only on a group trip, and shelters only on foot. The store keeps every POI,
  so `t` and `:group` show them again. A test of a POI without a name takes a water category. The
  one inner cursor `poi_cursor` reads the list of the focused box (`focused_pois`), and `App::focus`
  sets it to 0 in another box. The popup and its next water read all POIs of the track.
- The popup of a POI stands next to the centre of the map (`draw/map/popup.rs`). It draws into the
  buffer of the whole map, so it scrolls with the map. It shows only while the POI is in the centre:
  a pan or a zoom at the pointer hides it. The tile map lies under the cells
  (`PictureCache::place_map` with `place_crop_under`). Thus only a cell with a ground other than the
  default covers the picture. The popup has the ground of the terminal (`frame::ground()`), else
  `Color::Black`. The keys of the popup stand in the message row (`popup_hint`), not in the popup.
- A picker, a form or the help covers the pictures with `PictureCache::cover`, not with a hide. The
  pictures of the frame go under the cells, and the box of `frame::dialog_box` has the ground of the
  terminal, so the pictures beside the box stay. While such a box shows, the selected entry of Gear,
  Weather and Routes draws without its ground (`overlay_shows`), because the ground hides the icon
  under it. When the terminal does not give its ground (OSC 11), `cover` hides every picture.
- The fetch keeps only the OSM tags of `pois::facts::KEPT` in `pois.tags`, as a JSON object. `name`
  and `opening_hours` have columns of their own. A row of an older fetch has no tags until `r`. `ow`
  adds `https://` to a website without a scheme and opens it through `web::open`, so a tag with
  another scheme never opens.
- A prompt keeps its text on an error, and the error takes the place of its label until the next key
  (`prompt::label`). `Store::set_notes` takes the stored text that the edit started from. When the
  store holds another text, it refuses the write. After a refusal, the notes prompt opens again with
  the new stored text, a blank line and the draft.
- `i` has no import. In the details, `i` and Enter enter the focused box (since 2026-12-08). Inside
  the POIs and the Links, Enter keeps its own use. `e` edits. On the boxes of the notes, `e` opens
  the prompt of the note, as `i` does, and Ctrl-G in the prompt opens the editor. Inside the Links
  box, `e` edits the link under the cursor. On the other boxes, `e` does nothing. In the list, `i`
  does nothing. Only `:import` and `glisr route import` import a GPX file. A routes session test
  runs the import with `Session::import` and `after_command`.
- A transport stands alone: the way there and an optional way back. The removal of an adventure
  keeps its transport without the link. The Routes session records each removed or merged adventure
  in `removed`. `share_links` hands it to `transport.app.forget_adventure` before the adventures
  load again, because SQLite can reuse the id.
- A test of the place search of `ob` sets `Session::place_site` to the test server. The Routes tab
  gets the transports from the Transport tab in `share_links` for `gt` and its hint, and reads the
  transport of an adventure only through `App::transport`. `gt` closes the search of the Transport
  tab and keeps an open question or picker.
- A test of the Transport tab builds transports with `app::tests::{transport, ridge_transport}`.
  `ridge_transport(true)` is there and back. The kind compares the stop names of the rides, so a
  test of "back from another place" changes the `from` name of the first ride of the way back.
- The target of `R` (`Way::Back`) ends with the save of the way back and with the removal of its
  transport (`App::set_transports`), also for the shown results. Else a later `a` asks to replace a
  way back that the search does not belong to.
- SQLite reuses the id of the newest removed row (no `AUTOINCREMENT`). `Store::set_regions` matches
  the id and the name, so a reused id gets no old region. The tab change loads the adventures of the
  Routes tab again from the store (`share_links`), so a session test that builds invented adventures
  writes them into the tempdir store. A list removal in the Gear tab removes its links from
  `gear.app.adventures` at once. A removal or a merge of the adventure of a pending `:import` ends
  the import (`adventure_gone`). The join of `:import` runs outside the loop
  (`tracks::import::loaded`).
- The Routes tab has one track view. The track on top is the tracked track, else the planned track
  (`Adventure::top_track`). The POIs, the areas, `r` and the fetch stamps use it.
  `App::follow_selection` resets the map of another adventure (`App::followed`). The session calls
  it after each event and each message. A new path that changes the selection outside the session
  must call it too.
- The planned track under a tracked track has no dim in the terminal (the maintainer, 2026-12-08:
  the light magenta of the theme was too soft). On the tile map, it has a little less opacity
  (`UNDER_ALPHA`) and the thinner line. The tracked track has the alpha `TRACKED_ALPHA`. The tile
  render draws all edges before the lines, so the magenta line shows through the green line. The
  profile draws both tracks on one scale (`chart::profile::chart` takes several series).
- `x` asks `y` (the adventure), `p` or `t` (one track), with only the keys of the tracks that exist.
  `:split` asks `p` or `t`, then `y`. `:import` always asks `p` or `t`.
- On the keys page of the help, `?` or Tab shows the data sources (`Overlay::Sources`). Any other
  key closes the help. The keys page of Weather, Routes and Transport names `? sources` in the
  bottom border (`HelpView::hint`), not in the title. Gear has no sources page.
- An import, an edit or a merge marks a running map task as stale (`MapState::stale`) and keeps
  `loading`, so no second task starts. The session drops the `MapRendered` of a stale task without a
  picture.
- The loop lends the terminal through `session::Lend`. A loop test uses the fake
  `gear::tests::InPlace`, and `lent` counts the lends. The session tests build with
  `file_picker = "none"`. A test of the picker of `:import` calls `use_file_picker` and sets
  `Session::pick_files`. No test starts yazi. The picker comes from `tuilibr::programs::picker`.
- `:import` runs one import at a time. Its network steps run in tasks, and the store write happens
  in the loop. `Store::save_seen_track` compares the `Seen` of the read with the stored track inside
  its transaction, and it refuses a changed track or another name. A test sets `Session::import_sites` to the test server and
  `Session::zone` to UTC.
- No test asks Open-Meteo for the forecast of an adventure. The session tests of Routes and the hub
  builders `session_on` and `session_with` set `Session::forecast_site` to `None`. A forecast test
  sets it to the test server. `routes::Session::new` already calls `follow_selection`. Thus give
  invented adventures no dates, or dates outside the 71 days before today to today + 16 (one day of
  slack on each side, `route::in_range`). Open-Meteo sends `null` for the weather code on the
  oldest 21 of 92 past days, so `PAST_DAYS` is 70. A past
  trip asks the same request with `past_days` (`meteo::route::past_days`), and the box then shows
  the weather that was. One forecast fetch runs at a time. A forecast stays fresh for 1 hour
  (`FRESH`), an error for `FETCH_PAUSE`. A result with another `meteo::route::Stamp` (days and start
  point) drops. `ForecastState::NoTrack` ("No track for a forecast") is a dated adventure without a
  track. The forecast keeps no cache file.
- The tab group takes 16 cells of the status bar: one Nerd Font glyph per tab, `" <glyph>  "`, with
  a slot of 2 cells. On a narrow screen, the bar hides its right groups first. A test of a right
  group draws a screen of 140 cells or more.
- Nominatim allows one request a second and blocks a faster client with the status 629 for a while.
  `glisr route import` takes many files. It waits `tracks::import::PAUSE` before the next file only
  when the last file asked a web service (`Services::asked_web`). A test of
  many imports uses a temporary profile and a test server, never the real service.
- The elevation fill asks Open-Meteo only for about one point per 90 m (`SPACING_M`) and for both
  ends of a longer step. The points between take the linear value over the distance. The Elevation
  API gets one request per 100 asked points. After 429, 502 or 504, it waits 1 s, 3 s and 10 s. A
  batch that still fails keeps no values, and the other batches keep theirs. A batch that stays busy
  after all waits stops the fill, and no further request goes out.
- No test asks a real tile server. The tile usage policy of the OSMF allows no bulk download and no
  prefetch. The render blends each tile over the background by its alpha. The store reads the
  retired layer keys `opentopomap` and `basemapde` as OSM Standard (`MapLayer::RETIRED_KEYS`).
  TopPlusOpen of the BKG has no zoom 19 (`MapLayer::max_zoom`): the zoom keys stop at 18, and `zm`
  lowers the zoom of the view (`MapView::cap`). Its credit names the year of today. The full form
  with the link to the data sources stands only on the sheet, because a URL does not wrap in the
  help. A test of the map points `MapTiles::sources` at the test server with
  `Sources::below(server.base())`. `Reply::header` gives headers, and `Server::heads` shows the
  headers of the requests.
- rusqlite 0.38 and newer read no `u64`. Read `COUNT(*)` as `i64` and convert it.
- `Store::connect` turns on `fullfsync` and `checkpoint_fullfsync` (`FULL_SYNC`), because a plain
  fsync on macOS leaves a commit in the drive cache. The tests skip them, because the syncs make the
  suite 15 times slower. `backup_to` syncs the copy of `VACUUM INTO`. Before `Store::open` migrates
  a file of an older schema, it writes the copy `glisr-before-v<N>-<time>.sqlite3` next to it.
- The frame, the terminal session, the text field, the time texts, the XDG directories, the atomic
  write, the capped log and the casts of a float to an integer (`tuilibr::cells`) come from the
  crate `tuilibr`. Do not edit `../tuilibr` from glisr. Do not copy its code into glisr. Send a
  change of a shared part as a request to the session that owns `../tuilibr`. That session runs
  `just check` there, then `just check` here. The maintainer commits the crate before the app.
- glisr is an app of tuilibr: `just apps-check` in `../tuilibr` runs `just check` here, and
  `just lints-diff` compares the lint tables. An intended lint difference gets one line with its
  reason in `[app.glisr]` of `tuilibr/lints-allow.toml`.
- `frame::accent()` is the one colour of everything active. A highlight of the active state goes
  through `frame::selection()`, `unfocused_selection()`, `pill()` or `accent()`, never through a
  colour literal of its own. The category colours are the one exception: `tui::colors` gives each
  category of a list one of ten RGB colours with distinct hues. The ANSI palette has too many blue
  tones for a chart. The heading block and the chart bar of a category take that colour. The list
  kinds keep ANSI colours. The closet and lists table headings take `DarkGray` with `White`. In the
  unfocused pane, `soften_headings` removes the dim of `frame::dim_pane` from these headings and
  gives them `colors::unfocused_heading()`.
- Only the module `offline` opens `osm.sqlite3`. `glisr backup` does not copy it, and `GLISR_HOME`
  moves it. Read it only through `offline::read::Offline`. The R*Tree tables are `pois_index`,
  `areas_index` and `places_index`, with the columns `west`, `east`, `south` and `north`. A point
  has a box of zero size. A query of the POIs reads the exact point after the R*Tree, because the
  R*Tree keeps 32-bit floats. `places_named` uses `LIKE` with `\` as the escape and ignores the case
  of ASCII letters only.
- No test runs osmium or asks Geofabrik. The CLI tests set `Sites::osmium` to
  `offline::osmium::fake`, which writes `offline/fixtures/export.geojsonseq` for `export`, and
  `Sites::geofabrik` to the test server. Only `glisr data update` needs osmium-tool.
- `glisr data update` writes `osm.sqlite3.new`, then renames it. A failed update keeps the old file
  and the downloads, so the next run keeps a `.pbf` whose MD5 matches. A successful update removes
  each download and each file between the steps by its path, and each `.osm.pbf`,
  `.osm.pbf.part` and `.poly` that an older run or a removed region left in the download
  directory (`update::leftovers`). The date of an extract in `meta`
  (`source.osm.<region>`) is the modification time of its `.pbf`, and a download sets it to the
  `Last-Modified` time of Geofabrik.
- `osmium export` writes a closed way twice, as a `LineString` and as an area. `update::read_export`
  writes the first POI of an id and skips the second. The read tests build their file through
  `read_export`.
- The offline reverse lookup takes the closest place within 10 km inside the coverage and the state
  of `offline::states` that holds the point. A point in no state, or without a place, goes to
  Nominatim. The offline names are local (the maintainer, 2026-12-08): München, Sachsen, Praha,
  where Nominatim gave Munich, Saxony, Prague. Thus `glisr route regions` proposes once to rename
  the stored English regions. It sleeps `PAUSE` only before a web request.
- `ob` lists the local hits first. The geocoder of Open-Meteo answers too, unless a local name
  equals the query (ASCII case-insensitive). A test of another module builds an offline file with
  `offline::write_test_file`.
- The DEM tiles sit in `<offline dir>/dem/` (`Source::dem_directory()`). The tiles are PixelIsPoint:
  the tiepoint is the centre of pixel (0, 0). `tracks::elevation::elevations` reads the DEM first
  and asks the API only for the asked points without a DEM value. The step `dem` keeps a present
  tile that starts with the TIFF magic, and downloads any other file again. It counts a failed
  download, refuses an answer that is no TIFF and removes each `.tif` outside the cells of the coverage by its
  path. A cell without land has no tile, and each update asks for it again. A point at a tile edge
  repeats the edge pixel and does not read the next tile. A test uses
  `offline::dem::fixture::tile()`.
- An area fetch reads the offline file first (`areas::Local`). If `meta` has `source.bfn`, it reads
  the BfN copy for the parts in Germany. It reads the OSM areas for the parts abroad inside the
  coverage. The parts outside the coverage ask the web. When that part fails, the offline areas stay
  with a note (`Outcome::Partial`), and the source loses its mark in `area_fetches`. The step `bfn` of
  `glisr data update` copies the two BfN layers, 500 features per page, with `STARTINDEX` after
  `TYPENAMES`. The first page with fewer features is the last. A full page without a new area id
  fails the step, and so does a layer of more than `MOST_PAGES` (200) pages. `offline::bfn::fixture` builds a test
  file.
- A POI fetch reads the offline file first (`pois::local`). A point counts as covered only when
  the coverage holds its box padded by the corridor. The parts outside the coverage go to Overpass.
  Overpass and the offline file give a POI its category from the order of `PoiCategory::ALL`, then
  drop the categories that the config does not list. When that part fails, the offline POIs stay with a note, and
  `Store::replace_partial_pois` writes no mark in `poi_fetches`, so `r` and the next start ask
  again. A test uses `offline::testing::source(dir)`.
- Offline first, then the web: the network is always there, but a service can be down (the
  maintainer, 2026-12-08). glisr has no setting that turns the web off. When the offline file is
  missing, old or fails to read, the web services answer the whole track. `Offline::areas` takes the
  `AreaSource` and filters in SQL. `shape::text` rounds each position to 6 decimals.
- The sources page of Routes shows the days of the offline copies. `use_offline` reads them once
  into `App::offline_dates` (`Source::dates`). The DEM notice is `offline::dem::CREDIT`, the text of
  article 6 (b) of the licence of the WorldDEM-90. Do not shorten it.
- A new source of the offline file is one entry in `offline::update::FURTHER_STEPS`. The step takes
  `&update::Environment`: the connection of the new file inside its transaction, the offline
  directory, the runtime, the HTTP client and the `Tools` with the base URLs (`Tools::bfn`,
  `Tools::dem`) that a test points at the test server.
- Read the offline file only through `offline::Source::open`. `routes::Session::offline`,
  `ImportSites.offline`, `weather::Session.offline` (the reverse lookup only),
  `tracks::import::Services.offline` and `geo::add::Bases.offline` hold it. A test sets `None`.
  `Sites.offline` of the CLI is a `bool`. `offline_source` loads the configuration only in
  `glisr route import`, `glisr route regions` and `glisr weather add`. The place search of the
  Weather tab keeps the geocoder and passes `None`.
- Each Nerd Font glyph takes a slot of 2 cells, because `unicode-width` gives 1 for the Private Use
  Area and many terminals draw the glyph wider. No text starts in the cell after a glyph. When a
  glyph stands directly left of the picker border, the picker box moves one cell right
  (`tui/picker.rs`, `is_glyph`).
- The loop gives each key to an open command line first (`session/command.rs`), before `H`, `L` and
  the tab. A tab gives its actions through `CommandTab`, and a command runs the action of its key.
  Thus a new remove key or fetch key changes its command too. `:delete!` answers the question of `x`
  with a `y` key. Enter closes the line, runs the command, then calls `CommandTab::after_command`. A
  waiting question or waiting results open only there, never in `close_command_line`. Else the `y`
  of `:delete!` can answer another question.
- The keymap has three tiers: single keys on the focused item, the prefixes `g` (go), `o` (open
  outside glisr) and `z` (view), and commands for rare actions. One `Pair` table per tab (`PREFIXES`
  in each `keys` module) feeds the key handler and the hint, and one `CommandSpec` table feeds the
  command line. Each tab has `KeyMap = prefix::KeyMap<Action>` in its `App` (`app.keys`). Its
  `action` calls `step` first: the release, the list key, Ctrl and the pairs end there, and only a
  plain key goes on to the `match` of the tab. A second key that does not complete a prefix only
  drops it, and a click and the wheel drop it too. The hint shows only in the normal mode. Inside a
  box of the Routes details, only the pairs of `routes::keys::pairs` start a prefix: the `z` keys,
  `gg` inside the POIs and the links, and `og`, `oo` and `ow` inside the POIs. The hint reads the
  same pairs. The place picker of `ob` (`App::places_found`) and the import question
  (`App::ask_import`) drop a waiting prefix. The pick of `:merge` keeps it, because it reads `gg`.
  The help of each tab builds its section `Prefixes` from `PREFIXES` (`prefix::with_help`). A help
  test makes sure through `with_help` that the help fits.
- Inside a box of the Routes details, only `?`, the `z` keys and the commands reach the tab. `:`,
  `H` and `L` stay global. Every other key that the box does not use does nothing. The commands have
  no focus: `:delete` runs `App::delete_command`, and `:reload` runs `App::fetch_key`.
  `CommandTab::tab_command` runs `:import`, `:kind`, `:merge`, `:sheet`, `:split`, `:group`,
  `:rename` and `:template`, and a session test can call it directly. `:kind` changes only the kind
  of the only track (`Store::set_track_kind`), because the kinds are unique per adventure. The
  session computes the times and the days of the new kind from the stored file (`edit::kind_facts`),
  as the import does. A tracked track gets its times, its days and the status done. A planned track
  loses its times and gets the status planned.
- The map draws no band along the sections of the areas. `za` toggles the overlay of the protected
  areas. With an offline file (`App::offline_areas`), the map task reads the shapes in the box of
  the picture (`areas::map_shapes`: the BfN areas, and the OSM areas whose centroid lies outside
  Germany). The render fills them (`strokes::fill_area`, which skips the points within `MIN_STEP_PX`
  of the last drawn point), in the whole coverage and without the WMS and its pause. Without an
  offline file, the WMS of the BfN answers, in Germany only. The profile gets its rows before the
  map (`details::map_rows`). Inside the Map box, the map takes every row below the header, so the
  box in focus is the box in view. The profile then keeps its rows below the screen. A draw test
  finds a box with `box_rows(rows, title)`.
- `zt`, and `t` inside the Map box, toggle the marked routes of Waymarked Trails (`App::trails`, off
  at the start, not stored). `layer::Routes::of` gives the kinds of the activity: hiking for a hike
  and a fastpack trip, cycling and MTB for a bike trip. `MapSpec::routes` carries them. The map task
  fetches them after the BfN overlay with the same first-tile rule (`overlays` with one `Half` per
  layer). A render `Overlay` without a `color` keeps the colours of its tiles. The credit row adds
  `layer::ROUTES_CREDIT`, because the CC BY-SA licence asks for it on the map. No test asks
  Waymarked Trails: `Sources::below` serves the routes at `<base>/waymarked/<kind>/`.
- The legend is one row in the bottom border of the Map box, right aligned, and off at the start.
  `zl` shows it. It names the tracks, the POI groups and the areas that the map shows. It draws only
  in a border that holds it. The area entries need the overlay in the picture. The short credit of
  the layer with `? sources` is the last line of the column, after a free row, and it scrolls with
  the column. The full credits are on the second page of the help. `draw_map` returns the `Legend`
  and the `Credit`. When the border row is in view, `draw_column` draws the legend into it.
  `draw_column` draws the credit at its line. A map out of view still gets a `draw_map` call without
  rows, so the credit stays, and `map_view.drawn` then goes back to `None`. A draw test reads the
  credit with `end_screen`.
- The share of `tracks::matching` and the POI distance of `pois::along` use `areas::corridor::plane`
  and `off_segment`. `pois::along::closest` scans blocks of 256 points, the nearest box first.
  `corridor::encoded_len` measures with `http::form_encoded`, the encoder of the form body. The km
  of an area section and of a POI come from one rule, `areas::sections::metres_along`.
- `Store::replace_areas` and `Store::replace_pois` take the `areas::Stamp` of the fetch. When the
  stored track has other files or another distance, because an import replaced it during the fetch,
  they write nothing. A test passes `&store.stamp(id, kind)`.
- The map task of Routes keeps one HTTP client for all pictures (`MapTiles`), so the tile servers
  see reused connections. The trim of the tile cache scans every file, so it runs at most once per 5
  minutes and never twice at a time.
- The order of the adventures is `Adventure::sorted_groups`, for the Routes list, the picker of `A`
  and `glisr route list`. The km and the hours texts are `tracks::kilometres` and `tracks::hours`.
  The time texts of Weather and Transport come from `tuilibr::time`.
- `corridor::near` and `corridor::unwrapped` keep a line across the antimeridian in one piece. The
  POI distance, the matching and `shape::point_at` use `corridor::near` for this. `Stats` can have a
  longitude larger than 180. `Fit::pixel` and `MapFrame::pixel` place a point in the copy of the
  world nearest to the centre of the map.
- A merge plan carries the rows that it read (`MergeSeen`): the track kinds with their file names,
  the file hashes, the notes, the dates and the status. `tracks::merge::merge` adds the hashes from
  the store before it reads the files. When a row changed, `Store::merge_adventures` refuses the
  merge. On that error, the Routes tab loads the adventures again, so the next `M` works. The
  overlap and the merge read the files in a task (`Msg::MergeOverlapRead`, `Msg::Merged`). While
  the task runs, `App::merging` refuses a second `:merge`. The end of the merge closes only the pick
  and the question of the merge, so a prompt that the user opened meanwhile stays open. A test
  that builds an `AdventureMerge` by hand fills `seen_from` and `seen_into` with `MergeSeen::of` and
  `Store::file_hashes`.
- `glisr route import` and `:import` share `join_stored`: `Seen` (`store::Seen`) comes before the
  load and the join. The save compares it again inside its transaction (`Store::save_seen_track`).
  A planned import sets the region from its start, and a tracked import fills only a missing region.
- The tracked import suggests a planned adventure of any status, so day 2 of a tour matches the plan
  that day 1 marked `done`.
- The Outdooractive page follows the planned track in a merge, in a split and in an import. A planned
  import without a link clears the page only when it replaces an Outdooractive track. A page that
  the user set with `oa` on another plan stays (the maintainer, 2026-12-09). Its link follows the
  page.

## Workflow for agents

- Read `docs/HUB-PLAN.md` and `docs/PLAN.md` before a change. When a milestone closes, update
  its plan.
- Run `just check` before you report. The shared pre-commit hook of the dotfiles
  (`core.hooksPath`) runs `just check` on every commit. `SKIP_CHECK=1 git commit` or
  `git commit -n` skips it once.
- Workers of the herdr-worktrees skill follow `.claude/worker-rules.md`. They run no git and
  change only the files of their scope. Worker briefs go to `/tmp/glisr-brief-<topic>.md`.
- The maintainer does all git work. Report the changed files and a Conventional Commits
  message (`type(scope): description`).
