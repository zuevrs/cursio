//! `New Thread starts with` (the row of the card `Profiles`, Settings, Agents): which profile a new Thread begins with (its agent, model, effort and mode), or the
//! agent that was used last. The row stands under the profiles it chooses between, in their card, and is not there while there is no profile to choose; a press on
//! a word of it picks the profile by its name (the first word picks none); the word of the profile that the file names is the one that is lit; a name that no profile has is
//! the first word; and the profile that is taken away takes its place as the default with it. Every window here has the list of agents that the test says
//! (`catalogue_stand_in`), whatever this Mac has: nothing is read, written or run.

use super::agent_list::{entries_named, found, home_of, scrolled_to, the_list};
use super::*;
use crate::catalogue::State;

const PROFILES: &str = "\
[[profile]]
name = \"Review\"
agent = \"claude\"
model = \"opus\"
effort = \"high\"
mode = \"plan\"

[[profile]]
name = \"Quick fix\"
agent = \"codex\"
";

/// The Agents page with Claude Code that is here and Codex that is not, and `text` in the file.
fn the_page(cx: &mut TestAppContext, text: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let config = Config::parse(text).expect("the file is right");
    let agents = entries_named(&["Claude Code", "Codex"])
        .into_iter()
        .map(|entry| {
            let state = if entry.name == "Codex" { State::NotFound } else { State::Ready };
            (entry, state)
        })
        .collect();
    let (guard, handle, view) = the_list(cx, &config, agents, &home_of("default-profile"));
    // The card stands behind More, with the other agents of the person's own: the fold is open, as a person who looks for the card has opened it.
    super::agents_calm::open_more(cx, handle, &view);
    (guard, handle, view)
}

/// What the page says is the default of a New Thread: the line that `describe` has for it.
fn default_said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find_map(|line| line.trim_start().strip_prefix("default profile: ")).unwrap_or("no line").to_string()
}

#[gpui_kit::test]
fn the_row_stands_under_the_profiles_in_their_card_and_is_not_there_while_there_is_no_profile(cx: &mut TestAppContext) {
    {
        // The window lock is held by a window for as long as its guard lives: the first window is let go of before the second one opens.
        let (_guard, handle, _view) = the_page(cx, "");
        let boxes = drawn(cx, handle);
        assert!(boxes.has("agents-profiles") && !boxes.has("agents-default-profile-row"), "with no profile there is nothing to choose between");
    }
    let (_guard, handle, view) = the_page(cx, PROFILES);
    let boxes = scrolled_to(cx, handle, &view, "agents-default-profile-row");
    assert!(boxes.has("agents-default-profile-row"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("agents-")).collect::<Vec<_>>());
    let (card, last, row) = (boxes.at("agents-profiles"), boxes.at("agents-profile-row-quick-fix"), boxes.at("agents-default-profile-row"));
    assert!(last.bottom() <= row.y + 1.0, "under the last profile: {last:?} {row:?}");
    assert!(row.y >= card.y && row.bottom() <= card.bottom() + 1.0, "inside the card of the profiles: {card:?} {row:?}");
    // One word for the agent that was used last and one for each profile, in the order of the file.
    for name in ["agents-default-profile-last-used", "agents-default-profile-review", "agents-default-profile-quick-fix"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().filter(|name| name.starts_with("agents-default")).collect::<Vec<_>>());
    }
    assert!(boxes.at("agents-default-profile-review").x < boxes.at("agents-default-profile-quick-fix").x, "in the order of the file");
}

#[gpui_kit::test]
fn a_press_on_a_profile_picks_it_by_its_name_and_the_first_word_picks_none(cx: &mut TestAppContext) {
    let named = format!("default_profile = \"Review\"\n{PROFILES}");
    let (_guard, handle, view) = the_page(cx, &named);
    let (picked, _listening) = listen(cx, &view);
    scrolled_to(cx, handle, &view, "agents-default-profile-row");
    click(cx, handle, "agents-default-profile-quick-fix");
    click(cx, handle, "agents-default-profile-last-used");
    assert_eq!(*picked.borrow(), [Pick::DefaultProfile("Quick fix".to_string()), Pick::DefaultProfile(String::new())], "the name as the card keeps it; none is an empty name");
}

#[gpui_kit::test]
fn the_word_that_is_lit_is_the_profile_the_file_names_and_a_name_that_no_profile_has_is_the_first_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, PROFILES);
    assert_eq!(default_said(cx, &view), "none (the agent used last)");
    for (text, says) in [
        (format!("default_profile = \"Quick fix\"\n{PROFILES}"), "Quick fix"),
        (format!("default_profile = \"review\"\n{PROFILES}"), "Review"),
        (format!("default_profile = \"Nobody\"\n{PROFILES}"), "none (the agent used last)"),
    ] {
        let config = Config::parse(&text).expect("the file is right");
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).unwrap();
        drawn(cx, handle);
        assert_eq!(default_said(cx, &view), says, "{text}");
    }
}

#[gpui_kit::test]
fn the_profile_that_is_taken_away_takes_its_place_as_the_default_with_it_and_another_one_leaves_the_default_alone(cx: &mut TestAppContext) {
    let named = format!("default_profile = \"Review\"\n{PROFILES}");
    let (_guard, handle, view) = the_page(cx, &named);
    let (picked, _listening) = listen(cx, &view);
    scrolled_to(cx, handle, &view, "agents-profile-remove-quick-fix");
    click(cx, handle, "agents-profile-remove-quick-fix");
    assert_eq!(*picked.borrow(), [Pick::ForgetProfile("Quick fix".to_string())], "a profile that is not the default goes alone");
    picked.borrow_mut().clear();
    scrolled_to(cx, handle, &view, "agents-profile-remove-review");
    click(cx, handle, "agents-profile-remove-review");
    assert_eq!(*picked.borrow(), [Pick::ForgetProfile("Review".to_string()), Pick::DefaultProfile(String::new())], "the default goes with the profile that was it");
}

#[gpui_kit::test]
fn a_search_for_what_a_new_thread_starts_with_finds_the_card_of_the_profiles(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, PROFILES);
    for text in ["starts with", "default profile", "new thread starts"] {
        let rows = found(cx, handle, &view, text);
        assert!(rows.iter().any(|row| row == "agents/Profiles"), "{text:?} finds the card: {rows:?}");
    }
}
