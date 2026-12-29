//! A search that is asked again at every key, over a list of three hundred thousand paths, looked at the whole list for each letter (260 to 420 ms of the thread that draws, in a test build). A word that is
//! typed one letter longer goes with fewer paths than the word before it did: every path that has the letters of `wspa` in that order has those of `wsp` too. So the paths that went with the last
//! words are the only ones that the next words can go with, and they are kept (`Narrowing`): the next key looks at those and not at the whole list. What it finds is what `find_counted` finds, the
//! same paths in the same order with the same count, which is what the tests of this file hold it to.

use super::{has_letters, scan, words_of};
use std::sync::{Arc, Weak};

/// How many of the last words are kept: the ones before this key, and the ones that a Backspace or two goes back to.
const KEPT: usize = 4;

/// The words that were searched for, the places in the list of every path that went with them (in the order of the list), and what the search found of them for the number of rows that it was asked for.
struct Seen {
    words: Vec<String>,
    places: Vec<u32>,
    found: (usize, Vec<usize>),
}

/// What a search of one list keeps from key to key: the last few words and what went with them.
#[derive(Default)]
pub struct Narrowing {
    /// The list that `seen` is about. It is held weakly so that a list that nobody uses any more is not kept alive by what was said of it, and a list is told from another by its allocation, which the
    /// weak handle keeps from being used for another list: a length or an address of the slice would be the same for a list that was made after the first was let go.
    list: Option<Weak<Vec<String>>>,
    /// How long the list was: a slice of another length is no slice of this list, whatever the owner said.
    len: usize,
    /// The last words, the latest first.
    seen: Vec<Seen>,
    /// How many paths each search scored, in order: a key that is asked twice (a caret that moved) scores none the second time.
    #[cfg(any(test, test_support))]
    scans: Vec<usize>,
}

/// Whether every word that was searched for before is in one of the words that are searched for now, letter for letter in that order (`has_letters`): then no path goes with the words now that did not go with
/// the words before.
fn is_narrower(now: &[String], before: &[String]) -> bool {
    before.iter().all(|word| now.iter().any(|longer| has_letters(longer, word)))
}

impl Narrowing {
    /// What is kept is about `list` and about no other: a list that was read again, or the list of another folder, has other paths at the same places, so all that was kept is let go when this is not the list
    /// that it was for.
    pub fn is_for(&mut self, list: &Arc<Vec<String>>) {
        let same = self.list.as_ref().is_some_and(|kept| Weak::ptr_eq(kept, &Arc::downgrade(list)));
        if !same {
            self.seen.clear();
            self.list = Some(Arc::downgrade(list));
            self.len = list.len();
        }
    }

    /// How many paths the last search scored, which is what a test counts to tell that a key did not look at the whole list.
    #[cfg(any(test, test_support))]
    pub fn scored(&self) -> usize {
        self.scans.last().copied().unwrap_or(0)
    }

    /// How many paths each search scored, the first first.
    #[cfg(any(test, test_support))]
    pub fn scans(&self) -> &[usize] {
        &self.scans
    }

    /// The kept words whose paths the words now can go with, the one with the fewest.
    fn narrowest(&self, words: &[String]) -> Option<usize> {
        self.seen.iter().enumerate().filter(|(_, seen)| is_narrower(words, &seen.words)).min_by_key(|(_, seen)| seen.places.len()).map(|(at, _)| at)
    }

    /// `file_find::find_counted` for the list that `is_for` was told, looking only at the paths that went with the words before where those are known to hold all that can go with these. Where none goes
    /// with the words as typed, the same keys on the other layout are searched as a query of their own (`ыкс` is `src`), which is kept from key to key as any other words are.
    pub fn find_counted(&mut self, files: &[String], query: &str, most: usize) -> (Vec<usize>, usize) {
        let (mut found, mut scored) = self.search(files, query, most);
        if found.1 == 0
            && let Some(other) = crate::fuzzy::other_layout(query)
        {
            let (twin, twin_scored) = self.search(files, &other, most);
            (found, scored) = (twin, scored + twin_scored);
        }
        #[cfg(any(test, test_support))]
        self.scans.push(scored);
        #[cfg(not(any(test, test_support)))]
        let _ = scored;
        found
    }

    /// What `find_counted` gives, and how many paths were scored to give it.
    fn search(&mut self, files: &[String], query: &str, most: usize) -> ((Vec<usize>, usize), usize) {
        let words = words_of(query);
        if words.is_empty() {
            return ((Vec::new(), 0), 0);
        }
        // Not told which list this is, or a list that is not the one that was told: nothing is kept for it, and nothing is taken from what was kept.
        if self.list.is_none() || files.len() != self.len || files.len() > u32::MAX as usize {
            self.seen.clear();
            return (scan(files, &words, most, 0..files.len(), None), files.len());
        }
        // The same words and the same number of rows as at an earlier key (a key that moved the caret, or a Backspace that came back to words that were searched before): what it found is what this finds.
        if let Some(at) = self.seen.iter().position(|seen| seen.words == words && seen.found.0 == most) {
            let again = self.seen.remove(at);
            let found = (again.found.1.clone(), again.places.len());
            self.seen.insert(0, again);
            return (found, 0);
        }
        let mut matched: Vec<u32> = Vec::new();
        let ((found, total), scored) = match self.narrowest(&words) {
            Some(at) => {
                let places = &self.seen[at].places;
                (scan(files, &words, most, places.iter().map(|place| *place as usize), Some(&mut matched)), places.len())
            }
            None => (scan(files, &words, most, 0..files.len(), Some(&mut matched)), files.len()),
        };
        self.seen.retain(|seen| seen.words != words);
        self.seen.insert(0, Seen { words, places: matched, found: (most, found.clone()) });
        self.seen.truncate(KEPT);
        ((found, total), scored)
    }

    /// `file_find::find` the same way.
    pub fn find(&mut self, files: &[String], query: &str, most: usize) -> Vec<usize> {
        self.find_counted(files, query, most).0
    }
}
