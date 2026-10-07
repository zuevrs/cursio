//! What the libraries under the window have to say, for whoever asks: with
//! `CURSIO_LOG=1` in the environment, their warnings and notes go to standard
//! error. The macOS notification code, for one, reports there whether the
//! user allowed notifications.

use log::{Level, LevelFilter, Log, Metadata, Record};

struct ToStderr;

impl Log for ToStderr {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        // Where it was said, when the library says where: a message with no
        // target is of little use without it.
        match (record.file(), record.line()) {
            (Some(file), Some(line)) if record.target().is_empty() => {
                eprintln!("cursio: {} ({file}:{line}): {}", record.level(), record.args())
            }
            _ => eprintln!("cursio: {} {}: {}", record.level(), record.target(), record.args()),
        }
    }

    fn flush(&self) {}
}

/// Starts reporting, when asked to.
pub fn init() {
    if std::env::var_os("CURSIO_LOG").is_some_and(|value| !value.is_empty()) && log::set_logger(&ToStderr).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
}
