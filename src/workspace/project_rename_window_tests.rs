//! `Rename project...` (b5106): the palette's typed question that names the project of the tab in front. The answer is the pick that the field `Name` of Settings' `Your projects` makes, so what is
//! checked here is what the window hands on and says, and that a name the page refuses is asked again and writes nothing. Nothing here pins a word of the window: the command is found by its own title and
//! the lines are told apart by what they hold.

use super::palette_scene_tests::{Opened, find_command, list_is_open, open, palette_says, press, settle, type_words, window_says};
use super::project_walk_window_tests::{offered, run, said};
use super::*;
use crate::config::project::NAME_MOST;
use crate::palette::Command;
use crate::settings_ui::your_projects::name_fault;
use gpui_kit::TestAppContext;

/// The folder the one tab of the window is kept with.
const FOLDER: &str = "/tmp/rename-project";

/// A window over the settings that `config` says, whose one tab is kept with a project: the folder `FOLDER`.
fn in_a_project(cx: &mut TestAppContext, config: &str) -> Opened {
    let o = open(cx, config);
    cx.update(|cx| o.view.update(cx, |ws, cx| ws.set_kept_with(ws.tabs[0].id, Some(PathBuf::from(FOLDER)), cx)));
    settle(cx, o.handle);
    o
}

/// The config text that gives the project of `FOLDER` the words in `lines`.
fn given(lines: &str) -> String {
    format!("[projects.\"{FOLDER}\"]\n{lines}\n")
}

/// The command is found and run, and the question is open.
fn ask(cx: &mut TestAppContext, o: &Opened) -> String {
    find_command(cx, o, Command::RenameProject);
    press(cx, o, "enter");
    palette_says(cx, o)
}

#[test]
fn a_name_is_refused_for_the_reasons_the_field_of_the_page_refuses_it() {
    assert_eq!(name_fault(""), None, "nothing is the folder's name again");
    assert_eq!(name_fault(&"x".repeat(NAME_MOST)), None);
    assert!(name_fault(&"x".repeat(NAME_MOST + 1)).is_some(), "one letter too many");
    assert!(name_fault("two\nlines").is_some(), "a name is one line");
    assert!(name_fault(&"\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467}".repeat(NAME_MOST)).is_none(), "a family of emoji is one letter, as the page counts it");
}

#[gpui_kit::test]
fn the_question_has_the_name_without_the_logo_in_its_line_and_the_answer_is_the_pick_of_the_pages_field(cx: &mut TestAppContext) {
    let config = given("name = \"Old name\"\nlogo = \"R\"");
    let o = in_a_project(cx, &config);
    let said = ask(cx, &o);
    assert!(said.starts_with("palette: question"), "the list became the question: {said}");
    assert!(said.contains("query \"Old name\""), "the line holds the name the project was given, and not its logo: {said}");
    type_words(cx, &o, "daily pages");
    press(cx, &o, "enter");
    let pick = Pick::ProjectName(FOLDER.to_string(), Some("daily pages".to_string()));
    assert_eq!(*o.heard.borrow(), std::slice::from_ref(&pick), "the pick that the field of the page makes, for the folder of the project");
    assert!(!list_is_open(cx, &o), "the question is gone");
    assert!(window_says(cx, &o).is_some_and(|said| said.contains("daily pages")), "the window says what it did");
    let text = crate::config_edit::apply(&config, &pick.changes()).unwrap();
    let about = Config::parse(&text).unwrap().project_about(Path::new(FOLDER));
    assert_eq!((about.name.as_deref(), about.logo.as_deref()), (Some("daily pages"), Some("R")), "what the pick writes is read back as the name, and the logo is left as it was");
}

#[gpui_kit::test]
fn a_project_that_was_given_no_name_has_its_folders_name_in_the_line_and_an_answer_that_is_it_writes_nothing(cx: &mut TestAppContext) {
    let o = in_a_project(cx, "");
    let folders = crate::projects::name_of(Path::new(FOLDER));
    let said = ask(cx, &o);
    assert!(said.contains(&format!("query \"{folders}\"")), "the name the project is drawn by: {said}");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "the project is not given its folder's name as a name of its own: {:?}", o.heard.borrow());
    assert!(!list_is_open(cx, &o), "and the question is gone");
}

#[gpui_kit::test]
fn the_name_the_project_has_is_no_change_when_it_is_answered_as_it_stands(cx: &mut TestAppContext) {
    let o = in_a_project(cx, &given("name = \"Old name\""));
    ask(cx, &o);
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
}

#[gpui_kit::test]
fn a_name_for_a_project_that_had_none_is_written(cx: &mut TestAppContext) {
    let o = in_a_project(cx, "");
    ask(cx, &o);
    type_words(cx, &o, "docs");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::ProjectName(FOLDER.to_string(), Some("docs".to_string()))]);
}

#[gpui_kit::test]
fn nothing_typed_takes_the_name_out_and_the_folders_name_is_used_again(cx: &mut TestAppContext) {
    let config = given("name = \"Old name\"\nlogo = \"R\"");
    let o = in_a_project(cx, &config);
    ask(cx, &o);
    press(cx, &o, "backspace");
    press(cx, &o, "enter");
    let pick = Pick::ProjectName(FOLDER.to_string(), None);
    assert_eq!(*o.heard.borrow(), std::slice::from_ref(&pick), "the key comes out as the page's `Use the folder's name` takes it");
    assert!(window_says(cx, &o).is_some(), "the window says what it did");
    let text = crate::config_edit::apply(&config, &pick.changes()).unwrap();
    let about = Config::parse(&text).unwrap().project_about(Path::new(FOLDER));
    assert_eq!((about.name.as_deref(), about.logo.as_deref()), (None, Some("R")), "the name is gone and the logo is still the project's");
}

#[gpui_kit::test]
fn nothing_typed_for_a_project_that_was_given_no_name_has_no_key_to_take_out(cx: &mut TestAppContext) {
    let o = in_a_project(cx, "");
    ask(cx, &o);
    press(cx, &o, "backspace");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    assert!(!list_is_open(cx, &o));
}

#[gpui_kit::test]
fn a_name_that_is_too_long_is_asked_again_with_what_was_typed_and_writes_nothing_until_it_is_mended(cx: &mut TestAppContext) {
    let o = in_a_project(cx, "");
    ask(cx, &o);
    let long = "x".repeat(NAME_MOST + 1);
    type_words(cx, &o, &long);
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question") && said.contains(&format!("query \"{long}\"")), "asked again, with what was typed: {said}");
    type_words(cx, &o, "short");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::ProjectName(FOLDER.to_string(), Some("short".to_string()))], "and it can be mended and sent");
}

#[gpui_kit::test]
fn escape_leaves_the_question_and_writes_nothing(cx: &mut TestAppContext) {
    let o = in_a_project(cx, &given("name = \"Old name\""));
    ask(cx, &o);
    type_words(cx, &o, "another");
    press(cx, &o, "escape");
    // Mended to the new fact: a page that was opened from the list goes back to the list on Esc (`PaletteEvent::Back`), and a second Esc leaves the search.
    assert!(palette_says(cx, &o).starts_with("palette: everything"), "Esc goes back to the list that opened it: {}", palette_says(cx, &o));
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "a second Esc leaves");
}

#[gpui_kit::test]
fn a_tab_of_no_project_has_none_to_rename_and_a_key_that_is_pressed_anyway_says_so(cx: &mut TestAppContext) {
    let o = open(cx, "");
    assert!(!offered(cx, &o.view, Command::RenameProject), "the palette does not list it for a tab that is in no project");
    run(cx, o.handle, &o.view, Command::RenameProject);
    assert!(!list_is_open(cx, &o), "no question was asked");
    assert!(said(cx, &o.view).is_some(), "and the pane says why");
}

#[gpui_kit::test]
fn the_command_is_listed_where_the_tab_in_front_is_in_a_project(cx: &mut TestAppContext) {
    let o = in_a_project(cx, "");
    assert!(offered(cx, &o.view, Command::RenameProject));
}
