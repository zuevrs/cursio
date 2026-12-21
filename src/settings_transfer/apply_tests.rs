//! Writing the ticked rows: whole or not at all, after a last look at the file, and taken back without touching what came after.

use super::apply::{self, Fault};
use super::fixtures_tests::{self as fixtures, Place, doc_of, doc_text};
use super::preview::Preview;
use super::target;
use super::Platform;
use crate::testkit::atomic_file::kit::{DISK_FULL, WRITE_CUT, WriteCut};
use crate::keymap::chord::Chord;
use crate::testkit::pc_keys::as_a_pc;
use toml::Value;

/// A person's own file: what is theirs alone (a comment, a setting of this computer, an agent), and what the incoming file below changes.
const THEIRS: &str = r#"# Kept as it is: my own words.
theme = "dark"
ui_scale = 100
local_note = "kept"

[font]
# the size I like
size = 14
family = "Menlo"

[terminal]
scrollback = 5000
local_only = "kept"

[[agents]]
name = "example"
command = "inert-agent"

[keys]
# my tab keys
next-tab = ["cmd-shift-]"]
"#;

const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n[terminal]\nfont_family = \"JetBrains Mono\"\nfont_size = 13.5\nscrollback = 20000\ncursor_shape = \"bar\"\n[keys]\nnext-tab = [\"alt-shift-d\"]\nfind-next = [\"primary-alt-l\"]\n";

fn at(text: &str, table: &str, key: &str) -> Option<Value> {
    let all: toml::Table = toml::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)).expect("the file is TOML");
    if table.is_empty() { all.get(key).cloned() } else { all.get(table)?.as_table()?.get(key).cloned() }
}

fn chords(text: &str, id: &str) -> Vec<Chord> {
    match at(text, "keys", id) {
        Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).filter_map(Chord::parse).collect(),
        Some(Value::String(word)) => Chord::parse(&word).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn preview_of(rest: &str, from: &str, place: &Place) -> Preview {
    Preview::build(&doc_text(rest, from), place.text().as_deref(), None).expect("the file is previewed")
}

/// The person looks at every row, and ticks each one that can be ticked.
fn tick_all(preview: &mut Preview) {
    for at in 0..preview.rows.len() {
        if !preview.rows[at].ticked && preview.rows[at].can_tick() {
            preview.toggle(at);
        }
    }
}

/// The next write on this thread lets `skip` writes go through, and is then cut: the new file keeps `kept` bytes and the disk says that it is full.
fn cut_after(skip: usize, kept: u64) {
    WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip, kept, code: DISK_FULL })));
}

/// Whether a write met the cut (and took it): a cut that no write reached shows nothing, and is taken off so that it is not met by whatever comes next.
fn was_met() -> bool {
    WRITE_CUT.with(std::cell::Cell::take).is_none()
}

#[test]
fn what_is_ticked_is_written_and_the_rest_of_the_file_is_as_the_person_left_it() {
    let place = Place::new(Some(THEIRS));
    let mut preview = preview_of(INCOMING, "mac", &place);
    // The row that the person does not tick is not written.
    let cursor = preview.rows.iter().position(|row| row.title == "Cursor").unwrap();
    preview.toggle(cursor);
    let applied = apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    assert_eq!(applied.rows, preview.ticked());
    assert!(applied.backup.is_some_and(|copy| copy.is_file()), "the file as it was is kept beside it");

    let now = place.text().unwrap();
    assert_eq!(at(&now, "", "theme"), Some(Value::String("nord".into())));
    assert_eq!(at(&now, "", "ui_scale"), Some(Value::Integer(110)));
    assert_eq!(at(&now, "font", "family"), Some(Value::String("JetBrains Mono".into())));
    assert_eq!(at(&now, "font", "size"), Some(Value::Float(13.5)));
    assert_eq!(at(&now, "terminal", "scrollback"), Some(Value::Integer(20000)));
    assert_eq!(at(&now, "terminal", "cursor_shape"), None, "an unticked row is not written");
    assert_eq!(chords(&now, "next-tab"), [Chord::parse("alt-shift-d").unwrap()]);
    assert_eq!(chords(&now, "find-next"), [Chord::parse("cmd-alt-l").unwrap()]);
    // What is the person's own: the words they wrote, what is for this computer alone, the agent, and the order of the file.
    for kept in ["# Kept as it is: my own words.", "# the size I like", "# my tab keys", "local_note = \"kept\"", "local_only = \"kept\"", "name = \"example\"", "command = \"inert-agent\""] {
        assert!(now.contains(kept), "{kept} was lost:\n{now}");
    }
    assert!(now.find("theme").unwrap() < now.find("[font]").unwrap() && now.find("[font]").unwrap() < now.find("[terminal]").unwrap());
    assert!(crate::config::Config::parse(&now).is_ok());
    assert!(apply::has_undo(&place.data));
}

#[test]
fn a_computer_with_no_file_is_given_one_with_the_values_in_it() {
    let place = Place::new(None);
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    let now = place.text().expect("the file was made");
    assert_eq!(at(&now, "", "theme"), Some(Value::String("nord".into())));
    assert_eq!(at(&now, "terminal", "scrollback"), Some(Value::Integer(20000)));
    assert!(crate::config::Config::parse(&now).is_ok());
}

#[test]
fn a_file_saved_with_windows_line_ends_keeps_them_and_its_words_through_apply_and_undo() {
    // Notepad leaves a carriage return before every line break: a change of a few lines must not turn all of them into another kind.
    let theirs = THEIRS.replace('\n', "\r\n");
    let place = Place::new(Some(&theirs));
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    let now = place.text().unwrap();
    assert_eq!(now.matches('\n').count(), now.matches("\r\n").count(), "every line end is still a carriage return and a line feed:\n{now:?}");
    assert_eq!(at(&now, "", "theme"), Some(Value::String("nord".into())));
    for kept in ["# Kept as it is: my own words.", "# the size I like", "# my tab keys", "local_only = \"kept\""] {
        assert!(now.contains(kept), "{kept} was lost:\n{now:?}");
    }
    apply::undo_in(&place.config, &place.data).expect("takes back");
    let back = place.text().unwrap();
    assert_eq!(back.matches('\n').count(), back.matches("\r\n").count(), "and so it is after it is taken back:\n{back:?}");
    let (now, was): (toml::Table, toml::Table) = (toml::from_str(&back).unwrap(), toml::from_str(THEIRS).unwrap());
    assert_eq!(now, was, "every key is as it was");
}

#[test]
fn a_file_that_changed_after_the_preview_is_not_written_over() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    // Another program, or the person in an editor, changes the file between the preview and the press.
    place.edit(|text| text.replace("size = 14", "size = 15"));
    let theirs_now = place.text().unwrap();
    assert_eq!(apply::apply_in(&place.config, &place.data, &preview), Err(Fault::Changed));
    assert_eq!(place.text().unwrap(), theirs_now, "nothing was written");
    assert!(!apply::has_undo(&place.data), "and nothing is said to be taken back");
    // A preview is for one write: the file it was made from is not the file after it.
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    assert_eq!(apply::apply_in(&place.config, &place.data, &preview), Err(Fault::Changed));
}

#[test]
fn a_file_that_went_after_the_preview_is_not_made_again() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    std::fs::remove_file(&place.config).unwrap();
    assert_eq!(apply::apply_in(&place.config, &place.data, &preview), Err(Fault::Changed));
    assert!(place.text().is_none());
}

#[test]
fn nothing_ticked_and_nothing_to_change_write_nothing() {
    let place = Place::new(Some(THEIRS));
    let mut preview = preview_of(INCOMING, "mac", &place);
    for at in 0..preview.rows.len() {
        if preview.rows[at].ticked {
            preview.toggle(at);
        }
    }
    assert_eq!(apply::apply_in(&place.config, &place.data, &preview), Err(Fault::Nothing));
    assert_eq!(place.text().as_deref(), Some(THEIRS));
    assert!(!apply::has_undo(&place.data));
}

#[test]
fn a_way_back_that_cannot_be_kept_stops_the_write() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    // The folder of the way back is a file: it cannot be made.
    std::fs::write(&place.data, "in the way").unwrap();
    let Err(Fault::Words(said)) = apply::apply_in(&place.config, &place.data, &preview) else { panic!("a write that cannot be taken back is not made") };
    assert!(!said.is_empty());
    assert_eq!(place.text().as_deref(), Some(THEIRS), "the file is as it was");
}

#[cfg(unix)]
#[test]
fn a_write_that_the_disk_refuses_leaves_the_file_whole_and_no_way_back_behind() {
    use std::os::unix::fs::PermissionsExt;
    struct Reset(std::path::PathBuf);
    impl Drop for Reset {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    let folder = place.config.parent().unwrap().to_path_buf();
    let _reset = Reset(folder.clone());
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A person who may write there anyway (a root) cannot show the case.
    if std::fs::File::create(folder.join("probe")).is_ok() {
        return;
    }
    let result = apply::apply_in(&place.config, &place.data, &preview);
    assert!(matches!(result, Err(Fault::Words(_))), "{result:?}");
    assert_eq!(place.text().as_deref(), Some(THEIRS), "the file is whole, as it was");
    assert!(!apply::has_undo(&place.data), "a transfer that was not made cannot be taken back");
}

/// The test above makes the disk refuse with a folder whose permissions forbid a new file, which only a Unix has. A disk that fills up needs no folder, so here the cut is made by the writer's own seam and is
/// the same on every system: it falls on the new file (the first write of an apply), on the copy of the file as it was (the second) and on the way back (the third, which the writer asks for last, a moment before it replaces the file).
#[test]
fn a_disk_that_fills_during_the_write_leaves_the_file_whole_and_no_way_back_behind() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    for (skip, cut) in [(0, "the new file"), (1, "the copy of the file as it was"), (2, "the way back")] {
        for kept in [0, 9] {
            cut_after(skip, kept);
            let result = apply::apply_in(&place.config, &place.data, &preview);
            assert!(was_met(), "{cut}, kept {kept}: the write was not cut, so this shows nothing: {result:?}");
            let Err(Fault::Words(said)) = result else { panic!("{cut}, kept {kept}: a write that the disk cuts is told in words: {result:?}") };
            assert!(said.contains("the disk is full"), "{cut}, kept {kept}: {said}");
            assert_eq!(place.text().as_deref(), Some(THEIRS), "{cut}, kept {kept}: the file is whole, as it was");
            assert!(!apply::has_undo(&place.data), "{cut}, kept {kept}: a transfer that was not made cannot be taken back");
            // What the transfer owns is named here; a piece of the write that was cut is the writer's, and a program that holds it may leave it under another name.
            assert!(!crate::install::backup_path(&place.config).exists(), "{cut}, kept {kept}: no copy is left of a change that was not made");
        }
    }
    // There is room again: the same transfer is made whole.
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    assert_eq!(at(&place.text().unwrap(), "", "theme"), Some(Value::String("nord".into())));
    assert!(apply::has_undo(&place.data));
}

/// The same disk, when it is the undo that is written: what the transfer wrote stands, and the way back is still there for another try.
#[test]
fn a_disk_that_fills_during_the_undo_leaves_the_file_as_the_transfer_made_it_and_the_way_back_for_another_try() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    let standing = place.text().unwrap();
    for kept in [0, 9] {
        cut_after(0, kept);
        let result = apply::undo_in(&place.config, &place.data);
        assert!(was_met(), "kept {kept}: the write was not cut, so this shows nothing: {result:?}");
        let Err(Fault::Words(said)) = result else { panic!("kept {kept}: a write that the disk cuts is told in words: {result:?}") };
        assert!(said.contains("the disk is full"), "kept {kept}: {said}");
        assert_eq!(place.text().as_deref(), Some(standing.as_str()), "kept {kept}: the file stands as the transfer made it");
        assert!(apply::has_undo(&place.data), "kept {kept}: the way back is still there");
    }
    // There is room again: it is taken back whole, and once.
    let undone = apply::undo_in(&place.config, &place.data).expect("takes back");
    assert_eq!(undone.kept, 0);
    let (now, was): (toml::Table, toml::Table) = (toml::from_str(&place.text().unwrap()).unwrap(), toml::from_str(THEIRS).unwrap());
    assert_eq!(now, was, "every key is as it was");
    assert!(!apply::has_undo(&place.data), "a way back is used once");
}

#[test]
fn taking_it_back_restores_what_was_there_and_leaves_what_the_person_did_since() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    let keys_written = preview.changes().len();
    // After the transfer the person changes one of its values, and adds a setting and a comment of their own.
    place.edit(|text| text.replace("ui_scale = 110", "ui_scale = 125").replacen("theme = ", "# added later\nsparkle = 1\ntheme = ", 1));
    let before_undo = place.text().unwrap();
    let undone = apply::undo_in(&place.config, &place.data).expect("takes back");
    assert_eq!(undone.kept, 1, "the one that they changed since is theirs");
    assert_eq!(undone.restored, keys_written - 1);
    let now = place.text().unwrap();
    assert_eq!(at(&now, "", "ui_scale"), Some(Value::Integer(125)), "the later change is left");
    assert_eq!(at(&now, "", "theme"), Some(Value::String("dark".into())));
    assert_eq!(at(&now, "font", "size"), Some(Value::Integer(14)));
    assert_eq!(at(&now, "font", "family"), Some(Value::String("Menlo".into())));
    assert_eq!(at(&now, "terminal", "scrollback"), Some(Value::Integer(5000)));
    assert_eq!(chords(&now, "next-tab"), [Chord::parse("cmd-shift-]").unwrap()]);
    assert_eq!(at(&now, "terminal", "cursor_shape"), None, "a key that was not there is not there");
    assert_eq!(at(&now, "keys", "find-next"), None);
    for kept in ["# Kept as it is: my own words.", "# added later", "sparkle = 1", "local_note = \"kept\"", "local_only = \"kept\"", "# the size I like", "# my tab keys"] {
        assert!(now.contains(kept), "{kept} was lost:\n{now}");
    }
    assert!(before_undo.contains("# added later"));
    assert!(!apply::has_undo(&place.data), "a way back is used once");
    assert_eq!(apply::undo_in(&place.config, &place.data), Err(Fault::NothingToUndo));
}

#[test]
fn taking_it_back_straight_away_gives_the_file_back_as_it_was() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    let undone = apply::undo_in(&place.config, &place.data).expect("takes back");
    assert_eq!(undone.kept, 0);
    let (now, was): (toml::Table, toml::Table) = (toml::from_str(&place.text().unwrap()).unwrap(), toml::from_str(THEIRS).unwrap());
    assert_eq!(now, was, "every key is as it was");
    let text = place.text().unwrap();
    assert!(text.contains("# Kept as it is: my own words.") && text.contains("# the size I like") && text.contains("# my tab keys"));
}

#[test]
fn a_file_that_was_made_by_the_transfer_loses_its_keys_and_keeps_the_file() {
    let place = Place::new(None);
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    let undone = apply::undo_in(&place.config, &place.data).expect("takes back");
    assert_eq!(undone.kept, 0);
    let now = place.text().expect("the file is still there");
    assert_eq!(at(&now, "", "theme"), None);
    assert_eq!(at(&now, "terminal", "scrollback"), None);
    assert!(crate::config::Config::parse(&now).is_ok());
}

#[test]
fn a_file_that_is_gone_when_the_person_takes_it_back_is_left_alone() {
    let place = Place::new(Some(THEIRS));
    let preview = preview_of(INCOMING, "mac", &place);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    std::fs::remove_file(&place.config).unwrap();
    let undone = apply::undo_in(&place.config, &place.data).expect("nothing breaks");
    assert_eq!(undone.restored, 0);
    assert!(undone.kept > 0);
    assert!(place.text().is_none(), "a file that is not there is not made to put a key back in");
}

#[test]
fn what_is_kept_for_taking_it_back_cannot_make_a_write_to_a_key_that_the_list_does_not_carry() {
    let place = Place::new(Some(THEIRS));
    std::fs::create_dir_all(&place.data).unwrap();
    // A record of a transfer that no Cursio made: it names an agent's command, a path and a key that a later Cursio may carry. It names this file as the file it was kept for, since a record that names
    // none is used by no file (`undo_target_tests`).
    let record = serde_json::json!({
        "version": 1,
        "target": target::identity(&place.config),
        "items": [
            { "table": "", "key": "editor", "before": "inert", "after": "inert" },
            { "table": "agents", "key": "command", "before": "x", "after": "inert-agent" },
            { "table": "terminal", "key": "shell", "before": "x", "after": null },
            { "table": "keys", "key": "quit", "before": ["cmd-w"], "after": null },
            { "table": "terminal", "key": "scrollback", "before": 1, "after": 5000 },
        ],
    });
    std::fs::write(place.data.join("settings-transfer-undo.json"), record.to_string()).unwrap();
    let undone = apply::undo_in(&place.config, &place.data).expect("reads");
    let now = place.text().unwrap();
    assert_eq!(undone.restored, 1, "only the key of the list");
    assert_eq!(at(&now, "terminal", "scrollback"), Some(Value::Integer(1)));
    assert!(now.contains("command = \"inert-agent\"") && !now.contains("quit"), "{now}");
    // A record that is not JSON at all is said, and nothing is changed.
    std::fs::write(place.data.join("settings-transfer-undo.json"), "{ not json").unwrap();
    let before = place.text().unwrap();
    assert!(matches!(apply::undo_in(&place.config, &place.data), Err(Fault::Words(_))));
    assert_eq!(place.text().unwrap(), before);
}

#[test]
fn a_record_of_a_write_that_never_happened_changes_nothing_when_it_is_used() {
    let place = Place::new(Some(THEIRS));
    std::fs::create_dir_all(&place.data).unwrap();
    // The way back is kept before the file is replaced, so a power cut between the two leaves a record whose `after` is not in the file.
    // (It names this file as the file it was kept for, as every record does now.)
    let record = serde_json::json!({ "version": 1, "target": target::identity(&place.config), "items": [{ "table": "", "key": "theme", "before": "dark", "after": "nord" }] });
    std::fs::write(place.data.join("settings-transfer-undo.json"), record.to_string()).unwrap();
    let undone = apply::undo_in(&place.config, &place.data).expect("reads");
    assert_eq!((undone.restored, undone.kept), (0, 1));
    assert_eq!(place.text().as_deref(), Some(THEIRS));
}

#[test]
fn a_mac_file_applied_on_windows_keeps_the_commands_on_control_only_when_the_person_ticks_them() {
    let mac = doc_of(fixtures::MAC, Platform::Mac);
    let place = Place::new(Some(fixtures::WINDOWS));
    as_a_pc(|| {
        let mut preview = Preview::build(&mac, place.text().as_deref(), None).unwrap();
        apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        let now = place.text().unwrap();
        assert_eq!(at(&now, "", "theme"), Some(Value::String("nord".into())));
        assert_eq!(at(&now, "font", "family"), Some(Value::String("JetBrains Mono".into())));
        assert_eq!(chords(&now, "next-tab"), [Chord::parse("ctrl-shift-y").unwrap(), Chord::parse("alt-k").unwrap()], "the person's own keys are still there: no silent remap");
        assert_eq!(chords(&now, "tab-1"), [Chord::parse("alt-j").unwrap()], "a key with no Command in it needs no look");
        assert_eq!(at(&now, "terminal", "token"), Some(Value::String("SENTINEL-token".into())), "the other computer's own settings stay");
        // Then they look at the keys and tick them.
        let place = Place::new(Some(fixtures::WINDOWS));
        preview = Preview::build(&mac, place.text().as_deref(), None).unwrap();
        tick_all(&mut preview);
        apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        let now = place.text().unwrap();
        assert_eq!(chords(&now, "next-tab"), [Chord::parse("ctrl-shift-y").unwrap()]);
        assert_eq!(chords(&now, "split-right"), [Chord::parse("alt-shift-y").unwrap()]);
        assert_eq!(at(&now, "keys", "find-previous"), Some(Value::Array(Vec::new())), "a command the file leaves with no key has none");
        assert_eq!(chords(&now, "find-next"), [Chord::parse("alt-l").unwrap()], "a command the file does not name keeps its key");
    });
}

#[test]
fn a_windows_file_applied_on_a_mac_moves_control_to_command_only_when_ticked() {
    let windows = doc_of(fixtures::WINDOWS, Platform::Windows);
    let place = Place::new(Some(THEIRS));
    let mut preview = Preview::build(&windows, place.text().as_deref(), None).unwrap();
    apply::apply_in(&place.config, &place.data, &preview).expect("the settings come without the keys that move");
    let now = place.text().unwrap();
    assert_eq!(chords(&now, "next-tab"), [Chord::parse("cmd-shift-]").unwrap()], "no key moved");
    assert_eq!(chords(&now, "find-next"), [Chord::parse("alt-l").unwrap()], "a key with no Control in it needs no look");
    let place = Place::new(Some(THEIRS));
    preview = Preview::build(&windows, place.text().as_deref(), None).unwrap();
    tick_all(&mut preview);
    apply::apply_in(&place.config, &place.data, &preview).expect("applies");
    let now = place.text().unwrap();
    assert_eq!(chords(&now, "next-tab"), [Chord::parse("cmd-shift-y").unwrap(), Chord::parse("alt-k").unwrap()]);
    assert_eq!(at(&now, "font", "family"), Some(Value::String("Cascadia Code".into())));
    assert_eq!(at(&now, "terminal", "scrollback"), Some(Value::Integer(10000)));
}

#[test]
fn nothing_of_the_senders_own_gets_into_the_destination() {
    for (config, from) in [(fixtures::MAC, Platform::Mac), (fixtures::WINDOWS, Platform::Windows)] {
        let doc = doc_of(config, from);
        let place = Place::new(Some(THEIRS));
        let mut preview = Preview::build(&doc, place.text().as_deref(), None).unwrap();
        tick_all(&mut preview);
        apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        let now = place.text().unwrap();
        assert!(!now.contains(fixtures::SENTINEL), "{from:?}:\n{now}");
        let record = std::fs::read_to_string(place.data.join("settings-transfer-undo.json")).unwrap();
        assert!(!record.contains(fixtures::SENTINEL));
    }
}

/// What of `config` may travel, as a file of `from`: the same words for the same settings, whatever order the person wrote them in.
fn travelling(config: &str, from: Platform) -> String {
    super::file::export(Some(config), from, &super::allow::Section::ALL).expect("exports").text
}

#[test]
fn a_round_trip_through_windows_comes_back_as_it_left_a_mac() {
    let there = Place::new(None);
    as_a_pc(|| {
        let mut preview = Preview::build(&doc_of(fixtures::MAC, Platform::Mac), None, None).unwrap();
        tick_all(&mut preview);
        apply::apply_in(&there.config, &there.data, &preview).expect("applies on windows");
    });
    let on_windows = there.text().unwrap();
    assert!(!on_windows.contains(fixtures::SENTINEL));
    let back = Place::new(None);
    let mut preview = Preview::build(&doc_of(&on_windows, Platform::Windows), None, None).unwrap();
    tick_all(&mut preview);
    apply::apply_in(&back.config, &back.data, &preview).expect("applies on the mac");
    assert_eq!(travelling(&back.text().unwrap(), Platform::Mac), travelling(fixtures::MAC, Platform::Mac));
}

#[test]
fn a_round_trip_through_a_mac_comes_back_as_it_left_windows() {
    let there = Place::new(None);
    let mut preview = Preview::build(&doc_of(fixtures::WINDOWS, Platform::Windows), None, None).unwrap();
    tick_all(&mut preview);
    apply::apply_in(&there.config, &there.data, &preview).expect("applies on the mac");
    let on_mac = there.text().unwrap();
    assert!(!on_mac.contains(fixtures::SENTINEL));
    let back = Place::new(None);
    as_a_pc(|| {
        let mut preview = Preview::build(&doc_of(&on_mac, Platform::Mac), None, None).unwrap();
        tick_all(&mut preview);
        apply::apply_in(&back.config, &back.data, &preview).expect("applies on windows");
    });
    assert_eq!(travelling(&back.text().unwrap(), Platform::Windows), travelling(fixtures::WINDOWS, Platform::Windows));
}

#[test]
fn the_same_file_applied_twice_in_a_row_is_the_same_as_once() {
    let place = Place::new(Some(THEIRS));
    let doc = doc_text(INCOMING, "mac");
    let mut first = Preview::build(&doc, place.text().as_deref(), None).unwrap();
    tick_all(&mut first);
    apply::apply_in(&place.config, &place.data, &first).expect("applies");
    let once = place.text().unwrap();
    let again = Preview::build(&doc, place.text().as_deref(), None).unwrap();
    assert!(again.rows.is_empty(), "everything that the file says is there: {:?}", again.rows.iter().map(|row| &row.title).collect::<Vec<_>>());
    assert_eq!(apply::apply_in(&place.config, &place.data, &again), Err(Fault::Nothing));
    assert_eq!(place.text().unwrap(), once);
}
