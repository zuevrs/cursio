//! A file of a Mac that is brought to Windows with a mix in it: a font that this PC does not have, a family in another case, a key that Windows keeps, a key that two rows want and a key that the person's own
//! file has. The preview sorts them before anything is written; the person corrects what is ticked, or gives it up, and what is written is what the ticked rows said while the rest of the file stays. Every
//! font, key and number here is made up for the test, the PC is the one that `as_a_pc` makes, and the files are in a folder of the test's own: nothing is registered, installed or run.

use super::Platform;
use super::allow::Section;
use super::apply;
use super::fixtures_tests::{Place, doc_text};
use super::keys::Portable;
use super::preview::{Preview, Row, What};
use crate::config_edit::{Change, Setting};
use crate::keymap::chord::Chord;
use crate::testkit::pc_keys::as_a_pc;
use toml::Value;

/// What a person on a Mac hands over, with one of each thing that a PC has to look at: a font that a PC lacks, Command and Control that are one key on Windows (the Command one is Next tab's, the Control one is
/// Previous tab's), keys that Windows keeps or that AltGr types, a key that the PC's own file has, and a key that the PC has already.
const FROM_A_MAC: &str = r#"[appearance]
ui_scale = 110

[terminal]
font_family = "SF Mono"
font_size = 13.5

[keys]
next-tab = ["primary-shift-y"]
previous-tab = ["control-shift-y"]
split-right = ["alt-shift-y"]
find = ["alt-f4"]
copy = ["primary-alt-q"]
find-next = ["primary-control-g"]
toggle-activity = ["alt-j"]
find-previous = ["alt-shift-g"]
"#;

/// The settings file of the person on the PC: valid, with words of their own, and with two keys that the file above does not mention.
const THIS_PC: &str = r#"# my own words
theme = "auto"
ui_scale = 100

[font]
family = "Cascadia Code"
size = 12

[keys]
# my tab keys
tab-2 = ["alt-j"]
next-pane = ["alt-k"]
"#;

/// The families that the PC has.
fn fonts() -> Vec<String> {
    ["Cascadia Code", "Cascadia Mono", "Consolas", "Segoe UI"].map(String::from).to_vec()
}

/// The place of the row for a setting (by the name the file gives it) or a command (by its id).
fn index_of(preview: &Preview, id: &str) -> usize {
    preview
        .rows
        .iter()
        .position(|row| match &row.what {
            What::Setting { field, .. } => field.id == id,
            What::Keys { command, .. } => command.id == id,
        })
        .unwrap_or_else(|| panic!("no row {id}: {:?}", preview.rows.iter().map(|row| &row.title).collect::<Vec<_>>()))
}

fn row_of<'a>(preview: &'a Preview, id: &str) -> &'a Row {
    &preview.rows[index_of(preview, id)]
}

/// The ids of the rows that are ticked, in the order of their names.
fn ticked_ids(preview: &Preview) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = preview
        .selected()
        .map(|row| match &row.what {
            What::Setting { field, .. } => field.id,
            What::Keys { command, .. } => command.id,
        })
        .collect();
    ids.sort_unstable();
    ids
}

/// The keys that the preview would write for a command, or none when it writes nothing for it.
fn keys_written(preview: &Preview, id: &str) -> Option<Vec<Chord>> {
    preview.changes().into_iter().find_map(|change| match change {
        Change::Set { table: "keys", key, value: Setting::List(words) } if key == id => Some(words.iter().filter_map(|word| Chord::parse(word)).collect()),
        _ => None,
    })
}

/// A list of the keys that a test names.
fn keys(words: &[&str]) -> Vec<Chord> {
    words.iter().map(|word| Chord::parse(word).expect("a key")).collect()
}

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

/// What the file says is wrong with its keys, a line each.
fn problems(text: &str) -> Vec<String> {
    let (config, _) = crate::config::Config::parse_keeping_the_good_keys(text).expect("the file reads");
    crate::keymap::edit::problems(&config.keys)
}

#[test]
fn a_mixed_file_of_a_mac_is_sorted_by_what_a_pc_can_take() {
    as_a_pc(|| {
        let installed = fonts();
        let preview = Preview::build(&doc_text(FROM_A_MAC, "mac"), Some(THIS_PC), Some(installed.as_slice())).expect("builds");
        assert_eq!((preview.from, preview.here), (Platform::Mac, Platform::Windows));
        assert_eq!(preview.same, 1, "Find previous is Alt+Shift+G on a PC already: counted, and not a row");

        // A font that the PC does not have is said, is not ticked for the person, and is theirs to tick.
        let font = row_of(&preview, "font_family");
        assert!(!font.ticked && font.can_tick() && font.blocked.is_none());
        assert!(font.notes.iter().any(|note| note.contains("SF Mono")), "{:?}", font.notes);
        assert_eq!((font.now.as_str(), font.next.as_str()), ("Cascadia Code", "SF Mono"));
        // What has nothing in the way is ticked.
        assert!(row_of(&preview, "ui_scale").ticked && row_of(&preview, "font_size").ticked);

        // Keys that Windows keeps, that AltGr types, and that need Control twice cannot be ticked, and each says why.
        let why = |id: &str| row_of(&preview, id).blocked.clone().unwrap_or_default();
        assert!(why("find").contains("Alt+F4"), "{}", why("find"));
        assert!(why("copy").contains("cannot be used"), "{}", why("copy"));
        assert!(why("find-next").contains("twice"), "{}", why("find-next"));
        for id in ["find", "copy", "find-next"] {
            assert!(!row_of(&preview, id).ticked && !row_of(&preview, id).can_tick(), "{id}");
        }

        // Command and Control of the Mac are one key here: the one that came by changing Command is not ticked for the person, and says whose key it meets.
        let next = row_of(&preview, "next-tab");
        assert!(!next.ticked && next.can_tick() && next.blocked.is_none());
        assert!(next.notes.iter().any(|note| note.contains("Command on a Mac is Control here")), "{:?}", next.notes);
        assert_eq!(next.meets, ["Previous tab"]);
        let previous = row_of(&preview, "previous-tab");
        assert!(previous.ticked && previous.meets.is_empty() && !previous.notes.iter().any(|note| note.contains("is Control here")), "{:?} {:?}", previous.notes, previous.meets);

        // A key that the PC's own file gives another command is not taken from it.
        let activity = row_of(&preview, "toggle-activity");
        assert!(!activity.ticked && activity.can_tick());
        assert_eq!(activity.meets, ["Go to tab 2"]);
        assert!(row_of(&preview, "split-right").ticked && row_of(&preview, "split-right").meets.is_empty());

        assert_eq!(ticked_ids(&preview), ["font_size", "previous-tab", "split-right", "ui_scale"]);
    });
}

#[test]
fn keys_that_windows_keeps_are_not_offered_when_they_only_come_by_changing_command_for_control() {
    as_a_pc(|| {
        let doc = doc_text("[keys]\nnext-tab = [\"primary-escape\"]\nprevious-tab = [\"primary-shift-escape\"]\nfind = [\"alt-space\"]\nnext-pane = [\"primary-alt-tab\"]\n", "mac");
        let preview = Preview::build(&doc, None, None).expect("builds");
        let why = |id: &str| row_of(&preview, id).blocked.clone().unwrap_or_default();
        assert!(why("next-tab").contains("Ctrl+Esc"), "{}", why("next-tab"));
        assert!(why("previous-tab").contains("Ctrl+Shift+Esc"), "{}", why("previous-tab"));
        assert!(why("find").contains("Alt+Space"), "{}", why("find"));
        assert!(why("next-pane").contains("Alt+Tab"), "{}", why("next-pane"));
        assert_eq!(preview.ticked(), 0);
        assert!(preview.changes().is_empty());
    });
}

#[test]
fn a_font_is_either_one_that_the_pc_lacks_or_one_in_another_case_that_it_has() {
    as_a_pc(|| {
        let installed = fonts();
        let said = |family: &str| {
            let doc = doc_text(&format!("[terminal]\nfont_family = \"{family}\"\n"), "mac");
            let preview = Preview::build(&doc, Some(THIS_PC), Some(installed.as_slice())).expect("builds");
            let font = row_of(&preview, "font_family");
            (font.ticked, font.blocked.is_none() && font.can_tick(), font.notes.clone())
        };
        for lacking in ["SF Mono", "Menlo", "Cascadia Mon", "Cascadia Mono Light"] {
            let (ticked, may_tick, notes) = said(lacking);
            assert!(!ticked && may_tick && notes.iter().any(|note| note.contains(lacking)), "{lacking}: {notes:?}");
        }
        for there in ["Cascadia Mono", "cascadia mono", "CASCADIA MONO", "segoe ui", "Consolas"] {
            let (ticked, may_tick, notes) = said(there);
            assert!(ticked && may_tick && notes.is_empty(), "{there}: {notes:?}");
        }
    });
}

#[test]
fn a_family_in_another_case_is_written_as_its_row_said_and_a_second_look_finds_nothing_left() {
    as_a_pc(|| {
        let place = Place::new(Some(THIS_PC));
        let installed = fonts();
        let doc = doc_text("[terminal]\nfont_family = \"cascadia mono\"\n", "mac");
        let preview = Preview::build(&doc, place.text().as_deref(), Some(installed.as_slice())).expect("builds");
        assert_eq!(preview.ticked(), 1, "the family is one that the PC has, in another case");
        let said = row_of(&preview, "font_family").next.clone();
        apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        let now = place.text().expect("the file is there");
        assert_eq!(at(&now, "font", "family"), Some(Value::String(said)), "what is written is what the row said");
        let again = Preview::build(&doc, Some(now.as_str()), Some(installed.as_slice())).expect("builds");
        assert!(again.rows.is_empty() && again.same == 1, "{:?}", again.rows.iter().map(|row| (&row.title, &row.now, &row.next)).collect::<Vec<_>>());
    });
}

#[test]
fn the_choice_is_corrected_after_the_first_preview_and_only_a_row_that_can_be_has_a_tick() {
    as_a_pc(|| {
        let installed = fonts();
        let mut preview = Preview::build(&doc_text(FROM_A_MAC, "mac"), Some(THIS_PC), Some(installed.as_slice())).expect("builds");
        assert_eq!(ticked_ids(&preview), ["font_size", "previous-tab", "split-right", "ui_scale"]);

        // A tick on what Windows keeps, or on a key that has an owner, is not given.
        for id in ["find", "copy", "find-next", "toggle-activity"] {
            let at = index_of(&preview, id);
            preview.toggle(at);
            assert!(!preview.rows[at].ticked, "{id}");
        }
        // The person wants Next tab to have the key: Previous tab has it, so it is let go first, and then the key is Next tab's and not Previous tab's.
        let (next, previous) = (index_of(&preview, "next-tab"), index_of(&preview, "previous-tab"));
        preview.toggle(next);
        assert!(!preview.rows[next].ticked && preview.rows[next].meets == ["Previous tab"]);
        preview.toggle(previous);
        assert!(!preview.rows[previous].ticked && preview.rows[next].meets.is_empty());
        preview.toggle(next);
        assert!(preview.rows[next].ticked);
        assert_eq!(preview.rows[previous].meets, ["Next tab"]);
        preview.toggle(previous);
        assert!(!preview.rows[previous].ticked, "the key is Next tab's now");
        assert_eq!(keys_written(&preview, "next-tab"), Some(keys(&["ctrl-shift-y"])));
        assert_eq!(keys_written(&preview, "previous-tab"), None);

        // Every key that can be ticked in one press is: not the ones that Windows keeps, not the one that is taken, not the one that has an owner.
        preview.set_section(Section::Keys, true);
        assert_eq!(ticked_ids(&preview), ["font_size", "next-tab", "split-right", "ui_scale"]);

        // The font is the person's to tick, and what is written for it is what the file says; unticked again, it is not written.
        let font = index_of(&preview, "font_family");
        preview.toggle(font);
        assert!(preview.rows[font].ticked && format!("{:?}", preview.changes()).contains("SF Mono"));
        preview.toggle(font);
        assert!(!format!("{:?}", preview.changes()).contains("SF Mono"));

        // All the keys cleared leaves the settings that were ticked, and no key.
        preview.set_section(Section::Keys, false);
        assert_eq!(ticked_ids(&preview), ["font_size", "ui_scale"]);
        assert!(["next-tab", "split-right"].iter().all(|id| keys_written(&preview, id).is_none()));
    });
}

#[test]
fn a_key_that_another_row_lets_go_of_is_free_until_that_row_is_unticked() {
    as_a_pc(|| {
        // The person's own file has Alt+J for Next pane; the file moves Next pane to Alt+K and gives Alt+J to Show agents only.
        let doc = doc_text("[keys]\nnext-pane = [\"alt-k\"]\ntoggle-activity = [\"alt-j\"]\n", "mac");
        let mut preview = Preview::build(&doc, Some("[keys]\nnext-pane = [\"alt-j\"]\n"), None).expect("builds");
        assert!(preview.rows.iter().all(|row| row.ticked && row.meets.is_empty()), "a key on its way out is free: {:?}", preview.rows);
        let (pane, activity) = (index_of(&preview, "next-pane"), index_of(&preview, "toggle-activity"));

        // Next pane is unticked: it keeps Alt+J, so Show agents only cannot have it and says who does.
        preview.toggle(pane);
        assert!(!preview.rows[pane].ticked && !preview.rows[activity].ticked);
        assert_eq!(preview.rows[activity].meets, ["Next pane"]);
        assert!(preview.changes().is_empty());
        // Next pane is ticked again: the key is free, and the tick of Show agents only is the person's to give.
        preview.toggle(pane);
        assert!(preview.rows[pane].ticked && !preview.rows[activity].ticked && preview.rows[activity].meets.is_empty());
        preview.toggle(activity);
        assert_eq!(ticked_ids(&preview), ["next-pane", "toggle-activity"]);
    });
}

#[test]
fn two_new_bindings_for_one_key_leave_neither_of_them_and_each_says_who_else_wants_it() {
    as_a_pc(|| {
        let doc = doc_text("[keys]\nsplit-right = [\"alt-shift-y\"]\nsplit-down = [\"alt-shift-y\"]\n", "windows");
        let mut preview = Preview::build(&doc, None, None).expect("builds");
        let (right, down) = (index_of(&preview, "split-right"), index_of(&preview, "split-down"));
        assert_eq!(preview.ticked(), 0, "{:?}", preview.rows.iter().map(|row| (&row.title, row.ticked, &row.meets)).collect::<Vec<_>>());
        assert_eq!(preview.rows[right].meets, [preview.rows[down].title.as_str()]);
        assert_eq!(preview.rows[down].meets, [preview.rows[right].title.as_str()]);
        assert!(keys_written(&preview, "split-right").is_none() && keys_written(&preview, "split-down").is_none(), "a key that is no one's yet is not written");

        // A tick on one of them gives it the key, and the other says so; a tick on the other is not given while the first has the key, and when the first lets go, it is the first that is told.
        preview.toggle(right);
        assert!(preview.rows[right].ticked && !preview.rows[down].ticked);
        assert_eq!(preview.rows[down].meets, [preview.rows[right].title.as_str()]);
        preview.toggle(down);
        assert!(!preview.rows[down].ticked && preview.rows[right].ticked);
        preview.toggle(right);
        preview.toggle(down);
        assert!(preview.rows[down].ticked && !preview.rows[right].ticked);
        assert_eq!(preview.rows[right].meets, [preview.rows[down].title.as_str()]);
        let written: Vec<Vec<Chord>> = ["split-right", "split-down"].iter().filter_map(|id| keys_written(&preview, id)).collect();
        assert_eq!(written, [keys(&["alt-shift-y"])], "the key is written for one command only");
    });
}

#[test]
fn command_and_control_of_a_mac_that_come_to_one_key_are_one_key_on_windows() {
    as_a_pc(|| {
        // The file says two words, and on Windows they are one key: Command and Control of a Mac are both the Control key there.
        let (command, control) = (Portable::parse("primary-shift-y").expect("a key"), Portable::parse("control-shift-y").expect("a key"));
        assert_ne!(command, control);
        assert_eq!(command.on(Platform::Windows), control.on(Platform::Windows));
        assert!(command.moves_a_modifier(Platform::Mac, Platform::Windows) && !control.moves_a_modifier(Platform::Mac, Platform::Windows));

        // Whichever comes first, the key is said once, in the place of the first, and the row is the one of a key that came by changing Command for Control.
        let cases: [(&str, &str, &[&str]); 3] = [
            (r#"["primary-shift-y", "control-shift-y"]"#, "Ctrl+Shift+Y", &["ctrl-shift-y"]),
            (r#"["control-shift-y", "primary-shift-y"]"#, "Ctrl+Shift+Y", &["ctrl-shift-y"]),
            (r#"["control-shift-y", "alt-shift-y", "primary-shift-y"]"#, "Ctrl+Shift+Y, Alt+Shift+Y", &["ctrl-shift-y", "alt-shift-y"]),
        ];
        for (words, said, written) in cases {
            let doc = doc_text(&format!("[keys]\nnext-tab = {words}\n"), "mac");
            let mut preview = Preview::build(&doc, None, None).expect("builds");
            let next = row_of(&preview, "next-tab");
            assert_eq!(next.next, said, "the key is said once: {words}");
            assert!(!next.ticked && next.blocked.is_none(), "{words}");
            assert!(next.notes.iter().any(|note| note.contains("Command on a Mac is Control here")), "{words}: {:?}", next.notes);
            let next = index_of(&preview, "next-tab");
            preview.toggle(next);
            assert!(preview.rows[next].ticked, "{words}");
            assert_eq!(keys_written(&preview, "next-tab"), Some(keys(written)), "{words}");
        }

        // What it comes to is what the person has, said once: nothing changes, and nothing is offered.
        let doc = doc_text("[keys]\nnext-tab = [\"primary-shift-y\", \"control-shift-y\"]\n", "mac");
        let preview = Preview::build(&doc, Some("[keys]\nnext-tab = [\"ctrl-shift-y\"]\n"), None).expect("builds");
        assert!(preview.rows.is_empty(), "{:?}", preview.rows.iter().map(|row| (&row.title, &row.now, &row.next)).collect::<Vec<_>>());
        assert_eq!(preview.same, 1);

        // And in the file that is written the key is there once.
        let place = Place::new(Some("# mine\n"));
        let mut preview = Preview::build(&doc, place.text().as_deref(), None).expect("builds");
        let next = index_of(&preview, "next-tab");
        preview.toggle(next);
        apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        let now = place.text().expect("the file is there");
        assert_eq!(chords(&now, "next-tab"), keys(&["ctrl-shift-y"]));
        assert!(matches!(at(&now, "keys", "next-tab"), Some(Value::Array(list)) if list.len() == 1), "{now}");
    });
}

#[test]
fn a_preview_that_is_given_up_has_written_nothing_and_the_next_one_starts_from_the_file() {
    as_a_pc(|| {
        let place = Place::new(Some(THIS_PC));
        let installed = fonts();
        let doc = doc_text(FROM_A_MAC, "mac");
        let mut preview = Preview::build(&doc, place.text().as_deref(), Some(installed.as_slice())).expect("builds");
        let first = ticked_ids(&preview);
        preview.set_section(Section::Keys, false);
        let next = index_of(&preview, "next-tab");
        preview.toggle(next);
        assert!(!preview.changes().is_empty());
        // The sheet is put away without Apply: what was ticked or corrected is dropped with it.
        drop(preview);
        assert_eq!(place.text().as_deref(), Some(THIS_PC), "nothing was written");
        assert!(!apply::has_undo(&place.data), "and there is nothing to take back");

        let again = Preview::build(&doc, place.text().as_deref(), Some(installed.as_slice())).expect("builds");
        assert_eq!(ticked_ids(&again), first, "a new preview is made from the file as it is, with the ticks it starts with");
    });
}

#[test]
fn importing_only_the_valid_choices_writes_what_the_preview_said_and_keeps_the_rest_of_the_file() {
    as_a_pc(|| {
        let place = Place::new(Some(THIS_PC));
        let installed = fonts();
        let doc = doc_text(FROM_A_MAC, "mac");
        let mut preview = Preview::build(&doc, place.text().as_deref(), Some(installed.as_slice())).expect("builds");
        // The first look is corrected: Next tab has the key, and not Previous tab; the font that the PC lacks is left.
        let (next, previous) = (index_of(&preview, "next-tab"), index_of(&preview, "previous-tab"));
        preview.toggle(previous);
        preview.toggle(next);
        preview.set_section(Section::Keys, true);
        assert_eq!(ticked_ids(&preview), ["font_size", "next-tab", "split-right", "ui_scale"]);
        let said: Vec<(String, String)> = preview.selected().map(|row| (row.title.clone(), row.next.clone())).collect();
        let left: Vec<(String, String)> = preview.rows.iter().filter(|row| !row.ticked).map(|row| (row.title.clone(), row.next.clone())).collect();
        assert_eq!(said.len(), 4);
        assert_eq!(left.len(), 6);

        let applied = apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        assert_eq!(applied.rows, said.len());
        let now = place.text().expect("the file is there");

        // What was ticked is written as the preview said it.
        assert_eq!(at(&now, "", "ui_scale"), Some(Value::Integer(110)));
        assert_eq!(at(&now, "font", "size"), Some(Value::Float(13.5)));
        assert_eq!(chords(&now, "next-tab"), keys(&["ctrl-shift-y"]));
        assert_eq!(chords(&now, "split-right"), keys(&["alt-shift-y"]));
        assert_eq!(keys_written(&preview, "next-tab"), Some(keys(&["ctrl-shift-y"])));
        // What was not ticked is not: the font that the PC lacks, the keys that Windows keeps, the key of Tab 2 and the one that Next tab took.
        assert_eq!(at(&now, "font", "family"), Some(Value::String("Cascadia Code".into())));
        for id in ["previous-tab", "find", "copy", "find-next", "toggle-activity", "find-previous"] {
            assert_eq!(at(&now, "keys", id), None, "{id}");
        }
        // What was the person's own and was not in the choice is as they left it, with their words.
        assert_eq!(chords(&now, "tab-2"), keys(&["alt-j"]));
        assert_eq!(chords(&now, "next-pane"), keys(&["alt-k"]));
        assert_eq!(at(&now, "", "theme"), Some(Value::String("auto".into())));
        for kept in ["# my own words", "# my tab keys"] {
            assert!(now.contains(kept), "{kept} was lost:\n{now}");
        }
        // The file is as clean as it was: the import made no pair of commands that share a key.
        let before = problems(THIS_PC);
        let after = problems(&now);
        assert!(after.iter().all(|line| before.contains(line)), "the import left a problem in the file: {after:?}");

        // The same file previewed against what was written: what was ticked is the person's now, and what was left is said as it was.
        let again = Preview::build(&doc, Some(now.as_str()), Some(installed.as_slice())).expect("builds");
        assert_eq!(again.same, preview.same + said.len());
        let rows: Vec<(String, String)> = again.rows.iter().map(|row| (row.title.clone(), row.next.clone())).collect();
        assert_eq!(rows, left);
    });
}
