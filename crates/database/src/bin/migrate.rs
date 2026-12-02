#![forbid(unsafe_code)]

use std::process::ExitCode;

use database::Database;
use database::migrator::{reset_and_migrate, run_migrations};

const USAGE: &str = "usage: migrate <migrate|reset> [--test]";

enum Action {
    Migrate,
    Reset,
}

struct Invocation {
    action: Action,
    test: bool,
}

// Strict on purpose: `--test=false` or a misspelt flag must not fall through to DATABASE_URL.
fn parse(args: impl Iterator<Item = String>) -> Option<Invocation> {
    let mut action = None;
    let mut test = false;
    for arg in args {
        match arg.as_str() {
            "--test" if !test => test = true,
            "migrate" if action.is_none() => action = Some(Action::Migrate),
            "reset" if action.is_none() => action = Some(Action::Reset),
            _ => return None,
        }
    }
    action.map(|action| Invocation { action, test })
}

#[tokio::main]
async fn main() -> ExitCode {
    let Some(Invocation { action, test }) = parse(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };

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

    let applied = match action {
        Action::Migrate => run_migrations(&database).await,
        Action::Reset => reset_and_migrate(&database).await,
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
