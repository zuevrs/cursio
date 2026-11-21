//! Find in the page: the window looks for a word, and goes on from a match to the next or the one before. The runtime's own find does the work (`ICoreWebView2Find`, which `web` calls): it marks every match
//! in the page and takes the page to the one that is the person's, which a script's `window.find()` does not (that selects one match and marks none). This file is what the page decides of it: when a word
//! is a new search and when it goes on from the last one, what ends one, and what the window is told; the calls are `web`'s, behind `Search` and `Looking`, so that all of it is a test with stand-ins.
//!
//! What the runtime does (measured, 157.0.4341.60):
//! - every ask of a search (a start, a next, a previous) ends with the runtime's count of the matches, told even where the count did not change, and a start tells it as soon as it is done;
//! - a new document ends a search, which the runtime says with a count of 0; a next or a previous after that is no error and moves nothing, and says 0 again;
//! - a stop says nothing, and a next after it is refused; a start for a word with no letter in it does nothing at all, so a word with none is a stop;
//! - a new search is at the first match, and a previous at the first match goes to the last;
//! - the runtime shows a bar of its own for a search (a window of the browser process, visible while the search stands) unless it is told not to when the search starts, and with the option none is shown.

use std::cell::{Cell, RefCell};

/// What a page is asked to do of its search: the runtime's find, or a stand-in.
pub(super) trait Search {
    /// A new search for `term`: every match is marked and the first is the person's, and the runtime tells the count of them.
    fn start(&self, term: &str) -> Result<(), String>;
    /// The match after the person's, or the first where it is the last.
    fn next(&self) -> Result<(), String>;
    /// The match before the person's, or the last where it is the first.
    fn previous(&self) -> Result<(), String>;
    /// The search ends and its marks are taken away.
    fn stop(&self) -> Result<(), String>;
}

/// How a search looks for a word (the options of the runtime's find), so that what is set is a test with a stand-in.
pub(super) trait Looking {
    fn term(&self, text: &str) -> Result<(), String>;
    /// Whether a capital and a small letter are two letters.
    fn case_matters(&self, on: bool) -> Result<(), String>;
    /// Whether only a whole word is a match.
    fn whole_words_only(&self, on: bool) -> Result<(), String>;
    /// Whether every match is marked, or only the person's.
    fn marks_every_match(&self, on: bool) -> Result<(), String>;
    /// Whether the runtime shows a bar of its own for a search.
    fn own_bar(&self, shown: bool) -> Result<(), String>;
}

/// Sets how `text` is looked for: in any case and inside a word as the Mac's find does, every match marked, and no bar of the runtime's own (the window has its strip).
pub(super) fn look(looking: &dyn Looking, text: &str) -> Result<(), String> {
    looking.term(text)?;
    looking.case_matters(false)?;
    looking.whole_words_only(false)?;
    looking.marks_every_match(true)?;
    looking.own_bar(false)
}

/// What a page remembers of its search: the word of the one that is alive, and the last count of matches that the runtime said.
#[derive(Default)]
pub(super) struct Seeking {
    term: RefCell<String>,
    count: Cell<i32>,
}

impl Seeking {
    /// The window looks for `text`, backwards where `backwards` (a word that is the search's own goes on from its match, any other word is a new search). An empty text ends the search.
    pub(super) fn ask(&self, search: &dyn Search, text: &str, backwards: bool) -> Result<(), String> {
        // No borrow is held across a call of the runtime: what it says comes back through `counted`.
        if text.is_empty() {
            let alive = !std::mem::take(&mut *self.term.borrow_mut()).is_empty();
            self.count.set(0);
            return if alive { search.stop() } else { Ok(()) };
        }
        // There is a match to go on from only where the runtime has counted one: before its first count, after a count of none and after a new document ended the search (which it says with a count of none) a word is looked for again.
        let goes_on = *self.term.borrow() == text && self.count.get() > 0;
        if goes_on {
            let moved = if backwards { search.previous() } else { search.next() };
            if moved.is_ok() {
                return Ok(());
            }
        }
        *self.term.borrow_mut() = text.to_string();
        self.count.set(0);
        let started = search.start(text);
        if started.is_err() {
            self.term.borrow_mut().clear();
        }
        started
    }

    /// The runtime said how many matches there are. What the window is told of it: whether there is one, while a search is alive; nothing when none is (what the runtime says of a search that ended is not an answer).
    pub(super) fn counted(&self, count: i32) -> Option<bool> {
        let count = count.max(0);
        self.count.set(count);
        (!self.term.borrow().is_empty()).then_some(count > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The runtime's find as a stand-in: it writes what it is asked, and refuses the calls that it is told to.
    #[derive(Default)]
    struct Runtime {
        said: RefCell<Vec<String>>,
        refuses: RefCell<Vec<&'static str>>,
    }

    impl Runtime {
        fn call(&self, line: String, name: &'static str) -> Result<(), String> {
            self.said.borrow_mut().push(line);
            if self.refuses.borrow().contains(&name) { Err(format!("{name} is refused")) } else { Ok(()) }
        }

        fn lines(&self) -> Vec<String> {
            std::mem::take(&mut *self.said.borrow_mut())
        }

        fn refuse(&self, name: &'static str) {
            self.refuses.borrow_mut().push(name);
        }
    }

    impl Search for Runtime {
        fn start(&self, term: &str) -> Result<(), String> {
            self.call(format!("start {term}"), "start")
        }

        fn next(&self) -> Result<(), String> {
            self.call("next".to_string(), "next")
        }

        fn previous(&self) -> Result<(), String> {
            self.call("previous".to_string(), "previous")
        }

        fn stop(&self) -> Result<(), String> {
            self.call("stop".to_string(), "stop")
        }
    }

    #[test]
    fn a_new_word_is_a_new_search_and_the_same_word_goes_on_from_it_in_either_direction() {
        let (seeking, runtime) = (Seeking::default(), Runtime::default());
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(seeking.counted(6), Some(true));
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(seeking.ask(&runtime, "lorem", true), Ok(()));
        assert_eq!(seeking.ask(&runtime, "lorem ip", false), Ok(()));
        assert_eq!(runtime.lines(), ["start lorem", "next", "previous", "start lorem ip"]);
        assert_eq!(seeking.ask(&runtime, "lorem", true), Ok(()));
        assert_eq!(runtime.lines(), ["start lorem"], "a word that is not the search's is a new one even where it asks for the way back");
    }

    #[test]
    fn a_word_that_is_asked_again_before_the_runtime_has_counted_is_a_new_search() {
        let (seeking, runtime) = (Seeking::default(), Runtime::default());
        assert_eq!(seeking.ask(&runtime, "a", false), Ok(()));
        assert_eq!(seeking.ask(&runtime, "a", false), Ok(()));
        assert_eq!(runtime.lines(), ["start a", "start a"], "there is no match to go on from yet");
    }

    #[test]
    fn a_search_with_no_match_has_nothing_to_go_on_from_so_the_word_is_looked_for_again() {
        let (seeking, runtime) = (Seeking::default(), Runtime::default());
        assert_eq!(seeking.ask(&runtime, "zzzzz", false), Ok(()));
        assert_eq!(seeking.counted(0), Some(false));
        assert_eq!(seeking.ask(&runtime, "zzzzz", false), Ok(()));
        assert_eq!(seeking.ask(&runtime, "zzzzz", true), Ok(()));
        assert_eq!(runtime.lines(), ["start zzzzz", "start zzzzz", "start zzzzz"]);
    }

    #[test]
    fn an_empty_word_takes_the_marks_away_once_and_says_nothing_after_it() {
        let (seeking, runtime) = (Seeking::default(), Runtime::default());
        assert_eq!(seeking.ask(&runtime, "", false), Ok(()));
        assert_eq!(runtime.lines(), Vec::<String>::new(), "no search was made, so there is nothing to stop");
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(seeking.counted(3), Some(true));
        assert_eq!(seeking.ask(&runtime, "", false), Ok(()));
        assert_eq!(seeking.ask(&runtime, "", false), Ok(()));
        assert_eq!(runtime.lines(), ["start lorem", "stop"]);
        assert_eq!(seeking.counted(3), None, "the count of a search that was ended is no answer");
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(runtime.lines(), ["start lorem"], "and the word is a new search again");
    }

    #[test]
    fn the_count_is_the_answer_for_as_long_as_the_search_is_alive_and_a_page_that_ended_it_leaves_none_to_go_on_from() {
        let (seeking, runtime) = (Seeking::default(), Runtime::default());
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(seeking.counted(6), Some(true));
        assert_eq!(seeking.counted(2), Some(true), "the page changed under the search");
        // A new document ends the search, and the runtime says that with a count of 0.
        assert_eq!(seeking.counted(0), Some(false));
        assert_eq!(seeking.counted(-1), Some(false), "a number that is not a count is none");
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(runtime.lines(), ["start lorem", "start lorem"], "the runtime moves nothing for a next after that, so it is asked again");
    }

    #[test]
    fn a_next_that_the_runtime_refuses_is_a_new_search_and_a_start_that_it_refuses_leaves_no_search() {
        let (seeking, runtime) = (Seeking::default(), Runtime::default());
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(seeking.counted(6), Some(true));
        runtime.refuse("next");
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(runtime.lines(), ["start lorem", "next", "start lorem"]);
        runtime.refuse("start");
        let why = seeking.ask(&runtime, "other", false).expect_err("a start that is refused is told");
        assert!(why.contains("start is refused"), "{why}");
        assert_eq!(seeking.counted(4), None, "nothing is searched for, so a count is no answer");
    }

    #[test]
    fn a_stop_that_the_runtime_refuses_is_told_and_the_search_is_over_for_the_window_all_the_same() {
        let (seeking, runtime) = (Seeking::default(), Runtime::default());
        assert_eq!(seeking.ask(&runtime, "lorem", false), Ok(()));
        assert_eq!(seeking.counted(3), Some(true));
        runtime.refuse("stop");
        assert!(seeking.ask(&runtime, "", false).is_err());
        assert_eq!(seeking.counted(3), None);
    }

    /// The options of a search as a stand-in: it writes what is set, and refuses the option that it is told to.
    #[derive(Default)]
    struct Options {
        said: RefCell<Vec<String>>,
        refuses: Cell<&'static str>,
    }

    impl Options {
        fn set(&self, line: String, name: &'static str) -> Result<(), String> {
            self.said.borrow_mut().push(line);
            if self.refuses.get() == name { Err(format!("{name} is refused")) } else { Ok(()) }
        }
    }

    impl Looking for Options {
        fn term(&self, text: &str) -> Result<(), String> {
            self.set(format!("term {text}"), "term")
        }

        fn case_matters(&self, on: bool) -> Result<(), String> {
            self.set(format!("case_matters {on}"), "case_matters")
        }

        fn whole_words_only(&self, on: bool) -> Result<(), String> {
            self.set(format!("whole_words_only {on}"), "whole_words_only")
        }

        fn marks_every_match(&self, on: bool) -> Result<(), String> {
            self.set(format!("marks_every_match {on}"), "marks_every_match")
        }

        fn own_bar(&self, shown: bool) -> Result<(), String> {
            self.set(format!("own_bar {shown}"), "own_bar")
        }
    }

    #[test]
    fn a_word_is_looked_for_in_any_case_and_inside_words_with_every_match_marked_and_no_bar_of_the_runtimes_own() {
        // The Mac's find is case-insensitive and finds a word inside another; the window has its own strip, so the runtime's bar would be a second one.
        let options = Options::default();
        assert_eq!(look(&options, "Lorem ipsum"), Ok(()));
        assert_eq!(*options.said.borrow(), ["term Lorem ipsum", "case_matters false", "whole_words_only false", "marks_every_match true", "own_bar false"]);
    }

    #[test]
    fn an_option_that_the_runtime_refuses_is_told_in_its_words() {
        for name in ["term", "case_matters", "whole_words_only", "marks_every_match", "own_bar"] {
            let options = Options::default();
            options.refuses.set(name);
            let why = look(&options, "x").expect_err("a refused option is told");
            assert!(why.contains(&format!("{name} is refused")), "{why}");
        }
    }
}
