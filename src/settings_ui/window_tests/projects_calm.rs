//! The calm Projects page (the owner's choice A of `design6_settings_calm`, built by `build6_settings_pages2`): one sentence, one card of
//! the folders, a quiet button that shows the field of a typed path, and the Editor row that says what it is for. One test for each
//! promise, named for it.

use super::welcome_settings::narrow;
use super::*;

/// A home folder for the test with these folders in it (the usual places that the page offers are looked for there), set as the
/// home of the page; `done` takes it away again.
fn a_home(name: &str, folders: &[&str]) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("cursio-projects-calm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for folder in folders {
        std::fs::create_dir_all(home.join(folder)).expect("a folder in the home");
    }
    super::roots::set_test_home(Some(home.clone()));
    home
}

fn done(home: &std::path::Path) {
    super::roots::set_test_home(None);
    let _ = std::fs::remove_dir_all(home);
}

/// The names of the controls and words that stand inside the body of the page, which is the page's own and not the window's chrome.
pub(super) fn named_in_the_body(boxes: &Drawn) -> Vec<String> {
    let body = boxes.at("settings-body");
    boxes
        .0
        .iter()
        .filter(|(name, spot)| {
            name.as_str() != "settings-body"
                && spot.x >= body.x - 0.5
                && spot.right() <= body.right() + 0.5
                && spot.y >= body.y - 0.5
                && spot.bottom() <= body.bottom() + 0.5
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// What the page builds, as items.
fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open")
}

fn shown_field(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).roots_field_shown())
}

#[gpui_kit::test]
fn the_page_at_rest_is_a_sentence_a_card_of_folders_and_the_editor_row_with_no_field_and_no_open_folder_button(cx: &mut TestAppContext) {
    let home = a_home("rest", &["Projects"]);
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let boxes = drawn(cx, handle);
    let inside = named_in_the_body(&boxes);

    // the calm Projects page (build6_settings_pages2): the page's pressable controls at rest are the usual place that is offered, the one
    // quiet button, and the Editor row's control (10 became 8 with the card, the row's name and the empty block, which are words and a ground).
    // Mended to the new fact (build261): Auto and the three editors are four choices, which stand as a list that opens, so the control at rest is
    // its one chip (`select-editor`) where it was the three tabs.
    let pressable: Vec<&str> = inside
        .iter()
        .map(String::as_str)
        .filter(|name| name.starts_with("root-") || name.starts_with("editor-") || name.starts_with("select-editor") || name.starts_with("add-") || name.starts_with("open-"))
        .filter(|name| !name.starts_with("editor-none"))
        .collect();
    assert_eq!(pressable, ["root-suggest-0", "root-type", "select-editor"], "{inside:?}");
    // The design's own count leaves out the words that only mark a place (the title and the hint of the empty block). Eight were the calm page's;
    // b872 added the Worktrees group at the end of the page (its heading, its card, its row and the row's switch), which made twelve; build170 p5
    // took the heading that stood over that one row away and let the row stand in the card of the Editor row (two rows in one card), so the group
    // is its row and the row's switch and the page has ten.
    let counted = inside.iter().filter(|name| !name.ends_with("-title") && !name.ends_with("-hint")).count();
    // Mended to the new fact (build261): the chip of the list is one box where the three tabs were three, so eight and not ten.
    // Mended to the new fact (fix377): the Worktrees group has a row before the switch that says how a new Task starts (`task_worktree`: the row's box and
    // its three words Ask, Always and Never), so twelve and not eight.
    assert_eq!(counted, 12, "twelve named boxes at rest, the six of the calm page (the Editor row's one chip), the four of the row of how a new Task starts and the two of the clean-up row (no heading and no card of its own since build170 p5): {inside:?}");
    assert!(["clean-merged", "settings-row-clean-up-merged-tasks"].iter().all(|name| inside.iter().any(|have| have == name)), "{inside:?}");
    assert!(
        ["task-worktree-ask", "task-worktree-always", "task-worktree-never", "settings-row-worktree-for-each-new-task"].iter().all(|name| inside.iter().any(|have| have == name)),
        "{inside:?}"
    );
    assert!(!inside.iter().any(|have| have == "settings-header-worktrees"), "the head over the one row is gone: {inside:?}");
    // The field of a typed path, its Add, and the button that opened a folder are not on the page until they are asked for.
    for gone in ["root-field", "add-root", "open-folder"] {
        assert!(!boxes.has(gone), "{gone} is on the page at rest: {inside:?}");
    }
    assert!(said(cx, &view).contains("[field: behind Type a path]"), "{}", said(cx, &view));
    done(&home);
}

#[gpui_kit::test]
fn type_a_path_shows_the_field_with_the_keyboard_in_it_and_hide_the_field_puts_it_away_with_its_reason(cx: &mut TestAppContext) {
    let home = a_home("typing", &["code"]);
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(!drawn(cx, handle).has("root-field"));

    // The quiet button shows the field and the Add beside it, and the keyboard is in the field, so that what a person types goes there.
    click(cx, handle, "root-type");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("root-field") && boxes.has("add-root"), "{:?}", named_in_the_body(&boxes));
    assert!(said(cx, &view).contains("[field: shown]"), "{}", said(cx, &view));
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).root_field.read(cx).focus.is_focused(window)).unwrap(), "the keyboard is in the field");
    // The button is the same box, and says that a press puts the field away.
    assert!(boxes.at("add-root").h >= 24.0 && boxes.at("root-field").h >= 24.0);

    // A path that is a folder here is taken, as it was when the field was always there.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_root("~/code", window, cx))).unwrap();
    click(cx, handle, "add-root");
    assert_eq!(*picked.borrow(), [Pick::AddProjectRoot("~/code".to_string())]);

    // One that is not is refused with its reason under the field, and the field stays so that it can be mended.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_root("~/nowhere", window, cx))).unwrap();
    click(cx, handle, "add-root");
    assert_eq!(picked.borrow().len(), 1, "a refused path is not taken");
    assert!(said(cx, &view).contains("root note: ~/nowhere is not a folder here"), "{}", said(cx, &view));
    assert!(shown_field(cx, &view));

    // The button puts the field away (it reads `Hide the field` while it is shown), and the reason goes with it.
    click(cx, handle, "root-type");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("root-field") && !boxes.has("add-root"), "{:?}", named_in_the_body(&boxes));
    assert!(!said(cx, &view).contains("root note:"), "{}", said(cx, &view));
    assert!(!shown_field(cx, &view));
    // And the same press brings it back.
    click(cx, handle, "root-type");
    assert!(drawn(cx, handle).has("root-field"));
    done(&home);
}

#[gpui_kit::test]
fn a_script_that_types_a_path_finds_the_field_where_it_types(cx: &mut TestAppContext) {
    // `type root ...` of a script is typed where it is seen: the field is behind the button until something is typed in it.
    let home = a_home("script", &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    assert!(!shown_field(cx, &view));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_root("~/code", window, cx))).unwrap();
    assert!(drawn(cx, handle).has("root-field"), "the field is shown for what was typed");
    done(&home);
}

#[gpui_kit::test]
fn the_line_about_another_computer_is_drawn_only_where_the_config_has_one(cx: &mut TestAppContext) {
    let remote = |items: &[Item]| items.iter().filter(|item| matches!(item, Item::About(line) if *line == crate::editor::REMOTE_LINE)).count();

    // the calm Projects page (build6_settings_pages2): with no `[[machine]]` the ssh paragraph is not on the page, and it is not said by
    // the dump either; the Editor row and the sentence are.
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let items = items_of(cx, handle, &view);
    assert_eq!(remote(&items), 0, "the page tells of ssh with no computer to reach");
    assert!(items.iter().any(|item| matches!(item, Item::Row(row) if row.title == "Editor")));
    assert!(said(cx, &view).contains("[ssh line: none]"));
    drop(_guard);

    // With one it is the item right under the Editor row it belongs to (it was the last thing on the page until b872 put the Worktrees group
    // after it, so that the line and its row stay together), and the Worktrees group is what comes after it.
    let config = Config::parse("[[machine]]\nname = \"studio\"\nhost = \"me@studio\"\n").expect("valid config");
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    let items = items_of(cx, handle, &view);
    assert_eq!(remote(&items), 1, "one line about ssh");
    let editor = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == "Editor")).expect("the Editor row");
    assert!(matches!(items.get(editor + 1), Some(Item::About(line)) if *line == crate::editor::REMOTE_LINE), "it is under the Editor row");
    assert!(items.len() > editor + 2, "the Worktrees group is after the line, and the line is not the last thing now");
    assert!(said(cx, &view).contains("[ssh line: shown]"));
}

#[gpui_kit::test]
fn the_editor_row_says_what_auto_takes_under_its_name_and_what_a_named_editor_is_for_and_the_search_says_the_same_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let items = items_of(cx, handle, &view);
    let row = items
        .iter()
        .find_map(|item| match item {
            Item::Row(row) if row.title == "Editor" => Some(row),
            _ => None,
        })
        .expect("the Editor row");
    let said_under = row.detail.as_ref().map(|(text, _)| text.to_string()).expect("the row has a line under its name");
    // Mended to the new fact (build261): the window's Mac has the three editors (`stand_in_computer`) and the config says nothing, so the row says
    // that it is Auto and which editor Auto takes (it said what the choice was for); the line for none installed is the third test's.
    assert_eq!(said_under, "Auto: Cursor, the first found");
    let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Projects))).unwrap();
    assert!(table.iter().any(|(title, detail, ..)| *title == "Editor" && *detail == said_under), "{table:?}");
    drop(_guard);
    // An editor that is named and is here: the row says what the choice is for, as it did.
    let named = Config { editor: Some("zed".to_string()), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &named);
    let items = items_of(cx, handle, &view);
    let row = items.iter().find_map(|item| match item {
        Item::Row(row) if row.title == "Editor" => Some(row),
        _ => None,
    });
    let line = row.and_then(|row| row.detail.as_ref().map(|(text, _)| text.to_string()));
    assert_eq!(line.as_deref(), Some(super::editor_row::EDITOR_SAYS));
    assert_eq!(super::editor_row::EDITOR_SAYS, "Open in Editor uses this one.");
    // A named editor that is not installed is Auto's, and the row says so, in one line.
    let gone = Config { editor: Some("xcode".to_string()), ..Config::default() };
    drop(_guard);
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &gone);
    assert_eq!(
        cx.update_window(handle, |_, _, cx| view.read(cx).editor_detail()).unwrap(),
        "Xcode is not installed here; Auto: Cursor, the first found"
    );
}

#[gpui_kit::test]
fn the_page_at_the_narrowest_settings_window_shows_its_rows_whole(cx: &mut TestAppContext) {
    let home = a_home("narrow", &["Projects"]);
    let config = Config {
        project_roots: vec!["~/Projects".into(), "~/a/very/long/path/to/a/folder/that/keeps/going/and/going/on/and/on/and/on".into(), "/srv/git".into()],
        ..Config::default()
    };
    let (_guard, handle, _view) = settings_window(cx, Page::Projects, &config);
    let boxes = narrow(cx, handle, 560.0, 900.0);
    click(cx, handle, "root-type");
    let boxes_typing = drawn(cx, handle);
    let body = boxes.at("settings-body");
    assert!(body.w < 560.0 && body.w > 300.0, "the page is drawn in the narrow window: {body:?}");
    for (label, boxes) in [("at rest", &boxes), ("typing", &boxes_typing)] {
        // Every control the page draws is whole inside the body: nothing is pushed past its right edge or cut by the left one.
        for (name, spot) in boxes.0.iter().filter(|(name, _)| {
            name.starts_with("forget-root-") || name.starts_with("root-") || name.starts_with("editor-") || name.as_str() == "add-root"
        }) {
            assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{label}: {name} {spot:?} is not whole in {body:?}");
            assert!(spot.w >= 24.0 || name.starts_with("editor-"), "{label}: {name} is squeezed to {spot:?}");
        }
        // The three forget buttons are in one column, at the right of the card, and the long path did not push them out of it.
        let forgets: Vec<Spot> = (0..3).map(|ix| boxes.at(&format!("forget-root-{ix}"))).collect();
        assert!(forgets.windows(2).all(|pair| same(pair[0].right(), pair[1].right())), "{label}: {forgets:?}");
    }
    // The field has room to type in, with its Add beside it, in the window that is the narrowest.
    let (field, add) = (boxes_typing.at("root-field"), boxes_typing.at("add-root"));
    assert!(field.w >= 150.0 && field.right() <= add.x, "{field:?} {add:?}");
    done(&home);
}

/// The row of a Mac that has the editors that `found` names, drawn: the window's Mac has all three (`stand_in_computer`), and these
/// tests say another.
fn editor_row_with(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, found: &[crate::editor::Editor]) -> Drawn {
    let found = found.iter().map(|&editor| crate::editor::Found { editor, launcher: format!("/stand-in/{}", editor.word()).into() }).collect();
    super::editor_row::set_test_editors(Some(found));
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).expect("the window is open");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn with_no_editor_installed_the_row_has_no_tab_and_says_what_to_install_and_the_search_says_the_same_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let boxes = editor_row_with(cx, handle, &view, &[]);
    assert!(boxes.has("editor-none"), "{:?}", named_in_the_body(&boxes));
    for gone in ["editor-auto", "editor-cursor", "editor-zed", "editor-vs-code", "editor-choose-another"] {
        assert!(!boxes.has(gone), "{gone} is on the page with no editor installed: {:?}", named_in_the_body(&boxes));
    }
    assert!(boxes.has("editor-get"), "a link to get the first editor of the table stands where the choice would: {:?}", named_in_the_body(&boxes));
    assert!(said(cx, &view).contains("editor: none found"), "{}", said(cx, &view));
    let items = items_of(cx, handle, &view);
    let row = items
        .iter()
        .find_map(|item| match item {
            Item::Row(row) if row.title == "Editor" => Some(row),
            _ => None,
        })
        .expect("the Editor row");
    let said_under = row.detail.as_ref().map(|(text, _)| text.to_string()).expect("the row has a line under its name");
    assert_eq!(said_under, super::editor_row::NO_EDITOR);
    let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Projects))).unwrap();
    assert!(table.iter().any(|(title, detail, ..)| *title == "Editor" && *detail == said_under), "{table:?}");
}

#[gpui_kit::test]
fn with_one_editor_installed_the_row_says_what_auto_takes_and_offers_to_choose_another_and_only_what_is_installed_is_a_choice(cx: &mut TestAppContext) {
    use crate::editor::Editor;
    // Mended to the new fact (build261): an editor that is not installed is not a choice (it was there greyed, and a press on it picked nothing), and
    // with one there is nothing to choose between: the row says what Auto takes and has a button that opens the choice.
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = editor_row_with(cx, handle, &view, &[Editor::Zed]);
    assert!(boxes.has("editor-choose-another"), "{:?}", named_in_the_body(&boxes));
    for name in ["editor-auto", "editor-cursor", "editor-zed", "editor-vs-code", "editor-none"] {
        assert!(!boxes.has(name), "{name} is on the page before the choice was asked for: {:?}", named_in_the_body(&boxes));
    }
    assert!(said(cx, &view).contains("editor: found Zed; lit Auto; Auto: Zed, the first found"), "{}", said(cx, &view));
    click(cx, handle, "editor-choose-another");
    let boxes = drawn(cx, handle);
    for name in ["editor-auto", "editor-zed"] {
        assert!(boxes.has(name), "{name} is not on the page: {:?}", named_in_the_body(&boxes));
    }
    for name in ["editor-cursor", "editor-vs-code", "editor-choose-another"] {
        assert!(!boxes.has(name), "{name} is on the page: Cursor and VS Code are not installed: {:?}", named_in_the_body(&boxes));
    }
    click(cx, handle, "editor-zed");
    click(cx, handle, "editor-auto");
    assert_eq!(*picked.borrow(), [Pick::Editor("zed".to_string()), Pick::Editor("auto".to_string())]);
}

#[gpui_kit::test]
fn with_three_editors_installed_the_choice_is_a_list_that_opens_with_auto_first_and_a_pick_writes_its_word(cx: &mut TestAppContext) {
    // The window's Mac has Cursor, VS Code and Zed (`stand_in_computer`): with Auto that is four choices, which a pill cannot hold in 260 points,
    // so the choice is the kit's list that opens (`controls::select`), the chip says Auto and the rows are there only while it is open.
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let closed = drawn(cx, handle);
    assert!(closed.has("select-editor"), "{:?}", named_in_the_body(&closed));
    for name in ["editor-auto", "editor-cursor", "editor-vs-code", "editor-zed", "editor-choose-another", "editor-none"] {
        assert!(!closed.has(name), "{name} is on the page with the list shut: {:?}", named_in_the_body(&closed));
    }
    assert!(said(cx, &view).contains("editor: found Cursor, VS Code, Zed; lit Auto; Auto: Cursor, the first found"), "{}", said(cx, &view));
    super::keyboard_page::touch(cx, handle, &view, "select-editor");
    let open = drawn(cx, handle);
    for name in ["editor-auto", "editor-cursor", "editor-vs-code", "editor-zed"] {
        assert!(open.has(name), "{name} is not in the list: {:?}", named_in_the_body(&open));
    }
    click(cx, handle, "editor-zed");
    assert_eq!(*picked.borrow(), [Pick::Editor("zed".to_string())]);
}

#[gpui_kit::test]
fn with_two_editors_installed_the_choice_is_a_pill_of_auto_and_the_two_and_each_press_writes_its_word(cx: &mut TestAppContext) {
    use crate::editor::Editor;
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = editor_row_with(cx, handle, &view, &[Editor::Cursor, Editor::Zed]);
    for name in ["editor-auto", "editor-cursor", "editor-zed"] {
        assert!(boxes.has(name), "{name} is not on the page: {:?}", named_in_the_body(&boxes));
    }
    for name in ["editor-vs-code", "select-editor", "editor-choose-another", "editor-none"] {
        assert!(!boxes.has(name), "{name} is on the page: {:?}", named_in_the_body(&boxes));
    }
    click(cx, handle, "editor-zed");
    click(cx, handle, "editor-auto");
    assert_eq!(*picked.borrow(), [Pick::Editor("zed".to_string()), Pick::Editor("auto".to_string())]);
}

#[gpui_kit::test]
fn the_editor_rows_control_is_no_wider_than_260_points_whichever_editors_the_mac_has(cx: &mut TestAppContext) {
    use crate::editor::Editor;
    // `row_kit` measures the page with the window's three editors; this is the row with the sets that sit at each edge of a pill and of a list.
    let _probing = super::row_kit::Probing::on();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let sets: [&[Editor]; 7] = [
        &[],
        &[Editor::Zed],
        &[Editor::SublimeText, Editor::Zed],
        &[Editor::ZedPreview, Editor::Kiro],
        &[Editor::Cursor, Editor::VsCodeInsiders],
        &Editor::ALL[..4],
        &Editor::ALL,
    ];
    for set in sets {
        let boxes = editor_row_with(cx, handle, &view, set);
        let control = boxes.at("settings-control-editor");
        assert!(control.w <= 260.0, "the Editor row's control is {} points wide with {set:?} installed", control.w);
    }
}
