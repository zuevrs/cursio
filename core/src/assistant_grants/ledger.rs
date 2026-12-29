//! The handle on the file of the yes's and the rules: the one place that reads it and the one that writes it.
//!
//! Every change is made the way the tasks' are (`assistant_tasks::store`): take the turn to change the folder (`install::hold`, shared by two windows and by Cursio and the programs it starts),
//! read the file as it is NOW, make the change to that copy, write it whole. Two changes at one moment are made one after the other and neither is lost, a change that a rule refuses writes
//! nothing, and a change that finds everything as it should be writes nothing either. That is what makes "once" true: the check that a yes is good and the mark that it is being used are ONE
//! change, so two starts at one moment cannot both have it.
//!
//! The yes's and rules have a folder of their own, so the turn for them is never the tasks' turn: nothing in a change here asks the tasks for a change, and the other way round.

use super::book::Book;
use super::file;
use super::refusal::Refused;
use std::path::PathBuf;

/// A handle on the file. It holds no copy of what is in it: every call reads the file, so a window that was opened long ago sees what another changed since.
#[derive(Clone, Debug)]
pub struct Grants {
    file: PathBuf,
    clock: fn() -> u64,
}

impl Grants {
    /// The yes's of this person on this computer.
    pub fn here() -> Grants {
        Grants::at(file::place())
    }

    /// The yes's kept in the file at `file`: how a test, or a computer with its data in another place, says where.
    pub fn at(file: PathBuf) -> Grants {
        Grants { file, clock: crate::manager_notes::now }
    }

    /// The same with its own clock, for a test that needs to say when things happened.
    #[cfg(any(test, test_support))]
    pub fn with_clock(self, clock: fn() -> u64) -> Grants {
        Grants { clock, ..self }
    }

    /// The moment now, in seconds since 1970, as this handle tells it.
    pub fn now(&self) -> u64 {
        (self.clock)()
    }

    /// The yes's and rules as the file holds them now. A file that cannot be read is kept beside itself and the answer is none (`Book::found` says so); one that a newer build wrote is left as it
    /// is and the answer is none as well, until that build is back. What ran out by now is not let go of here (a read writes nothing): `covers` and `fits` look at the time themselves.
    pub fn read(&self) -> Book {
        Book::from_loaded(file::load(&self.file))
    }

    /// Makes `change` to the newest copy and writes the result whole, or writes nothing when `change` says no, changes nothing, or the file may not be written over. What ran out is let go of
    /// first, in the same write. `change` is given the copy and the moment now.
    pub fn change<T>(&self, change: impl FnOnce(&mut Book, u64) -> Result<T, Refused>) -> Result<T, Refused> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Refused::Disk(crate::io_words::why(&error)))?;
        }
        let _turn = crate::install::hold(&self.file);
        let mut book = Book::from_loaded(file::load(&self.file));
        if let Some(refused) = file::forbids_writing(book.found()) {
            return Err(refused);
        }
        let now = (self.clock)();
        book.sweep(now);
        let made = change(&mut book, now)?;
        if book.dirty {
            let revision = book.revision().checked_add(1).ok_or_else(|| {
                Refused::Disk(crate::io_words::why(&std::io::ErrorKind::InvalidData.into()))
            })?;
            let doc = book.to_doc(revision)?;
            file::save(&self.file, &doc)?;
        }
        Ok(made)
    }

    /// Writes down that something was refused, by its code only. A file that cannot be written is no reason to say more than the refusal itself: this is a record, not a gate.
    pub fn note_refusal(&self, operation: Option<&crate::assistant_tasks::id::OperationId>, grant: Option<&super::id::GrantId>, refused: &Refused) {
        let _ = self.change(|book, now| {
            book.note_refusal(operation, grant, refused, now);
            Ok(())
        });
    }
}

#[cfg(any(test, test_support))]
#[test]
fn an_exhausted_revision_cannot_wrap_or_replace_the_saved_decision() {
    let path = file::place_in(&crate::testkit::scratch::fresh("grant-revision"));
    let mut doc = file::Doc::empty();
    doc.revision = u64::MAX;
    file::save(&path, &doc).unwrap();
    let before = std::fs::read(&path).unwrap();
    let grants = Grants::at(path.clone());
    let result = grants.change(|book, now| {
        book.note_refusal(None, None, &Refused::NoGrant, now);
        Ok(())
    });
    assert!(matches!(result, Err(Refused::Disk(_))));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(Grants::at(path).read().revision(), u64::MAX);
}
