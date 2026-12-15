//! What a key that is about to be given to a command meets (`conflict::holders_of`, `edit::prefix_holders`): the other command that has the same key where both can be pressed,
//! the one whose longer key the new key starts, and the one whose key it goes on from, in both directions of a prefix; beside the system's own keys, a command that cannot be
//! changed, and the command's own keys. Each case is a file and a key, and what is told is the commands (by id), how, and the chords where the two meet.

use super::chord::Chord;
use super::conflict::{Hold, Holder, holders_of};
use super::edit::{self, Token};
use super::reserved::{care, owner_in};
use super::table::{Row, row_of};
use crate::config::KeysConfig;

fn keys(prefix: Option<&str>, rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig {
        prefix: prefix.map(str::to_string),
        rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(),
        ..KeysConfig::default()
    }
}

fn row(id: &str) -> &'static Row {
    row_of(id).unwrap_or_else(|| panic!("{id} is a command"))
}

fn key(word: &str) -> Token {
    Token::parse(word).unwrap_or_else(|| panic!("{word} is a key"))
}

fn chord(word: &str) -> Chord {
    Chord::parse(word).unwrap_or_else(|| panic!("{word} is a chord"))
}

/// What the page is told: the id of each command, how its key meets the new one, and the chords of the meeting as the file writes them.
fn told(found: &[Holder]) -> Vec<(&'static str, Hold, String)> {
    found.iter().map(|one| (one.row.id, one.hold, one.path.iter().map(Chord::unparse).collect::<Vec<_>>().join(">"))).collect()
}

fn is(id: &'static str, hold: Hold, path: &str) -> (&'static str, Hold, String) {
    (id, hold, path.to_string())
}

fn ids(found: &[Holder]) -> Vec<&'static str> {
    found.iter().map(|one| one.row.id).collect()
}

fn prefix_ids(file: &KeysConfig, word: &str) -> Vec<&'static str> {
    edit::prefix_holders(file, &chord(word)).iter().map(|row| row.id).collect()
}

// ---- the same key --------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_chord_meets_the_command_that_has_it_and_a_chord_that_nothing_has_meets_nothing() {
    let file = KeysConfig::default();
    assert_eq!(told(&holders_of(&file, row("split-right"), &key("cmd-t"))), [is("new-tab", Hold::Same, "cmd-t")]);
    let free = holders_of(&file, row("split-right"), &key("alt-cmd-j"));
    assert!(free.is_empty(), "{free:?}");
}

#[test]
fn a_sign_with_shift_and_the_shifted_sign_are_the_one_key_as_the_keymap_hears_it() {
    // Next tab ships on `cmd-shift-]`, which is the key that makes `cmd-}`.
    let file = KeysConfig::default();
    assert_eq!(told(&holders_of(&file, row("new-tab"), &key("cmd-}"))), [is("next-tab", Hold::Same, "cmd-}")]);
    // A file that spells it the other way has the same key, and so does the one that is asked about.
    let given = keys(None, &[("find-next", &["cmd-}"])]);
    assert_eq!(ids(&holders_of(&given, row("find"), &key("cmd-shift-]"))), ["next-tab", "find-next"]);
}

#[test]
fn a_key_that_another_command_has_in_a_place_that_cannot_hold_the_keyboard_with_it_is_free() {
    let file = KeysConfig::default();
    // Go to the previous prompt is the Terminal's and Go to your previous message is a Thread's, both on `cmd-up`: a pane shows one or the other.
    for id in ["previous-prompt", "thread-prev-prompt"] {
        let found = holders_of(&file, row(id), &key("cmd-up"));
        assert!(found.is_empty(), "{id}: {found:?}");
    }
    // A command of the whole window can be pressed in both, so it meets both.
    let wide = ids(&holders_of(&file, row("new-tab"), &key("cmd-up")));
    assert!(wide.contains(&"previous-prompt") && wide.contains(&"thread-prev-prompt"), "{wide:?}");
    // `cmd-shift-c` is Copy last output's in a Terminal and Copy link to this Thread's in a Thread: a command of a Thread meets the second and not the first.
    assert_eq!(ids(&holders_of(&file, row("thread-prev-prompt"), &key("cmd-shift-c"))), ["copy-thread-link"]);
    assert_eq!(ids(&holders_of(&file, row("previous-prompt"), &key("cmd-shift-c"))), ["copy-last-output"]);
}

#[test]
fn two_commands_that_take_turns_on_a_key_are_not_in_one_another_s_way() {
    // Find next has the key where a find bar is open, and Go to recent folder is the command of a prompt, which the pane puts away then.
    let file = keys(None, &[("find-next", &["cmd-j"]), ("find-previous", &["cmd-l"])]);
    let turns = ids(&holders_of(&file, row("go-to-recent-directory"), &key("cmd-j")));
    assert!(!turns.contains(&"find-next"), "{turns:?}");
    let not_turns = ids(&holders_of(&file, row("go-to-recent-directory"), &key("cmd-l")));
    assert!(not_turns.contains(&"find-previous"), "{not_turns:?}");
}

#[test]
fn a_command_that_cannot_be_changed_is_named_before_one_that_can_be_and_is_given_no_key_itself() {
    // Quote the selection and Add to prompt are the system's own on `cmd-l` where a bar is up; a file gives Clear screen the same key.
    let file = keys(None, &[("clear-screen", &["cmd-l"])]);
    let found = holders_of(&file, row("new-tab"), &key("cmd-l"));
    let order = ids(&found);
    for id in ["quote-selection", "add-to-prompt", "clear-screen"] {
        assert!(order.contains(&id), "{id}: {order:?}");
    }
    let fixed = found.iter().take_while(|held| !held.row.rebindable).count();
    assert!(fixed >= 2 && found[fixed..].iter().all(|held| held.row.rebindable), "the ones that cannot be changed come first: {order:?}");
    // A command that cannot be changed is never given a key, so there is nothing for it to meet.
    let none = holders_of(&KeysConfig::default(), row("quote-selection"), &key("cmd-t"));
    assert!(none.is_empty(), "{none:?}");
}

#[test]
fn a_double_tap_meets_the_command_that_has_it_and_names_no_chords() {
    let file = keys(None, &[("next-tab", &["double-cmd"])]);
    assert_eq!(told(&holders_of(&file, row("new-tab"), &key("double-cmd"))), [is("next-tab", Hold::Same, "")]);
    let other = holders_of(&file, row("new-tab"), &key("double-alt"));
    assert!(other.is_empty(), "{other:?}");
}

// ---- the prefix, in both directions ---------------------------------------------------------------------------------------------------------

#[test]
fn a_chord_that_starts_the_sequence_of_another_command_meets_it_and_a_sequence_meets_the_chord_it_goes_on_from() {
    // New tab has `ctrl-o>t`: pressing `ctrl-o` starts it, so a command that is given `ctrl-o` waits for the next key before it runs.
    let file = keys(None, &[("new-tab", &["ctrl-o>t"])]);
    assert_eq!(told(&holders_of(&file, row("next-tab"), &key("ctrl-o"))), [is("new-tab", Hold::Starts, "ctrl-o>t")]);
    // The other way round: Next tab has `ctrl-o`, and the command that is given `ctrl-o>t` is the longer key that it waits for.
    let file = keys(None, &[("next-tab", &["ctrl-o"])]);
    assert_eq!(told(&holders_of(&file, row("new-tab"), &key("ctrl-o>t"))), [is("next-tab", Hold::Follows, "ctrl-o>t")]);
}

#[test]
fn a_shorter_sequence_and_a_longer_one_that_goes_on_from_it_meet_whichever_is_given_last() {
    let file = keys(None, &[("close-pane", &["ctrl-o>x"])]);
    assert_eq!(told(&holders_of(&file, row("zoom-pane"), &key("ctrl-o>x>z"))), [is("close-pane", Hold::Follows, "ctrl-o>x>z")]);
    let file = keys(None, &[("zoom-pane", &["ctrl-o>x>z"])]);
    assert_eq!(told(&holders_of(&file, row("close-pane"), &key("ctrl-o>x"))), [is("zoom-pane", Hold::Starts, "ctrl-o>x>z")]);
    // Two sequences that only begin alike are in no one's way.
    let file = keys(None, &[("split-right", &["ctrl-o>r"])]);
    let alike = holders_of(&file, row("split-down"), &key("ctrl-o>d"));
    assert!(alike.is_empty(), "{alike:?}");
}

#[test]
fn the_start_of_a_sequence_is_heard_wherever_the_keyboard_is_so_it_meets_a_command_of_any_place() {
    // `cmd-k` is Clear screen's, a command of the Terminal only; a sequence that begins with it is heard in a Terminal as well, and Clear screen then waits.
    let found = told(&holders_of(&KeysConfig::default(), row("zoom-pane"), &key("cmd-k>cmd-s>z")));
    assert!(found.contains(&is("clear-screen", Hold::Follows, "cmd-k>cmd-s>z")), "{found:?}");
}

#[test]
fn a_key_after_the_prefix_meets_the_same_key_the_sequence_that_walks_it_and_the_sequence_that_goes_on_from_it() {
    // `prefix c` is New tab's key where a prefix is set.
    let file = keys(Some("ctrl-b"), &[]);
    assert_eq!(told(&holders_of(&file, row("close-pane"), &key("prefix c"))), [is("new-tab", Hold::Same, "ctrl-b>c")]);
    // Split right's `ctrl-b>u` is the same two chords as `prefix u`, whichever of the two is written first.
    let file = keys(Some("ctrl-b"), &[("split-right", &["ctrl-b>u"])]);
    assert_eq!(told(&holders_of(&file, row("close-pane"), &key("prefix u"))), [is("split-right", Hold::Same, "ctrl-b>u")]);
    let file = keys(Some("ctrl-b"), &[("close-pane", &["cmd-w", "prefix u"])]);
    assert_eq!(told(&holders_of(&file, row("split-right"), &key("ctrl-b>u"))), [is("close-pane", Hold::Same, "ctrl-b>u")]);
    // `ctrl-b>c>d` goes on from `prefix c`, which New tab has as well.
    let file = keys(Some("ctrl-b"), &[("split-right", &["ctrl-b>c>d"])]);
    assert_eq!(
        told(&holders_of(&file, row("close-pane"), &key("prefix c"))),
        [is("new-tab", Hold::Same, "ctrl-b>c"), is("split-right", Hold::Starts, "ctrl-b>c>d")]
    );
}

#[test]
fn a_key_after_the_prefix_has_nothing_to_meet_until_there_is_a_prefix_or_another_has_it_written() {
    let none = holders_of(&KeysConfig::default(), row("close-pane"), &key("prefix c"));
    assert!(none.is_empty(), "{none:?}");
    let file = keys(None, &[("new-tab", &["prefix c"])]);
    assert_eq!(told(&holders_of(&file, row("close-pane"), &key("prefix c"))), [is("new-tab", Hold::Same, "c")]);
}

#[test]
fn a_chord_that_is_about_to_become_the_prefix_meets_the_commands_where_a_terminal_hears_the_prefix_first() {
    // New tab is the one command of the table on `cmd-t`, and it is a command of the whole window, a Terminal pane's among them.
    assert_eq!(prefix_ids(&KeysConfig::default(), "cmd-t"), ["new-tab"]);
    // A Thread's field has the key for itself, so a command of a Thread is not in the way; a command of the window is.
    let given = keys(None, &[("thread-prev-prompt", &["ctrl-b"]), ("split-right", &["ctrl-b"])]);
    assert_eq!(prefix_ids(&given, "ctrl-b"), ["split-right"]);
    // The sign with Shift and the shifted sign are one key.
    let given = keys(None, &[("split-right", &["cmd-}"])]);
    assert_eq!(prefix_ids(&given, "cmd-shift-]"), ["split-right", "next-tab"]);
    // It is what the banner says of the prefix that the file has, so the page before the save and the banner after it name the same commands.
    let lines = edit::problems(&keys(Some("ctrl-b"), &[("split-right", &["ctrl-b"])]));
    let said: Vec<&str> = lines.iter().map(String::as_str).filter(|line| line.contains("is the prefix and also a key of")).collect();
    assert_eq!(said, ["\u{2303}B is the prefix and also a key of Split right: in a terminal pane the prefix is heard first"]);
}

// ---- the system's own keys ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_key_that_the_system_keeps_meets_no_command_and_one_that_a_command_was_given_in_the_file_still_does() {
    let file = KeysConfig::default();
    // A chord, the first chord of a sequence (the system takes it before the sequence is heard) and a chord of the arrows: no command has them, the system does.
    for word in ["cmd-space", "cmd-space>t", "ctrl-up"] {
        let found = holders_of(&file, row("new-tab"), &key(word));
        assert!(found.is_empty(), "{word} is no command's: {found:?}");
    }
    assert_eq!(owner_in(false, &chord("cmd-space")), Some("Spotlight"));
    assert!(care(&key("cmd-space>t")).is_some(), "the page says what the system keeps for the first chord of a sequence");
    // A PC has no list of the Mac's; the commands of the file are the same there.
    assert_eq!(owner_in(true, &chord("cmd-space")), None);
    // A person who gave Find that key in the file has made a command hold it: that command is the one named, and the system holds it as well.
    let given = keys(None, &[("find", &["cmd-space"])]);
    assert_eq!(told(&holders_of(&given, row("new-tab"), &key("cmd-space"))), [is("find", Hold::Same, "cmd-space")]);
    assert_eq!(owner_in(false, &chord("cmd-space")), Some("Spotlight"));
}

// ---- the command's own keys ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_command_never_meets_its_own_keys_whether_it_has_the_key_already_or_goes_on_from_one_it_has() {
    // The key that the command ships on, given again.
    let own = holders_of(&KeysConfig::default(), row("new-tab"), &key("cmd-t"));
    assert!(own.is_empty(), "{own:?}");
    // A key that the command has in the file and a longer one that begins with it: the two wait on one another, and that is no other command.
    let file = keys(None, &[("next-tab", &["ctrl-o"])]);
    let starts = holders_of(&file, row("next-tab"), &key("ctrl-o>t"));
    assert!(starts.is_empty(), "{starts:?}");
    let file = keys(None, &[("new-tab", &["ctrl-o>t"])]);
    let again = holders_of(&file, row("new-tab"), &key("ctrl-o>t"));
    assert!(again.is_empty(), "{again:?}");
    // The other commands are still named beside it: the commands that meet the key are the ones that are not the command asked about.
    let file = keys(None, &[("next-tab", &["ctrl-o", "ctrl-o>t"]), ("zoom-pane", &["ctrl-o>t>z"])]);
    assert_eq!(told(&holders_of(&file, row("next-tab"), &key("ctrl-o>t"))), [is("zoom-pane", Hold::Starts, "ctrl-o>t>z")]);
    // Asking is no edit: the keys of the file are as they were.
    let before = file.rows.clone();
    let _ = holders_of(&file, row("next-tab"), &key("ctrl-o"));
    assert_eq!(file.rows, before);
}

// ---- the order, and the page against the banner -------------------------------------------------------------------------------------------

#[test]
fn the_same_key_is_named_before_the_commands_that_wait_and_a_command_is_named_once_for_each_way() {
    // `ctrl-o>t` is New tab's, `ctrl-o>t>z` is Zoom pane's and `ctrl-o` is Next tab's: the key that Previous tab is given is the same as the first, starts the second and goes on from the third.
    let file = keys(None, &[("new-tab", &["ctrl-o>t"]), ("zoom-pane", &["ctrl-o>t>z"]), ("next-tab", &["ctrl-o"])]);
    assert_eq!(
        told(&holders_of(&file, row("previous-tab"), &key("ctrl-o>t"))),
        [is("new-tab", Hold::Same, "ctrl-o>t"), is("zoom-pane", Hold::Starts, "ctrl-o>t>z"), is("next-tab", Hold::Follows, "ctrl-o>t")]
    );
    // A command with two sequences that begin with the chord is named once for it.
    let file = keys(None, &[("new-tab", &["ctrl-o>t", "ctrl-o>y"])]);
    assert_eq!(told(&holders_of(&file, row("next-tab"), &key("ctrl-o"))), [is("new-tab", Hold::Starts, "ctrl-o>t")]);
}

#[test]
fn the_pair_that_is_told_before_the_save_is_the_pair_that_the_banner_tells_after_it() {
    let cases = [
        (KeysConfig::default(), "split-right", "cmd-t"),
        (keys(None, &[]), "new-tab", "cmd-}"),
        (keys(Some("ctrl-b"), &[]), "close-pane", "prefix c"),
        (keys(Some("ctrl-b"), &[("split-right", &["ctrl-b>u"])]), "close-pane", "prefix u"),
        (keys(None, &[("new-tab", &["ctrl-g>t"])]), "close-pane", "ctrl-g>t"),
        (keys(None, &[("next-tab", &["double-cmd"])]), "new-tab", "double-cmd"),
    ];
    for (file, id, word) in cases {
        let (row, token) = (row(id), key(word));
        let found = holders_of(&file, row, &token);
        let mut after = file.clone();
        let list = edit::with(&edit::tokens_of(row, &file), None, token);
        after.rows.insert(row.id.to_string(), list.iter().map(Token::unparse).collect());
        let lines = edit::problems(&after);
        let same: Vec<&Holder> = found.iter().filter(|held| held.hold == Hold::Same).collect();
        assert!(!same.is_empty(), "{id} given {word} meets a command: {found:?}");
        for held in same {
            assert!(
                lines.iter().any(|line| line.contains(row.words) && line.contains(held.row.words) && line.contains(" both have ")),
                "{id} given {word}: the page names {} and the banner says {lines:?}",
                held.row.id
            );
        }
    }
}
