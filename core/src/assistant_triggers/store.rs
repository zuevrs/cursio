//! The triggers of a person on this computer, on the disk: the one place that reads the file and the one that writes it.
//!
//! Every change is made the same way: take the turn to change the folder (`install::hold`, shared by two windows and by Cursio and the programs it starts), read the file as it is NOW, make the
//! change to that copy, and write it whole (`file::save`). So two workers that wake at one moment are made one after the other and only the first takes the place; a change that a rule refuses
//! writes nothing, and a change that finds everything as it should be (a duplicate event, a look that found nothing new) writes nothing either.

use super::Fault;
use super::book::Book;
use super::file;
use std::path::PathBuf;

/// A handle on the file of the triggers. It holds no copy of what is in it: every call reads the file, so a window that was opened long ago sees what another changed since.
#[derive(Clone, Debug)]
pub struct Triggers {
    file: PathBuf,
}

impl Triggers {
    /// The triggers of this person on this computer.
    pub fn here() -> Triggers {
        Triggers::at(file::place())
    }

    /// The triggers kept in the file at `file` (`file::place_in` says where it lies under a folder of data).
    pub fn at(file: PathBuf) -> Triggers {
        Triggers { file }
    }

    /// The triggers as the file holds them now. A file that cannot be read is kept beside itself and the answer is no triggers (`Book::found` says so); one that a newer build wrote is left as it is
    /// and the answer is none as well, until that build is back.
    pub fn read(&self) -> Book {
        Book::from_loaded(file::load(&self.file))
    }

    /// Makes `change` to the newest copy of the triggers and writes the result whole, or writes nothing when `change` says no, changes nothing, or the file may not be written over.
    pub fn change<T>(&self, change: impl FnOnce(&mut Book) -> Result<T, Fault>) -> Result<T, Fault> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        }
        let turn = crate::install::hold(&self.file);
        if turn.gave_up() { return Err(Fault::Busy) }
        let mut book = Book::from_loaded(file::load(&self.file));
        if let Some(fault) = book.found().forbids_writing() {
            return Err(fault);
        }
        let made = change(&mut book)?;
        if book.dirty {
            let doc = book.to_doc(book.revision() + 1)?;
            file::save(&self.file, &doc)?;
        }
        Ok(made)
    }
}
