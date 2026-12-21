//! What a file would change, shown before anything is written: the differences, what is in the way, and what a tick may and may not do.

use super::allow::{Section, Why};
use super::preview::{Preview, What};
use super::fixtures_tests::{self as fixtures, doc_of, doc_text};
use super::Platform;
use crate::testkit::pc_keys::as_a_pc;

fn row<'a>(preview: &'a Preview, title: &str) -> &'a super::preview::Row {
    preview.rows.iter().find(|row| row.title == title).unwrap_or_else(|| panic!("no row {title}: {:?}", preview.rows.iter().map(|row| &row.title).collect::<Vec<_>>()))
}

#[test]
fn a_computer_with_no_settings_file_is_offered_every_value_of_the_file() {
    let doc = doc_of(fixtures::MAC, Platform::Mac);
    let preview = Preview::build(&doc, None, None).expect("a missing file is an untouched one");
    assert_eq!(preview.from, Platform::Mac);
    assert_eq!(preview.here, Platform::Mac);
    let settings = preview.rows.iter().filter(|row| matches!(row.what, What::Setting { .. })).count();
    assert_eq!(settings, doc.values.len(), "each value of the file is a row: none of them is the default");
    assert!(preview.rows.iter().all(|row| row.now != row.next), "a row that changes nothing is not a row");
    assert!(preview.rows.iter().all(|row| row.ticked && row.blocked.is_none() && row.meets.is_empty()), "{:?}", preview.rows.iter().filter(|row| !row.ticked).collect::<Vec<_>>());
    let theme = row(&preview, "Theme");
    assert_eq!((theme.now.as_str(), theme.next.as_str()), ("Default", "Nord"));
    let size = row(&preview, "Interface size");
    assert_eq!(size.next, "110%");
}

#[test]
fn what_the_computer_has_already_is_counted_and_not_listed() {
    let doc = doc_of(fixtures::MAC, Platform::Mac);
    // The person's own file, read on the computer it came from: every value is theirs already, in the window's words and not as they wrote them (`Nord`).
    let preview = Preview::build(&doc, Some(fixtures::MAC), None).expect("builds");
    assert!(preview.rows.is_empty(), "{:?}", preview.rows.iter().map(|row| (&row.title, &row.now, &row.next)).collect::<Vec<_>>());
    assert_eq!(preview.same, doc.values.len() + doc.keys.len());
    assert_eq!(preview.ticked(), 0);
    assert!(preview.changes().is_empty());
}

#[test]
fn a_value_that_differs_says_what_it_is_now_and_what_it_would_be() {
    let doc = doc_text("[terminal]\nfont_size = 13.5\ncursor_shape = \"bar\"\nscrollback = 20000\ncopy_on_select = true\n", "mac");
    let preview = Preview::build(&doc, Some("[font]\nsize = 14\n[terminal]\ncursor_shape = \"block\"\nscrollback = 20000\n"), None).unwrap();
    let size = row(&preview, "Font size");
    assert_eq!((size.now.as_str(), size.next.as_str()), ("14", "13.5"));
    let cursor = row(&preview, "Cursor");
    assert_eq!((cursor.now.as_str(), cursor.next.as_str()), ("Block", "Bar"));
    let copy = row(&preview, "Copy on select");
    assert_eq!((copy.now.as_str(), copy.next.as_str()), ("Default", "On"));
    assert_eq!(preview.same, 1, "the scrollback is the same");
    assert_eq!(preview.rows.len(), 3);
}

#[test]
fn a_font_that_this_computer_does_not_have_is_said_and_not_ticked_for_the_person() {
    let doc = doc_text("[terminal]\nfont_family = \"JetBrains Mono\"\n", "mac");
    let missing = Preview::build(&doc, None, Some(&["Menlo".to_string(), "Monaco".to_string()])).unwrap();
    let font = row(&missing, "Font");
    assert!(!font.ticked && font.blocked.is_none() && font.can_tick());
    assert!(font.notes.iter().any(|note| note.contains("JetBrains Mono")), "{:?}", font.notes);
    let there = Preview::build(&doc, None, Some(&["jetbrains mono".to_string()])).unwrap();
    let font = row(&there, "Font");
    assert!(font.ticked && font.notes.is_empty(), "the system's own spelling of the name counts: {:?}", font.notes);
    // Where it is not known which fonts there are, nothing is claimed.
    let unknown = Preview::build(&doc, None, None).unwrap();
    assert!(row(&unknown, "Font").ticked);
}

#[test]
fn keys_of_a_mac_come_to_windows_by_the_key_that_has_the_commands_and_are_not_ticked_for_the_person() {
    let doc = doc_of(fixtures::MAC, Platform::Mac);
    as_a_pc(|| {
        let preview = Preview::build(&doc, None, None).unwrap();
        assert_eq!((preview.from, preview.here), (Platform::Mac, Platform::Windows));
        let next = row(&preview, "Next tab");
        assert!(next.next.contains("Ctrl+Shift+Y"), "{}", next.next);
        assert!(!next.ticked && next.blocked.is_none());
        assert!(next.notes.iter().any(|note| note.contains("Command on a Mac is Control here") && note.contains("\u{2318}")), "{:?}", next.notes);
        // A key with no Command in it is the same key on both: it moves nothing, and it is ticked.
        let split = row(&preview, "Split right");
        assert!(split.next.contains("Alt+Shift+Y") && split.ticked && split.notes.is_empty(), "{:?}", split.notes);
        // The settings are the same on both computers, and are ticked.
        assert!(row(&preview, "Font size").ticked && row(&preview, "Theme").ticked);
        // What the person ticks is what is written: only after they look.
        let mut preview = preview;
        preview.toggle(preview.rows.iter().position(|row| row.title == "Next tab").unwrap());
        assert!(row(&preview, "Next tab").ticked);
    });
}

#[test]
fn keys_of_windows_come_to_a_mac_by_command_and_are_not_ticked_for_the_person() {
    let doc = doc_of(fixtures::WINDOWS, Platform::Windows);
    let preview = Preview::build(&doc, None, None).unwrap();
    assert_eq!((preview.from, preview.here), (Platform::Windows, Platform::Mac));
    let next = row(&preview, "Next tab");
    assert!(next.next.contains("\u{2318}"), "{}", next.next);
    assert!(!next.ticked);
    assert!(next.notes.iter().any(|note| note.contains("Control on Windows is Command here")), "{:?}", next.notes);
    // A key that has no Control or Command in it is the same key on both, and moves nothing.
    let find = row(&preview, "Find next");
    assert!(find.ticked && !find.notes.iter().any(|note| note.contains("Control on Windows")), "{:?}", find.notes);
}

/// A shell or an editor in a pane is given Control with a letter, so the window taking it from them is said when a file brings one.
#[test]
fn a_control_key_that_a_program_in_a_pane_uses_is_said_when_it_comes_to_windows() {
    let doc = doc_text("[keys]\nfind = [\"primary-d\"]\n", "mac");
    as_a_pc(|| {
        let preview = Preview::build(&doc, None, None).unwrap();
        let find = row(&preview, "Find");
        assert!(find.next.contains("Ctrl+D"), "{}", find.next);
        assert!(find.notes.iter().any(|note| note.contains("a shell or an editor in a pane uses")), "{:?}", find.notes);
        assert!(!find.ticked, "it comes by changing which key is pressed, so it is the person's to tick");
    });
}

#[test]
fn a_file_between_two_of_the_same_kind_of_computer_is_ticked_and_moves_nothing() {
    let doc = doc_text("[keys]\nnext-tab = [\"alt-shift-y\"]\nfind-next = [\"primary-g\"]\n", "mac");
    let preview = Preview::build(&doc, None, None).unwrap();
    assert_eq!(preview.same, 1, "Command-G is what Find next has on a Mac already");
    assert!(!preview.rows.is_empty() && preview.rows.iter().all(|row| row.ticked && !row.notes.iter().any(|note| note.contains("is Control here"))), "{:?}", preview.rows);
    as_a_pc(|| {
        let doc = doc_text("[keys]\nnext-tab = [\"alt-shift-y\"]\nfind-next = [\"primary-shift-g\"]\n", "windows");
        let preview = Preview::build(&doc, None, None).unwrap();
        assert_eq!(preview.same, 1, "Control-Shift-G is what Find next has on Windows already");
        assert!(!preview.rows.is_empty() && preview.rows.iter().all(|row| row.ticked), "{:?}", preview.rows.iter().map(|row| (&row.title, &row.notes, &row.blocked)).collect::<Vec<_>>());
    });
}

#[test]
fn a_key_that_the_system_keeps_cannot_be_ticked_and_says_why() {
    as_a_pc(|| {
        let doc = doc_text("[keys]\nnext-tab = [\"alt-tab\"]\nprevious-tab = [\"alt-f4\"]\nfind = [\"f\"]\ncopy = [\"primary-alt-q\"]\nfind-next = [\"primary-control-g\"]\nnext-pane = [\"alt-shift-space\"]\n", "windows");
        let preview = Preview::build(&doc, None, None).unwrap();
        let why = |title: &str| row(&preview, title).blocked.clone();
        assert!(why("Next tab").unwrap().contains("Alt+Tab"), "{:?}", why("Next tab"));
        assert!(why("Previous tab").unwrap().contains("Alt+F4"));
        assert!(why("Find").unwrap().contains("plain key"));
        assert!(why("Copy").unwrap().contains("cannot be used"), "the AltGr key types: {:?}", why("Copy"));
        assert!(why("Find next").unwrap().contains("twice"), "two Controls are one on a PC");
        assert_eq!(why("Next pane"), None, "Alt+Shift+Space is not kept");
        for title in ["Next tab", "Previous tab", "Find", "Copy", "Find next"] {
            let blocked = row(&preview, title);
            assert!(!blocked.ticked && !blocked.can_tick());
        }
        let mut preview = preview;
        let at = preview.rows.iter().position(|row| row.title == "Next tab").unwrap();
        preview.toggle(at);
        assert!(!preview.rows[at].ticked, "a tick on a key that Windows keeps is not given");
        preview.set_section(Section::Keys, true);
        assert_eq!(preview.ticked(), 1, "only the key that can be ticked is");
    });
}

#[test]
fn a_key_that_macos_keeps_is_said_and_left_to_the_person() {
    let doc = doc_text("[keys]\nfind = [\"primary-space\"]\n", "mac");
    let preview = Preview::build(&doc, None, None).unwrap();
    let find = row(&preview, "Find");
    assert!(find.notes.iter().any(|note| note.contains("macOS keeps")), "{:?}", find.notes);
    assert!(find.ticked && find.blocked.is_none(), "the page does not refuse it either: a person may have turned that shortcut off");
}

#[test]
fn a_key_that_another_command_has_is_not_given_and_the_command_is_named() {
    // The destination's own file gives `Previous tab` the key that the file gives `Next tab`.
    let dest = "[keys]\nprevious-tab = [\"cmd-alt-j\"]\n";
    let doc = doc_text("[keys]\nnext-tab = [\"primary-alt-j\"]\n", "mac");
    let mut preview = Preview::build(&doc, Some(dest), None).unwrap();
    let next = row(&preview, "Next tab");
    assert_eq!(next.meets, ["Previous tab"]);
    assert!(!next.ticked);
    let at = preview.rows.iter().position(|row| row.title == "Next tab").unwrap();
    preview.toggle(at);
    assert!(!preview.rows[at].ticked, "a tick that would give a key that has an owner is not given");
    preview.set_section(Section::Keys, true);
    assert_eq!(preview.ticked(), 0);
    assert!(preview.changes().is_empty());
}

#[test]
fn two_commands_may_swap_their_keys_and_two_may_not_want_the_same_one() {
    let dest = "[keys]\nnext-tab = [\"cmd-alt-j\"]\nprevious-tab = [\"cmd-alt-k\"]\n";
    let swap = doc_text("[keys]\nnext-tab = [\"primary-alt-k\"]\nprevious-tab = [\"primary-alt-j\"]\n", "mac");
    let preview = Preview::build(&swap, Some(dest), None).unwrap();
    assert!(preview.rows.iter().all(|row| row.ticked && row.meets.is_empty()), "a key that is on its way out is free: {:?}", preview.rows);

    let both = doc_text("[keys]\nfind-next = [\"primary-alt-l\"]\ngo-back = [\"primary-alt-l\"]\n", "mac");
    let mut preview = Preview::build(&both, None, None).unwrap();
    let state = |preview: &Preview| (row(preview, "Find next").ticked, row(preview, "Back").ticked, row(preview, "Find next").meets.clone(), row(preview, "Back").meets.clone());
    // Neither is given the key at the first look, as neither is by a press on the whole part: each says who else wants it, and the place of a row in the file or in the window decides nothing.
    assert_eq!(state(&preview), (false, false, vec!["Back".to_string()], vec!["Find next".to_string()]));
    assert_eq!(preview.ticked(), 0);
    assert!(preview.changes().is_empty(), "a key that is no one's yet is not written");
    let find_next = preview.rows.iter().position(|row| row.title == "Find next").unwrap();
    let back = preview.rows.iter().position(|row| row.title == "Back").unwrap();
    // The person gives the key to one of them: it is theirs, and the other says so.
    preview.toggle(find_next);
    assert_eq!(state(&preview), (true, false, vec![], vec!["Find next".to_string()]));
    preview.toggle(back);
    assert!(!preview.rows[back].ticked, "the key is taken: the tick is not given");
    // The key is free again when the one that has it lets go, and then it is the person's to give to the other.
    preview.toggle(find_next);
    assert_eq!(state(&preview), (false, false, vec![], vec![]));
    preview.toggle(back);
    assert!(preview.rows[back].ticked && preview.rows[back].meets.is_empty(), "once the other lets go, the key is free");
    assert!(!preview.rows[find_next].ticked && preview.rows[find_next].meets == ["Back"]);
}

/// What each row says of itself at a look: its title, whether it is ticked, and the commands that are in its way.
fn looks(preview: &Preview) -> Vec<(String, bool, Vec<String>)> {
    preview.rows.iter().map(|row| (row.title.clone(), row.ticked, row.meets.clone())).collect()
}

#[test]
fn the_first_look_says_of_two_rows_for_one_key_what_a_press_on_the_part_says() {
    as_a_pc(|| {
        // Every file is a Windows file on a PC, so no key comes by changing a modifier and every row comes ticked until it meets a key.
        let cases = [
            // Two commands on one key, and a third on a key of its own.
            ("[keys]\nsplit-right = [\"alt-shift-y\"]\nsplit-down = [\"alt-shift-y\"]\nnext-pane = [\"alt-m\"]\n", None),
            // Command and Control are one key on a PC.
            ("[keys]\nnext-tab = [\"primary-shift-y\"]\nprevious-tab = [\"control-shift-y\"]\n", None),
            // Two commands on a key that this computer's file has for a third.
            ("[keys]\nsplit-right = [\"alt-j\"]\ntoggle-activity = [\"alt-j\"]\n", Some("[keys]\ntab-2 = [\"alt-j\"]\n")),
            // Two commands that swap their keys are in no one's way.
            ("[keys]\nnext-pane = [\"alt-k\"]\ntoggle-activity = [\"alt-j\"]\n", Some("[keys]\nnext-pane = [\"alt-j\"]\n")),
        ];
        let split = cases[0].0;
        for (file, dest) in cases {
            let opening = Preview::build(&doc_text(file, "windows"), dest, None).expect("builds");
            let mut pressed = opening.clone();
            pressed.set_section(Section::Keys, true);
            assert_eq!(looks(&pressed), looks(&opening), "a press on the part changes nothing of the first look: {file}");
            let mut cleared = opening.clone();
            cleared.set_section(Section::Keys, false);
            cleared.set_section(Section::Keys, true);
            assert_eq!(looks(&cleared), looks(&opening), "and clearing the part before the press makes no difference: {file}");
        }

        let opening = Preview::build(&doc_text(split, "windows"), None, None).expect("builds");
        let expected: [(&str, bool, &[&str]); 3] = [("Next pane", true, &[]), ("Split right", false, &["Split down"]), ("Split down", false, &["Split right"])];
        for (title, ticked, meets) in expected {
            let found = row(&opening, title);
            assert_eq!(found.ticked, ticked, "{title}");
            assert_eq!(found.meets, meets, "{title}");
        }
        assert_eq!(opening.changes().len(), 1, "only the row that meets nothing is written");
    });
}

#[test]
fn a_key_that_the_person_gave_to_one_of_two_rows_stays_theirs_when_the_part_is_pressed() {
    as_a_pc(|| {
        let doc = doc_text("[keys]\nsplit-right = [\"alt-shift-y\"]\nsplit-down = [\"alt-shift-y\"]\n", "windows");
        for (mine, other, id) in [("Split right", "Split down", "split-right"), ("Split down", "Split right", "split-down")] {
            let mut preview = Preview::build(&doc, None, None).expect("builds");
            assert_eq!(preview.ticked(), 0, "the first look gives the key to neither of them");
            let at = preview.rows.iter().position(|row| row.title == mine).unwrap();
            preview.toggle(at);
            preview.set_section(Section::Keys, true);
            assert!(row(&preview, mine).ticked && row(&preview, mine).meets.is_empty(), "{mine}: the tick of the person stays after a press on the part");
            assert!(!row(&preview, other).ticked && row(&preview, other).meets == [mine], "{other}: the key is not given to it in its place");
            let said = format!("{:?}", preview.changes());
            assert_eq!(preview.changes().len(), 1, "{said}");
            assert!(said.contains(id), "the key is written for the row that the person ticked: {said}");
        }
    });
}

#[test]
fn a_key_that_a_send_key_has_is_said() {
    let dest = "[keys]\nsend-ctrl-u = \"ctrl-alt-j\"\n";
    let doc = doc_text("[keys]\nfind = [\"control-alt-j\"]\n", "mac");
    let preview = Preview::build(&doc, Some(dest), None).unwrap();
    let find = row(&preview, "Find");
    assert!(find.meets.iter().any(|one| one.contains("Send")), "{:?}", find.meets);
    assert!(!find.ticked);
}

#[test]
fn a_section_is_ticked_or_cleared_in_one_press() {
    let doc = doc_of(fixtures::MAC, Platform::Mac);
    let mut preview = Preview::build(&doc, None, None).unwrap();
    let total = preview.rows.len();
    assert_eq!(preview.ticked(), total);
    preview.set_section(Section::Terminal, false);
    assert!(preview.rows.iter().filter(|row| row.section == Section::Terminal).all(|row| !row.ticked));
    assert!(preview.rows.iter().filter(|row| row.section != Section::Terminal).all(|row| row.ticked));
    preview.set_section(Section::Terminal, true);
    assert_eq!(preview.ticked(), total);
    preview.toggle(0);
    assert_eq!(preview.ticked(), total - 1);
    preview.toggle(99);
    assert_eq!(preview.ticked(), total - 1, "a row that is not there is not a tick");
}

#[test]
fn the_changes_are_those_of_the_ticked_rows_only_and_those_of_the_settings_rows() {
    let doc = doc_text("[appearance]\ninterface_style = \"classic\"\nui_scale = 110\n[terminal]\nfont_size = 13.5\n[keys]\nnext-tab = [\"primary-alt-j\"]\n", "mac");
    let mut preview = Preview::build(&doc, None, None).unwrap();
    let size = preview.rows.iter().position(|row| row.title == "Font size").unwrap();
    preview.toggle(size);
    let said = format!("{:?}", preview.changes());
    assert!(said.contains("interface_style") && said.contains("glass") && said.contains("ui_scale") && said.contains("next-tab"), "{said}");
    assert!(!said.contains("size"), "an unticked row is not written: {said}");
}

#[test]
fn a_destination_with_a_mistake_is_not_previewed() {
    let doc = doc_text("[appearance]\ntheme = \"nord\"\n", "mac");
    let said = Preview::build(&doc, Some("theme = \"dark\"\n\nfont = [\n"), None).unwrap_err();
    assert!(said.contains("mistake") && said.contains("line"), "{said}");
    assert!(Preview::build(&doc, Some("\u{feff}theme = \"dark\"\n"), None).is_ok(), "a mark at the start of the file is not a mistake");
}

#[test]
fn what_the_file_names_and_this_cursio_does_not_take_is_listed_with_the_preview() {
    let doc = doc_text("[appearance]\ntheme = \"nord\"\ntheme_dark = \"someone-elses-look\"\nsparkle = 1\n", "mac");
    let preview = Preview::build(&doc, None, None).unwrap();
    assert_eq!(preview.unsupported.len(), 2);
    assert!(preview.unsupported.iter().any(|one| one.why == Why::UnknownLook));
    assert!(preview.unsupported.iter().any(|one| one.why == Why::NotCarried));
}
