//! The points of interest along a track: water, food, sights, stations and shelters from OSM.
//! The fetch stores each POI with the metre of the closest point of the track and its distance
//! from the track.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::Coordinate;

/// The kind of a POI. The config key `pois.categories` takes the keys of this enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PoiCategory {
    Supermarket,
    Bakery,
    /// A convenience shop or a kiosk, often open late and on Sundays.
    LateShop,
    Restaurant,
    Cafe,
    DrinkingWater,
    WaterTap,
    /// Every spring counts, because a water filter makes it drinkable.
    Spring,
    /// A cemetery mostly has a water tap.
    Cemetery,
    /// A fuel station sells water and has a tap.
    Fuel,
    Viewpoint,
    Castle,
    Ruins,
    Monument,
    /// A tree that is a natural monument.
    OldTree,
    Peak,
    Attraction,
    TrainStation,
    Shelter,
    TrekkingSite,
}

/// The group of a POI category, with one colour on the map and in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PoiGroup {
    Water,
    Food,
    Sights,
    StayAndGo,
}

impl PoiGroup {
    /// Every group, in the order of the legend.
    pub(crate) const ALL: [Self; 4] = [Self::Water, Self::Food, Self::Sights, Self::StayAndGo];

    /// Gives the name in the legend of the map.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Water => "Water",
            Self::Food => "Food",
            Self::Sights => "Sights",
            Self::StayAndGo => "Stay & go",
        }
    }
}

impl PoiCategory {
    /// Every category, in the order of the default config. An element with the tags of two
    /// categories takes the first: a supermarket stays food, a fuel station with a shop stays
    /// water, and a castle is no attraction.
    pub(crate) const ALL: [Self; 20] = [
        Self::Supermarket,
        Self::Bakery,
        Self::Fuel,
        Self::LateShop,
        Self::Restaurant,
        Self::Cafe,
        Self::DrinkingWater,
        Self::WaterTap,
        Self::Spring,
        Self::Cemetery,
        Self::Viewpoint,
        Self::Castle,
        Self::Ruins,
        Self::Monument,
        Self::OldTree,
        Self::Peak,
        Self::Attraction,
        Self::TrainStation,
        Self::Shelter,
        Self::TrekkingSite,
    ];

    /// Gives the stable key of the store and of the config.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Supermarket => "supermarket",
            Self::Bakery => "bakery",
            Self::LateShop => "late_shop",
            Self::Restaurant => "restaurant",
            Self::Cafe => "cafe",
            Self::DrinkingWater => "drinking_water",
            Self::WaterTap => "water_tap",
            Self::Spring => "spring",
            Self::Cemetery => "cemetery",
            Self::Fuel => "fuel",
            Self::Viewpoint => "viewpoint",
            Self::Castle => "castle",
            Self::Ruins => "ruins",
            Self::Monument => "monument",
            Self::OldTree => "old_tree",
            Self::Peak => "peak",
            Self::Attraction => "attraction",
            Self::TrainStation => "train_station",
            Self::Shelter => "shelter",
            Self::TrekkingSite => "trekking_site",
        }
    }

    /// Finds the category of a store key.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.key() == key)
    }

    /// The short name in the list below the map, 8 cells or fewer.
    pub(crate) const fn short(self) -> &'static str {
        match self {
            Self::Supermarket => "market",
            Self::Bakery => "bakery",
            Self::LateShop => "kiosk",
            Self::Restaurant => "dining",
            Self::Cafe => "cafe",
            Self::DrinkingWater => "water",
            Self::WaterTap => "tap",
            Self::Spring => "spring",
            Self::Cemetery => "cemetery",
            Self::Fuel => "fuel",
            Self::Viewpoint => "view",
            Self::Castle => "castle",
            Self::Ruins => "ruins",
            Self::Monument => "monument",
            Self::OldTree => "tree",
            Self::Peak => "peak",
            Self::Attraction => "sight",
            Self::TrainStation => "station",
            Self::Shelter => "shelter",
            Self::TrekkingSite => "trekking",
        }
    }

    /// Gives the group, which sets the colour of the POI.
    pub(crate) const fn group(self) -> PoiGroup {
        match self {
            Self::DrinkingWater | Self::WaterTap | Self::Spring | Self::Cemetery | Self::Fuel => {
                PoiGroup::Water
            }
            Self::Supermarket | Self::Bakery | Self::LateShop | Self::Restaurant | Self::Cafe => {
                PoiGroup::Food
            }
            Self::Viewpoint
            | Self::Castle
            | Self::Ruins
            | Self::Monument
            | Self::OldTree
            | Self::Peak
            | Self::Attraction => PoiGroup::Sights,
            Self::TrainStation | Self::Shelter | Self::TrekkingSite => PoiGroup::StayAndGo,
        }
    }
}

/// One POI along a track.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Poi {
    /// The OSM element: `node/123`, `way/456` or `relation/789`.
    pub(crate) osm_id: String,
    pub(crate) category: PoiCategory,
    pub(crate) name: Option<String>,
    /// The node, or the centre of a way or a relation.
    pub(crate) at: Coordinate,
    /// The closest point of the track, in metres from the start.
    pub(crate) at_m: u32,
    /// The distance from the track in metres.
    pub(crate) off_m: u32,
    /// The OSM tag `opening_hours`, as received.
    pub(crate) opening_hours: Option<String>,
    /// The other OSM tags that the popup shows (`pois::facts::kept`).
    pub(crate) tags: BTreeMap<String, String>,
}

impl Poi {
    /// The POI on one pass of the track: a trail that passes a POI twice holds it twice, once at
    /// the metre of each pass (`pois::along::place`).
    pub(crate) fn key(&self) -> (&str, u32) {
        (&self.osm_id, self.at_m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_category_reads_its_own_key() {
        for category in PoiCategory::ALL {
            assert_eq!(PoiCategory::from_key(category.key()), Some(category));
            assert!(category.short().len() <= 8, "{}", category.short());
        }
        assert_eq!(PoiCategory::from_key("pub"), None);
    }

    #[test]
    fn the_keys_of_the_first_version_still_read() {
        let old = [
            "supermarket",
            "bakery",
            "drinking_water",
            "water_tap",
            "cemetery",
            "train_station",
            "shelter",
            "trekking_site",
        ];
        for key in old {
            assert_eq!(PoiCategory::from_key(key).map(PoiCategory::key), Some(key));
        }
    }

    #[test]
    fn each_category_has_its_group() {
        let groups = PoiGroup::ALL.map(|group| {
            PoiCategory::ALL
                .into_iter()
                .filter(|category| category.group() == group)
                .map(PoiCategory::key)
                .collect::<Vec<_>>()
        });
        assert_eq!(
            groups,
            [
                vec!["fuel", "drinking_water", "water_tap", "spring", "cemetery"],
                vec!["supermarket", "bakery", "late_shop", "restaurant", "cafe"],
                vec![
                    "viewpoint",
                    "castle",
                    "ruins",
                    "monument",
                    "old_tree",
                    "peak",
                    "attraction"
                ],
                vec!["train_station", "shelter", "trekking_site"],
            ]
        );
        let names = PoiGroup::ALL.map(PoiGroup::name);
        assert_eq!(names, ["Water", "Food", "Sights", "Stay & go"]);
    }

    #[test]
    fn the_config_key_of_a_category_is_its_store_key() {
        #[derive(Deserialize)]
        struct Wrapper {
            categories: Vec<PoiCategory>,
        }
        let text = PoiCategory::ALL
            .iter()
            .map(|category| format!("\"{}\"", category.key()))
            .collect::<Vec<_>>()
            .join(", ");
        let read: Wrapper = toml::from_str(&format!("categories = [{text}]")).unwrap();
        assert_eq!(read.categories, PoiCategory::ALL);
    }
}
