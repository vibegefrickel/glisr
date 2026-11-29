//! The weights, the flags, the measures, the list kinds and the lookups of the library.

use super::*;

fn item(id: i64) -> Item {
    Item {
        id: ItemId(id),
        name: "Tarp".to_owned(),
        description: String::new(),
        weight: Grams::new(217),
        closet_category: ClosetCategoryId(1),
    }
}

fn list(id: i64) -> List {
    List {
        id: ListId(id),
        name: "Weekend".to_owned(),
        description: String::new(),
        starred: false,
        template: false,
        kind: ListKind::Gear,
        links: Vec::new(),
        position: 0,
        categories: Vec::new(),
    }
}

#[test]
fn grams_display_uses_grams_only() {
    assert_eq!(Grams::new(0).to_string(), "0 g");
    assert_eq!(Grams::new(10065).to_string(), "10065 g");
}

#[test]
fn grams_new_and_value_round_trip() {
    assert_eq!(Grams::new(754).value(), 754);
    assert_eq!(Grams::default(), Grams::new(0));
}

#[test]
fn grams_multiply_by_quantity() {
    assert_eq!(Grams::new(1000) * 2, Grams::new(2000));
    let none = 0;
    assert_eq!(Grams::new(1000) * none, Grams::new(0));
}

#[test]
fn grams_multiply_saturates() {
    assert_eq!(Grams::new(u32::MAX) * 2, Grams::new(u32::MAX));
}

#[test]
fn toggled_turns_over_one_flag_only() {
    let flags = Flags {
        worn: true,
        ..Flags::default()
    };
    for flag in [
        Flag::Worn,
        Flag::Consumable,
        Flag::Partner,
        Flag::Undecided,
        Flag::Reweigh,
        Flag::Luxury,
        Flag::Review,
        Flag::Packed,
    ] {
        let toggled = flags.toggled(flag);
        assert_ne!(toggled, flags, "{flag:?}");
        assert_eq!(toggled.toggled(flag), flags, "{flag:?}");
    }
    assert_eq!(flags.toggled(Flag::Worn), Flags::default());
}

#[test]
fn grams_saturating_add_and_sub() {
    assert_eq!(
        Grams::new(u32::MAX).saturating_add(Grams::new(1)),
        Grams::new(u32::MAX)
    );
    assert_eq!(Grams::new(5).saturating_sub(Grams::new(9)), Grams::new(0));
    assert_eq!(Grams::new(9).saturating_sub(Grams::new(5)), Grams::new(4));
}

#[test]
fn grams_sum_saturates() {
    let small: Grams = [Grams::new(217), Grams::new(754)].into_iter().sum();
    assert_eq!(small, Grams::new(971));
    let huge: Grams = [Grams::new(u32::MAX), Grams::new(10)].into_iter().sum();
    assert_eq!(huge, Grams::new(u32::MAX));
}

#[test]
fn measure_cycles_through_four_values() {
    let mut measure = Measure::default();
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push(measure);
        measure = measure.next();
    }
    assert_eq!(
        seen,
        [
            Measure::Total,
            Measure::Base,
            Measure::Worn,
            Measure::Consumable
        ]
    );
    assert_eq!(measure, Measure::Total);
}

#[test]
fn library_finds_item_and_list_by_id() {
    let library = Library {
        closet_categories: Vec::new(),
        items: vec![item(1), item(2)],
        lists: vec![list(7)],
    };
    assert_eq!(library.item(ItemId(2)), Some(&library.items[1]));
    assert_eq!(library.item(ItemId(3)), None);
    assert_eq!(library.list(ListId(7)), Some(&library.lists[0]));
    assert_eq!(library.list(ListId(8)), None);
}

#[test]
fn flags_default_to_all_off() {
    assert_eq!(
        Flags::default(),
        Flags {
            worn: false,
            consumable: false,
            partner: false,
            undecided: false,
            reweigh: false,
            luxury: false,
            review: false,
            packed: false,
        }
    );
}

#[test]
fn every_kind_has_a_stable_key_that_finds_it_again() {
    let keys: Vec<&str> = ListKind::ALL.iter().map(|kind| kind.key()).collect();
    assert_eq!(
        keys,
        [
            "spring",
            "summer",
            "autumn",
            "winter",
            "gear",
            "kitchen",
            "repair",
            "first_aid",
            "clothing",
            "bike",
            "hike",
            "fastpack",
        ]
    );
    for kind in ListKind::ALL {
        assert_eq!(ListKind::from_key(kind.key()), Some(kind));
    }
}

#[test]
fn an_unknown_key_finds_no_kind() {
    assert_eq!(ListKind::from_key("canoe"), None);
    assert_eq!(ListKind::from_key("Gear"), None);
    assert_eq!(ListKind::from_key(""), None);
}

#[test]
fn a_list_is_gear_by_default_and_first_aid_has_a_space_in_its_name() {
    assert_eq!(ListKind::default(), ListKind::Gear);
    assert_eq!(ListKind::FirstAid.name(), "first aid");
    assert_eq!(ListKind::Winter.name(), "winter");
}
