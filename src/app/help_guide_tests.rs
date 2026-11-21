//! The Help menu has a line for the guide, as the Help menu of Rex Beta has one for its own help. The guide had a row in the palette (`Open the guide`) and no line in the
//! menu, so a person who looked in Help for it found the config file, the notes and the version but not the guide.
use super::*;
use gpui_kit::{OwnedMenuItem, TestAppContext};

/// The lines of the Help menu as the window installs them: the words of the line and the name of the action it sends.
fn help_lines(cx: &mut TestAppContext) -> Vec<(String, String)> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        set_menus(cx);
    });
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let help = menus.iter().find(|menu| menu.name.as_ref() == "Help").expect("a Help menu");
    help.items
        .iter()
        .filter_map(|item| match item {
            OwnedMenuItem::Action { name, action, .. } => Some((name.to_string(), action.name().rsplit("::").next().unwrap_or_default().to_string())),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn the_help_menu_has_a_line_for_the_guide_that_sends_the_action_of_the_guide(cx: &mut TestAppContext) {
    let lines = help_lines(cx);
    let guide = lines.iter().find(|(words, _)| words == "Cursio Guide");
    assert_eq!(guide.map(|(_, action)| action.as_str()), Some("OpenGuide"), "the lines of Help are {lines:?}");
}

#[gpui_kit::test]
fn the_guide_comes_after_the_welcome_and_the_other_four_lines_of_help_stay_in_their_order(cx: &mut TestAppContext) {
    let lines = help_lines(cx);
    let words: Vec<&str> = lines.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(words, ["Welcome and Setup…", "Cursio Guide", "Open Config File", "Release Notes", "Copy Version Info"]);
}
