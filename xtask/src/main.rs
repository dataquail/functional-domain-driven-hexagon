#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("arch" | "arch-probes") => ExitCode::SUCCESS,
        other => {
            eprintln!("unknown xtask {other:?}; expected one of: arch, arch-probes");
            ExitCode::FAILURE
        }
    }
}
