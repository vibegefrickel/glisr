//! The read of the GeoJSON lines of the export and the records that each line gives.

use super::*;
use crate::model::PoiCategory;

fn records_of(line: &str) -> Vec<Record> {
    records(line.as_bytes()).unwrap()
}

#[test]
fn a_node_with_a_poi_tag_gives_a_poi_with_the_kept_tags() {
    let line = "\u{1e}{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[14.5,50.1]},\
                \"properties\":{\"@type\":\"node\",\"@id\":42,\"amenity\":\"drinking_water\",\
                \"name\":\"Example Spring\",\"opening_hours\":\"24/7\",\"fee\":\"no\",\"note\":\"x\"}}\n";
    let records = records_of(line);
    let [Record::Poi(poi)] = records.as_slice() else {
        panic!("no single POI");
    };
    assert_eq!(poi.osm_id, "node/42");
    assert_eq!(poi.category, PoiCategory::DrinkingWater);
    assert_eq!(poi.name.as_deref(), Some("Example Spring"));
    assert_eq!(poi.opening_hours.as_deref(), Some("24/7"));
    assert_eq!(poi.at, at(50.1, 14.5));
    assert_eq!(poi.tags.get("fee").map(String::as_str), Some("no"));
    assert!(!poi.tags.contains_key("note"));
    assert!(!poi.tags.contains_key("amenity"));
}

#[test]
fn a_shape_with_a_poi_tag_gives_its_centroid() {
    let line = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"LineString\",\"coordinates\":\
                [[10,50],[12,50]]},\"properties\":{\"@type\":\"way\",\"@id\":7,\"railway\":\"halt\"}}";
    let records = records_of(line);
    let [Record::Poi(poi)] = records.as_slice() else {
        panic!("no single POI");
    };
    assert_eq!(poi.osm_id, "way/7");
    assert_eq!(poi.at, at(50.0, 11.0));
    let polygon = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Polygon\",\"coordinates\":\
                   [[[10,50],[12,50],[12,52],[10,52],[10,50]]]},\
                   \"properties\":{\"@type\":\"way\",\"@id\":8,\"landuse\":\"cemetery\"}}";
    let records = records_of(polygon);
    let [Record::Poi(poi)] = records.as_slice() else {
        panic!("no single POI");
    };
    assert_eq!(poi.at, at(51.0, 11.0));
}

#[test]
fn a_nature_reserve_with_a_poi_tag_gives_an_area_and_a_poi() {
    let line = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"MultiPolygon\",\"coordinates\":\
                [[[[10,50],[12,50],[12,52],[10,52],[10,50]]]]},\"properties\":{\"@type\":\
                \"relation\",\"@id\":9,\"leisure\":\"nature_reserve\",\"name\":\"Example Moor\",\
                \"tourism\":\"attraction\"}}";
    let records = records_of(line);
    let [Record::Area(area), Record::Poi(poi)] = records.as_slice() else {
        panic!("{records:?}");
    };
    assert_eq!(area.class, AreaClass::NatureReserve);
    assert_eq!(area.name, "Example Moor");
    assert_eq!(area.area_id, "relation/9");
    assert_eq!(area.rings[0][0][2], [12.0, 52.0]);
    assert_eq!(poi.category, PoiCategory::Attraction);
    assert_eq!(poi.at, at(51.0, 11.0));
}

#[test]
fn an_area_without_a_name_or_a_class_or_a_shape() {
    let polygon = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Polygon\",\"coordinates\":\
                   [[[10,50],[12,50],[12,52],[10,50]]]},\"properties\":{\"@type\":\"way\",\
                   \"@id\":3,\"boundary\":\"national_park\"}}";
    let records = records_of(polygon);
    let [Record::Area(area)] = records.as_slice() else {
        panic!("no single area");
    };
    assert_eq!(area.name, "unnamed area");
    assert_eq!(area.class, AreaClass::NationalPark);
    let open = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"LineString\",\"coordinates\":\
                [[10,50],[12,50]]},\"properties\":{\"@type\":\"way\",\"@id\":4,\
                \"boundary\":\"national_park\"}}";
    assert_eq!(records_of(open), []);
    let other = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Polygon\",\"coordinates\":\
                 [[[10,50],[12,50],[12,52],[10,50]]]},\"properties\":{\"@type\":\"way\",\
                 \"@id\":5,\"boundary\":\"protected_area\",\"protect_class\":\"4\"}}";
    assert_eq!(records_of(other), []);
}

#[test]
fn a_place_node_gives_a_place_with_its_population() {
    let line = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":\
                [13.4,52.5]},\"properties\":{\"@type\":\"node\",\"@id\":1,\"place\":\"city\",\
                \"name\":\"Example City\",\"population\":\"3500000\"}}";
    assert_eq!(
        records_of(line),
        [Record::Place(Place {
            name: "Example City".to_owned(),
            kind: "city".to_owned(),
            at: at(52.5, 13.4),
            population: 3_500_000,
        })]
    );
    let hamlet = line
        .replace("city", "hamlet")
        .replace("3500000", "about 20");
    let records = records_of(&hamlet);
    let [Record::Place(place)] = records.as_slice() else {
        panic!("no single place");
    };
    assert_eq!(place.population, 0);
}

#[test]
fn a_place_needs_a_node_a_wanted_kind_and_a_name() {
    let node = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":\
                [13.4,52.5]},\"properties\":{\"@type\":\"node\",\"@id\":1,\"place\":\"suburb\",\
                \"name\":\"Example Suburb\"}}";
    assert_eq!(records_of(node), []);
    assert_eq!(
        records_of(
            &node
                .replace("suburb\",", "town\",")
                .replace(",\"name\":\"Example Suburb\"", "")
        ),
        []
    );
    let way = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":\
               [13.4,52.5]},\"properties\":{\"@type\":\"way\",\"@id\":1,\"place\":\"town\",\
               \"name\":\"Example Town\"}}";
    assert_eq!(records_of(way), []);
}

#[test]
fn a_member_without_a_glisr_tag_and_an_empty_line_give_nothing() {
    let member = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":\
                  [13.4,52.5]},\"properties\":{\"@type\":\"node\",\"@id\":1}}";
    assert_eq!(records_of(member), []);
    assert_eq!(records_of("\u{1e}\n"), []);
    assert_eq!(records_of(""), []);
}

#[test]
fn a_broken_line_or_an_unknown_geometry_is_an_error() {
    records(b"{\"type\":\"Feature\"").unwrap_err();
    let lines = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"MultiLineString\",\"coordinates\":\
                 [[[10,50],[12,50]]]},\"properties\":{}}";
    let error = records(lines.as_bytes()).unwrap_err();
    assert!(format!("{error:#}").contains("read a GeoJSON feature"));
}

#[test]
fn a_shape_without_a_position_has_no_centre() {
    assert_eq!(centre(&Geometry::LineString(Vec::new())), None);
    assert_eq!(centre(&Geometry::Polygon(Vec::new())), None);
    assert_eq!(centre(&Geometry::MultiPolygon(Vec::new())), None);
}
