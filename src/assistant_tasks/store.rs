//! The tasks of a person on this computer, on the disk: the one place that reads the file and the one that writes it.
//!
//! Every change is made the same way: take the turn to change the folder (`install::hold`, shared by two windows and by Cursio and the programs it starts), read the file as it is NOW, make the
//! change to that copy, and write it whole (`file::save`). So two changes made at the same moment are made one after the other and neither is lost, a change that a rule refuses writes nothing,
//! and a change that finds everything as it should be (a duplicate event) writes nothing either.

use super::Fault;
use super::book::Book;
use super::file;
use std::path::PathBuf;

/// A handle on the file of the tasks. It holds no copy of what is in it: every call reads the file, so a window that was opened long ago sees what another changed since.
#[derive(Clone, Debug)]
pub struct Tasks {
    file: PathBuf,
    clock: fn() -> u64,
}

impl Tasks {
    /// The tasks of this person on this computer.
    pub fn here() -> Tasks {
        Tasks::at(file::place())
    }

    /// The tasks kept in the file at `file`: how a test, or a computer with its data in another place, says where.
    pub fn at(file: PathBuf) -> Tasks {
        Tasks { file, clock: crate::manager_notes::now }
    }

    /// The same with its own clock, for a test that needs to say when things happened.
    #[cfg(test)]
    pub fn with_clock(self, clock: fn() -> u64) -> Tasks {
        Tasks { clock, ..self }
    }

    /// The moment now, in seconds since 1970, as this handle tells it.
    pub fn now(&self) -> u64 {
        (self.clock)()
    }

    /// The tasks as the file holds them now. A file that cannot be read is kept beside itself and the answer is no tasks (`Book::found` says so); one that a newer build wrote is left as it is
    /// and the answer is none as well, until that build is back.
    pub fn read(&self) -> Book {
        Book::from_loaded(file::load(&self.file))
    }

    /// Makes `change` to the newest copy of the tasks and writes the result whole, or writes nothing when `change` says no, changes nothing, or the file may not be written over. `change` is
    /// given the copy and the moment now (seconds since 1970).
    pub fn change<T>(&self, change: impl FnOnce(&mut Book, u64) -> Result<T, Fault>) -> Result<T, Fault> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        }
        let _turn = crate::install::hold(&self.file);
        let mut book = Book::from_loaded(file::load(&self.file));
        if let Some(fault) = book.found().forbids_writing() {
            return Err(fault);
        }
        let made = change(&mut book, (self.clock)())?;
        if book.dirty {
            let doc = book.to_doc(book.revision() + 1)?;
            file::save(&self.file, &doc)?;
        }
        Ok(made)
    }
}
