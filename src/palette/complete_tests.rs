//! What finishes the word that is being typed in the one search (`complete::tail`): the logic of it, with no window.

use super::complete::tail;

#[test]
fn a_word_being_typed_is_finished_by_a_title_that_has_a_word_beginning_so() {
    assert_eq!(tail("ter", "Terminal anchoring").as_deref(), Some("minal"));
    assert_eq!(tail("Ter", "Terminal anchoring").as_deref(), Some("minal"), "the letters typed keep their case, the rest is the title's");
    assert_eq!(tail("anch", "Terminal anchoring").as_deref(), Some("oring"), "any word of the title may be the one that is finished, not only the first");
    assert_eq!(tail("terminal a", "Terminal anchoring").as_deref(), Some("nchoring"), "the words typed before the last one are kept as they stand in the title");
}

#[test]
fn nothing_is_offered_when_there_is_nothing_to_finish() {
    for typed in ["", "   ", "terminal ", "terminal", "TERMINAL", "xyz"] {
        assert_eq!(tail(typed, "Terminal anchoring"), None, "{typed:?}");
    }
    assert_eq!(tail("ter", ""), None, "a row with no title offers nothing");
    assert_eq!(tail("new te", "New tab"), None, "a word that the title does not have begun so is not finished");
}

#[test]
fn the_words_must_stand_as_they_were_typed() {
    assert_eq!(tail("tab new", "New tab"), None, "another order of the words is the ranker's to find, and nothing to finish");
    assert_eq!(tail("ab", "New tab"), None, "the middle of a word is not the beginning of one");
}

#[test]
fn a_word_is_finished_to_its_end_and_no_further() {
    assert_eq!(tail("ter", "Terminal anchoring settings").as_deref(), Some("minal"));
    assert_eq!(tail("terminal anch", "Terminal anchoring settings").as_deref(), Some("oring"));
    assert_eq!(tail("set", "Terminal settings \u{b7} Terminal").as_deref(), Some("tings"));
}

#[test]
fn letters_of_any_script_are_finished_by_their_own_letters() {
    assert_eq!(tail("при", "Приватный режим").as_deref(), Some("ватный"));
    assert_eq!(tail("ПРИ", "Приватный режим").as_deref(), Some("ватный"), "the case of the letters typed does not matter to what is found");
    assert_eq!(tail("caf", "Caf\u{e9} crème").as_deref(), Some("\u{e9}"));
    assert_eq!(tail("日本", "日本語 text").as_deref(), Some("語"));
}
