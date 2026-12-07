//! Cache tests on a Kitty terminal of `tuilibr`: the rendered icon, the palette, the placements
//! that go out to the terminal and the answers of the terminal.

use ratatui::style::Color;
use tuilibr::{icons::Weight, pictures::test_support::assert_close};

use super::*;

/// The cells of the tests: 8 x 16 pixels, as many terminals at a small font.
const CELL: CellSize = CellSize {
    width: 8,
    height: 16,
};

/// The box of a place entry: 4 x 2 cells.
const ENTRY: (u32, u32) = (32, 32);

/// The rain icon in the entry box, rendered for a flushed placement.
fn key() -> IconKey {
    IconKey {
        icon: Icon::CloudRain,
        look: Look::plain(Weight::Duotone, Color::Blue),
        size: ENTRY,
        dimmed: false,
        palette: Palette::default(),
    }
}

/// A cache on a Kitty terminal.
fn cache() -> PictureCache {
    PictureCache::new(Start::for_kitty(CELL), true)
}

/// A cache with the rendered copy of `key` in the entry box.
fn loaded(key: IconKey) -> PictureCache {
    let mut cache = cache();
    let bitmap = key.render().unwrap();
    cache.store().insert(key.into(), bitmap);
    cache
}

/// Places `key` on 4 x 2 cells and flushes the frame.
fn flush(cache: &mut PictureCache, key: IconKey) -> String {
    cache
        .store()
        .place(&PictureKey::from(key), Rect::new(1, 0, 4, 2));
    let mut out = Vec::new();
    cache.flush(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn a_terminal_without_the_kitty_protocol_gets_no_picture() {
    let cache = PictureCache::new(Start::without_kitty(), true);
    assert!(!cache.shows_pictures());
    assert!(!cache.store.self_checks());
}

#[test]
fn the_config_key_turns_the_pictures_off() {
    let cache = PictureCache::new(Start::for_kitty(CELL), false);
    assert!(!cache.shows_pictures());
    assert!(!cache.store.self_checks());
}

#[test]
fn the_cache_keeps_the_cell_size_and_the_palette_of_the_start() {
    let mut start = Start::for_kitty(CELL);
    let mut slots = [None; 16];
    slots[4] = Some([30, 60, 200]);
    start.palette = Palette::new(slots, None);
    let cache = PictureCache::new(start, true);
    assert_eq!(cache.cell_size(), CELL);
    assert_eq!(cache.palette().rgb(Color::Blue), [30, 60, 200]);
}

#[test]
fn an_icon_renders_to_its_exact_size_and_tint() {
    for size in [ENTRY, (64, 64), (72, 74)] {
        let key = IconKey { size, ..key() };
        let bitmap = key.render().unwrap();
        assert_eq!(bitmap.dimensions(), size);
        assert!(bitmap.has_alpha(), "the clear pixels stay transparent");
        let rgba = bitmap.to_rgba8();
        assert!(rgba.pixels().any(|pixel| pixel[3] > 0));
        for pixel in rgba.pixels().filter(|pixel| pixel[3] > 0) {
            assert_eq!(pixel.0[..3], Palette::default().rgb(Color::Blue));
        }
    }
}

#[test]
fn the_dimmed_form_has_half_the_alpha() {
    let bright = key();
    let dimmed = IconKey {
        dimmed: true,
        ..key()
    };
    let bright = bright.render().unwrap().to_rgba8();
    let dimmed = dimmed.render().unwrap().to_rgba8();
    let index = bright
        .pixels()
        .position(|pixel| pixel[3] == u8::MAX)
        .unwrap();
    let bright = bright.pixels().nth(index).unwrap();
    let dimmed = dimmed.pixels().nth(index).unwrap();
    assert_close(dimmed.0, [bright[0], bright[1], bright[2]]);
    assert_eq!(dimmed[3], bright[3].div_ceil(2));
}

#[test]
fn a_placed_picture_goes_out_once() {
    let mut cache = loaded(key());
    let out = flush(&mut cache, key());
    assert!(out.contains("a=T"), "the transmit: {out:?}");
    assert!(out.contains("f=32"), "RGBA for the clear pixels: {out:?}");
    assert!(out.contains("s=32,v=32"), "the box size: {out:?}");
    assert!(out.contains("c=4,r=2"), "the cells: {out:?}");
    assert_eq!(flush(&mut cache, key()), "");
    assert!(!cache.has_waiting());
    assert!(!cache.has_lost());
}

#[test]
fn a_key_that_is_not_ready_places_nothing() {
    let mut cache = cache();
    assert_eq!(flush(&mut cache, key()), "");
}

#[test]
fn a_cover_puts_the_picture_under_the_cells_or_removes_it_without_a_ground() {
    let _ground = tuilibr::frame::test_ground(None);
    let mut cache = loaded(key());
    assert!(flush(&mut cache, key()).contains("a=T"));
    cache.cover();
    let out = flush(&mut cache, key());
    assert!(out.contains("a=d,d=i"), "the placement goes: {out:?}");
    assert!(!out.contains("d=I"), "the pixels stay: {out:?}");
    // With the ground of the terminal, the placement stays and goes under the cells.
    tuilibr::frame::set_ground(Some([30, 30, 46]));
    let mut cache = loaded(key());
    assert!(flush(&mut cache, key()).contains("a=T"));
    cache.cover();
    let out = flush(&mut cache, key());
    assert!(out.contains("a=p") && out.contains(",z=-"), "{out:?}");
    assert!(!out.contains("a=d"), "{out:?}");
}

#[test]
fn a_resize_and_a_focus_gain_send_the_pixels_again() {
    let mut cache = loaded(key());
    assert!(flush(&mut cache, key()).contains("a=T"));
    cache.resized(100, 30);
    assert!(flush(&mut cache, key()).contains("a=T"));
    cache.focus_gained();
    assert!(flush(&mut cache, key()).contains("a=T"));
}

#[test]
fn a_lost_picture_needs_a_draw() {
    let mut cache = loaded(key());
    flush(&mut cache, key());
    // The first copy gets the Kitty id 1.
    cache.answer(&Answer {
        id: 1,
        error: "ENOENT: image not found".to_owned(),
    });
    assert!(cache.has_lost());
    assert!(flush(&mut cache, key()).contains("a=T"));
}

#[test]
fn a_picture_that_keeps_getting_lost_gives_the_time_of_its_release() {
    let mut cache = loaded(key());
    flush(&mut cache, key());
    let lost = Answer {
        id: 1,
        error: "ENOENT: image not found".to_owned(),
    };
    assert_eq!(cache.next_held_release(), None);
    // A terminal answers ENOENT only for a placement without pixels, so the picture moves before
    // each further loss. An answer after a new transfer belongs to an older placement.
    let moved = |cache: &mut PictureCache| {
        cache
            .store()
            .place(&PictureKey::from(key()), Rect::new(1, 2, 4, 2));
        cache.flush(&mut Vec::new()).unwrap();
    };
    // The screen of tuilibr sends a picture again after at most 3 losses in 10 s.
    for loss in 0..3 {
        if loss > 0 {
            moved(&mut cache);
        }
        cache.answer(&lost);
        assert!(flush(&mut cache, key()).contains("a=T"), "loss {loss}");
    }
    moved(&mut cache);
    let before = Instant::now();
    cache.answer(&lost);
    assert!(!cache.has_lost(), "the store holds the fourth loss");
    let release = cache.next_held_release().unwrap();
    assert!(release > before, "the loop wakes later: {release:?}");
}

#[test]
fn a_refusal_does_not_mark_a_picture_lost() {
    let mut cache = loaded(key());
    flush(&mut cache, key());
    let refusal = |error: &str| Answer {
        id: 1,
        error: error.to_owned(),
    };
    cache.answer(&refusal("EINVAL: bad"));
    cache.answer(&refusal("EINVAL: bad"));
    cache.answer(&refusal("EFBIG: large"));
    assert!(!cache.has_lost());
    assert_eq!(flush(&mut cache, key()), "");
}

#[test]
fn the_end_deletes_every_picture() {
    let mut cache = loaded(key());
    flush(&mut cache, key());
    let mut out = Vec::new();
    cache.delete_all(&mut out).unwrap();
    assert!(String::from_utf8(out).unwrap().contains("d=I"));
}

#[test]
fn a_new_map_replaces_the_old_one_beside_the_icons() {
    let mut cache = loaded(key());
    let cells = Rect::new(0, 4, 10, 3);
    assert!(!cache.place_map(cells, CROP));
    let map = |shade| Bitmap::Rgb(image::RgbImage::from_pixel(80, 48, image::Rgb([shade; 3])));
    cache.insert_map(map(10));
    assert!(cache.place_map(cells, CROP));
    cache
        .store()
        .place(&PictureKey::from(key()), Rect::new(1, 0, 4, 2));
    assert_eq!(cache.placed_map(), Some(cells));
    assert_eq!(cache.placed().len(), 1);
    let mut out = Vec::new();
    cache.flush(&mut out).unwrap();
    cache.insert_map(map(20));
    assert!(cache.place_map(cells, CROP));
    let mut out = Vec::new();
    cache.flush(&mut out).unwrap();
    // The first map leaves the terminal.
    assert!(String::from_utf8(out).unwrap().contains("d=I"));
}

/// The whole map picture of 80 × 48 pixels.
const CROP: Crop = Crop {
    x: 0,
    y: 0,
    width: 80,
    height: 48,
};

#[test]
fn a_new_crop_of_the_map_sends_a_placement_and_no_new_pixels() {
    let mut cache = cache();
    cache.insert_map(Bitmap::Rgb(image::RgbImage::new(80, 48)));
    let mut flush = |crop: Crop| {
        assert!(cache.place_map(Rect::new(0, 4, 10, 2), crop));
        let mut out = Vec::new();
        cache.flush(&mut out).unwrap();
        String::from_utf8(out).unwrap()
    };
    let first = flush(Crop {
        x: 0,
        y: 16,
        width: 80,
        height: 32,
    });
    assert!(first.contains("a=T") || first.contains("a=t"), "{first}");
    assert!(first.contains("x=0,y=16,w=80,h=32"), "{first}");
    let second = flush(Crop {
        x: 8,
        y: 16,
        width: 80,
        height: 32,
    });
    assert!(second.contains("x=8,y=16,w=80,h=32"), "{second}");
    assert!(
        !second.contains("a=T") && !second.contains("a=t"),
        "{second}"
    );
}
