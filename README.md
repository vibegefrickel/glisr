# glisr

glisr is an outdoor planning hub in the terminal. It has four tabs: Weather, Routes, Transport
and Gear. `H` and `L` change the tab, and a click on a tab selects it.

- **Weather** shows the [Open-Meteo](https://open-meteo.com/) forecast of your places, with
  hourly curves and the sun times. It replaces the separate app wettr. `:sheet` writes the next
  12 days of the selected place on one A4 page as a PDF.
- **Gear** is lighterpack in the terminal: a gear closet and packing lists for hiking and
  bikepacking, with the weight totals and a bar chart per category. A list without a year in
  its name is a template, and `:template` changes the mark. `zo` gives the next order of the
  rows, and `:merge` merges an item into another. Space checks off a row while you pack, and
  `U` unpacks the list. `:sheet` writes the open list as an A4 PDF: the weight chart of its
  categories, then a checklist with a box per row. It opens the PDF for the print.
- **Routes** keeps your adventures, each with a planned track and a tracked track from GPX files.
  The tab shows the stats, the tracks on a map and the elevation profile. With only a planned
  track, the map shows it in magenta. With a tracked track, the tracked track is green on top of
  the thinner planned track, and the magenta shows through where the two overlap. The profile
  shows both curves on one scale.
  - Below the header, the details are boxes: the map, the elevation, then a grid with Water,
    Water gaps, Food, Stay & go, Sights, Protected areas, Transport, Forecast, Packing list,
    Links, Notes and Post-trip notes.
    On a narrow pane, the grid has one column. `h` `j` `k` `l` move the focus between the
    boxes, and `h` in the left column moves the focus to the list. `i` or Enter enters a box,
    and Esc leaves it. Inside the map, `h` `j` `k` `l` pan. On Transport, Forecast and Packing
    list, `i` opens the tab or the picker. On the notes, `i` or `e` opens the editor. Inside the
    boxes of the POIs and the links, `gg` goes to the first entry.
  - The Forecast box starts with the sunrise, the sunset and the daylight of the first day. Then
    it shows the daily forecast at the start of the track for the days of the adventure in the
    next 16 days. For a trip in the last 70 days, it shows the weather that was.
  - The map layers are OSM Standard, CyclOSM and TopPlusOpen. `zm` changes the layer. Without
    Kitty graphics, the map is in braille.
  - `glisr route import` or `:import` in the tab adds the tracks. These keys of the tab edit the
    adventures:
    - `a` adds an adventure. `R` or `:rename new name` renames it.
    - `d` sets the dates in spoken words (`next sat`, `sat to mon`, `18.5.-20.5.`, `20260518`).
      Commas separate the parts of a trip on several weekends (`2.5.-3.5., 16.5.-17.5.`). A
      tracked import after a gap adds a part.
    - `e` edits the notes. `D` toggles planned and done.
    - `t` changes the activity (hike, bike, fastpack). `:group` switches between a solo and a
      group trip.
    - `:split` asks `p` or `t` and moves that track into a new adventure. `:kind` makes the only
      track tracked or planned.
    - `x` or `:delete` asks `y` (the adventure), `p` or `t` (one track).
  - The Links box shows only the URLs. Inside the box, the links take the keys of the list links
    of Gear. `oa` opens the Outdooractive page, and `oA` edits its URL. `ob` opens brouter-web
    at the whole planned track or at a place that you name. `gt` opens the transports of the
    adventure in Transport, or fills the search of a missing direction.
  - The box `Protected areas` lists the parts of each track inside a protected area, with the
    km, the class and the name. The areas come from the Bundesamt für Naturschutz (BfN) in
    Germany and from OpenStreetMap abroad. The BfN says that its data is not suitable for
    planning.
  - The overlay of the map shows all protected areas in red, apart from the green and the
    magenta of the tracks. With the offline copy, the map draws the areas of the copy, also in
    the Czech Republic. Without it, the map asks the map service of the BfN, for Germany only.
    `za` shows or hides the overlay. `zt` shows the marked routes of Waymarked Trails: the
    hiking routes for a hike, the cycling and MTB routes for a bike trip.
  - The bottom border of the Map box holds a legend of the colours of the tracks, the POIs and
    the overlay. It is off at the start, and `zl` shows or hides it.
  - In the Map box, `=` and `-` zoom the tile map one level, and `0` fits the tracks again.
    Inside the box, `m`, `a` and `t` change the layer, the areas and the routes. Ctrl and the
    wheel over the map zoom at the pointer. A drag with the left button pans the map. The
    elevation profile shows the part of the track in the map, with its km range in the legend.
  - Four boxes list the POIs within 500 m of the track from OpenStreetMap, one box per group:
    Water, Food, Sights, and Stay & go with the stations and the shelters. The POIs of one
    category within 300 m of each other, 1000 m on a bike trip, share a row, for example
    `3× Linde, Post, Krone` in a town. Each row shows the km along the track and the distance from it, for example `0.9km`,
    `11km` and `400m`.
  - Each category word has the colour of its group from the terminal theme: Water light blue,
    Food light yellow, Sights light cyan, Stay & go white. The map dots and the `zl` legend use
    the same colours.
  - `Enter` centres the map on a POI and opens its popup. The popup shows the opening hours,
    the details from OpenStreetMap, the elevation of the track and the way to the next water.
    The map then takes the keys. Esc closes the popup and keeps the zoom. A click on a POI of
    the map opens its popup too. `og` opens the POI in Google Maps, `oo` on OpenStreetMap and
    `ow` on its website.
  - The box `Water gaps` lists each stretch of 5 km or more without water, 15 km on a bike
    trip. The stretch to the first water and the stretch after the last water always show.
  - Inside the elevation profile, `h` and `l` move a marker, and the map centres on it.
  - `r` fetches the areas and the POIs again. An adventure with POIs from an older glisr keeps
    them until `r` fetches them again.
- **Transport** searches trips with [Transitous](https://transitous.org/sources/) and keeps the
  ones that you save. Transitous asks for light use. `:sheet` writes the right pane as an A4
  PDF: the results of the search, or both ways of the selected transport.
  - The search sits at the top of the list. It has two fields: `from` and `to`. Each field holds
    a place and can hold a spoken time, for example `Bern tomorrow around 11` or
    `Berlin, tomorrow at 9`.
  - When both fields hold a date or both hold a time, `from` holds the way there and `to` holds
    the way back. Enter searches the way there, and `a` saves a result and then searches the
    way back at once. A way back before the way there is an error.
  - A `from` without a place is home, the first starred Weather place. `s` or Enter focuses the
    search, Tab changes the field, `→` takes the completion, and Enter searches. A place is a
    station, a Weather place or `lat, lon`. glisr asks the geocoder of Transitous for the other
    names, with the stations first. `in 2 days` is a date, here and in `d` of Routes.
  - `at 11` departs at 11:00, `around 11` departs from 10:30, and `by 18` arrives by 18:00. A
    bare hour after a place is part of the name, so write `Bern at 18`. A line without a time
    departs now. A date without a time departs at 7:00. A dim row under the line shows the time
    that the search uses. `↑` and `↓` move the day of the field with the time.
  - A transport is one unit: the way there and an optional way back, each with any number of
    legs. The list shows `A → B` for one way, `A ⇄ B` for there and back, and `A → B · C → A`
    for a way back from another place. An example is a hike from one station to the next. An
    adventure has at most one transport.
  - `a` or Enter saves a result as a new transport, and an equal saved way refuses the save.
    The saved transports sit under the search, the coming ones first.
  - `R` on a transport searches the way back from the end of the way there. Change the start to
    come back from another place. `a` saves the result as the way back, and it asks before it
    replaces one.
  - `gt` in Routes fills both fields from home to a stop near the start of the track, at 7:00 on
    the start date. After the save, it fills the search of the way back: it arrives home by
    18:00 on the last day. That is the end date, else the day after the start. A save sets the
    dates of an adventure without dates.
  - `A` links a transport to an adventure, and `A` on a linked transport removes the link. The
    removal of an adventure keeps its transport. `x` removes a transport with both ways after
    `y`. In the right pane, `j` and `k` select a way.
  - `o d` opens bahn.de for the selected way, `o l` opens l.de, `g r` opens the linked
    adventure in Routes and `g p` its packing list.

The tabs link to each other. In Routes, `i` on the Packing list box links a copy of a template
as the packing list of the adventure. `g p` opens that list in Gear, and `g w` opens the weather
at the start point. If no place exists there, `g w` adds one. In Gear, `g r` on a list opens its
adventure in Routes.

glisr uses the shared screen frame of `tuilibr`. Open-Meteo and Nominatim need no API key and no
login.

**Status:** glisr is in development and has no release. All four tabs work.
`docs/HUB-PLAN.md` holds the plan of the hub. `docs/PLAN.md` holds the plan of the Gear tab.

## Data

glisr keeps the closet, the lists, the places and the adventures with their GPX files in one
SQLite file, `~/.local/share/glisr/glisr.sqlite3`. The file is the only copy of your data. The
last forecast of each place is a copy in `~/.cache/glisr/forecast/`.

`glisr export --all <dir>` writes every list as a lighterpack CSV. The CSV keeps only the lists.
`glisr backup [<file>]` copies the whole database: the closet, the flags, the templates, the
links, the adventures and the places.

glisr imports the CSV export of [lighterpack](https://lighterpack.com/). Weights are grams only.

The Routes tab reads an offline copy of the OSM data for Germany and the Czech Republic:
`~/.local/share/glisr/offline/osm.sqlite3` with the POIs, the protected areas and the places,
and the elevation tiles of the Copernicus DEM in `~/.local/share/glisr/offline/dem/`.
`glisr data update` builds the copy. glisr can build it again at any time, so `glisr backup`
does not copy it. The POIs, the protected areas, the elevations of an import, the regions and
the place search of `ob` come from the copy first. A web service answers for a part of a track
outside the copy. Without the copy, the web services answer for the whole track.

## Install

You need macOS on Apple Silicon, Rust (through rustup) and just. The terminal needs a Nerd Font
for the flag glyphs. Ghostty and kitty include the symbols.

```sh
brew install rustup just
git clone https://github.com/vibegefrickel/glisr.git
cd glisr
just install
```

glisr builds against the library crate `tuilibr`, which must sit next to it as `../tuilibr`.
The crate is not public today, so the build works only with access to it.

`just install` builds a release binary and copies it to `~/.local/bin/glisr`. Set `PREFIX` to
install into another prefix. `just uninstall` removes the binary.

`glisr data update` needs osmium-tool. glisr runs without it.

```sh
brew install osmium-tool
glisr data update
```

The update downloads about 6 GB of extracts from Geofabrik. It keeps about 1 GB after the build.

## Usage

- `glisr` starts the TUI. `?` shows the keys, and `:` opens the command line ("Commands" below).
- `glisr import <file.csv> [--name NAME]` imports a lighterpack export as a new list. Close the
  TUI before the import. The TUI loads the database only once, at the start. Without `--name`,
  the list name is the file name, and each run of `_` becomes one space. Thus `Hike_2026.csv`
  from `glisr export --all` comes back as `Hike 2026`. Give `--name` to keep the `_`.
- `glisr export <list> [--out FILE]` writes a list as a lighterpack CSV.
- `glisr export --all <dir>` writes every list into a directory.
- `glisr backup [<file>]` copies the whole database with `VACUUM INTO`. Without a file, it writes
  `glisr-backup-<UTC time>.sqlite3` next to the database and prints the path.
- `glisr list` prints the lists with their weights. The starred lists come first.
- `glisr weather list` prints the places. The starred places come first.
- `glisr weather add <name or coordinates>` adds a place, for example
  `glisr weather add Leipzig` or `glisr weather add 51.3396, 12.3713`.
- `glisr route import <file.gpx>... --planned|--tracked [--to ADVENTURE] [--name NAME]` imports
  GPX files as tracks, one after the other. In the Routes tab, `:import` does the same for one
  file.
  - `:import` imports a GPX file into the selected adventure. `p` or `t` gives the kind. The
    file picker (yazi) opens in the folder of the last import, else in the home folder. Pick one
    file. Without a picker, or after a failed picker, a prompt takes the path.
  - Between two files, glisr waits 1.1 s, because Nominatim allows one request a second. Give all
    files to one command, not to a shell loop.
  - Without `--to`, a planned track makes a new adventure. A tracked track first looks for a
    planned adventure within 3 days whose line passes within 5 km of the start, and asks `y`.
  - A second tracked file for one adventure asks `y` and adds its segments, one per day.
  - A tracked file adds only the days that the adventure does not have. glisr skips a segment
    with the same first time stamp as a stored segment. It names the skipped and the added days.
    If all segments of a file are in the track, the file adds nothing and the command says so.
    For a file without time stamps, the same file name counts as the same file.
  - The offline copy gives the elevation of the points without one and the name of the start.
    Outside the copy, Open-Meteo and Nominatim answer. The link to the tour in an Outdooractive
    file goes into the links of the adventure. glisr removes the control characters from the
    names.
- `glisr route export <adventure> --planned|--tracked [--out FILE]` writes the GPX file of a
  track.
- `glisr route list` prints the adventures with the activity, the distance, the climb and the
  times.
- `glisr route merge <from> <into>` merges one adventure into another: the tracks, the links,
  the notes and the dates. It asks `y` first. If both have a planned track, it asks which one
  stays. Two tracked tracks join as segments of several days. In the Routes tab, `:merge` does the
  same: it marks the selected adventure, `j` `k` pick the target and Enter asks. The question
  shows how much of the recording lies on each planned track that the merge can keep.
- `glisr route split <adventure> --planned|--tracked [--yes]` moves the track into a new
  adventure with its POIs, areas and Outdooractive link. It asks `y` first, and `--yes` skips
  the question. In the Routes tab, `:split` does the same.
- `glisr route regions` looks up the region of each adventure again at the start of its track:
  the village, else the town, else the city. It shows each change and asks `y`. Before the
  write, it puts a backup `glisr-before-regions-<time>.sqlite3` next to the database. The
  offline copy answers first. Before each request to Nominatim, it waits 1.1 s.
- `glisr route sheet <adventure>` writes the A4 sheet of the adventure for the trip as a PDF and
  opens it in the default PDF viewer. Print it at 100 % from Preview. The first page holds the
  head, the train times there and back side by side and the notes. Up to 4 map pages follow,
  one per section of the track, on OSM Standard with the numbered POIs, the protected areas and
  the elevation profile. The list pages follow with the water, the water gaps, the food and the
  places to stay, in two columns and never cut. In the Routes tab, `:sheet` does the same for
  the selected adventure. The sheets use the font Berkeley Mono from the font folders of the
  Mac, else Menlo. glisr ships no font.
- `glisr data update` builds the offline copy: the OSM extracts of `offline.regions` through
  osmium, the protected areas of the BfN and the Copernicus DEM tiles. A failed update keeps the
  old copy.
- `glisr data status` shows the date of each source, the size of the copy and its counts.
- `glisr paths` shows where glisr keeps its files.

The closet holds kinds of gear, for example clothing, shelter or cooking gear. A list sorts its
rows by function or by place, for example `Cockpit` or `Left pannier`. The import puts each new
item into the closet category `Unsorted`. Sort it from there with `c` in the closet.

### Commands

`?` shows the keys of the tab. On that help, `?` or Tab shows the data sources of the tab with
their full credits. The details column of Routes ends with the short credit of the map layer.

`:` opens the command line in each tab. Tab completes a name, and with several matches the
message row shows the names. Esc closes the line.

| Command | Tabs | What it does |
|---|---|---|
| `:delete` | all | Removes the selection of the tab, as `x` does. The question of `x` waits for `y`. |
| `:delete!` | all | Removes the selection without the question. |
| `:reload` | Weather, Routes | Fetches again, as `r` does. |
| `:weather` `:routes` `:transport` `:gear` | all | Changes the tab, as a click on the tab does. |
| `:sheet` | all | Writes an A4 PDF and opens it: the forecast, the adventure, the trips or the packing list. |
| `:help` | all | Shows the commands of the tab. `?` shows the keys. |
| `:quit` | all | Quits glisr, as `q` does. |

`:delete` removes the selection of each tab:

- Weather: the selected place.
- Routes: the adventure, one track or the link under the cursor.
- Transport: the selected transport.
- Gear: the row, the item, the category, the link or the list of the view.

## Configuration

glisr reads its configuration from `~/.config/glisr/config.toml`. All keys are optional:

```toml
layout = "maximal"      # maximal (rounded boxes, the default) or minimal (one line)
pictures = true         # the Phosphor icons in a terminal with the Kitty graphics protocol
forecast_days = 12      # the length of the forecast, from 1 to 16 days

[map]
cache_mib = 500         # the cap of the tile cache in MiB
saturation = 0.45       # the colour that the tiles keep: 0.0 grey, 1.0 the colours of the server
fade = 0.35             # the blend of the tiles toward white: 0.0 none, 1.0 white

[routes]
brouter_profile = "hiking-mountain"   # the profile of `ob`: letters, digits, `-`, `_` and `.`
file_picker = "auto"    # the picker of `:import`: auto (yazi on PATH), none (type the path), or a
                        # command with {out} (the chooser file) and {dir}, as
                        # "lf -selection-path={out} {dir}"

[pois]
categories = ["supermarket", "bakery", "fuel", "late_shop", "restaurant", "cafe",
              "drinking_water", "water_tap", "spring", "cemetery",
              "viewpoint", "castle", "ruins", "monument", "old_tree", "peak", "attraction",
              "train_station", "shelter", "trekking_site"]
corridor_m = 500        # the corridor along the track, from 100 to 2000 m

[offline]
regions = ["germany", "czech-republic"]   # the Geofabrik extracts below europe/
```

A wrong value stops glisr with an error. The error names the key and the allowed values.

## Development

```sh
brew install cargo-nextest cargo-deny taplo typos-cli cargo-shear
just          # format check, clippy, tests, rustdoc, cargo deny and audit
just run      # build and start glisr
just --list   # all recipes
```

`AGENTS.md` has the code layout, the rules and the workflow for contributors.

## AI assistance

The maintainer writes glisr with the help of Claude by Anthropic. The maintainer reviews and
tests each change.

## License

glisr has the MIT license. See `LICENSE`.
