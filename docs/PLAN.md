# glisr plan

glisr is lighterpack in the terminal: a gear closet and packing lists for hiking and bikepacking.
It is a Rust TUI on the shared frame of `../tuilibr`, the sixth app next to schnattr, youtr,
phewr, agendr and wettr. The left pane lists the closet, the lists overview and the packing
lists. The right pane shows the items of the selected list, grouped by category, with the
weight totals and a bar chart per category. The data lives in one SQLite file.

## Handoff

- Date: 2026-11-21
- Commit: 0a1d71f
- Done: milestones 0 to 7 of this plan, merged through herdr worktree workers with an automatic
  review round each. 327 tests. The chart of milestone 7 came with milestone 4.
- Done: the 18 lighterpack exports are in the real database: 18 lists, 1041 rows, 321 items.
  Schema version 2.
- Done: the closet holds 16 generic closet categories. A list category never becomes a closet
  category. The import puts a new item into `Unsorted` (`607494b`).
- Done: the two list names with lost umlauts are fixed in the database.
- Open (agent): one transaction for an edit that adds a category together with its row or
  item. Today it takes two.
- Open (agent): the hint of the item form writes `ctrl+s`, the help box writes `^s`.
- Open (agent): the import keeps a map of all closet categories, but only looks up `Unsorted`.
- Done: every list has the real name and the note from its lighterpack share page
  (2026-11-21). The wording cleanup ran: 258 changes to names, notes and categories.
- Done: the coloured item stars of the share pages became flags where a list note explains them
  (42 rows in 5 lists). Star 1 is yellow, 2 red, 3 green. "Maybe" or "sometimes" stars became
  `undecided`, luxury stars `luxury`, and the yellow shared-weight stars on rows with qty 0
  became `partner` with qty 1. Stars without an explanation stay unmapped.
- Done (`230655f`): no `glisr` text in the bar, the sort key `o` (stored, weight, name, for the
  run only, `J` `K` `p` `P` wait for the stored order), a colour per category from the agendr
  palette for the heading block and the chart bar, 1 cell of padding, an empty line before each
  heading, the totals row with total last. The list name shows in the pane title only.
- Done (`5edbc2d`): the flag `review` (schema v3, key `v`, glyph `md-flag_outline`). The full
  note sits below the chart and scrolls away with the rows. On the first heading, `j` and `k`
  scroll a note taller than the pane. The 22 rows with an unexplained lighterpack star carry
  `review`. The real database is on schema v3.
- Done (`44c4771`): each list has a kind (11 kinds, schema v4, key `i`) with a Nerd Font glyph
  and a fixed colour in its entry. The list view, the closet and the lists table have the header
  of 4 rows beside the picture box, as wettr. `KindIcon` (`src/tui/draw/icon.rs`) is the adapter
  that step 6 of the icon plan turns into the Phosphor picture. The 18 lists carry their kinds:
  5 spring, 1 summer, 2 autumn, 2 winter, 4 bike, 1 gear, 1 kitchen, 1 repair, 1 first aid.
- Open (user): keep the list name in row 1 of the header, or remove it. The star sits after
  the name.
- Done (`0a1d71f`): step 6 of the icon plan. Each list kind shows its Phosphor icon on a square
  in its colour, in the entry and in the header. The Nerd Font glyph shows without Kitty or with
  `pictures = false`. glisr builds the picture feature of tuilibr (`a0c0062`).
- Done (`7b8d2d9`): `Closet` and `Lists` show the tuilibr icons `CoatHanger` and
  `ListChecks` on a grey square. The header has no kind name. The header takes the bare right
  pane, as in wettr, so the icon has no extra row and column of padding.
- Done (uncommitted, 2026-11-21): the list details view. With the focus on a list in the right
  pane, `Tab` toggles the rows and the details. The header stays. The details show a Braille pie
  with a legend, the full note and the links. Schema v5 adds `list_links`. `a` `e` `x` `J` `K`
  edit the links, and Enter opens a web URL with `open`. 427 tests. The real database migrates
  to v5 at the next start.
- Done (uncommitted, 2026-11-21): the bar chart moves from the rows view to the details and
  replaces the pie. The chart ends with the total of the measure in bold, with the name of the
  measure in capitals (`TOTAL`) just left of the value. The rows view shows no note and no
  chart. The categories take ten RGB colours with distinct hues, because the ANSI palette gives
  too many blue tones. The left box has the title `Lists`, the right box the title
  `Details`. A row shows `qty`, the name, the description, the flags and the weight. 416 tests.
- Open (user): a flag glyph of a row directly left of the border of a picker has no free slot.
- Done (uncommitted, 2026-11-21): the description is the multi-line draft of schnattr in the
  message row. The status bar shows the selected list with its kind. 421 tests.
- Done (uncommitted, 2026-11-21): Ctrl-G opens the editor of the user in every text field.
  430 tests.
- Done: the 154 items of the lighterpack gear library that no list uses are in the closet
  category `Unsorted` (from `lists/dump.html`, 2026-11-21). 15 of them weigh 0 g.
- Open (user): sort or remove the items in `Unsorted`.
- Open (user): the cursor on a grey closet heading in the unfocused pane is hard to see. The
  worker suggests `Color::Gray` with black text.
- Open (user): item 58 "Sea" (Ortlieb PS10 Valve) needs its real name.
- Wording rules (decision of the maintainer, 2026-11-21): item names and categories in sentence
  case, brand names keep their case. Compound gear words as two words: water bottle, stuff sack,
  rain jacket. A note starts with a capital letter. "Cold-soaking" keeps its hyphen.
- Open (user): compare the chart of `Kelten, April 2026` with the lighterpack pie.
- Open (user): sort single items in the closet with `c`. Merge duplicate items with `M`. Rename
  the lists whose names lost punctuation in the export file name, for example
  `Kelten, April 2026`.
- Open (user): delete the backups `/tmp/glisr-backup-before-v2.sqlite3` and
  `/tmp/glisr-backup-before-closet.sqlite3` when the data looks right.
- Health: `just check` is green on `0a1d71f` (the merge check). No worker is live.

## Facts that the plan rests on

The facts below come from the lighterpack source (`client/dataTypes.js`, 2026-11-20), the 18
exports of the maintainer in `lists/` and the sibling projects.

- A lighterpack export has these columns, in this order: `Item Name`, `Category`, `desc`,
  `qty`, `weight`, `unit`, `url`, `price`, `worn`, `consumable`. The unit is `gram`, `oz`, `lb`
  or `kg`. The `worn` column holds `Worn` or nothing. The `consumable` column holds `Consumable`
  or nothing. The file has no list name and no list description.
- One export is one list. The same item name can appear more than one time in a list, with a
  different description and in a different category. The example has `Bandana` in `Worn Items`
  and in `Small stuff`.
- lighterpack stores the weight in milligrams and the item fields `name`, `description`,
  `weight`, `authorUnit`, `price`, `image`, `imageUrl` and `url` on the item. The list row
  (`categoryItem`) holds `qty`, `worn`, `consumable` and `star`. A category belongs to one list
  and holds its rows in order. A list holds `name`, `description` and its category ids in order.
- lighterpack computes: total = Σ weight × qty. consumable = Σ weight × qty of the consumable
  rows. worn = Σ weight × 1 of the worn rows, so only one unit of a worn row counts as worn.
  base = total − worn − consumable. pack = total − worn.
- The example list has 7 categories and 66 rows. Its totals on lighterpack.com are 10065 g
  total, 1981 g worn, 2925 g consumable and 5159 g base.
- The 18 exports have 1041 rows. Every row has the unit `gram`. No row has a url or a price.
  No file has a BOM. The `qty` values are 1 (932 rows), 0 (58), 2 (32), 3 (13), 4 (5) and 7 (1).
  314 rows are worn, 58 are consumable.
- The rows give 321 distinct pairs of name and grams and 272 distinct names. Only 4 pairs have
  two descriptions. 40 names have several weights, for example `Battery Pack` with 151, 157 and
  186 g, and `Rain Jacket` with 181 and 397 g. Some are different gear, some are the same gear
  after a new weighing.
- The maintainer uses `qty` 0 for three things: gear that the wife carries (`Other shared gear
  carried by my wife`, 15 rows), comparison lists (`Hammock vs Hammock`) and sub-kits that
  another list counts as one item (`Bike repair kit`, `see cook-kit`).
- The files have 54 distinct category names, with case variants: `Worn items` and `Worn Items`,
  `Fanny Pack`, `Fanny pack` and `Fannypack`, `Frame Bag` and `Framebag`. Many names are places
  on the bike (`Cockpit`, `Left pannier`), not kinds of gear.
- Seven lists have the pair `Bandana`, 7 g two times. One has `Cuben Stuff Sack`, 7 g two times.
- lighterpack writes `_` for every character of the list name that is not a letter or a digit:
  `__-10__C__Winter_Hammocking.csv`, `Nur_mal_kurz_in_den_Biergarten_r_ber_____2021.csv`.
- agendr is the sibling with SQLite: `rusqlite 0.43` with the feature `bundled`, WAL,
  `PRAGMA user_version` for the schema version, one migration function per version
  (`src/cache/schema.rs`). rusqlite 0.38 and newer read no `u64`. Read `COUNT(*)` as `i64`.
- wettr is the newest sibling. Its scaffolding is the template: `Cargo.toml` with the lint table
  of tuilibr, `justfile`, `clippy.toml`, `deny.toml`, `rustfmt.toml`, `rust-toolchain.toml`,
  `rust-analyzer.toml`, `.taplo.toml`, `_typos.toml`, `.editorconfig`, `.config/nextest.toml`,
  `.claude/worker-rules.md`, `.claude/merge-check`, `AGENTS.md`, `README.md` and `docs/PLAN.md`.
- tuilibr builds without the feature `pictures` (`default-features = false`, as agendr). The
  frame then still has the `Pictures` trait, and `draw_entry` takes a `&mut dyn Pictures`. An
  implementation with `shows_pictures() == false` gives the text the full width.
- tuilibr has no tokio dependency. `terminal::reader::spawn_reader` runs a thread that hands each
  crossterm event to a callback. The frame gives `Layout`, `split`, `draw_entry`, `draw_header`,
  `draw_bar`, `draw_omnibox`, `draw_question`, `draw_text_field`, `draw_help`, `dialog_box`,
  `scroll_to_show` and the styles `accent`, `selection`, `pill`, `dim`, `note`, `alert`.
- The justfile of tuilibr lists the apps in `apps`, and `lints-allow.toml` has one `[app.<name>]`
  table per app. The session tuilibr-82 added glisr to both on 2026-11-20. `just lints-diff`
  there must show no drift between the lint table of glisr and the table of the crate.
- tuilibr-82 names the parts of the crate for glisr: `frame` (bar, omnibox, two panes, dialog
  box, help, question row, `Layout` with maximal as the default, `buffer`), `text_field`
  (`edit_for_key`, `line_edit_for_key`, Ctrl-G opens the editor), `terminal` (`Session`,
  `spawn_reader`, the panic hook, `lend_keeping`), `time`, `cells::to_u16`, `dirs::AppDirs`,
  `files::write_atomic`, `log_file::CappedLog`, `programs::open` and `copy`. A change of the
  crate goes as a request to tuilibr-82. Worker briefs go to `/tmp/glisr-brief-<topic>.md`.

## Decisions

The maintainer made these decisions on 2026-11-20.

- **Storage.** One SQLite file through `rusqlite` with the feature `bundled`, as agendr. The
  file is `~/.local/share/glisr/glisr.sqlite3`, the XDG data directory of
  `tuilibr::dirs::AppDirs`. It is the only copy of the data, not a cache. WAL mode, foreign keys
  on, `PRAGMA user_version` as the schema version, one migration function per version.
- **Units.** Grams only. The weight is an integer of grams. Every text shows grams, also above
  1000 g: `10065 g`, never `10.1 kg`. The import converts `oz`, `lb` and `kg` to grams and rounds
  to the nearest gram. No config key changes the unit.
- **Where the flags live.** The closet item holds the name, the description, the weight and the
  closet category. The list row holds `qty` and the flags. The same item can be worn in one list
  and packed in another, as on lighterpack.
- **Flags of a list row.** Six flags. Two change the totals: `worn` and `consumable`. One zeroes
  the row: `partner`, for a part that the hiking partner carries. Three are marks only:
  `undecided`, `reweigh` (the weight is a guess, weigh it again) and `luxury`.
- **Import matching.** `glisr import` matches a CSV row to a closet item on the name and the
  weight in grams, after a trim of the name. A match links the row to the item and keeps the
  description of the item. No match creates the item with the description of the row. The two
  `Bandana` rows of the example become one closet item and two list rows. The import never asks.
- **Closet categories are kinds of gear, list categories are places or functions.** The closet
  holds generic buckets: clothing, insulation, shelter, sleeping gear, cooking gear and so on. A
  list sorts its rows by function or by place on the bike: `Cockpit`, `Left pannier`, `Kitchen`,
  `Electronics`. A list category never becomes a closet category (decision of the maintainer,
  2026-11-21).
- **Closet categories from the import.** A new item goes into the closet category `Unsorted`.
  The user sorts it from there with `c`. The categories of a list match with no regard to case,
  so `Worn items` and `Worn Items` are one list category.
- **Merge commands.** `c` on a closet category heading opens the picker. Every item of the
  category moves to the picked category, then the category goes away. `M` on a closet item opens
  the picker. Every row of the item moves to the picked item, then the item goes away. Both ask
  no `y`, because the picker is the confirmation.
- **`qty` 0 is a valid state.** A row with `qty` 0 stays in its list and counts 0 g in every
  total, as on lighterpack. The row shows in the dim style. `-` stops at 0. `x` removes the row.
- **The list name of an import.** `--name`, or the file stem with every run of `_` as one space,
  trimmed: `Kelten__April_2026` becomes `Kelten April 2026`. `R` in the TUI fixes the rest.
- **Flag glyphs.** The flag column shows Nerd Font glyphs of the set `nf-md`, one slot of 2
  cells per flag, as the weather glyphs of wettr. The section "Icons" lists them. An unset flag
  leaves its slot empty. The column is 12 cells wide. In a narrow pane, the description gives way
  first, the flags stay.
- **The exports stay out of git.** `.gitignore` lists `lists/`. The real gear of the maintainer
  never goes into the repository. The fixtures use invented gear.
- **Backup.** `glisr export --all <dir>` writes one lighterpack CSV per list into the directory.
  It is part of milestone 3.
- **Fallback category.** When a closet category with items goes away, its items move to the
  closet category `Miscellaneous`. glisr creates it when it does not exist.
- **No url, no price, no images.** The maintainer did not pick `url` and `price`. The data model
  has no such columns. The export writes an empty `url` and `0` as `price`. A later migration can
  add a column.
- **List description.** A list has a free text. The import cannot read it, so it starts empty.
  `e` on a list edits it.
- **Vim keys.** `j` `k` `gg` `G` move the cursor. `J` `K` move a row or a category. `dd` cuts a
  row, `yy` copies it, `p` and `P` put it. `x` removes a row without the cut buffer.
- **Chart.** One horizontal bar per category of the list. `t` cycles the measure: total, base,
  worn, consumable. The bars use `frame::accent()` for the selected category and `dim` for the
  others. No own colour.
- **CLI.** `glisr` starts the TUI. `glisr import <file.csv> [--name NAME]`, `glisr export
  <list> [--out FILE]`, `glisr export --all <dir>`, `glisr list` and `glisr paths` run without
  the TUI. No import in the TUI.
- **No tokio, no `Msg`.** glisr has no network and no background task. The event loop is a plain
  loop over a `std::sync::mpsc` channel that the reader thread of tuilibr fills. `recv_timeout`
  wakes the loop for the minute clock of the bar. Every write goes to SQLite before the next
  draw. This is a deliberate difference from wettr and youtr.
- **No pictures.** `tuilibr = { path = "../tuilibr", default-features = false }`, as agendr.
  `src/tui/draw/pictures.rs` holds `NoPictures`, an implementation of `frame::Pictures` with
  `shows_pictures() == false`. If a second app needs it, it moves to tuilibr.
- **Base.** glisr copies the structure of wettr: the XDG paths, the justfile, the lints,
  `deny.toml`, `AGENTS.md`, the worker rules, the test layout and the coverage rule of 90 % for
  a pure module. The TUI copies the two panes, the status bar, the message row, the `/` filter,
  the `?` help, the `B` layout toggle and the mouse support of wettr.
- **Test data.** The gear in tests, fixtures and docs is invented. The real export of the
  maintainer never goes into a fixture. The fixture `src/import/fixtures/example.csv` has about
  12 invented rows with every unit, a quoted description, a duplicate name and empty columns.
- **Words.** "Closet" is the set of all items. "Item" is a thing in the closet. "List" is a
  packing list. "Row" is one item in one list with its `qty` and flags. "Category" is a group of
  rows in a list. "Closet category" is the default category of an item. The code uses the same
  words: `Item`, `List`, `Row`, `Category`, `ClosetCategory`.

## Data model

The schema version 5. Version 2 adds `items.position`, dense per closet category. Version 3 adds
`rows.review`, version 4 adds `lists.kind`, and version 5 adds the table `list_links`. Every id is
an `INTEGER PRIMARY KEY`. Every `position` is the order inside its parent, from 0.

```sql
CREATE TABLE closet_categories (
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
    position INTEGER NOT NULL,  -- schema v2, the order inside the closet category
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
    updated_at TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'gear'  -- schema v4, the key of the kind
);
CREATE TABLE list_links (           -- schema v5
    id INTEGER PRIMARY KEY,
    list_id INTEGER NOT NULL REFERENCES lists(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    url TEXT NOT NULL
);
CREATE INDEX list_links_list_idx ON list_links(list_id);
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
    luxury INTEGER NOT NULL DEFAULT 0,
    review INTEGER NOT NULL DEFAULT 0  -- schema v3
);
CREATE INDEX rows_item_idx ON rows(item_id);
CREATE INDEX rows_category_idx ON rows(category_id);
```

Rules of the model:

- An item has exactly one closet category. A category of a list is a name and an order. It has
  no link to a closet category. When a row joins a list, the row goes into the category with the
  name of the closet category of the item. If the list has no such category, glisr creates it at
  the end.
- A row has no unique key on `(category_id, item_id)`. The same item can sit two times in a list.
- An item that a row uses cannot go away. `x` on an item in the closet asks `y`, then removes
  the item and all its rows. The message names the number of rows.
- A closet category without an item can go away. A closet category with items asks `y`, then
  the items move to the category `Miscellaneous`.
- The times are RFC 3339 texts from `jiff::Timestamp`. The TUI shows none of them today.
- A link holds a web URL with `https://` or `http://` and a free label. An empty label shows
  the host of the URL without `www.`. The CSV of lighterpack has no links, so the import and
  the export ignore them.

The in-memory types in `src/model.rs`:

```
ItemId, ListId, CategoryId, RowId, ClosetCategoryId,
LinkId                                                newtypes over i64
Grams(u32)                                            Display `{n} g`
Item { id, name, description, weight, closet_category }
ClosetCategory { id, name, position }
List { id, name, description, starred, kind, position, categories: Vec<Category>,
       links: Vec<Link> }
Link { id, label, url, position }                     shown_label: the label or the host
Category { id, name, position, rows: Vec<Row> }
Row { id, item, position, qty, flags }
Flags { worn, consumable, partner, undecided, reweigh, luxury, review }
Totals { total, pack, base, worn, consumable, rows, items }
Measure { Total, Base, Worn, Consumable }             the chart toggle
```

`src/store/` loads the whole database into a `Library { closet_categories, items, lists }` at
the start. Each edit is one method of `Store`. The method writes one transaction and then changes
the `Library`. The TUI reads only the `Library`. A test opens the store below a `tempdir()`.

## Totals

The pure module `src/totals.rs` computes them from a `List` and the items. The rules copy
lighterpack, plus the `partner` flag:

- A row with `partner` counts 0 in every sum. The row shows its weight in the dim style. A row
  with `qty` 0 counts 0 in every sum too, and shows in the dim style.
- `total` = Σ weight × qty over all rows.
- `consumable` = Σ weight × qty over the consumable rows.
- `worn` = Σ weight × 1 over the worn rows with `qty` above 0. The other units of a worn row are
  packed.
- `base` = `total` − `worn` − `consumable`.
- `pack` = `total` − `worn`.
- A row that is worn and consumable counts in both sums, as on lighterpack.
- `base` and `pack` saturate at 0 g. Each category saturates on its own. If a row is worn and
  consumable, the sum of the category bases can differ from the list base. The maintainer
  accepts this difference, because a negative weight has no meaning on the screen.
- The category subtotals use the same rules. The chart shows the subtotal of the selected
  measure.

The test of the module imports the fixture CSV and compares every total with a hand-computed
value. A second test uses invented rows with `qty > 1`, `worn`, `consumable` and `partner`.

## Icons

The code points come from `glyphnames.json` of the Nerd Fonts repository (2026-11-20). Each glyph
takes a slot of 2 cells, as in wettr, because `unicode-width` gives 1 for the Private Use Area and
many terminals draw the glyph wider. A test makes sure that no text starts in the cell after a
glyph.

| Flag | Glyph | Code point |
|---|---|---|
| worn | `md-tshirt_crew` | U+F0A7B |
| consumable | `md-food` | U+F025A |
| partner | `md-account_multiple` | U+F000E |
| undecided | `md-help_circle_outline` | U+F0625 |
| reweigh | `md-scale_balance` | U+F05D1 |
| luxury | `md-diamond_stone` | U+F01C8 |
| review | `md-flag_outline` | U+F023D |

The star of a list is the plain `★`, as the favorite of wettr.

## Files

```
~/.config/glisr/config.toml          layout
~/.local/share/glisr/glisr.sqlite3   the closet and the lists
~/.local/state/glisr/glisr.log       the log, capped at 10 MiB
```

`config.toml` has one key today: `layout`, as in wettr. `GLISR_HOME=/tmp/x` moves all three
directories below one root. `GLISR_LOG=debug` raises the log level.

## The screen

The minimal layout, the list `Kelten, April 2026` selected, the row `Tarp` under the cursor:

```
 Closet                      66 ⎸ Kelten, April 2026 ★                 total 10065 g
   7 categories · 11850 g       ⎸ With a good friend. Three days, Bad Königshofen to Haßfurt.
 Lists                        3 ⎸ pack 8084 g · base 5159 g · worn 1981 g · consumable 2925 g
   2 starred                    ⎸─────────────────────────────────────────────────────────────
────────────────────────────────⎸ Worn Items               ████████████████████        2779 g
 ★ Kelten, April 2026       66 ⎸ Pack, Sleeping & Shelter ███████████████             2085 g
   base 5159 g · total 10065 g  ⎸ Additional Clothing      ███████                      985 g
 ★ Bikepacking Elbe          41 ⎸ Small stuff              ███                          474 g
   base 4210 g · total 7900 g   ⎸ Kitchen & Water          ██                           294 g
────────────────────────────────⎸ Miscellaneous            ████                         523 g
 Winter Overnighter          52 ⎸ Consumables              █████████████████████       2925 g
   base 6300 g · total 9800 g   ⎸─────────────────────────────────────────────────────────────
                                ⎸ Pack, Sleeping & Shelter                     9 rows  2085 g
                                ⎸   1  Backpack      Palante V2 Laminate large         481 g
                                ⎸   1  Pack liner    Exped Schnozzel Pumpsack           57 g
                                ⎸ ▸ 1  Tarp          YMG Custom DCF 8/6x10, cordage    217 g
                                ⎸   1  Stakes        8 total, 2 long ones               66 g
                                ⎸ W 1  Hiking Poles  Black Diamond Distance FLZ        428 g
                                ⎸ C 2  Water         one liter carried at least  2000 g
 glisr · 3 lists · 66 items                                         Lists  Items  20:14
 t: total · dd cut · p put · ? help
```

- **Left pane.** Two fixed entries, `Closet` and `Lists`, then a rule, then the starred lists,
  then a rule, then the other lists. Only the lists under the second rule scroll, as the
  favorites of wettr. A short pane scrolls the whole list. The pill shows the row count of a
  list or the item count of the closet. The second row shows the base and the total weight.
  `s` stars a list. `J` and `K` move a list in its group. The order goes to `lists.position`.
- **Right pane, `Closet`.** The items grouped by closet category, with the subtotal and the item
  count on each heading. A row shows the name, the description, the weight and the number of
  lists that use the item. `a` adds an item, `e` edits it, `c` moves it to another closet
  category through a picker, `x` removes it after `y`. `A` adds a closet category, `R` renames
  the one under the cursor.
- **Right pane, `Lists`.** One row per list: star, name, rows, total, base, worn, consumable,
  description. `a` adds a list, `R` renames it, `e` edits the description, `s` stars it, `x`
  removes it after `y`, Enter opens it.
- **Right pane, a list.** The header of 4 rows beside the icon of the kind: the name with the
  star, the totals row, the counts and the flag counts. Then the categories with their rows. The
  details show the chart and the note. A heading shows the name, the row count and the
  subtotal. A row shows `qty`, the name and the description at the left, the flag column and the
  weight × qty at the right. The cursor moves over the headings and the rows.
- **Right pane, the details of a list.** With the focus on a list in the right pane, `Tab`
  toggles the rows and the details. The header stays. The details show the chart: one row per
  category with the name, the bar in the colour of the category and the weight, at most 12
  rows, then the total of the measure in bold, with `TOTAL`, `BASE`, `WORN` or `CONSUMABLE`
  just left of the value. `t` changes the measure. Below the chart come the
  full note and the links. The cursor moves over the heading `Links` and the links. The view
  stays when the left pane selects another list. A short pane drops the chart.
- **Flag column.** One slot of 2 cells per flag, in this order: worn, consumable, partner,
  undecided, reweigh, luxury. The glyphs are in the section "Icons". The sketch above shows one
  letter in place of the glyph, because the pane is narrow in the sketch. The real column is 12
  cells wide.
- **Status bar.** The mode block, the item of the buffer, the counts, the selected list with its
  kind (`gear: Bavarian Forest`, at most 40 cells, as the chat title of schnattr), the measure or
  the order, and the clock, through `frame::draw_bar`. In the lists table, the bar names the
  list under the cursor. The message row shows a hint, a prompt, a question or an error.

## Keys

The keys of wettr stay. The new keys follow vim.

| Key | Where | What |
|---|---|---|
| `j` `k` `↓` `↑` | all | the next or the previous entry |
| `gg` `G` `Home` `End` | all | the first or the last entry |
| `h` `l` `←` `→` | all | the other pane |
| `Tab` | a list, the right pane | toggles the rows and the details |
| `Tab` | the left pane, the closet, `Lists` | the other pane |
| `Enter` | left pane | opens the entry in the right pane |
| `/` | all | the filter of the pane, as in wettr |
| `?` `B` `q` `Esc` | all | help, layout, quit, back |
| `Ctrl-B` | all | hides the left pane and sets the minimal layout, or shows the left pane again |
| `J` `K` | left pane | moves the list one step in its group |
| `J` `K` | a list | moves the row one step, also over the border of a category. On a heading, moves the category |
| `dd` | a list | cuts the row into the buffer and removes it from the list |
| `yy` | a list, the closet | copies the row or the item into the buffer |
| `p` `P` | a list | puts the buffer after or before the cursor, into the category of the cursor. On a heading, `p` puts at the start of that category |
| `x` | all | removes the entry. A row goes at once. An item, a list or a category with rows asks `y` |
| `a` | a list | the item picker: type to filter the closet, Enter adds the item as a row into the category of the cursor. The last choice is `New item "<text>"`, which opens the item form |
| `a` | the closet | the item form for a new item |
| `a` | `Lists` | a name prompt for a new list |
| `A` | a list, the closet | a name prompt for a new category |
| `e` | a list, the closet | the item form of the item under the cursor |
| `e` | `Lists`, the left pane | the description prompt of the list |
| `R` | all | renames the entry under the cursor: a list, a category or a closet category |
| `c` | a list | moves the row to another category through a picker |
| `c` | the closet | on an item, moves it to another closet category through a picker. On a heading, moves every item of the category to a picked category and removes the category |
| `M` | the closet | merges the item into a picked item: every row moves, the item goes away |
| `+` `-` | a list | `qty` one up or one down. `-` stops at 0 |
| `w` `C` `%` `u` `!` `$` | a list | toggles worn, consumable, partner, undecided, reweigh, luxury |
| `s` | the left pane, `Lists` | stars the list |
| `t` | a list | the next measure of the chart |
| `y` | all | the answer to a question in the message row |
| `a` | the details | the prompt `link (label url): ` for a new link. The word with `https://` or `http://` is the URL, the other words are the label |
| `e` | the details | the prompt of the link under the cursor |
| `x` | the details | removes the link after `y` |
| `J` `K` | the details | moves the link one step |
| `Enter` | the details | opens the URL of the link with `open` |

`yy` on an item in the closet and `p` in a list adds the item as a new row. The buffer holds one
row: the item id, `qty` and the flags. The buffer lives in the app state and ends with the run.

## Dialogs

- **Prompts.** A one-line text field in the message row, as the rename of wettr: a list name, a
  category name, a link. The description is the multi-line draft of schnattr
  (`OmniboxView::Draft`): the message row grows with the text, up to a third of the screen.
  Alt-Enter and Shift-Enter break the line, Enter saves, Esc cancels. The bar shows these keys.
  Shift-Enter needs a terminal that reports Shift.
- **Editor.** Ctrl-G in each text field opens the editor of the user (`$VISUAL`, `$EDITOR`, else
  `nvim`) with the text of the field, as in schnattr: the `/` filter, a prompt, the draft of a
  description, the filter of a picker and the text fields of the item form. The description
  keeps its line breaks. In a field of one line, the lines of the result join with one space.
  The weight keeps its digits only. The session lends the terminal through
  `tuilibr::terminal::Session::lend_keeping`, and the pausable reader of tuilibr holds still
  meanwhile. A failed editor keeps the text and shows the error in the message row.
- **Picker.** A `frame::dialog_box` over the right pane: the filter line through
  `frame::draw_omnibox`, a rule, then up to 10 choices. Every letter goes into the filter, as in
  fzf. `↓` `↑`, `Ctrl-j` `Ctrl-k` and `Ctrl-n` `Ctrl-p` move the cursor. Enter takes, Esc
  cancels. The cursor stays in view in a short pane. The item picker, the category picker and
  the closet category picker use it. If a sibling needs it, it moves to tuilibr.
- **Item form.** A `frame::dialog_box` with four fields: name, description, weight in grams,
  closet category. `Tab` and `Shift-Tab` move between the fields. Enter on the first three
  fields goes to the next field. Enter on the closet category opens the picker, and the choice
  saves the form. `Ctrl-S` saves from every field. Esc in the picker goes back to the form, Esc
  in the form closes it. The weight field takes digits only. The picker of the form offers
  `New closet category "<text>"` as its last choice.
- **The closet category of a new item.** In the closet, the closet category of the cursor. From
  the item picker of a list, an existing closet category with the name of the category of the
  cursor, with no regard to case. Else `Miscellaneous`. The form can change it.
- **Prompts.** The text is `<label>: <text>` with `enter save · esc cancel` at the right. A
  closet category name that exists, with no regard to case, is an error before the store.
- **Questions.** `frame::draw_question` in the message row, as the remove of wettr.

## Import and export

`glisr import <file.csv> [--name NAME]`:

1. Reads the file with the `csv` crate, as `youtr import`. The header names select the columns,
   with no regard to case. A missing `Item Name`, `Category` or `weight` column is an error.
2. The list name is `--name`, or the file stem with every run of `_` as one space, trimmed.
   `Kelten__April_2026` becomes `Kelten April 2026`. `R` renames it in the TUI.
3. Each row: the weight in grams from `weight` and `unit`. `qty` empty means 1. If the `worn` column is
   not empty, the row is worn. If the `consumable` column is not empty, the row is consumable.
4. The closet item: the match on the trimmed name and the grams. No match creates the item in the
   closet category `Unsorted`. If `Unsorted` does not exist, the import creates it.
5. The list category: the CSV category, matched with no regard to case, in the order of its
   first row. `qty` 0 stays 0.
6. One transaction for the whole file. An error leaves the database as it was.
7. The report on stdout: `imported "<name>": 66 rows in 7 categories, 64 new items, 2 linked`.

`glisr export <list> [--out FILE]` and `glisr export --all <dir>`:

- `<list>` is the name of a list, with no regard to case, or its id. Two lists with the same
  name are an error that names both ids.
- The columns and their order are the lighterpack columns. `unit` is `gram`, `url` is empty,
  `price` is `0`. `worn` is `Worn` or empty. `consumable` is `Consumable` or empty. The flags
  `partner`, `undecided`, `reweigh` and `luxury` do not exist in the format, so they stay out.
- Without `--out`, the CSV goes to stdout.
- `--all <dir>` writes one file per list into the directory: `<name>.csv`, with `/` and the
  control characters of the name as `_`. A file of the same name is written over. If two lists
  give the same file name, with no regard to case, the second file is `<name> (<id>).csv`. The
  report on stdout names each file. `--all` and `<list>` together are an error.
- The export writes the rows by category, in the order of the list.

The import rounds each item to whole grams before it multiplies by `qty`. A list in `oz` can
differ from lighterpack.com by a few grams. The 18 exports of the maintainer use grams only. The
import of `Kelten April 2026` gives 10065 g total, 1981 g worn, 2925 g consumable and 5159 g base,
the same as lighterpack.com (tested by hand on 2026-11-20). A test imports the fixture
and compares the totals. A second test exports the import and compares the CSV with the input,
except for the merged `Bandana` description.

Run `glisr import` while the TUI is closed. The TUI loads the database once at the start.

## Code layout

```
src/main.rs           clap: `glisr`, `glisr import`, `glisr export`, `glisr list`,
                      `glisr paths`, logging
src/paths.rs          the file names on the XDG directories of `tuilibr::dirs::AppDirs`
src/config.rs         config.toml (Config with a frame::Layout)
src/model.rs          the ids, Grams, Item, ClosetCategory, List, Link, Category, Row, Flags,
                      Measure
src/totals.rs         Totals of a list and of a category, pure
src/store/            mod.rs (Store, Library, load), schema.rs (version, migrations),
                      items.rs, lists.rs, links.rs, rows.rs (the edits, one transaction each),
                      tests/ with a tempdir database
src/import/           mod.rs (`glisr import`), csv.rs (the parse, the units), export.rs
                      (`glisr export`), fixtures/example.csv
src/chart/            bars.rs: the horizontal bars as strings, pure and without ratatui
src/tui/              mod.rs (terminal setup, the reader thread), session/ (the loop), app/
                      (state, content, lists, navigation, filter, status; milestones 5 and 6
                      add the edits, the picker, the form and the buffer, edit/links.rs the
                      links), draw/ (entries, closet, lists, list, details, chart, body,
                      status, pictures), mouse/, keys,
                      format, help
../tuilibr/           the shared screen frame, a sibling crate (path dependency)
docs/PLAN.md          this file
```

## Milestones

Each milestone ends with `just check` green and a coverage report of the changed files. A pure
module reaches 90 % line coverage. The milestone that needs a crate adds it to `Cargo.toml`.

### Milestone 0: the scaffolding

- Copy from wettr: `Cargo.toml` (name, description, the lint table, `[profile]`), `justfile`
  (`test_profile := "--release"`, the binary name), `clippy.toml`, `deny.toml`, `rustfmt.toml`,
  `rust-toolchain.toml`, `rust-analyzer.toml`, `.taplo.toml`, `_typos.toml`, `.editorconfig`,
  `.gitignore` (plus `lists/`), `.config/nextest.toml`, `.claude/worker-rules.md`,
  `.claude/merge-check`, `LICENSE`.
- Write `AGENTS.md` and `README.md` for glisr, in the structure of wettr.
- `src/main.rs` with clap and `glisr paths`, `src/paths.rs` (config, data, state), the log
  through `CappedLog`. Dependencies: anyhow, clap, serde, toml, tracing, tracing-subscriber,
  tuilibr without default features.
- Read `tuilibr/AGENTS.md` and `tuilibr/docs/plan.md` ("Decisions of the maintainer", "Rules for
  the work") first. tuilibr-82 registered glisr in the crate already.
- Done: `just check` is green, `glisr paths` prints the three paths, and `just lints-diff` in
  `../tuilibr` shows no drift for glisr.

### Milestone 1: the model and the totals

- `src/model.rs` and `src/totals.rs`, pure. No new dependency. Done in `25d1f4a`.
- Tests: `Grams` display, the totals with every flag, `qty > 1`, the lighterpack worn rule.
- Done: the totals of an invented list match hand-computed values.

### Milestone 2: the store

- `src/store/` with the schema v1, the load into `Library` and every edit: add, rename, remove,
  move, star, flags, `qty`, category changes. Dependency: rusqlite with `bundled`.
- The integrity check at the start, as agendr. A database from a newer schema is an error.
- Tests below a `tempdir()`: the migration from an empty file, every edit, the cascade of a list
  removal, the refusal of a newer version, the move of `position` values.
- Done: the store round-trips a `Library` with two lists.
- Store facts: an unknown id is an error in every edit. `reorder` clamps
  a position past the end. `Miscellaneous` with items cannot go away. The store does not apply
  the rule "a row joins the category with the name of the closet category of its item".
  The edits of milestone 5 apply it.

### Milestone 3: the import, the export and the CLI

- `src/import/` with the CSV parse, the unit table, the match rule, the transaction and the
  report. `glisr import`, `glisr export`, `glisr export --all`, `glisr list`. Dependency: csv.
  Done in `2452df4`.
- Tests with `fixtures/example.csv`: the totals, the merge of a duplicate name, the units, a BOM,
  a missing column, `qty` 0, the case variants of a category, the list name from the file stem,
  the export round trip.
- Done: the import of the real export of the maintainer gives 10065 g, 1981 g, 2925 g and
  5159 g. The maintainer runs this test by hand.

### Milestone 4: the TUI, read only

- `src/tui/` with the terminal setup, the reader thread, the loop, the two panes, the three
  views of the right pane, the status bar, the message row, the `/` filter, the help, `B`, the
  mouse and `NoPictures`. Dependencies: ratatui, crossterm.
- Draw tests through `frame::buffer` with an invented library: the left pane with and without
  starred lists, the compact list, the closet view, the lists view, a list view, the narrow pane.
- Done: the TUI shows an imported list, and every key of the table that reads only works.
  Done in `650158c`.
- Behavior: the right pane always shows the entry under the cursor of the left pane, as the
  weather pane of wettr. `Enter` and `l` move the focus there. `Enter` on a row of the lists
  table opens that list. A filter of the left pane puts the cursor on the first list that
  matches. The `/` filter of the lists table matches the names and the descriptions. In the
  closet and in a list, it matches the item names and the descriptions. A new entry in the left
  pane drops the filter of the right pane.
- Behavior: a narrow lists table drops the description first, then the number columns from the
  right. The name keeps at least 8 cells. A totals row that does not fit leaves out the unit
  `g`. The chart gives way in a short pane, because the categories below it need 3 rows. The
  closet view shows `unused` for an item that no list uses.

### Milestone 5: the edits

- The prompts, the picker, the item form, the questions and the two merge commands. Every edit
  key of the table except the moves and the buffer. Each edit goes through `Store` before the next draw.
- Tests on the app state: each edit changes the `Library` and the store below a `tempdir()`.
- Done: a user can build a list from an empty database without the CLI. Done in `03e7922`.
- After each edit, the session loads the `Library` again, so the rules of the merges and the
  removals live in SQLite only. An edit that adds a new category or closet category with its
  row or item runs two transactions. An error between them leaves an empty category and loses
  no data. One transaction for both is later work.

### Milestone 6: the vim moves and the buffer

- `J` `K` over rows, over the border of a category, over categories and over lists. `dd`, `yy`,
  `p`, `P`, `x`. The `position` values after each move.
- Tests on the app state and the store: every move keeps the `position` values dense, from 0.
- Done: a row moves from the first to the last category with `J` only. Done in `a5ae3c9`.
- The store moved to schema version 2: `items.position`, dense per closet category, filled in id
  order by the migration. The maintainer chose this over moves of the headings only. New store
  methods: `reorder_item`, `reorder_closet_category` and `put_row`.
- A removed or merged item empties the cut buffer. The status bar shows the item of the buffer
  as a pill. The help box writes each Control key with `^`, and it has no `?` row, because the
  message row shows `? help` in every view.

### Milestone 7: the chart

- `src/chart/bars.rs`, pure: the rows of the bars for a width, the longest bar fills the width.
  The draw in the list view, the `t` toggle, the selected category in the accent colour.
- Tests: the bar lengths for known subtotals, a category of 0 g, the toggle order.
- Done: the chart of the real export matches the lighterpack pie by proportion.
- The module, the draw, the `t` toggle (in a list only) and the accent are done in `650158c`.
  A partial cell uses the eighth blocks `▏` to `▉`, so a difference below one cell shows. The
  check against the lighterpack pie is open. The maintainer does it by hand.

## Open questions

None today. The maintainer answered every question on 2026-11-20. A new question goes here with
a number and the options.
