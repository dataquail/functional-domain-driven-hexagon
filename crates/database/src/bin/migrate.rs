#![forbid(unsafe_code)]

use std::process::ExitCode;

use database::Database;
use database::migrator::{reset_and_migrate, run_migrations};

const USAGE: &str = "usage: migrate <migrate|reset> [--test]";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let test = args.iter().any(|arg| arg == "--test");
    let command = args.iter().find(|arg| !arg.starts_with("--"));

    let variable = if test {
        "DATABASE_URL_TEST"
    } else {
        "DATABASE_URL"
    };

    let Ok(url) = std::env::var(variable) else {
        eprintln!("{variable} is not set");
        return ExitCode::FAILURE;
    };

    let database = match Database::connect(&database::Config::new(url)) {
        Ok(database) => database,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };

    let applied = match command.map(String::as_str) {
        Some("migrate") => run_migrations(&database).await,
        Some("reset") => reset_and_migrate(&database).await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };

    match applied {
        Ok(applied) if applied.is_empty() => {
            eprintln!("No pending migrations ({variable})");
            ExitCode::SUCCESS
        }
        Ok(applied) => {
            let names: Vec<&str> = applied.iter().map(|(_, name)| *name).collect();
            eprintln!(
                "Applied {} migration(s): {}",
                applied.len(),
                names.join(", ")
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
