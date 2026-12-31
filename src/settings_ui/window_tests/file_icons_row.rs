//! The choice `File icons` of Settings, Appearance (`file_icons`, build148): `Calm` and `Colour`, in a row that stands after `Shell icons`, says in the
//! row what `Colour` does, is found by the search by the words a person would use, and a press picks its own end of the key and no other. What the two
//! lists draw for it is in `workspace/card/file_icons_window_tests.rs`.

use super::agent_list::{found, scrolled_to};
use super::*;
use crate::config::FileIcons;

/// The rows that the appearance page has, in order: the title and what the row says under it.
fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(&'static str, Option<String>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            flat_items(view.items(Page::Appearance, window, cx))
                .iter()
                .filter_map(|item| if let Item::Row(row) = item { Some((row.title, row.detail.as_ref().map(|(words, _)| words.to_string()))) } else { None })
                .collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_choice_stands_after_the_shell_icons_says_what_colour_does_and_a_press_picks_its_end_of_the_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = rows(cx, handle, &view);
    let at = rows.iter().position(|(title, _)| *title == "Shell icons").expect("the page has the row of the shell icons");
    let (title, detail) = rows.get(at + 1).cloned().expect("a row after the shell icons");
    assert_eq!(title, "File icons", "the new row stands beside the other icons");
    assert!(detail.is_some(), "the row says what its choice does");
    let (picked, _listening) = listen(cx, &view);
    let boxes = scrolled_to(cx, handle, &view, "settings-file-icons-colour");
    // MENDED to the new fact (b3482): the choice of the shell icons has four words and is a chip and a list under it, so what the choice of the file icons stands under is the chip (it was the box of the word `Plain`
    // of three segments side by side).
    let (shell, calm, colour) = (boxes.at("select-shell-icons"), boxes.at("settings-file-icons-calm"), boxes.at("settings-file-icons-colour"));
    assert!(shell.bottom() <= calm.y + 1.0 && calm.x < colour.x, "the choice is under the shell icons': {shell:?} {calm:?} {colour:?}");
    assert!(calm.h >= crate::controls::HIT - 1.0, "the control is as tall to press as the others of its kind: {calm:?}");
    click(cx, handle, "settings-file-icons-colour");
    click(cx, handle, "settings-file-icons-calm");
    assert_eq!(*picked.borrow(), [Pick::FileIcons(FileIcons::Colour), Pick::FileIcons(FileIcons::Calm)], "each press says only its own end of the key");
}

#[gpui_kit::test]
fn bot_icons_can_be_changed_with_agent_icons_still_plain(cx: &mut TestAppContext) {
    use crate::config::AgentIcons;
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // Colour is now the default, so change to Calm first and then restore Colour.
    scrolled_to(cx, handle, &view, "settings-bot-icons-calm");
    click(cx, handle, "settings-bot-icons-calm");
    click(cx, handle, "settings-bot-icons-colour");
    assert_eq!(*picked.borrow(), [Pick::BotIcons(AgentIcons::Plain), Pick::BotIcons(AgentIcons::Colour)]);
    assert!(found(cx, handle, &view, "bloub").iter().any(|row| row.ends_with("/Bot avatars")));
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_file_icons_finds_their_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["file icons", "tint type", "language extension"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.iter().any(|row| row.ends_with("/File icons")), "{typed:?} finds the row: {rows:?}");
    }
}
