//! `tracing` to the Workers console (Workers Logs once deployed). No OTLP exporter: a deployed
//! stage has Workers Observability, as the TS server does (ADR-0035).

use std::io;

use tracing_subscriber::fmt::MakeWriter;

pub struct ConsoleWriter {
    line: Vec<u8>,
}

impl io::Write for ConsoleWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.line.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for ConsoleWriter {
    fn drop(&mut self) {
        let line = String::from_utf8_lossy(&self.line);
        worker::console_log!("{}", line.trim_end());
    }
}

pub struct Console;

impl<'a> MakeWriter<'a> for Console {
    type Writer = ConsoleWriter;

    fn make_writer(&'a self) -> Self::Writer {
        ConsoleWriter { line: Vec::new() }
    }
}

pub fn install() {
    let installed = tracing_subscriber::fmt()
        .with_writer(Console)
        .with_ansi(false)
        .without_time()
        .try_init();
    if installed.is_err() {
        worker::console_log!("tracing was already installed");
    }
}
