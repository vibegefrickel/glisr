//! The points of interest along a track: food, water, stations and shelters from OSM. The fetch
//! stores each POI with the metre of the closest point of the track and its distance from the
//! track.

use serde::Deserialize;

use super::Coordinate;

/// The kind of a POI. The config key `pois.categories` takes the keys of this enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PoiCategory {
    Supermarket,
    Bakery,
    DrinkingWater,
    WaterTap,
    /// A cemetery mostly has a water tap.
    Cemetery,
    TrainStation,
    Shelter,
    TrekkingSite,
}

impl PoiCategory {
    /// Every category, in the order of the default config.
    pub(crate) const ALL: [Self; 8] = [
        Self::Supermarket,
        Self::Bakery,
        Self::DrinkingWater,
        Self::WaterTap,
        Self::Cemetery,
        Self::TrainStation,
        Self::Shelter,
        Self::TrekkingSite,
    ];

    /// Gives the stable key of the store and of the config.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Supermarket => "supermarket",
            Self::Bakery => "bakery",
            Self::DrinkingWater => "drinking_water",
            Self::WaterTap => "water_tap",
            Self::Cemetery => "cemetery",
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
            Self::DrinkingWater => "water",
            Self::WaterTap => "tap",
            Self::Cemetery => "cemetery",
            Self::TrainStation => "station",
            Self::Shelter => "shelter",
            Self::TrekkingSite => "trekking",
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
