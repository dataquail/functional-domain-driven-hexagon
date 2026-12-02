use std::path::Path;
use std::process::Command;

use serde::Deserialize;

const CONFIG: &str = "coverage-rust.toml";
const DATABASE_VARIABLE: &str = "DATABASE_URL_TEST";

#[derive(Debug, Deserialize)]
struct CoverageConfig {
    exclude_packages: Vec<String>,
    ignore_filename_regex: String,
    floors: Floors,
}

#[derive(Debug, Deserialize)]
struct Floors {
    lines: u8,
    regions: u8,
    functions: u8,
}

/// Unit and integration suites under one instrumentation, then one report held to the floors.
pub fn run(root: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(root.join(CONFIG))
        .map_err(|error| format!("reading {CONFIG}: {error}"))?;
    let config: CoverageConfig =
        toml::from_str(&text).map_err(|error| format!("{CONFIG}: {error}"))?;
    if std::env::var_os(DATABASE_VARIABLE).is_none() {
        return Err(format!(
            "{DATABASE_VARIABLE} must be set: the floors are over unit and integration suites merged"
        ));
    }
    let excludes: Vec<String> = config
        .exclude_packages
        .iter()
        .flat_map(|package| ["--exclude".to_owned(), package.clone()])
        .collect();
    let suite = |filter: &[&str]| {
        let mut args = vec!["llvm-cov", "--no-report", "--workspace", "--all-features"];
        args.extend(excludes.iter().map(String::as_str));
        args.push("--");
        args.extend_from_slice(filter);
        args.into_iter().map(str::to_owned).collect::<Vec<_>>()
    };
    let floors = &config.floors;
    let steps: Vec<Vec<String>> = vec![
        vec!["llvm-cov".into(), "clean".into(), "--workspace".into()],
        suite(&["--skip", "_integration_test"]),
        suite(&["_integration_test", "--test-threads=1"]),
        vec![
            "llvm-cov".into(),
            "report".into(),
            "--summary-only".into(),
            "--ignore-filename-regex".into(),
            config.ignore_filename_regex.clone(),
            "--fail-under-lines".into(),
            floors.lines.to_string(),
            "--fail-under-regions".into(),
            floors.regions.to_string(),
            "--fail-under-functions".into(),
            floors.functions.to_string(),
        ],
    ];
    for step in steps {
        let status = Command::new("cargo")
            .args(&step)
            .current_dir(root)
            .status()
            .map_err(|error| format!("running cargo {}: {error}", step.join(" ")))?;
        if !status.success() {
            return Ok(false);
        }
    }
    Ok(true)
}
