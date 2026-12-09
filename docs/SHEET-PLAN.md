# glisr sheet plan

This plan replaces the printed sheet of an adventure. glisr writes a PDF itself, with full
control of the A4 pages, and no browser takes part. The sheet is for the time before the trip
and for the trip itself, on paper in the pocket.

## Facts (measured on 2026-12-08)

The HTML sheet of `Zittauschweizverbindung` (123.7 km, a box of 54.5 × 11.7 km) printed to A4
with Chromium gave these faults:

- Page 2 holds 1510 px of content in a page of 1123 px, so 51 text cells do not print. The
  opening hours wrap to three lines, and the caps of the lists count rows, not lines.
- The lists show each POI on its own row: 7 taps at km 7.0, 16 shelters at km 16.2, the same
  sight three times. The Routes tab groups such rows (`pois::facts::rows`), the sheet does not.
- The map always takes basemap.de grey (`sheet::map::LAYER`). basemap.de has tiles for Germany
  only, so the part in the Czech Republic shows on an empty grey ground.
- The map picture always has 1600 × 1180 px, whatever the shape of the track. The elevation
  profile has one blue line per water point, about 60 lines over the curve.
- Each page is exactly 210 × 297 mm with no print margin. Safari adds its own margins when it
  prints, so the page does not fit A4.
- The grouped rows of the track: 53 rows of water (66 POIs), 60 rows of food (106 POIs) and
  89 rows of places to stay and go (160 POIs), 202 rows in total.
- Berkeley Mono is in `~/Library/Fonts` as OTF files with CFF outlines. Menlo is in
  `/System/Library/Fonts/Menlo.ttc` on each Mac.

## Decisions (the maintainer, 2026-12-08)

1. **glisr writes the PDF directly.** The crate `krilla` (MIT OR Apache-2.0) writes the pages,
   embeds and subsets the font, and draws the paths and the PNG of the map. `glisr route sheet`
   and `:sheet` of the Routes tab write `<cache>/sheets/<id>-<slug>.pdf` and open it with `open`.
   The module `sheet/html` goes away.
2. **The font comes from the Mac.** glisr reads Berkeley Mono from `~/Library/Fonts` or
   `/Library/Fonts`, else Menlo from `/System/Library/Fonts/Menlo.ttc`. glisr ships no font
   file. Berkeley Mono is a paid font, and the PDF is for the own print of the maintainer.
3. **The pages are A4, 210 × 297 mm, with a margin of 10 mm.** The content box is 190 × 277 mm.
   The maintainer prints at 100 % from Preview.
4. **A sheet has at most 8 pages:** 4 sheets of paper, printed on both sides.
5. **The track splits into sections of about the same length, one map page each.** More
   sections follow while the map of a section is coarser than 1:50,000, up to the limit.
6. **No list is ever cut.** No row shows `… N more`. The list pages take as many pages as the
   rows need.
7. **The map pages come first, then the list pages** (the maintainer, 2026-12-08). A map page
   holds the map of its section and its elevation profile. The first page starts with the head
   (the name, the dates, the region and the totals, no sun times), the way there and the way
   back side by side, and the notes across the page. The list pages follow with every row of
   the track in two columns of 8 pt, so each row keeps room for its distance from the track.
   The page limit of decision 4 counts the map pages only. A track like Zittau prints on
   3 sheets: 4 map pages and 2 list pages (the maintainer, 2026-12-09).
8. **The order of the lists:** Water, Water gaps, Food and resupply, Stay and go. The sheet
   prints no Sights and no list of the protected areas.
9. **A row has exactly one line:** the km, the kind with its count (`7× tap`), the names (cut
   at the end of the column), and the distance from the track on every row (the maintainer,
   2026-12-09). The number and the km columns take the width of the widest row of the sheet. A row
   groups the POIs of one category within `facts::row_m`, as the Routes tab does. No opening
   hours. The headings are small and bold.
10. **The map of a section:** its box at the scale of the section, the section in black, the
    rest of the track thin and grey, the POI dots in the print colours, and the protected areas
    of the offline copy (`areas::map_shapes`), the Czech areas too. The layer is the layer
    of the adventure (`zm`), at most its highest zoom (the maintainer, 2026-12-09: TopPlusOpen
    prints the contours). The full credit of the layer stands under the map.
11. **The elevation profile of a section:** a km scale, an elevation scale on the y axis, and
    the water points as small ticks under the curve, not as lines through it.
12. **The Routes tab orders its details boxes in the same way:** Water, Water gaps, Food and
    resupply, Stay and go, then Sights and Protected areas.
13. **The checklist of a packing list (`:sheet` of the Gear tab) is a PDF too** (the maintainer,
    2026-12-09), with the weight chart of its categories in their Gear colours on the first
    page. It goes on to as many pages as its rows need.
14. **Each grouped POI row has one number along the track,** over all groups in the order of
    the km: 1, 2, 3 and so on. The same number labels the row in the lists of the sheet, the dot
    on the map of the sheet, the row in the POI boxes of the Routes tab and the dot on its map.
    The sheet prints no Sights, so its numbers can skip a value.

## Before the PDF: the HTML sheet (the maintainer, 2026-12-08, done)

The PDF waits. The HTML sheet gets the rules of this plan first, with two changes: at most
4 pages, and the margins of Safari (`@page` margin 12 mm, a page of 186 × 265 mm). The
milestones below then move the same layout into the PDF.

Done on 2026-12-08: S1 (the order of the boxes), the numbers of decision 14 in the POI boxes and
on the tile map of the Routes tab, and the HTML sheet with `sheet::sections`, one map per
section and the profile with its scales. The sheet of `Zittauschweizverbindung` takes 4 pages
of 31 km each, and Chromium prints all rows: 63, 35, 38 and 53 lines of lists. Open: the black
line of the section is 12.5 px wide (`render::WIDE` × 5 px), and the head says "no date" for an
adventure without dates.

## Done on 2026-12-09

S2 to S6 are merged (`081894d`): the adventure sheet and the packing list are PDFs, written with
`krilla`, with the margin of 10 mm of decision 3. The HTML of the sheets is gone. The PDF keeps
the layout of the HTML sheet: decisions 4 to 12 and 14, with 4 map pages at most.

## The weather and the transport sheets (the maintainer, 2026-12-09)

`:sheet` exists in every tab: Routes the adventure, Gear the packing list, Weather the forecast
of the selected place, Transport the content of the right pane.

15. **Weather:** one A4 page with 12 days from today (`forecast_days`) in 3 rows of 4 days.
    Each day: the date, the icon or the WMO text, the minimum and the maximum temperature, the
    rain and its chance, the wind and the gusts, the sun times, and an hourly temperature curve
    with the rain bars, as the bands of the Weather tab. All days share one temperature scale.
16. **Transport:** the results of the search with their legs, or the way there and the way back
    of the selected transport with their legs.
17. Both sheets need no network and write in the loop, as the packing list does.

Decisions 15 to 17 are merged (`2fe2741`). One deviation from decision 15: the icon takes a dark
grey ink, not the tint of the tab, because the white and the yellow tint do not show on paper.
The rain bars have one colour and do not show the chance of rain. The sheet shows no snow.

## The POI filter and the packing font (the maintainer, 2026-12-09)

18. **The trip decides which POIs show** (`facts::shows`), in the Routes tab and on the sheet.
    Every water source shows, also without a name. A shop, a bakery, a café and a train station
    show with a name. A restaurant shows with a name on a group trip only. A sight needs a name,
    and on a bike trip a `wikipedia` tag too. A shelter and a trekking site show on foot, also
    without a name, and never on a bike trip. The store keeps every POI, and
    `Store::adventures` drops the hidden ones at the load.
19. **A bike trip groups the POIs of one category within 1000 m,** a hike and a fastpack trip
    within 300 m (`facts::row_m`).
20. **The packing list prints at 7 pt in one column across the page,** with lines of 3.2 mm.
    A category never breaks across a page, unless it is longer than a page. Each page before
    the last says `turn over →` at the bottom right, for the print on both sides. The longest
    list of the maintainer (129 rows in 9 categories) takes both sides of one sheet. A
    category heading and its rule sit 0.64 mm higher in their line, so the rule keeps about
    1 mm to the first box.
24. **The notes are never cut** (the maintainer, 2026-12-09). The lines that do not fit above
    the first map at its least height go on pages of their own under `Notes (cont.)`, after the
    map pages and before the list pages.
21. **The elevation profile is as wide as the map** and 52.5 mm high, 1.75 times the old
    height. The elevation labels stand inside its left edge, because a printer cannot print near
    the edge of the paper.
22. **The water gaps:** the first stretch, the last stretch (the water to carry to the end, for
    example to the train home) and each stretch of 5 km or more between them, 15 km on a bike
    trip. When no stretch between them reaches the minimum, the longest one stays. The start km
    stands in the km column of the POI rows, and the end km and the length follow in aligned
    columns.
23. **The POI dots on the sheet map are `render::WIDE` times as large,** as the track is.

## Milestones

- **S1, the order of the boxes:** decision 12 in `DetailBox::ALL` and `GRID`, with the tests
  of the focus moves.
- **S2, the PDF base:** `krilla` in `Cargo.toml`, the font search of decision 2, one A4 page
  with text, a test that writes a PDF below a tempdir and counts its pages. Make sure that
  `krilla` embeds the OTF of Berkeley Mono (CFF) and the TTC of Menlo.
- **S3, the sections (pure):** the split of decision 5, the row count of a page, the font step
  of decision 6. Tests with invented tracks and POIs, 90 % line coverage.
- **S4, the map of a section:** the frame at the scale of the section, the layer of decision
  10, the areas of the offline copy, the grey rest of the track.
- **S5, the profile of a section:** decision 11.
- **S6, the lists and the pages:** decisions 7 to 9, the head line, the transport, the wire of
  `glisr route sheet` and `:sheet`, the removal of `sheet/html`, the docs.

## Risks

- `krilla` is a new dependency of medium size. `just deny` must accept it and its tree.
- A section with very many POIs in one town can need the font step of decision 6 early.
- Preview can scale a page to fit the paper. The maintainer prints at 100 %.

## Open questions

1. Answered on 2026-12-08: the transport and the notes go on the first page under the head.
2. Answered on 2026-12-09: the ten category colours stay in `tui::gear::colors`. tuilibr gives
   only the ANSI slots of the terminal theme, and a PDF has no terminal to ask. The weather and
   the transport sheets read `format` of their tabs too, so a move of the colours alone does
   not separate the sheets from the TUI.
