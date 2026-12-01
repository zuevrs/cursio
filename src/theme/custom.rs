//! The looks that are not built in: those that were made of another terminal's colours (`cursio import`, a file
//! `schemes/imported-NAME.toml` beside the config) and those that a person wrote by hand (`schemes/NAME.toml`, `by_hand.rs`),
//! each read into a `Scheme` like the built-in ones and added to the end of the list (`theme::schemes`). The words of an
//! imported file and what is checked in them are `import::SchemeFile`, which has no window.
//!
//! The list is made when the window opens and again after an import or an undo and whenever a file of the folder changes
//! (`reload`); a look is a few hundred bytes that are kept for as long as the program runs, which is what lets a `Scheme`
//! stay what it has always been: a plain value with words that live for ever. A reading that finds the same list as the
//! one before keeps that one, and the words of a name are made to live once (`interned_name`), so that a window that hears
//! the folder change a thousand times does not grow by a thousand lists.

use super::{Appearance, Chrome, Scheme, TermPalette, builtin, to_hsla};
use crate::import::SchemeFile;
use alacritty_terminal::vte::ansi::Rgb;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, RwLock};

mod by_hand;
pub mod delete;
pub mod edit;
pub mod pick;
pub mod save;

// The editor's own check of "a scheme called that" holds two names up one against the other by the fold of every place that looks for a person's words.
#[cfg(test)]
mod names_folded_tests;

pub use by_hand::Mistake;

/// The built-in looks and then the others, once `reload` has made it; the built-in ones alone before.
static LIST: RwLock<Option<&'static [Scheme]>> = RwLock::new(None);

/// The files of looks written by hand that have a mistake in them, as the last reading found them.
static MISTAKES: RwLock<Vec<Mistake>> = RwLock::new(Vec::new());

/// Each look written by hand as it was when its file was last good, by the file's name: what a file with a mistake in it keeps.
static GOOD: Mutex<Vec<(String, Scheme)>> = Mutex::new(Vec::new());

/// The names that looks have been given, each made to live once: a name that is the same as one before is that one.
static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// How many different names are kept. A person who saves a file at every letter of a name makes a name for each; past the end the
/// look is called by a name of its own words, and not by the new one.
const MOST_NAMES: usize = 4096;

/// How many different lists of looks a run takes. A list is kept for as long as the program runs (`Scheme` holds words that live for ever, so the list that was
/// replaced is not given back), and a different one is made at every change of the folder that the window hears: a look saved from the editor, a file written by hand.
/// A window that stays open for weeks while looks are made over and over grew by a list at each change (`b1611`). A list of the built-in looks and the few that a person
/// made is some 10 KB, so 256 are a few MB at most; past that the list stays as it was, and the log says so once.
const MOST_LISTS: usize = 256;

/// How many readings of the folder found a list unlike the one the program held, in this run, the ones that were not taken included.
static LISTS_FOUND: AtomicUsize = AtomicUsize::new(0);

/// What a reading of the folder comes to for the list that the program holds.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// The list is the one that the program holds already: nothing changes and nothing is counted.
    Same,
    /// A list unlike the one held, within the bound: it becomes the program's, and is kept.
    Take,
    /// The first one past the bound: the list stays as it was, and the log is told once.
    RefuseAndSay,
    /// Every one after that: the list stays as it was.
    Refuse,
}

/// Makes `list`, which a reading of the folder found, the one that `current` holds, unless it is the one held already, or the run has found `most` lists unlike
/// the one before it and this is one more: then `current` stays as it is. `found` counts the lists that were unlike the one held, the ones that were not taken included.
fn adopt(current: &mut Option<&'static [Scheme]>, list: Vec<Scheme>, found: &AtomicUsize, most: usize) -> Verdict {
    if current.is_some_and(|old| old == list.as_slice()) {
        return Verdict::Same;
    }
    match found.fetch_add(1, Ordering::Relaxed).cmp(&most) {
        std::cmp::Ordering::Less => {
            *current = Some(Box::leak(list.into_boxed_slice()));
            Verdict::Take
        }
        std::cmp::Ordering::Equal => Verdict::RefuseAndSay,
        std::cmp::Ordering::Greater => Verdict::Refuse,
    }
}

/// The list, the mistakes and what each look written by hand was when it was last good.
#[cfg(test)]
type Own = (&'static [Scheme], Vec<Mistake>, Vec<(String, Scheme)>);

#[cfg(test)]
thread_local! {
    /// What a test puts in the place of the program's list, on its own thread: the list is the program's one, and tests that run side
    /// by side must not change it for each other.
    static OWN: std::cell::RefCell<Option<Own>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// The folder that a test's own list was last read from: what the window means by "the folder of looks" while the test has its own list
    /// (`import::schemes_dir`), so that a look the window deletes is a file of the test's own folder and no other.
    static OWN_DIR: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The folder the test's own list was read from, when it has one.
#[cfg(test)]
pub(crate) fn own_dir() -> Option<std::path::PathBuf> {
    OWN_DIR.with(|dir| dir.borrow().clone())
}

#[cfg(test)]
fn own_list() -> Option<&'static [Scheme]> {
    OWN.with(|own| own.borrow().as_ref().map(|own| own.0))
}

#[cfg(not(test))]
fn own_list() -> Option<&'static [Scheme]> {
    None
}

#[cfg(test)]
fn own_mistakes() -> Option<Vec<Mistake>> {
    OWN.with(|own| own.borrow().as_ref().map(|own| own.1.clone()))
}

#[cfg(not(test))]
fn own_mistakes() -> Option<Vec<Mistake>> {
    None
}

/// Every look: the built-in ones, then those that came from another terminal, then those that were written by hand.
pub fn all() -> &'static [Scheme] {
    if let Some(own) = own_list() {
        return own;
    }
    let list = *LIST.read().unwrap_or_else(|poisoned| poisoned.into_inner());
    list.unwrap_or_else(builtin::all)
}

/// The look that is not a built-in one with this id.
pub fn find(id: &str) -> Option<&'static Scheme> {
    all().get(builtin::all().len()..)?.iter().find(|scheme| scheme.id == id)
}

/// The files of looks written by hand that have a mistake in them now, by the name of the file, with what is wrong.
pub fn mistakes() -> Vec<Mistake> {
    own_mistakes().unwrap_or_else(|| MISTAKES.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone())
}

/// The mistake of the file of this look (its id), or of the file of this name.
pub fn mistake_of(id: &str) -> Option<Mistake> {
    mistakes().into_iter().find(|mistake| mistake.id == Some(id) || mistake.stem == id)
}

fn rgb(colour: [u8; 3]) -> Rgb {
    Rgb { r: colour[0], g: colour[1], b: colour[2] }
}

/// A name as a word that lives for the whole run: the same word as before when it is the same name.
fn interned_name(name: &str) -> &'static str {
    let mut known = NAMES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = known.iter().find(|known| **known == name) {
        return found;
    }
    if known.len() >= MOST_NAMES {
        return tr!("Look");
    }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    known.push(leaked);
    leaked
}

/// A look of the window from a file's colours. Its words are made to live as long as the program does.
pub fn scheme_of(file: &SchemeFile) -> Option<Scheme> {
    let id = crate::import::intern(&file.id)?;
    let name = interned_name(&file.name);
    Some(Scheme {
        id,
        name,
        family: if file.light { Appearance::Light } else { Appearance::Dark },
        term: TermPalette {
            fg: rgb(file.fg),
            bg: rgb(file.bg),
            cursor: rgb(file.cursor),
            // The letter under the block of the cursor is the background unless the file says another colour.
            cursor_text: file.cursor_text.map_or_else(|| rgb(file.bg), rgb),
            extended: None,
            selection: to_hsla(rgb(file.selection)),
            selection_text: file.selection_text.map(|colour| to_hsla(rgb(colour))),
            ansi: file.ansi.map(rgb),
        },
        chrome: Chrome::Derived { accent: rgb(file.accent) },
    })
}

/// What one reading of the folder found.
struct Reading {
    /// The built-in looks, those of another terminal, and those written by hand.
    list: Vec<Scheme>,
    /// The files written by hand: their looks and what is wrong in the others.
    hand: by_hand::Found,
    /// One line for each file that could not be read, with its path.
    broken: Vec<String>,
}

/// Reads the folder and touches nothing the program holds. `good` is what each look written by hand was when it was last good.
fn read_folder(dir: &Path, good: &[(String, Scheme)]) -> Reading {
    let (files, mut broken) = crate::import::read_schemes(dir);
    let mut list: Vec<Scheme> = builtin::all().to_vec();
    for file in &files {
        if let Some(scheme) = scheme_of(file)
            && !list.iter().any(|known| known.id == scheme.id)
        {
            list.push(scheme);
        }
    }
    let hand = by_hand::read_in(dir, &list, good);
    for mistake in &hand.mistakes {
        broken.push(format!("{}: {}", dir.join(format!("{}.toml", mistake.stem)).display(), mistake.text));
    }
    list.extend(hand.looks.iter().copied());
    Reading { list, hand, broken }
}

/// Reads the looks in `dir` and makes them the ones after the built-in ones. What could not be read is returned, one
/// line each. Called when the window opens, after an import, and when a file of the folder changes: a reading that finds the same
/// looks as the one before changes nothing and keeps nothing new, and a run takes at most `MOST_LISTS` different lists (`adopt`).
pub fn reload(dir: &Path) -> Vec<String> {
    // A test that has its own list reads into it, so that what the window does (a look deleted, a file saved) is seen by the test and by nobody else.
    #[cfg(test)]
    if OWN.with(|own| own.borrow().is_some()) {
        return read_into_own(dir);
    }
    let mut good = GOOD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let reading = read_folder(dir, &good);
    *good = reading.hand.looks.iter().map(|look| (look.id.to_string(), *look)).collect();
    drop(good);
    let verdict = {
        let mut current = LIST.write().unwrap_or_else(|poisoned| poisoned.into_inner());
        adopt(&mut current, reading.list, &LISTS_FOUND, MOST_LISTS)
    };
    // Told once the lock is let go: a line of the log is a write to a file.
    if verdict == Verdict::RefuseAndSay {
        crate::window_log::note(&format!("looks: the folder of looks changed more than {MOST_LISTS} times in this run; the looks stay as they are until Cursio is started again"));
    }
    *MISTAKES.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = reading.hand.mistakes;
    reading.broken
}

/// A test's own list: while this lives, `all`, `find` and `mistakes` on the test's thread answer from the folder it read and not from the
/// program's list, and nothing the other tests read is changed.
#[cfg(test)]
pub(crate) struct OwnList;

#[cfg(test)]
impl OwnList {
    pub(crate) fn begin() -> OwnList {
        OWN.with(|own| *own.borrow_mut() = Some((builtin::all(), Vec::new(), Vec::new())));
        OwnList
    }

    /// The folder is read again, as `reload` reads it, into this test's list.
    pub(crate) fn reload(&self, dir: &Path) -> Vec<String> {
        read_into_own(dir)
    }
}

/// Reads the folder into the list of the test that has one (`OwnList::begin`), keeping what each look written by hand was when it was last good.
/// It is no method of `OwnList` because `reload` calls it for the window, and an `OwnList` made there for the moment would clear the test's list
/// when it was dropped.
#[cfg(test)]
fn read_into_own(dir: &Path) -> Vec<String> {
    OWN_DIR.with(|own| *own.borrow_mut() = Some(dir.to_path_buf()));
    let good = OWN.with(|own| own.borrow().as_ref().map(|own| own.2.clone()).unwrap_or_default());
    let reading = read_folder(dir, &good);
    let good = reading.hand.looks.iter().map(|look| (look.id.to_string(), *look)).collect();
    let list: &'static [Scheme] = Box::leak(reading.list.into_boxed_slice());
    OWN.with(|own| *own.borrow_mut() = Some((list, reading.hand.mistakes, good)));
    reading.broken
}

#[cfg(test)]
impl Drop for OwnList {
    fn drop(&mut self) {
        OWN.with(|own| *own.borrow_mut() = None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, contrast};

    fn file(id: &str, light: bool, bg: [u8; 3], fg: [u8; 3]) -> SchemeFile {
        let mut ansi = [[0u8; 3]; 16];
        for (at, slot) in ansi.iter_mut().enumerate() {
            *slot = [at as u8 * 16, 255 - at as u8 * 16, 128];
        }
        SchemeFile { id: id.into(), name: format!("Imported: {id}"), light, bg, fg, cursor: fg, cursor_text: None, selection: [60, 60, 90], selection_text: None, accent: [10, 120, 200], ansi }
    }

    #[test]
    fn a_file_makes_a_look_the_window_can_dress_in() {
        let dark = scheme_of(&file("imported-test-dark", false, [0x20, 0x20, 0x28], [0xe0, 0xe0, 0xe0])).unwrap();
        assert_eq!((dark.id, dark.family), ("imported-test-dark", Appearance::Dark));
        assert_eq!(dark.term.bg, Rgb { r: 0x20, g: 0x20, b: 0x28 });
        assert_eq!(dark.term.cursor_text, dark.term.bg);
        let theme = Theme::from_scheme(&dark);
        assert_eq!(theme.scheme, "imported-test-dark");
        assert!(contrast(theme.text, theme.card) >= 4.5, "the window's own text is readable on a look from a file");
        let light = scheme_of(&file("imported-test-light", true, [0xf8, 0xf8, 0xf0], [0x20, 0x20, 0x20])).unwrap();
        assert_eq!(light.family, Appearance::Light);
        assert!(scheme_of(&file("not-imported", false, [0; 3], [255; 3])).is_none(), "an id that is not of a look that was brought along");
    }

    /// The words of a look's file: its colours, and `extra` lines more before the sixteen.
    fn text_with(extra: &str) -> String {
        let ansi = ["\"#202020\""; 16].join(", ");
        format!(
            "name = \"Letters\"\nfamily = \"dark\"\nbackground = \"#102030\"\nforeground = \"#e0e0e0\"\ncursor = \"#e0e0e0\"\nselection = \"#304050\"\naccent = \"#3080c0\"\n{extra}ansi = [{ansi}]\n"
        )
    }

    /// The look that a file of these words makes.
    fn look_of_text(extra: &str) -> Scheme {
        let file = SchemeFile::parse("imported-test-letters", &text_with(extra)).expect("a file of a look");
        scheme_of(&file).expect("a look of the window")
    }

    #[test]
    fn a_file_that_says_the_letter_under_the_cursor_has_it_and_one_that_does_not_keeps_the_background() {
        assert_eq!(look_of_text("cursor_text = \"#101820\"\n").term.cursor_text, Rgb { r: 0x10, g: 0x18, b: 0x20 });
        let plain = look_of_text("");
        assert_eq!(plain.term.cursor_text, plain.term.bg, "no value is the background, as it was");
        assert_eq!(plain.term.cursor_text, Rgb { r: 0x10, g: 0x20, b: 0x30 });
    }

    #[test]
    fn a_file_that_says_the_colour_of_selected_letters_has_it_and_one_that_does_not_has_none() {
        assert_eq!(look_of_text("selection_text = \"#fff5d0\"\n").term.selection_text, Some(to_hsla(Rgb { r: 0xff, g: 0xf5, b: 0xd0 })));
        assert_eq!(look_of_text("").term.selection_text, None, "no value: the letters keep their own colours, as they did");
    }

    #[test]
    fn a_letter_colour_of_a_file_that_is_no_colour_makes_the_file_no_look() {
        assert!(SchemeFile::parse("imported-test-letters", &text_with("cursor_text = \"red\"\n")).is_err());
        assert!(SchemeFile::parse("imported-test-letters", &text_with("selection_text = \"#12\"\n")).is_err());
    }

    #[test]
    fn the_colour_of_selected_letters_is_written_where_a_look_has_one_and_not_otherwise() {
        let mut look = file("imported-test-letters", false, [0x10, 0x20, 0x30], [0xe0, 0xe0, 0xe0]);
        assert!(!look.render().contains("selection_text"), "a look without one is the file it always was");
        look.selection_text = Some([0xff, 0xf5, 0xd0]);
        let text = look.render();
        assert!(text.contains("selection_text = \"#fff5d0\"\n"), "{text}");
        assert_eq!(SchemeFile::parse("imported-test-letters", &text).expect("it reads back"), look);
    }

    #[test]
    fn the_letter_under_the_cursor_is_written_where_a_look_has_one_and_not_otherwise() {
        let mut look = file("imported-test-letters", false, [0x10, 0x20, 0x30], [0xe0, 0xe0, 0xe0]);
        assert!(!look.render().contains("cursor_text"), "a look without one is the file it always was");
        look.cursor_text = Some([0x10, 0x18, 0x20]);
        let text = look.render();
        assert!(text.contains("cursor_text = \"#101820\"\n"), "{text}");
        assert_eq!(SchemeFile::parse("imported-test-letters", &text).expect("it reads back"), look);
    }

    #[test]
    fn the_list_has_the_built_in_looks_first_and_what_is_in_the_folder_after() {
        // The folder's own list is checked without touching the one the program has: tests share it.
        let dir = crate::import::tests_folder("custom-list");
        let good = file("imported-test-one", false, [0x10, 0x10, 0x10], [0xee, 0xee, 0xee]);
        std::fs::write(dir.join("imported-test-one.toml"), good.render()).unwrap();
        std::fs::write(dir.join("imported-test-two.toml"), "name = ").unwrap();
        let (files, broken) = crate::import::read_schemes(&dir);
        assert_eq!(files.len(), 1);
        assert_eq!(broken.len(), 1);
        // build118 t2: nine looks were added to Cursio's own, so they were 25 (it was 16); b3359 added eight more, so they are 33.
        assert_eq!(builtin::all().len(), 33);
        assert_eq!(all().len(), 33, "nothing is added until the program says to read the folder");
        assert!(find("imported-test-one").is_none());
    }

    /// A list of `len` looks: the built-in ones, round again as many times as it takes. Lists of two lengths are two different lists.
    fn list_of(len: usize) -> Vec<Scheme> {
        builtin::all().iter().cycle().take(len).cloned().collect()
    }

    #[test]
    fn a_run_takes_256_different_lists_keeps_the_last_of_them_and_says_once_that_it_refuses_the_rest() {
        assert_eq!(MOST_LISTS, 256);
        // The counter and the list are this test's own: the program's list is not touched, for the tests that run beside this read it.
        let (found, mut current) = (AtomicUsize::new(0), None);
        assert_eq!(adopt(&mut current, list_of(1), &found, MOST_LISTS), Verdict::Take, "the first list");
        assert_eq!(adopt(&mut current, list_of(1), &found, MOST_LISTS), Verdict::Same, "the same list again changes nothing");
        assert_eq!(found.load(Ordering::Relaxed), 1, "and is not counted");
        // A folder that changes three hundred times in a run: each reading is unlike the one before it.
        let (mut taken, mut said) = (1, 0);
        for len in 2..=300 {
            match adopt(&mut current, list_of(len), &found, MOST_LISTS) {
                Verdict::Take => taken += 1,
                Verdict::RefuseAndSay => said += 1,
                Verdict::Refuse => {}
                Verdict::Same => panic!("a list of {len} looks is not the list of {} that is held", current.map_or(0, <[Scheme]>::len)),
            }
        }
        assert_eq!((taken, said), (MOST_LISTS, 1), "256 lists are taken and the log is told ONE time");
        assert_eq!(current.map(<[Scheme]>::len), Some(MOST_LISTS), "the program holds the last list that was taken, and the readings after it were refused");
        assert_eq!(adopt(&mut current, list_of(MOST_LISTS), &found, MOST_LISTS), Verdict::Same, "the list that is held is no change, past the bound too");
        assert_eq!(adopt(&mut current, list_of(301), &found, MOST_LISTS), Verdict::Refuse, "a different one is refused without another word");
    }
}
