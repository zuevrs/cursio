//! Read through the Book inside Memory::change so a dismissal in another window wins.
//! The journal already persists deletions and dismissed proposals. Retired rows remain
//! in the Book, so their fingerprints need no second file or expiry policy.

use super::{Fault, book::Book, journal, record::State, scope::Anchor};

pub(crate) struct ReaddGuard<'a> {
    book: &'a Book,
    at: &'a Anchor,
}

fn fingerprint(text: &str) -> String {
    // journal::normalized uses words::key and ignores terminal sentence punctuation.
    crate::sha256::hex(journal::normalized(text).as_bytes())
}

impl<'a> ReaddGuard<'a> {
    pub(crate) fn new(book: &'a Book, at: &'a Anchor) -> Self {
        Self { book, at }
    }

    pub(crate) fn check(&self, text: &str) -> Result<(), Fault> {
        let owner = self.at.assistant();
        let project = self.at.project();
        self.book.check_proposal(owner, project, text)?;
        let key = fingerprint(text);
        if self.book.of(owner, project).any(|row| row.state == State::Retired && fingerprint(&row.text) == key) {
            return Err(Fault::Scope("restore the decision in memory review first"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_memory::fixtures::{empty, memory_at, people, place};

    #[test]
    fn dismissal_and_deletion_survive_reopening_until_person_saves_again() {
        let world = people();
        let at = world.anchor(&world.mira, &world.app);
        let memory = memory_at(&place("readd"));
        for proposed in [true, false] {
            memory.change(|book, now| {
                let id = if proposed {
                    book.put_forward(&at, "Keep the ZIP.", None, now)?
                } else {
                    book.save(&at, "Keep the ZIP.", None, now)?
                };
                book.remove(&id, book.get(&id).unwrap().revision)?;
                Ok(())
            }).unwrap();
            let book = memory.read();
            assert!(ReaddGuard::new(&book, &at).check("KEEP  the zip!").is_err());
            assert!(ReaddGuard::new(&book, &at).check("Keep the log").is_ok());
            let other = world.anchor(&world.ola, &world.app);
            assert!(ReaddGuard::new(&book, &other).check("Keep the ZIP.").is_ok());
            memory.change(|book, now| book.save(&at, "Keep the ZIP.", None, now)).unwrap();
            assert!(ReaddGuard::new(&memory.read(), &at).check("keep the zip").is_ok());
        }
    }

    #[test]
    fn retirement_follows_the_row_and_its_project() {
        let world = people();
        let at = world.anchor(&world.ola, &world.app);
        let other = world.anchor(&world.ola, &world.other_app);
        let mut book = empty();
        let id = book.save(&at, "Use short replies", None, 1).unwrap();
        for retire in [true, false] {
            let shown = book.get(&id).unwrap().clone();
            book.set_retired(&at, &shown, retire, 2).unwrap();
            assert_eq!(ReaddGuard::new(&book, &at).check("use short replies.").is_err(), retire);
            assert!(ReaddGuard::new(&book, &other).check("Use short replies").is_ok());
        }
    }
}
