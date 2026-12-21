//! What the Command line row says and offers for each way the command can stand (build84, c1). The row's words are data here, so the
//! tests need no window: `row_view` is the whole mapping from the state of `command_link` to the words and the buttons.

use super::*;
use crate::command_link::Entry;
use crate::command_link::world::MemoryDisk;
use std::collections::HashSet;
use std::path::PathBuf;

fn home() -> PathBuf {
    PathBuf::from("/Users/me")
}

fn view(state: State) -> RowView {
    row_view(Some(&state), None, &home(), &Facts::default())
}

#[test]
fn while_the_shell_is_asked_the_row_says_it_looks_and_has_no_button() {
    let looking = row_view(None, None, &home(), &Facts::default());
    assert_eq!(looking.detail, "Looking at your shell\u{2026}");
    assert!(looking.presses.is_empty(), "nothing can be pressed before the state is known");
    assert!(!looking.wrong);
    assert_eq!(looking.describe, "checking");
}

#[test]
fn a_missing_command_with_a_place_offers_one_button_and_names_the_place_from_home() {
    let missing = view(State::Missing { place: Some(PathBuf::from("/Users/me/.local/bin")) });
    assert_eq!(missing.presses, vec![Press::Install]);
    assert!(missing.detail.contains("~/.local/bin"), "the folder is said as a person says it: {}", missing.detail);
    assert!(!missing.detail.contains("/Users/me"), "the home folder is never spelled out: {}", missing.detail);
    assert_eq!(missing.describe, "missing, place ~/.local/bin");
    assert!(!missing.wrong);
}

#[test]
fn a_missing_command_with_no_place_gives_the_command_to_copy_and_no_install() {
    let missing = view(State::Missing { place: None });
    assert_eq!(missing.presses, vec![Press::Copy], "an install that cannot be done is not offered");
    assert!(missing.detail.contains("without a password"), "{}", missing.detail);
    assert_eq!(missing.describe, "missing, no place");
}

#[test]
fn a_linked_command_says_where_and_offers_only_the_way_back() {
    let linked = view(State::Linked { at: PathBuf::from("/usr/local/bin/cursio") });
    assert_eq!(linked.presses, vec![Press::Remove]);
    assert_eq!(linked.detail, "On your PATH: /usr/local/bin/cursio goes to this app");
    assert_eq!(linked.describe, "linked, /usr/local/bin/cursio");
}

#[test]
fn a_stale_link_names_the_app_it_goes_to_and_offers_repair_before_remove() {
    let stale = view(State::Stale {
        at: PathBuf::from("/Users/me/.local/bin/cursio"),
        to: PathBuf::from("/Applications/Cursio Old.app/Contents/MacOS/cursio"),
        another: false,
    });
    assert_eq!(stale.presses, vec![Press::Repair, Press::Remove], "the way forward comes first");
    assert_eq!(stale.detail, "~/.local/bin/cursio goes to /Applications/Cursio Old.app, which is not this app");
    assert_eq!(stale.describe, "stale, ~/.local/bin/cursio to /Applications/Cursio Old.app/Contents/MacOS/cursio");
}

#[test]
fn a_link_that_another_install_keeps_is_said_to_stay_and_has_repair_and_no_remove() {
    let kept = view(State::Stale {
        at: PathBuf::from("/Users/me/.local/bin/cursio"),
        to: PathBuf::from("/Applications/Cursio Beta.app/Contents/MacOS/cursio"),
        another: true,
    });
    assert_eq!(kept.presses, vec![Press::Repair], "a Remove would leave the link where it is, so none is offered; Repair is the person's own word and stays");
    assert_eq!(kept.detail, "~/.local/bin/cursio goes to /Applications/Cursio Beta.app, another install of Cursio, so Cursio leaves it as it is. Repair makes it go to this app");
    assert_eq!(kept.describe, "stale, ~/.local/bin/cursio to /Applications/Cursio Beta.app/Contents/MacOS/cursio kept by another install");
    assert!(!kept.wrong, "it is no fault, and what a person is told before a press is not drawn as one");
}

#[test]
fn a_command_that_is_not_ours_is_left_alone_and_has_no_button() {
    let elsewhere = view(State::Elsewhere { at: PathBuf::from("/opt/homebrew/bin/cursio") });
    assert!(elsewhere.presses.is_empty(), "a file that is not Cursio's own link is never touched, so nothing is offered");
    assert_eq!(elsewhere.detail, "/opt/homebrew/bin/cursio runs when you type cursio: Cursio leaves it as it is");
    assert_eq!(elsewhere.describe, "elsewhere, /opt/homebrew/bin/cursio");
}

#[test]
fn a_cursio_that_is_not_in_applications_says_when_it_will_work() {
    let outside = view(State::NotInApplications);
    assert!(outside.presses.is_empty());
    assert_eq!(outside.detail, "Available when Cursio is in Applications");
    assert_eq!(outside.describe, "not in applications");
}

#[test]
fn a_shell_that_did_not_answer_offers_to_ask_again() {
    let unknown = view(State::Unknown);
    assert_eq!(unknown.presses, vec![Press::Again]);
    assert!(unknown.detail.contains("could not ask your shell"), "{}", unknown.detail);
    assert_eq!(unknown.describe, "unknown");
}

#[test]
fn what_a_press_said_takes_the_place_of_the_words_and_is_kept_in_the_line_a_script_reads() {
    let state = State::Linked { at: PathBuf::from("/Users/me/.local/bin/cursio") };
    let said = ("Linked cursio at ~/.local/bin/cursio: type cursio in a terminal.".to_string(), false);
    let after = row_view(Some(&state), Some(&said), &home(), &Facts::default());
    assert_eq!(after.detail, said.0);
    assert!(!after.wrong);
    assert_eq!(after.presses, vec![Press::Remove], "the buttons still follow how things stand");
    assert_eq!(after.describe, format!("linked, ~/.local/bin/cursio, said \"{}\"", said.0));

    let wrong = ("Cursio could not link it: the folder is not open to it.".to_string(), true);
    let failed = row_view(Some(&State::Missing { place: Some(PathBuf::from("/Users/me/bin")) }), Some(&wrong), &home(), &Facts::default());
    assert!(failed.wrong, "a refusal is drawn in the colour of a fault");
    assert_eq!(failed.presses, vec![Press::Install], "and the person can try again");
}

#[test]
fn the_app_that_a_link_goes_to_is_named_by_its_bundle_not_its_program() {
    assert_eq!(app_of(Path::new("/Applications/Cursio.app/Contents/MacOS/cursio")), Path::new("/Applications/Cursio.app"));
    assert_eq!(app_of(Path::new("/Users/me/Applications/Cursio.app/Contents/MacOS/cursio")), Path::new("/Users/me/Applications/Cursio.app"));
    // A path too short to have three parents is named as it is rather than guessed at.
    assert_eq!(app_of(Path::new("cursio")), Path::new("cursio"));
}

#[test]
fn every_button_has_its_own_words_and_its_own_name_for_a_script() {
    let all = [Press::Install, Press::Repair, Press::Remove, Press::Copy, Press::Again];
    let labels: HashSet<_> = all.iter().map(|press| press.label()).collect();
    let probes: HashSet<_> = all.iter().map(|press| press.probe()).collect();
    assert_eq!(labels.len(), all.len(), "two buttons with the same words cannot be told apart by a person");
    assert_eq!(probes.len(), all.len(), "two buttons with the same name cannot be told apart by a script");
    assert!(probes.iter().all(|probe| probe.starts_with("command-line-")), "{probes:?}");
    assert_eq!(Press::Install.label(), "Install the cursio command", "the words the owner asked for");
}

#[test]
fn only_the_way_forward_is_drawn_as_a_button_and_the_way_back_stays_quiet() {
    assert_eq!(Press::Install.kind(), Kind::Secondary);
    assert_eq!(Press::Repair.kind(), Kind::Secondary);
    for press in [Press::Remove, Press::Copy, Press::Again] {
        assert_eq!(press.kind(), Kind::Quiet, "{press:?}");
    }
}

#[test]
fn the_row_is_found_by_the_words_a_person_would_search_for() {
    for word in ["cursio", "path", "symlink", "homebrew", "install", "remove", "repair", "shell"] {
        assert!(COMMAND_LINE_WORDS.contains(word), "a search for {word} should find the Command line row");
    }
    assert_eq!(COMMAND_LINE_TITLE, "Command line");
}

// ---- a press over a link that another install keeps: the row over a disk of a few entries in memory, so that no link of anyone's is made or taken away ----

/// The programs of this install, of another install that is there, and of one that is not there any more. The folder is the tests' own, where no real app stands, so no answer depends on the computer that runs them.
const THIS: &str = "/fixture/Applications/Cursio.app/Contents/MacOS/cursio";
const BETA: &str = "/fixture/Applications/Cursio Beta.app/Contents/MacOS/cursio";
const OLD: &str = "/fixture/Applications/Cursio Old.app/Contents/MacOS/cursio";
const LOCAL: &str = "/Users/me/.local/bin";

fn link_to(program: &str, works: bool) -> Entry {
    Entry::Link { to: PathBuf::from(program), works }
}

/// The link at the name as a row showed it, going to `to`.
fn showed(to: &str, another: bool) -> State {
    State::Stale { at: Path::new(LOCAL).join(command_link::LINK_FILE), to: PathBuf::from(to), another }
}

/// A row that has shown `seen`, over a made-up Mac whose disk has `entry` at the name of the command. The Mac is a made-up one, so that what a press keeps of the first run stays in memory and nothing is written where the test runs.
fn row_over(entry: Entry, seen: State) -> CommandLine {
    let gathered = command_link::Gathered { binary: Some(PathBuf::from(THIS)), path: Some(vec![PathBuf::from(LOCAL)]), home: home() };
    let disk = MemoryDisk::default().folder(LOCAL, false).entry_in(LOCAL, entry);
    CommandLine { world: Some(World::of(gathered, disk)), made: Some(Made::Missing), standing: Some(seen), ..CommandLine::default() }
}

/// What the last press said, and whether it went wrong.
fn said_of(row: &CommandLine) -> (String, bool) {
    row.said.clone().expect("a press says what it did")
}

#[test]
fn the_row_over_a_link_that_another_install_keeps_says_before_any_press_that_it_stays() {
    let mut row = row_over(link_to(BETA, true), State::Unknown);
    row.standing = row.world.as_ref().map(World::state);
    let view = row.view();
    assert!(view.detail.contains("another install of Cursio") && view.detail.contains("leaves it as it is"), "{}", view.detail);
    assert_eq!(view.presses, vec![Press::Repair], "no Remove that would leave it where it is");
    assert!(row.said.is_none(), "it is said before a press, and not only after one");
    let mut gone = row_over(link_to(OLD, false), State::Unknown);
    gone.standing = gone.world.as_ref().map(World::state);
    assert_eq!(gone.view().presses, vec![Press::Repair, Press::Remove], "a link to an app that is gone is nobody's, and a Remove takes it");
}

#[test]
fn a_remove_pressed_after_another_install_made_its_link_leaves_it_and_the_row_then_offers_repair_alone() {
    // The row showed a link to an app that is gone, with Remove beside Repair; by the press another install has made its link over the name.
    let mut row = row_over(link_to(BETA, true), showed(OLD, false));
    assert_eq!(row.view().presses, vec![Press::Repair, Press::Remove], "what the row showed before the press");
    row.act(Press::Remove);
    let (words, wrong) = said_of(&row);
    assert!(wrong && words.contains("another install of Cursio") && words.contains("Cursio Beta.app"), "{words}");
    assert_eq!(row.facts.first, None, "nothing was taken away, so no removal is kept as the person's word");
    assert!(matches!(row.standing, Some(State::Stale { another: true, .. })), "the row reads the link again: {:?}", row.standing);
    assert_eq!(row.view().presses, vec![Press::Repair], "no Remove is offered over a link that stays");
    row.act(Press::Remove);
    assert_eq!(said_of(&row), (words, true), "a second press says the same and takes nothing");
}

#[test]
fn a_remove_over_a_link_to_an_app_that_is_gone_takes_it_and_is_kept_as_the_persons_word() {
    let mut row = row_over(link_to(OLD, false), showed(OLD, false));
    row.act(Press::Remove);
    let (words, wrong) = said_of(&row);
    assert!(!wrong && words.starts_with("Removed the link at "), "{words}");
    assert_eq!(row.facts.first, Some(Marker::Removed));
    assert!(matches!(row.standing, Some(State::Missing { .. })), "{:?}", row.standing);
    assert_eq!(row.view().presses, vec![Press::Install], "the way back is the person's to press");
}

#[test]
fn a_repair_pressed_after_another_install_made_its_link_leaves_it_and_a_second_press_mends_what_the_row_then_shows() {
    let mut row = row_over(link_to(BETA, true), showed(OLD, false));
    row.act(Press::Repair);
    let (words, wrong) = said_of(&row);
    assert!(wrong && words.contains("changed since the row showed it") && words.contains("Cursio Beta.app") && words.contains("left as it is"), "{words}");
    assert_eq!(row.facts.first, None, "nothing was done, so nothing is kept");
    assert!(matches!(row.standing, Some(State::Stale { another: true, .. })), "{:?}", row.standing);
    // The row now shows another install's link, says it stays, and offers Repair alone: a Repair over that is made over what the person was shown.
    assert_eq!(row.view().presses, vec![Press::Repair]);
    row.act(Press::Repair);
    let (words, wrong) = said_of(&row);
    assert!(!wrong && words.starts_with("Mended the link at "), "{words}");
    assert_eq!(row.facts.first, Some(Marker::Asked));
    assert!(matches!(row.standing, Some(State::Linked { .. })), "{:?}", row.standing);
}

#[test]
fn an_install_pressed_after_another_install_made_its_link_does_not_replace_it() {
    let mut row = row_over(link_to(BETA, true), State::Missing { place: Some(PathBuf::from(LOCAL)) });
    assert_eq!(row.view().presses, vec![Press::Install]);
    row.act(Press::Install);
    let (words, wrong) = said_of(&row);
    assert!(wrong && words.contains("changed since the row showed it") && words.contains("Cursio Beta.app"), "{words}");
    assert_eq!(row.facts.first, None, "nothing was done, so nothing is kept");
    assert_eq!(row.view().presses, vec![Press::Repair], "the row shows the link of the other install now, with Repair alone beside it");
}

#[test]
fn an_install_over_no_link_and_a_repair_over_a_dead_link_are_made_as_they_were() {
    let mut fresh = row_over(Entry::Nothing, State::Missing { place: Some(PathBuf::from(LOCAL)) });
    fresh.act(Press::Install);
    let (words, wrong) = said_of(&fresh);
    assert!(!wrong && words.starts_with("Linked cursio at "), "{words}");
    assert_eq!(fresh.facts.first, Some(Marker::Asked));
    assert!(matches!(fresh.standing, Some(State::Linked { .. })), "{:?}", fresh.standing);
    let mut dead = row_over(link_to(OLD, false), showed(OLD, false));
    dead.act(Press::Repair);
    let (words, wrong) = said_of(&dead);
    assert!(!wrong && words.starts_with("Mended the link at "), "{words}");
    assert!(matches!(dead.standing, Some(State::Linked { .. })), "{:?}", dead.standing);
}
