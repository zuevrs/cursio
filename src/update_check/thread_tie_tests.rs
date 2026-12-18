//! What an update that took is for the program that the next Thread runs (`tie`), and which program that is for Codex (`codex_next`), with the disk, the places and the person's words given as plain values: no
//! file is looked at, no program is started and no environment is read, and every place, word and version below is made up.

use super::thread_tie::{codex_next, named_program, tie, Next, Tie};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

fn place(name: &str) -> PathBuf {
    std::env::temp_dir().join("made-up-places").join(name).join("claude")
}

/// Two places are one file where they are the same text: nothing is looked at.
fn same(one: &Path, other: &Path) -> bool {
    one == other
}

/// A version is newer where it sorts higher as text of equal length: enough for the made-up `2.1.2` and `2.1.9`.
fn newer(installed: &str, newest: &str) -> bool {
    installed < newest
}

fn never_read(_: &Path) -> Result<String, String> {
    panic!("the program that a Thread runs is read only where it is another file than the one that changed");
}

fn says(version: &'static str) -> impl FnOnce(&Path) -> Result<String, String> {
    move |_| Ok(version.to_string())
}

#[test]
fn a_thread_that_runs_the_copy_that_changed_is_told_as_it_took_and_nothing_is_read() {
    let updated = place("one");
    assert_eq!(tie("2.1.9", &updated, &Next::Found(updated.clone()), same, newer, never_read), Tie::Took);
    assert_eq!(tie("2.1.9", &updated, &Next::Named(updated.clone()), same, newer, never_read), Tie::Took, "the person named the copy that changed");
}

#[test]
fn where_nothing_is_known_of_what_a_thread_runs_the_update_took_and_nothing_is_read() {
    assert_eq!(tie("2.1.9", &place("one"), &Next::Unknown, same, newer, never_read), Tie::Took);
}

#[test]
fn another_file_that_says_the_version_that_the_row_says_is_told_as_it_took() {
    let (updated, other) = (place("one"), place("other"));
    assert_eq!(tie("2.1.9", &updated, &Next::Found(other.clone()), same, newer, says("2.1.9")), Tie::Took);
    assert_eq!(tie("2.1.9", &updated, &Next::Named(other), same, newer, says("2.1.9")), Tie::Took, "a program of the person's own that says the new version is the new version");
}

#[test]
fn an_older_copy_that_a_thread_runs_is_where_the_agent_stayed_and_the_changed_copy_is_named() {
    let (updated, run) = (place("one"), place("other"));
    assert_eq!(
        tie("2.1.9", &updated, &Next::Found(run.clone()), same, newer, says("2.1.2")),
        Tie::Stayed { still: "2.1.2".into(), elsewhere: Some((run, updated)) },
        "the copy that runs first, then the copy that the line changed"
    );
}

#[test]
fn a_program_that_the_person_named_is_where_the_agent_stayed_and_is_never_named_back() {
    let (updated, named) = (place("one"), place("named-by-the-person"));
    let came = tie("2.1.9", &updated, &Next::Named(named.clone()), same, newer, says("2.1.2"));
    assert_eq!(came, Tie::Stayed { still: "2.1.2".into(), elsewhere: None });
    let told = format!("{came:?} {:?}", Next::Named(named));
    assert!(!told.contains("named-by-the-person"), "no place of the person's own is in what is told or logged: {told}");
}

#[test]
fn a_program_that_says_a_higher_version_than_the_one_that_changed_is_not_named_as_another_copy() {
    let (updated, run) = (place("one"), place("other"));
    assert_eq!(
        tie("2.1.9", &updated, &Next::Found(run), same, newer, says("3.0.0")),
        Tie::Stayed { still: "3.0.0".into(), elsewhere: None },
        "the copy that runs is not older, so the row has no other copy to send the person to"
    );
}

#[test]
fn a_program_that_does_not_say_its_version_is_told_as_one_that_could_not_be_read_and_why() {
    let (updated, run) = (place("one"), place("other"));
    let silent = |_: &Path| Err("it did not answer".to_string());
    assert_eq!(tie("2.1.9", &updated, &Next::Found(run.clone()), same, newer, silent), Tie::Unread { why: "it did not answer".into() });
    assert_eq!(tie("2.1.9", &updated, &Next::Named(run), same, newer, silent), Tie::Unread { why: "it did not answer".into() });
}

#[test]
fn a_word_names_a_program_only_as_a_whole_place() {
    let whole = place("named");
    assert_eq!(named_program(whole.as_os_str()), Some(whole));
    assert_eq!(named_program(OsStr::new("")), None, "an empty word names none: the adapter takes it for none");
    assert_eq!(named_program(OsStr::new("claude")), None, "a bare name is found by the adapter's own rules");
    assert_eq!(named_program(OsStr::new("bin/claude")), None, "a place that is relative to the folder of a Thread is the adapter's to find");
}

fn codex(name: &str) -> PathBuf {
    std::env::temp_dir().join("made-up-places").join(name).join("codex")
}

/// What the next Thread of Codex runs where the person's environment holds `adapter` as `CODEX_PATH` and `relay` as `CURSIO_CODEX`, this file is Cursio's own or not, and the places have `found`.
fn runs(adapter: Option<&str>, relay: Option<&str>, is_cursio: bool, found: Option<&PathBuf>) -> Next {
    codex_next(adapter.map(OsStr::new), relay.map(OsStr::new), is_cursio, found.cloned())
}

#[test]
fn the_word_that_the_adapter_runs_comes_before_the_relays_and_before_any_copy_that_is_found() {
    let (adapter, relay, found) = (codex("adapter-word"), codex("relay-word"), codex("found"));
    let (adapter_word, relay_word) = (adapter.to_str().unwrap(), relay.to_str().unwrap());
    for is_cursio in [true, false] {
        assert_eq!(runs(Some(adapter_word), Some(relay_word), is_cursio, Some(&found)), Next::Named(adapter.clone()), "CODEX_PATH wins over CURSIO_CODEX and the places (Cursio's own: {is_cursio})");
        assert_eq!(runs(Some(adapter_word), None, is_cursio, None), Next::Named(adapter.clone()), "and needs neither of them");
    }
}

#[test]
fn a_codex_path_that_names_no_whole_place_is_the_adapters_to_find_and_nothing_below_it_is_asked() {
    let (relay, found) = (codex("relay-word"), codex("found"));
    for word in ["", "codex", "bin/codex", "./codex"] {
        assert_eq!(
            runs(Some(word), Some(relay.to_str().unwrap()), true, Some(&found)),
            Next::Unknown,
            "the word {word:?} is the adapter's; the relay is not put in front of it, so its word and the places say nothing of what runs"
        );
    }
}

#[test]
fn without_a_codex_path_the_relay_runs_its_word_then_the_copy_that_is_found_and_only_in_cursios_own_file() {
    let (relay, found) = (codex("relay-word"), codex("found"));
    let relay_word = relay.to_str().unwrap();
    assert_eq!(runs(None, Some(relay_word), true, Some(&found)), Next::Named(relay.clone()), "the relay's word comes before the copy that is found");
    assert_eq!(runs(None, Some(relay_word), true, None), Next::Named(relay.clone()), "and needs no copy");
    assert_eq!(runs(None, None, true, Some(&found)), Next::Found(found.clone()), "with no word the relay runs the copy that the places have");
    assert_eq!(runs(None, Some(""), true, Some(&found)), Next::Found(found.clone()), "an empty word names none");
    assert_eq!(runs(None, Some(relay_word), false, Some(&found)), Next::Unknown, "any file that is not Cursio's own has no relay: the adapter runs the program of its package");
    assert_eq!(runs(None, None, false, Some(&found)), Next::Unknown);
}

#[test]
fn a_relay_word_that_names_no_whole_place_is_not_taken_for_none_and_no_copy_is_guessed_in_its_stead() {
    let found = codex("found");
    for word in ["codex", "codex-beta", "bin/codex", "./codex"] {
        assert_eq!(runs(None, Some(word), true, Some(&found)), Next::Unknown, "the relay looks {word:?} up in the adapter's own folders: what it finds is not known here");
    }
}

#[test]
fn where_the_relay_has_nothing_to_run_but_the_bare_name_nothing_is_known() {
    assert_eq!(runs(None, None, true, None), Next::Unknown, "no word and no copy: the relay runs the bare `codex` of the adapter's own folder");
    assert_eq!(runs(None, Some(""), true, None), Next::Unknown);
}

#[cfg(unix)]
#[test]
fn a_place_that_is_not_text_is_read_as_the_relay_reads_it() {
    use std::os::unix::ffi::OsStringExt;
    let bytes = std::ffi::OsString::from_vec(b"/made-up-places/\xff/codex".to_vec());
    let (found, odd) = (codex("found"), PathBuf::from(&bytes));
    // `CURSIO_CODEX` that is not text is none to the relay (`env::var` fails), so the copy that is found stands.
    assert_eq!(codex_next(None, Some(bytes.as_os_str()), true, Some(found.clone())), Next::Found(found.clone()));
    // A copy that is found at a place that is not text is left to the bare name (`program_among`), which is not known here.
    assert_eq!(codex_next(None, None, true, Some(odd)), Next::Unknown);
    // `CODEX_PATH` is the adapter's own word, and the adapter reads whatever bytes it is given.
    assert_eq!(codex_next(Some(bytes.as_os_str()), None, false, None), Next::Named(PathBuf::from(&bytes)));
}

#[test]
fn a_codex_that_the_person_named_is_where_the_update_stayed_and_is_not_named_back() {
    // The update changed the copy that is found, and the word of the person's own names another file that says the old version.
    let (found, named) = (codex("found"), codex("pinned-by-the-person"));
    let next = runs(Some(named.to_str().unwrap()), None, false, Some(&found));
    let came = tie("0.46.0", &found, &next, same, newer, says("0.45.0"));
    assert_eq!(came, Tie::Stayed { still: "0.45.0".into(), elsewhere: None });
    let told = format!("{came:?} {next:?}");
    assert!(!told.contains("pinned-by-the-person"), "no place of the person's own is in what is told or logged: {told}");
    // The relay's word, and the word of the adapter that comes first, are read as the one that runs: the one that says the new version leaves the update done.
    let (pinned, other) = (codex("pinned"), codex("other"));
    let next = runs(Some(pinned.to_str().unwrap()), Some(other.to_str().unwrap()), true, Some(&found));
    assert_eq!(tie("0.46.0", &found, &next, same, newer, says("0.46.0")), Tie::Took, "what runs is the adapter's word, and it says the new version");
    let next = runs(None, Some(other.to_str().unwrap()), true, Some(&found));
    assert_eq!(tie("0.46.0", &found, &next, same, newer, says("0.45.0")), Tie::Stayed { still: "0.45.0".into(), elsewhere: None }, "what runs is the relay's word");
}
