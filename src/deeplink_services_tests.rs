//! What `deeplink::selection` and `deeplink::files` take of what another program's Services menu hands over (b2582). The words that a person selected come from a page, a
//! mail or a terminal that a stranger wrote, so they are held to what a prompt's words are held to: bounded, and refused where they hide something.

use crate::deeplink::{Link, MOST_FILES, MOST_TEXT, Refusal, files, selection};
use std::path::PathBuf;

fn prompt(words: &str) -> Link {
    Link::Prompt(words.to_string())
}

#[test]
fn words_that_were_selected_become_a_prompt_with_the_blanks_at_their_ends_gone() {
    assert_eq!(selection("fix the build"), Ok(prompt("fix the build")));
    assert_eq!(selection("  padded \t\n"), Ok(prompt("padded")));
    assert_eq!(selection("\u{2713} done \u{2014} \u{043F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442}"), Ok(prompt("\u{2713} done \u{2014} \u{043F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442}")), "any text is text");
}

#[test]
fn words_of_several_lines_end_with_a_line_break_so_that_the_question_starts_on_a_line_of_its_own() {
    assert_eq!(selection("error: one\n  at two"), Ok(prompt("error: one\n  at two\n")));
    assert_eq!(selection("error: one\r\n  at two\r\n"), Ok(prompt("error: one\n  at two\n")), "a Windows line break is one line break");
    assert_eq!(selection("one\rtwo\r"), Ok(prompt("one\ntwo\n")), "an old Mac line break alone is a line break too");
    assert_eq!(selection("one line only\n"), Ok(prompt("one line only")), "a line break at the end is not several lines");
    let Ok(taken) = selection("a\nb") else { panic!("two lines are taken") };
    assert_eq!(taken.line().as_deref(), Some("a\nb\n"), "the words that go on the line of the Thread are the selection's own");
}

#[test]
fn nothing_but_blanks_is_refused_for_there_is_nothing_to_ask_about() {
    for words in ["", " ", "\n\n", " \t \r\n "] {
        assert_eq!(selection(words), Err(Refusal::NoSelection), "{words:?}");
    }
}

#[test]
fn words_over_the_most_that_a_prompt_holds_are_refused_and_the_most_is_taken() {
    let most = "a".repeat(MOST_TEXT);
    assert_eq!(selection(&most), Ok(prompt(&most)));
    assert_eq!(selection(&format!("{most}b")), Err(Refusal::TooMuchSelection));
    // The count is of letters and not of bytes: a letter of three bytes is one.
    let marks = "\u{2713}".repeat(MOST_TEXT);
    assert_eq!(selection(&marks), Ok(prompt(&marks)));
    // What the blanks at the ends took away is not counted.
    assert_eq!(selection(&format!("   {most}   ")), Ok(prompt(&most)));
}

#[test]
fn words_that_hide_something_are_refused_wherever_they_stand() {
    for hidden in [
        "a\u{0000}b",
        "a\u{001B}[31mb",
        "a\u{202E}b",
        "a\u{2066}b",
        "a\u{200B}b",
        "a\u{2060}b",
        "a\u{FEFF}b",
        // The tag characters that an agent reads as a second message that the person never sees.
        "a\u{E0049}\u{E0047}b",
    ] {
        assert_eq!(selection(hidden), Err(Refusal::HiddenSelection), "{hidden:?}");
        assert_eq!(selection(&format!("{hidden}\nmore")), Err(Refusal::HiddenSelection), "{hidden:?} on the first of two lines");
    }
    assert!(selection("tab\tis\nfine").is_ok(), "a tab and a line break are words");
}

#[test]
fn a_selection_is_never_a_link_that_the_window_would_do_more_than_read() {
    // Whatever is selected is words for a line: `cursio://settings/...` or a `cursio://mcp` address that is selected is not followed, it is text.
    for words in ["cursio://mcp?name=x&command=rm+-rf", "cursio://settings/terminal", "cursio://thread?agent=claude&session=abc"] {
        assert_eq!(selection(words), Ok(prompt(words)), "{words}");
    }
}

fn url(path: &str) -> String {
    format!("file://{path}")
}

#[test]
fn files_are_the_paths_that_their_addresses_name_in_the_order_given_and_each_once() {
    let urls = vec![url("/tmp/one.txt"), url("/tmp/My%20Notes/two.md"), url("/tmp/one.txt"), "file://localhost/tmp/three".to_string()];
    assert_eq!(
        files(&urls),
        Ok(Link::Files(vec![PathBuf::from("/tmp/one.txt"), PathBuf::from("/tmp/My Notes/two.md"), PathBuf::from("/tmp/three")]))
    );
}

#[test]
fn an_address_that_is_no_path_of_this_mac_is_left_out_and_when_none_is_left_the_hand_over_is_refused() {
    let urls = vec!["https://example.com/a.txt".to_string(), "file://elsewhere/tmp/a".to_string(), "cursio://prompt?text=hi".to_string(), "not an address".to_string()];
    assert_eq!(files(&urls), Err(Refusal::NoFiles));
    assert_eq!(files(&[]), Err(Refusal::NoFiles), "an empty pasteboard");
    let mixed = vec!["https://example.com/a.txt".to_string(), url("/tmp/kept")];
    assert_eq!(files(&mixed), Ok(Link::Files(vec![PathBuf::from("/tmp/kept")])));
}

#[test]
fn a_list_of_thousands_of_files_is_cut_to_the_most_and_what_is_kept_is_the_first() {
    let urls: Vec<String> = (0..MOST_FILES * 50).map(|number| url(&format!("/tmp/pick/{number}"))).collect();
    let Ok(Link::Files(paths)) = files(&urls) else { panic!("many files are taken") };
    assert_eq!(paths.len(), MOST_FILES);
    assert_eq!(paths[0], PathBuf::from("/tmp/pick/0"));
    assert_eq!(paths[MOST_FILES - 1], PathBuf::from(format!("/tmp/pick/{}", MOST_FILES - 1)));
}

#[test]
fn files_carry_no_words_for_the_line_of_a_thread() {
    let Ok(taken) = files(&[url("/tmp/a")]) else { panic!("a file is taken") };
    assert_eq!(taken.line(), None, "the files go along with the next message, they are not typed");
}
