//! The defaults of a missing or empty file, the read of each key, and the errors of a bad key, a
//! bad value and a directory in place of the file.

use super::*;

fn paths_with(config: Option<&str>) -> (tempfile::TempDir, Paths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    if let Some(text) = config {
        std::fs::write(paths.config_file(), text).unwrap();
    }
    (dir, paths)
}

fn load_config(text: &str) -> anyhow::Result<Config> {
    let (_dir, paths) = paths_with(Some(text));
    Config::load(&paths)
}

#[test]
fn missing_config_is_default() {
    let (_dir, paths) = paths_with(None);
    let config = Config::load(&paths).unwrap();
    assert_eq!(config.layout, Layout::Maximal);
    assert!(config.pictures);
}

#[test]
fn an_empty_config_is_default() {
    let config = load_config("").unwrap();
    assert_eq!(config.layout, Layout::Maximal);
    assert!(config.pictures);
}

#[test]
fn config_reads_the_pictures_switch() {
    assert!(!load_config("pictures = false\n").unwrap().pictures);
    assert!(load_config("pictures = true\n").unwrap().pictures);
}

#[test]
fn config_reads_the_layout() {
    assert_eq!(
        load_config("layout = \"minimal\"\n").unwrap().layout,
        Layout::Minimal
    );
    assert_eq!(
        load_config("layout = \"Maximal\"\n").unwrap().layout,
        Layout::Maximal
    );
}

#[test]
fn unknown_key_is_an_error() {
    let error = load_config("unit = \"oz\"\n").unwrap_err();
    assert!(format!("{error:#}").contains("unit"), "{error:#}");
}

#[test]
fn a_bad_layout_names_the_key_and_the_allowed_values() {
    let error = load_config("layout = \"wide\"\n").unwrap_err();
    let text = format!("{error:#}");
    assert!(text.contains("layout:"), "{text}");
    assert!(text.contains("wide"), "{text}");
    assert!(text.contains("\"minimal\" or \"maximal\""), "{text}");
}

#[test]
fn a_layout_that_is_not_a_text_is_an_error() {
    load_config("layout = 3\n").unwrap_err();
}

#[test]
fn config_reads_the_forecast_days() {
    assert_eq!(load_config("").unwrap().forecast_days, 12);
    assert_eq!(
        load_config("forecast_days = 16\n").unwrap().forecast_days,
        16
    );
    load_config("forecast_days = 2.5\n").unwrap_err();
}

#[test]
fn config_reads_the_cap_of_the_tile_cache() {
    let default = load_config("").unwrap().map;
    assert_eq!(default.cache_mib, 500);
    assert_eq!(default.cache_bytes(), 500 * 1024 * 1024);
    let map = load_config("[map]\ncache_mib = 20\n").unwrap().map;
    assert_eq!(map.cache_bytes(), 20 * 1024 * 1024);
    let error = load_config("[map]\ncache_mib = 0\n").unwrap_err();
    assert!(format!("{error:#}").contains("map.cache_mib"), "{error:#}");
    load_config("[map]\nzoom = 3\n").unwrap_err();
}

#[test]
fn config_reads_the_look_of_the_tiles() {
    let default = load_config("").unwrap().map;
    assert_eq!(default.look(), Look::default());
    let map = load_config("[map]\nsaturation = 1\nfade = 0.0\n")
        .unwrap()
        .map;
    assert_eq!(
        map.look(),
        Look {
            saturation: 1.0,
            fade: 0.0
        }
    );
    for (key, value) in [
        ("saturation", "1.5"),
        ("saturation", "-0.1"),
        ("fade", "2"),
        ("fade", "nan"),
    ] {
        let error = load_config(&format!("[map]\n{key} = {value}\n")).unwrap_err();
        let text = format!("{error:#}");
        assert!(
            text.contains(&format!("map.{key} must be from 0.0 to 1.0")),
            "{text}"
        );
    }
    load_config("[map]\nfade = \"soft\"\n").unwrap_err();
}

#[test]
fn config_reads_the_profile_of_brouter_web() {
    let default = load_config("").unwrap().routes;
    assert_eq!(default.brouter_profile, "hiking-mountain");
    let routes = load_config("[routes]\nbrouter_profile = \"trekking\"\n")
        .unwrap()
        .routes;
    assert_eq!(routes.brouter_profile, "trekking");
    for bad in ["", "hiking mountain", "a&b=c"] {
        let text = format!("[routes]\nbrouter_profile = \"{bad}\"\n");
        let error = load_config(&text).unwrap_err();
        assert!(
            format!("{error:#}").contains("routes.brouter_profile"),
            "{error:#}"
        );
    }
    load_config("[routes]\nprofile = \"trekking\"\n").unwrap_err();
}

#[test]
fn config_takes_auto_none_or_a_picker_command_with_out() {
    let picker = |value: &str| {
        load_config(&format!("[routes]\nfile_picker = '{value}'\n"))
            .map(|config| config.routes.file_picker)
    };
    assert_eq!(load_config("").unwrap().routes.file_picker, "auto");
    for good in ["auto", "none", "lf -selection-path={out} {dir}"] {
        assert_eq!(picker(good).unwrap(), good);
    }
    let error = picker("yazi").unwrap_err();
    assert!(
        format!("{error:#}").contains("routes.file_picker"),
        "{error:#}"
    );
}

#[test]
fn a_bad_forecast_days_names_the_key_and_the_range() {
    for value in ["0", "17", "-1"] {
        let error = load_config(&format!("forecast_days = {value}\n")).unwrap_err();
        let text = format!("{error:#}");
        assert!(
            text.contains("forecast_days must be from 1 to 16"),
            "{text}"
        );
    }
}

#[test]
fn config_reads_the_categories_and_the_corridor_of_the_pois() {
    let default = load_config("").unwrap().pois;
    assert_eq!(default.categories, PoiCategory::ALL);
    assert_eq!(default.categories.len(), 20);
    assert!(default.categories.contains(&PoiCategory::OldTree));
    assert_eq!(default.corridor_m, 500);
    let new = load_config("[pois]\ncategories = [\"spring\", \"old_tree\", \"late_shop\"]\n")
        .unwrap()
        .pois;
    assert_eq!(
        new.categories,
        [
            PoiCategory::Spring,
            PoiCategory::OldTree,
            PoiCategory::LateShop
        ]
    );
    let pois = load_config("[pois]\ncategories = [\"bakery\", \"shelter\"]\ncorridor_m = 500\n")
        .unwrap()
        .pois;
    assert_eq!(
        pois,
        PoisConfig {
            categories: vec![PoiCategory::Bakery, PoiCategory::Shelter],
            corridor_m: 500,
        }
    );
    for bad in ["50", "2001"] {
        let error = load_config(&format!("[pois]\ncorridor_m = {bad}\n")).unwrap_err();
        assert!(
            format!("{error:#}").contains("pois.corridor_m must be from 100 to 2000"),
            "{error:#}"
        );
    }
    load_config("[pois]\ncategories = [\"pub\"]\n").unwrap_err();
}

#[test]
fn a_config_path_that_is_a_directory_is_an_error() {
    let (_dir, paths) = paths_with(None);
    std::fs::create_dir_all(paths.config_file()).unwrap();
    let error = Config::load(&paths).unwrap_err();
    assert!(format!("{error:#}").contains("read"), "{error:#}");
}

#[test]
fn config_reads_the_regions_of_the_offline_file() {
    let default = load_config("").unwrap().offline;
    assert_eq!(default.regions, ["germany", "czech-republic"]);
    let config = load_config("[offline]\nregions = [\"germany/bayern\", \"austria\"]\n")
        .unwrap()
        .offline;
    assert_eq!(config.regions, ["germany/bayern", "austria"]);
}

#[test]
fn a_bad_region_of_the_offline_file_is_an_error() {
    for region in ["", "../germany", "Germany", "germany/", "germany latest"] {
        let error = load_config(&format!("[offline]\nregions = [\"{region}\"]\n")).unwrap_err();
        let text = format!("{error:#}");
        assert!(
            text.contains("offline.regions must hold Geofabrik paths"),
            "{text}"
        );
    }
}

#[test]
fn config_reads_the_tickets_of_the_traveller() {
    assert_eq!(
        load_config("").unwrap().transport,
        TransportConfig::default()
    );
    let config = load_config("[transport]\nbahncard = 50\ndeutschlandticket = true\n")
        .unwrap()
        .transport;
    assert_eq!(
        config,
        TransportConfig {
            bahncard: 50,
            deutschlandticket: true
        }
    );
    let error = load_config("[transport]\nbahncard = 40\n").unwrap_err();
    let text = format!("{error:#}");
    assert!(
        text.contains("transport.bahncard must be 0, 25, 50 or 100, but it is 40"),
        "{text}"
    );
}
