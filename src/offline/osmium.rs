//! The run of osmium-tool, the one seam that the tests replace. Only `glisr data update` needs
//! osmium.

use std::{ffi::OsStr, process::Command};

use anyhow::{Context, bail};

/// Runs osmium with the arguments and gives its standard output.
pub(crate) type Osmium = fn(&[&OsStr]) -> anyhow::Result<String>;

/// The real osmium on `PATH`.
pub(crate) fn run(arguments: &[&OsStr]) -> anyhow::Result<String> {
    program("osmium", arguments)
}

/// Runs `name`. A missing program names the fix, and a failed run gives the first line of its
/// error output.
fn program(name: &str, arguments: &[&OsStr]) -> anyhow::Result<String> {
    let output = match Command::new(name).args(arguments).output() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            bail!("{name} is not on PATH. Install it with `brew install osmium-tool`")
        }
        result => result.with_context(|| format!("run {name}"))?,
    };
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        let what = arguments.first().map_or_else(
            || name.to_owned(),
            |first| format!("{name} {}", first.to_string_lossy()),
        );
        bail!(
            "{what} failed: {}",
            errors.lines().next().unwrap_or("no message")
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The osmium of the tests: `export` writes the invented GeoJSON sequence of the fixtures, and
/// the other commands write a stand-in file. Each input file must exist.
#[cfg(test)]
pub(crate) fn fake(arguments: &[&OsStr]) -> anyhow::Result<String> {
    use std::path::Path;
    let command = arguments.first().and_then(|first| first.to_str());
    if command == Some("--version") {
        return Ok("osmium version 0.0.0 (fake)\n".to_owned());
    }
    let output = arguments
        .iter()
        .position(|argument| *argument == "-o")
        .and_then(|index| arguments.get(index + 1))
        .context("no -o")?;
    for input in arguments
        .iter()
        .skip(1)
        .take_while(|argument| !argument.to_string_lossy().starts_with('-'))
    {
        if !Path::new(input).exists() {
            bail!("no input {}", input.to_string_lossy());
        }
    }
    let content: &[u8] = if command == Some("export") {
        include_bytes!("fixtures/export.geojsonseq")
    } else {
        b"a stand-in for an OSM file"
    };
    std::fs::write(output, content)?;
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_program_names_the_install() {
        let error = program("glisr-no-such-program", &[]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "glisr-no-such-program is not on PATH. Install it with `brew install osmium-tool`"
        );
    }

    #[test]
    fn a_program_gives_its_output_or_its_first_error_line() {
        let output = program("echo", &[OsStr::new("osmium version 1.19.1")]).unwrap();
        assert_eq!(output, "osmium version 1.19.1\n");
        let error = program("ls", &[OsStr::new("/glisr/no/such/dir")]).unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("ls /glisr/no/such/dir failed: "),
            "{error}"
        );
        let error = program("false", &[]).unwrap_err();
        assert_eq!(error.to_string(), "false failed: no message");
    }
}
