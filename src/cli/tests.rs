//! The parse of the commands and their run on a temporary store.

use super::*;

fn cli(arguments: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("glisr").chain(arguments.iter().copied()))
}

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
fn paths_runs_without_files() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    run(&Command::Paths, &paths).unwrap();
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
}

#[test]
fn the_route_list_and_export_run_on_a_temporary_store() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let list = Command::Route {
        command: RouteCommand::List,
    };
    run(&list, &paths).unwrap();
    let export = Command::Route {
        command: RouteCommand::Export {
            adventure: "Ridge".to_owned(),
            kind: KindFlags {
                planned: true,
                tracked: false,
            },
            out: None,
        },
    };
    run(&export, &paths).unwrap_err();
    let merge = Command::Route {
        command: RouteCommand::Merge {
            from: "Day 2".to_owned(),
            into: "Ridge".to_owned(),
        },
    };
    run(&merge, &paths).unwrap_err();
}

#[test]
fn the_commands_run_on_a_temporary_store() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/import/fixtures/example.csv");
    let import = Command::Import {
        file: fixture,
        name: None,
    };
    run(&import, &paths).unwrap();
    run(&Command::List, &paths).unwrap();
    let export = Command::Export {
        list: Some("example".to_owned()),
        out: Some(dir.path().join("example.csv")),
        all: None,
    };
    run(&export, &paths).unwrap();
    assert!(dir.path().join("example.csv").exists());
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

#[test]
fn the_first_open_creates_an_empty_store() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    assert!(open_store(&paths).unwrap().places().unwrap().is_empty());
    assert!(paths.database_file().exists());
    run(
        &Command::Weather {
            command: WeatherCommand::List,
        },
        &paths,
    )
    .unwrap();
}
