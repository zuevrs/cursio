//! The decisions of a person on this computer, on the disk: the one place that reads the file and the one that writes it.
//!
//! Every change is made the same way: take the turn to change the folder (`install::hold`, shared by two windows and by Cursio and the programs it starts), read the file as it is NOW, make the
//! change to that copy, and write it whole (`file::save`). So two changes made at the same moment are made one after the other and neither is lost, a change that a rule refuses writes nothing,
//! and a change that finds everything as it should be writes nothing either.

use super::Fault;
use super::book::Book;
use super::file;
use std::path::PathBuf;

/// A handle on the file of the decisions. It holds no copy of what is in it: every call reads the file, so a window that was opened long ago sees what another changed since.
#[derive(Clone, Debug)]
pub struct Memory {
    pub(super) file: PathBuf,
    clock: fn() -> u64,
}

impl Memory {
    /// The decisions of this person on this computer.
    pub fn here() -> Memory {
        Memory::at(file::place())
    }

    /// The decisions kept in the file at `file`: how a test, or a computer with its data in another place, says where.
    pub fn at(file: PathBuf) -> Memory {
        Memory { file, clock: crate::manager_notes::now }
    }

    /// The same with its own clock, for a test that needs to say when things happened.
    #[cfg(any(test, test_support))]
    pub fn with_clock(self, clock: fn() -> u64) -> Memory {
        Memory { clock, ..self }
    }

    /// What the file looks like from the outside, when it was written and how long it is, with nothing read of it: a window that holds a reading of the decisions looks at this to know that a window
    /// wrote the file since, this one or another. None where the file is not there.
    pub fn stamp(&self) -> Option<(std::time::SystemTime, u64)> {
        let meta = std::fs::metadata(&self.file).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// The decisions as the file holds them now. A file that cannot be read is kept beside itself and the answer is none (`Book::found` says so); one that a newer build wrote is left as it is and the
    /// answer is none as well, until that build is back.
    pub fn read(&self) -> Book {
        Book::from_loaded(file::load(&self.file))
    }

    /// Read without moving a damaged file during a local review.
    pub fn inspect(&self) -> Book {
        Book::from_loaded(file::inspect(&self.file))
    }

    /// Makes `change` to the newest copy of the decisions and writes the result whole, or writes nothing when `change` says no, changes nothing, or the file may not be written over. `change` is given
    /// the copy and the moment now (seconds since 1970).
    pub fn change<T>(&self, change: impl FnOnce(&mut Book, u64) -> Result<T, Fault>) -> Result<T, Fault> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        }
        let turn = crate::install::hold(&self.file);
        if turn.gave_up() {
            return Err(Fault::Disk(crate::io_words::why(&std::io::ErrorKind::WouldBlock.into())));
        }
        let mut book = Book::from_loaded(file::load(&self.file));
        if let Some(fault) = book.found().forbids_writing() {
            return Err(fault);
        }
        let before = book.clone();
        let now = (self.clock)();
        let made = change(&mut book, now)?;
        if book.dirty {
            if before.decisions != book.decisions {
                book.record_changes(before.all(), now)?;
            }
            let doc = book.to_doc(book.revision().checked_add(1).ok_or(Fault::TooBig)?)?;
            let changed = super::topic_files::invalidate(&self.file, &before, &book)
                .map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
            file::save(&self.file, &doc)?;
            // Projections can be regenerated on open. Never report a failed
            // transaction after the authority has already been replaced.
            super::topic_files::publish(&self.file, &book, changed);
        }
        Ok(made)
    }
}
