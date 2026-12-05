//! The parse of the arguments: the commands, their flags and the errors of clap.

use super::*;

#[test]
fn the_commands_parse() {
    assert!(matches!(
        cli(&["paths"]).unwrap().command,
        Some(Command::Paths)
    ));
    assert!(cli(&[]).unwrap().command.is_none());
}

#[test]
fn an_unknown_command_is_an_error() {
    cli(&["weigh"]).unwrap_err();
}

#[test]
fn the_import_and_export_commands_parse() {
    let command = cli(&["import", "trip.csv", "--name", "Trip"])
        .unwrap()
        .command;
    assert!(matches!(
        command,
        Some(Command::Import { name: Some(_), .. })
    ));
    cli(&["import"]).unwrap_err();
    cli(&["export", "Trip", "--out", "trip.csv"]).unwrap();
    cli(&["export", "--all", "backup"]).unwrap();
    cli(&["export"]).unwrap_err();
    cli(&["export", "Trip", "--all", "backup"]).unwrap_err();
    cli(&["export", "--all", "backup", "--out", "x.csv"]).unwrap_err();
    assert!(matches!(
        cli(&["list"]).unwrap().command,
        Some(Command::List)
    ));
}

#[test]
fn the_route_commands_parse_and_need_one_kind() {
    let command = cli(&["route", "import", "ridge.gpx", "--tracked", "--to", "Ridge"])
        .unwrap()
        .command;
    let Some(Command::Route {
        command: RouteCommand::Import { kind, to, .. },
    }) = command
    else {
        panic!("not an import: {command:?}");
    };
    assert_eq!(kind.kind(), TrackKind::Tracked);
    assert_eq!(to.as_deref(), Some("Ridge"));
    cli(&["route", "import", "ridge.gpx"]).unwrap_err();
    cli(&["route", "import", "a.gpx", "b.gpx", "--planned"]).unwrap();
    cli(&["route", "import", "--planned"]).unwrap_err();
    cli(&["route", "regions"]).unwrap();
    cli(&["route", "regions", "Ridge"]).unwrap_err();
    cli(&[
        "route",
        "import",
        "a.gpx",
        "--planned",
        "--to",
        "1",
        "--name",
        "x",
    ])
    .unwrap_err();
    cli(&["route", "import", "ridge.gpx", "--planned", "--tracked"]).unwrap_err();
    let command = cli(&[
        "route",
        "export",
        "Ridge",
        "--planned",
        "--out",
        "ridge.gpx",
    ])
    .unwrap()
    .command;
    assert!(matches!(
        command,
        Some(Command::Route {
            command: RouteCommand::Export { out: Some(_), .. }
        })
    ));
    cli(&["route", "export", "Ridge"]).unwrap_err();
    cli(&["route", "list"]).unwrap();
    let command = cli(&["route", "merge", "Day 2", "4"]).unwrap().command;
    assert!(matches!(
        command,
        Some(Command::Route {
            command: RouteCommand::Merge { from, into }
        }) if from == "Day 2" && into == "4"
    ));
    cli(&["route", "merge", "Day 2"]).unwrap_err();
    let command = cli(&["route", "split", "Ridge", "--tracked", "--yes"])
        .unwrap()
        .command;
    assert!(matches!(
        command,
        Some(Command::Route {
            command: RouteCommand::Split { adventure, kind, yes: true }
        }) if adventure == "Ridge" && kind.kind() == TrackKind::Tracked
    ));
    let command = cli(&["route", "split", "4", "--planned"]).unwrap().command;
    assert!(matches!(
        command,
        Some(Command::Route {
            command: RouteCommand::Split { kind, yes: false, .. }
        }) if kind.kind() == TrackKind::Planned
    ));
    cli(&["route", "split", "Ridge"]).unwrap_err();
    cli(&["route", "split", "Ridge", "--planned", "--tracked"]).unwrap_err();
}

#[test]
fn the_weather_commands_parse() {
    assert!(matches!(
        cli(&["weather", "list"]).unwrap().command,
        Some(Command::Weather {
            command: WeatherCommand::List
        })
    ));
    let Some(Command::Weather {
        command: WeatherCommand::Add { query },
    }) = cli(&["weather", "add", "Bad", "Ems"]).unwrap().command
    else {
        panic!("weather add does not parse");
    };
    assert_eq!(query, ["Bad", "Ems"]);
    cli(&["weather", "add"]).unwrap_err();
    cli(&["weather"]).unwrap_err();
}

/// The query of `weather add` for `arguments`.
fn weather_query(arguments: &[&str]) -> Vec<String> {
    let Some(Command::Weather {
        command: WeatherCommand::Add { query },
    }) = cli(arguments).unwrap().command
    else {
        panic!("weather add does not parse");
    };
    query
}

#[test]
fn weather_add_takes_negative_coordinates_and_keeps_its_help() {
    assert_eq!(
        weather_query(&["weather", "add", "-33.85,", "151.21"]),
        ["-33.85,", "151.21"]
    );
    assert_eq!(
        weather_query(&["weather", "add", "40.7,", "-74.0"]),
        ["40.7,", "-74.0"]
    );
    let help = cli(&["weather", "add", "--help"]).unwrap_err();
    assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
}

#[test]
fn backup_takes_an_optional_file() {
    assert!(matches!(
        cli(&["backup"]).unwrap().command,
        Some(Command::Backup { file: None })
    ));
    assert!(matches!(
        cli(&["backup", "copy.sqlite3"]).unwrap().command,
        Some(Command::Backup { file: Some(_) })
    ));
}
