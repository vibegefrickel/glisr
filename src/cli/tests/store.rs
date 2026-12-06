//! The commands without a service on a temporary store: `paths`, the CSV import and export, the
//! lists, the places and the routes.

use super::*;

#[test]
fn paths_runs_through_the_terminal_without_files() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::below(dir.path());
    run(&Command::Paths, &paths).unwrap();
    assert!(!paths.database_file().exists());
}

#[test]
fn the_first_open_creates_an_empty_store() {
    let bench = Bench::offline();
    let (result, output) = bench.run(&["weather", "list"], "");
    result.unwrap();
    assert!(bench.paths.database_file().exists());
    assert!(bench.store().places().unwrap().is_empty());
    assert!(output.starts_with("No places yet."), "{output}");
}

#[test]
fn the_list_commands_run_on_a_temporary_store() {
    let bench = Bench::offline();
    let csv = fixture("import/fixtures/example.csv");
    let (result, output) = bench.run(&["import", &csv, "--name", "Example trip"], "");
    result.unwrap();
    assert!(
        output.starts_with("imported \"Example trip\": 12 rows in 5 categories"),
        "{output}"
    );
    let (result, output) = bench.run(&["list"], "");
    result.unwrap();
    assert_eq!(
        output,
        "  Example trip  12 rows  2695 g total  1941 g base\n"
    );
    let file = bench.paths.database_file().with_file_name("trip.csv");
    let file = file.to_str().unwrap();
    let (result, output) = bench.run(&["export", "Example trip", "--out", file], "");
    result.unwrap();
    assert!(output.is_empty(), "{output}");
    let written = std::fs::read_to_string(file).unwrap();
    let (result, output) = bench.run(&["export", "Example trip"], "");
    result.unwrap();
    assert!(output.starts_with("Item Name,Category,desc,qty,weight,unit"));
    assert_eq!(output, written);
}

#[test]
fn the_route_commands_report_a_missing_adventure() {
    let bench = Bench::offline();
    let (result, output) = bench.run(&["route", "list"], "");
    result.unwrap();
    assert!(output.starts_with("No adventures yet."), "{output}");
    let missing = "no adventure is named or numbered";
    let (result, output) = bench.run(&["route", "export", "Ridge", "--planned"], "");
    assert!(result.unwrap_err().to_string().contains(missing));
    assert!(output.is_empty());
    let (result, output) = bench.run(&["route", "merge", "Day 2", "Ridge"], "y\n");
    assert!(result.unwrap_err().to_string().contains(missing));
    assert!(output.is_empty());
    let (result, output) = bench.run(&["route", "split", "Ridge", "--tracked"], "y\n");
    assert!(result.unwrap_err().to_string().contains(missing));
    assert!(output.is_empty());
    let (result, output) = bench.run(&["route", "sheet", "Ridge"], "");
    assert!(result.unwrap_err().to_string().contains(missing));
    assert!(output.is_empty());
}

#[test]
fn backup_copies_the_database_next_to_it_or_to_the_file() {
    let bench = Bench::offline();
    bench.store().add_adventure("Ridge").unwrap();
    let (result, output) = bench.run(&["backup"], "");
    result.unwrap();
    let copy = Path::new(output.trim());
    assert_eq!(copy.parent(), bench.paths.database_file().parent());
    let name = copy.file_name().unwrap().to_string_lossy();
    assert!(name.starts_with("glisr-backup-"), "{name}");
    assert!(name.ends_with(".sqlite3"), "{name}");
    let adventures = Store::open(copy).unwrap().adventures().unwrap();
    assert_eq!(adventures[0].name, "Ridge");

    let file = bench.paths.database_file().with_file_name("copy.sqlite3");
    let file = file.to_str().unwrap();
    let (result, output) = bench.run(&["backup", file], "");
    result.unwrap();
    assert_eq!(output.trim(), file);
    // A second copy to the same file refuses to overwrite it.
    bench.run(&["backup", file], "").0.unwrap_err();
}
