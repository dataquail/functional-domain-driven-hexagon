#![forbid(unsafe_code)]

mod engine;
mod manifest;
mod pattern;
mod probes;
mod rules;
mod syntax;
mod tree;
mod workspace;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use engine::Engine;
use tree::SourceTree;

const MANIFEST: &str = "crates/architecture.toml";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn load_engine(root: &Path) -> Result<Engine, String> {
    let path = root.join(MANIFEST);
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Engine::load(&text).map_err(|errors| {
        format!(
            "{MANIFEST} refused to load:\n{}",
            errors
                .iter()
                .map(|error| format!("  - {error}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}

fn arch(root: &Path, out: &mut impl Write) -> Result<bool, String> {
    let engine = load_engine(&repo_root())?;
    let tree = SourceTree::load(root)?;
    let (workspace, metadata_failure) = engine::workspace_or_finding(root);
    let mut findings = engine.check(&tree, &workspace);
    findings.extend(metadata_failure);
    for finding in &findings {
        writeln!(out, "{finding}\n").map_err(|error| error.to_string())?;
    }
    if findings.is_empty() {
        writeln!(
            out,
            "architecture: ok ({} rules, {} crates, {} source files)",
            engine.rules.len(),
            workspace.crates.len(),
            tree.rust_files().count()
        )
        .map_err(|error| error.to_string())?;
        Ok(true)
    } else {
        writeln!(out, "architecture: {} violation(s)", findings.len())
            .map_err(|error| error.to_string())?;
        Ok(false)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stderr = std::io::stderr();
    let result = match args.first().map(String::as_str) {
        Some("arch") => {
            let root = args
                .iter()
                .position(|arg| arg == "--root")
                .and_then(|index| args.get(index + 1))
                .map_or_else(repo_root, PathBuf::from);
            arch(&root, &mut stderr)
        }
        Some("arch-probes") => load_engine(&repo_root())
            .and_then(|engine| probes::run(&engine, &repo_root(), &mut stderr)),
        other => Err(format!(
            "unknown xtask {other:?}; expected one of: arch [--root DIR], arch-probes"
        )),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            let _ = writeln!(stderr, "error: {error}");
            ExitCode::FAILURE
        }
    }
}
