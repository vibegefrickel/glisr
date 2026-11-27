//! The protected areas along a track: one section per part of the track inside an area. The BfN
//! gives the areas of Germany, OSM the areas outside Germany.

/// The service that gave an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AreaSource {
    /// The Bundesamt für Naturschutz, for Germany.
    Bfn,
    /// OpenStreetMap through Overpass.
    Osm,
}

impl AreaSource {
    /// Gives the stable key of the store.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Bfn => "bfn",
            Self::Osm => "osm",
        }
    }

    /// Both sources, the BfN first.
    pub(crate) const ALL: [Self; 2] = [Self::Bfn, Self::Osm];

    /// Finds the source of a store key. The `CHECK` of the table allows no other key.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.key() == key)
    }
}

/// The class of a protected area. The first nine are the layers of the BfN, the last three the
/// tags of OSM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AreaClass {
    Naturschutzgebiet,
    Nationalpark,
    Naturmonument,
    /// The core zone of a Biosphaerenreservat.
    BiosphereCore,
    /// The other zones of a Biosphaerenreservat.
    Biosphere,
    Ffh,
    Vogelschutz,
    Landschaftsschutz,
    Naturpark,
    /// `boundary=national_park`, or `protect_class=2`.
    NationalPark,
    /// `leisure=nature_reserve`.
    NatureReserve,
    /// Another `boundary=protected_area`.
    ProtectedArea,
}

impl AreaClass {
    /// Every class, in the order of the list below the map.
    pub(crate) const ALL: [Self; 12] = [
        Self::Nationalpark,
        Self::Naturmonument,
        Self::Naturschutzgebiet,
        Self::BiosphereCore,
        Self::Biosphere,
        Self::Ffh,
        Self::Vogelschutz,
        Self::Landschaftsschutz,
        Self::Naturpark,
        Self::NationalPark,
        Self::NatureReserve,
        Self::ProtectedArea,
    ];

    /// Gives the stable key of the store.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Naturschutzgebiet => "naturschutzgebiet",
            Self::Nationalpark => "nationalpark",
            Self::Naturmonument => "naturmonument",
            Self::BiosphereCore => "biosphaere_kernzone",
            Self::Biosphere => "biosphaere",
            Self::Ffh => "ffh",
            Self::Vogelschutz => "vogelschutz",
            Self::Landschaftsschutz => "landschaftsschutz",
            Self::Naturpark => "naturpark",
            Self::NationalPark => "national_park",
            Self::NatureReserve => "nature_reserve",
            Self::ProtectedArea => "protected_area",
        }
    }

    /// Finds the class of a store key.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.key() == key)
    }

    /// The short mark of the class in the list below the map, at most 4 characters.
    pub(crate) const fn short(self) -> &'static str {
        match self {
            Self::Naturschutzgebiet => "NSG",
            Self::Nationalpark | Self::NationalPark => "NP",
            Self::Naturmonument => "NNM",
            Self::BiosphereCore => "BR-K",
            Self::Biosphere => "BR",
            Self::Ffh => "FFH",
            Self::Vogelschutz => "VSG",
            Self::Landschaftsschutz => "LSG",
            Self::Naturpark => "NRP",
            Self::NatureReserve => "NR",
            Self::ProtectedArea => "PA",
        }
    }

    /// The four classes of the "no night" mark: Naturschutzgebiet, Nationalpark, Nationales
    /// Naturmonument and the core zone of a Biosphaerenreservat. The mark is no legal advice.
    pub(crate) const fn no_night(self) -> bool {
        matches!(
            self,
            Self::Naturschutzgebiet
                | Self::Nationalpark
                | Self::Naturmonument
                | Self::BiosphereCore
        )
    }
}

/// One part of a track inside one protected area, in metres along the track. The gap between
/// two segments of the track adds no distance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AreaSection {
    pub(crate) source: AreaSource,
    pub(crate) class: AreaClass,
    pub(crate) name: String,
    /// The id of the area at its source: the OSM id, for example `relation/123`, or the BfN id
    /// of the feature. Two areas with one name keep two ids. A row of schema version 9 has an
    /// empty id.
    pub(crate) area_id: String,
    pub(crate) from_m: u32,
    pub(crate) to_m: u32,
}

impl AreaSection {
    /// The length of the section in metres.
    pub(crate) const fn length_m(&self) -> u32 {
        self.to_m.saturating_sub(self.from_m)
    }
}

/// What a fetch writes for one source of one track: the sections that replace the stored
/// sections of the source, and `true` when the source gets its mark. A source with a mark is
/// complete, so the next start does not ask it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AreaWrite {
    pub(crate) source: AreaSource,
    pub(crate) sections: Vec<AreaSection>,
    pub(crate) mark: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_class_and_source_reads_its_own_key() {
        for class in AreaClass::ALL {
            assert_eq!(AreaClass::from_key(class.key()), Some(class));
            assert!(class.short().len() <= 4, "{class:?}");
        }
        for source in [AreaSource::Bfn, AreaSource::Osm] {
            assert_eq!(AreaSource::from_key(source.key()), Some(source));
        }
        assert_eq!(AreaClass::from_key("park"), None);
        assert_eq!(AreaSource::from_key("wdpa"), None);
    }

    #[test]
    fn four_classes_get_the_no_night_mark() {
        let marked: Vec<AreaClass> = AreaClass::ALL
            .into_iter()
            .filter(|class| class.no_night())
            .collect();
        assert_eq!(
            marked,
            [
                AreaClass::Nationalpark,
                AreaClass::Naturmonument,
                AreaClass::Naturschutzgebiet,
                AreaClass::BiosphereCore
            ]
        );
    }

    #[test]
    fn a_section_knows_its_length() {
        let section = AreaSection {
            source: AreaSource::Bfn,
            class: AreaClass::Naturpark,
            name: "Invented Park".to_owned(),
            area_id: "NRP01".to_owned(),
            from_m: 1200,
            to_m: 4700,
        };
        assert_eq!(section.length_m(), 3500);
    }
}
