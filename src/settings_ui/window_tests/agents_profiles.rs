//! `Profiles` (build150 t2, research31d R10): the card of Settings, Agents under the list of agents. A profile is a name, one of the nine agents,
//! a model, an effort, a mode and one line that says when to use it. The card keeps the file and starts nothing: Add writes one `[[profile]]` with only
//! the words that were given, Remove takes it out, and a profile whose agent is not here is listed grey with the way to put the agent here. Every
//! window here has the list of agents that the test says (`catalogue_stand_in`), whatever this Mac has: nothing is read, written or run.

use super::agent_list::{entries_named, found, home_of, scrolled_to, the_list};
use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::State;
use crate::settings_ui::catalogue_page::profiles_card::Standing;

const PROFILES: &str = "\
[[profile]]
name = \"Review\"
agent = \"claude\"
model = \"opus\"
effort = \"high\"
mode = \"plan\"
when_to_use = \"A second look at a change before it is merged\"

[[profile]]
name = \"Quick fix\"
agent = \"codex\"
";

/// The Agents page with Claude Code that is here and Codex that is not, and these profiles in the file.
pub(super) fn the_page(cx: &mut TestAppContext, profiles: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let config = Config::parse(profiles).expect("the profiles are right");
    let agents = entries_named(&["Claude Code", "Codex"])
        .into_iter()
        .map(|entry| {
            let state = if entry.name == "Codex" { State::NotFound } else { State::Ready };
            (entry, state)
        })
        .collect();
    let (guard, handle, view) = the_list(cx, &config, agents, &home_of("profiles"));
    // The card stands behind More, with the other agents of the person's own: the fold is open, as a person who looks for the card has opened it.
    super::agents_calm::open_more(cx, handle, &view);
    (guard, handle, view)
}

/// A control of the card pressed where a script finds it: the page is taken down to it first, as a person scrolls, and then it is pressed.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &'static str) {
    scrolled_to(cx, handle, view, name);
    click(cx, handle, name);
}

pub(super) fn type_profile(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, which: &str, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_catalogue(&format!("profile-{which}"), text, window, cx)))
        .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_card_is_one_row_when_there_is_no_profile_and_the_form_is_not_drawn_until_add_is_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-profiles") && boxes.has("agents-profile-add"), "the card and its one button: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agents-profile-save") && !boxes.has("agents-profile-name") && !boxes.has("agents-profile-choose-claude"), "no form yet");
    assert!(said(cx, &view).contains("  profiles: 0\n"), "{}", said(cx, &view));
    // Mended to the new fact: the card is on the page for every agent, under the card of what holds for all of them (the choice of the agent that starts a Thread is its first row) and over `Find an agent`.
    let (first, card, find) = (boxes.at("select-agents-default"), boxes.at("agents-profiles"), boxes.at("agents-find"));
    assert!(first.bottom() <= card.y + 1.0 && card.bottom() <= find.y + 1.0, "the card of every agent, profiles, find: {first:?} {card:?} {find:?}");
}

#[gpui_kit::test]
fn each_profile_of_the_file_has_a_row_with_what_it_starts_and_one_that_is_not_here_is_grey_with_the_way_to_install_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, PROFILES);
    let boxes = drawn(cx, handle);
    for slug in ["review", "quick-fix"] {
        for part in ["row", "name", "agent", "remove"] {
            assert!(boxes.has(&format!("agents-profile-{part}-{slug}")), "{slug} has its {part}: {:?}", boxes.0.keys().filter(|name| name.starts_with("agents-profile")).collect::<Vec<_>>());
        }
    }
    assert!(boxes.has("agents-profile-when-review") && !boxes.has("agents-profile-when-quick-fix"), "the line that says when to use it is only on a profile that has one");
    let (first, second) = (boxes.at("agents-profile-row-review"), boxes.at("agents-profile-row-quick-fix"));
    assert!(first.y < second.y, "in the order of the file: {first:?} {second:?}");
    // Claude Code is here, Codex is not: only the second says why it is grey.
    assert!(!boxes.has("agents-profile-grey-review") && boxes.has("agents-profile-grey-quick-fix"), "the grey line is on the profile of the agent that is not here");
    let seen = said(cx, &view);
    assert!(seen.contains("  profiles: 2\n"), "{seen}");
    assert!(seen.contains("  profile Review: Claude Code \u{b7} opus \u{b7} high \u{b7} plan [ready] when: A second look at a change before it is merged\n"), "{seen}");
    assert!(seen.contains("  profile Quick fix: Codex [not here] when: -\n"), "{seen}");
    // The words under the grey row name the agent and the first way to install it that the list above gives.
    let hint = entries_named(&["Codex"])[0].how_to_install.first().map(|hint| hint.command.clone());
    let quick = cx.update(|cx| view.read(cx).config.profiles[1].clone());
    let why = cx.update(|cx| view.read(cx).profile_grey_words(&quick, &Standing::NotHere));
    let why = why.expect("a profile that is not here says why");
    assert!(why.starts_with("Codex is not installed here"), "{why}");
    if let Some(hint) = hint {
        assert!(why.contains(&hint), "the way to install it is in the line: {why}");
    }
}

#[gpui_kit::test]
fn a_profile_that_names_no_agent_of_the_nine_says_so_has_only_remove_and_is_never_started_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "[[profile]]\nname = \"Odd\"\nagent = \"aider\"\n");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-profile-row-odd") && boxes.has("agents-profile-remove-odd") && boxes.has("agents-profile-grey-odd"), "a row, Remove and why it is grey");
    assert!(said(cx, &view).contains("  profile Odd: aider [no such agent] when: -\n"), "{}", said(cx, &view));
    let odd = cx.update(|cx| view.read(cx).config.profiles[0].clone());
    let why = cx.update(|cx| view.read(cx).profile_grey_words(&odd, &Standing::NoSuchAgent)).expect("it says why");
    // Mended to the new fact: the line does not count the cards any more (it said `the nine`, and there are eleven with Droid and Hermes Agent).
    // Mended to the new fact (the Antigravity card): the same, and there are twelve cards now, so the words say no number.
    // Mended to the new fact (the card of Devin CLI): the same again, and the words still say no number, so that the next card does not make them false.
    assert_eq!(why, "No agent is called aider: the agents are in the list above");
}

#[gpui_kit::test]
fn add_opens_a_form_with_the_nine_agents_to_choose_from_and_nothing_else_to_install(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    press(cx, handle, &view, "agents-profile-add");
    let boxes = drawn(cx, handle);
    // The cards of `vendors/` are the only list of agents: a button for each, and no field that names a program. Mended to the new fact: twelve cards with
    // Droid, Hermes Agent and Antigravity, and the form has its button (the name of the test keeps the nine that it began with).
    // Mended to the new fact (the card of Devin CLI): thirteen cards.
    let keys: Vec<&str> = crate::testkit::vendors::all().iter().map(|vendor| vendor.spec().key).collect();
    // Mended to the new fact (the card of Droid): the form has a button for each card, ten now, and the name of the test says nine.
    assert_eq!(keys.len(), 13, "the thirteen cards");
    for key in &keys {
        assert!(boxes.has(&format!("agents-profile-choose-{key}")), "{key} is a button of the form");
    }
    // Mended to the new fact (the one kit of forms): what is wrong with a line is the hint of the last row, in the hint's place, and it is drawn while a line is refused (`agents-profile-note`), so
    // a form that has nothing to say has no note.
    for part in ["name", "model", "effort", "mode", "when", "save", "cancel"] {
        assert!(boxes.has(&format!("agents-profile-{part}")), "the form has {part}: {:?}", boxes.0.keys().filter(|name| name.starts_with("agents-profile")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("agents-profile-command") && !boxes.has("agents-profile-program"), "a profile names no program of its own");
    let seen = said(cx, &view);
    assert!(seen.contains("  profile form: agent none, name \"\", model \"\", effort \"\", mode \"\", when \"\", not ready (Give it a name)\n"), "{seen}");
    // The keyboard is in the name, and Cancel puts the form away and empties it.
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).catalogue_has_keyboard(window, cx)).unwrap(), "the keyboard is in the form");
    type_profile(cx, handle, &view, "name", "Draft");
    press(cx, handle, &view, "agents-profile-cancel");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agents-profile-save") && !boxes.has("agents-profile-name") && boxes.has("agents-profile-add"), "the form is gone and the row is as it was");
    press(cx, handle, &view, "agents-profile-add");
    assert!(said(cx, &view).contains("name \"\""), "the form begins empty: {}", said(cx, &view));
}

#[gpui_kit::test]
fn a_profile_that_is_right_is_written_with_only_the_words_given_and_its_row_is_there_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    let (picked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "agents-profile-add");
    type_profile(cx, handle, &view, "name", "  Review   ");
    press(cx, handle, &view, "agents-profile-choose-claude");
    type_profile(cx, handle, &view, "model", "opus");
    type_profile(cx, handle, &view, "mode", "plan");
    let seen = said(cx, &view);
    assert!(seen.contains("profile form: agent claude, name ") && seen.contains(", model \"opus\", effort \"\", mode \"plan\", when \"\", ready\n"), "{seen}");
    assert!(picked.borrow().is_empty(), "nothing is written until Add is pressed: {:?}", picked.borrow());
    press(cx, handle, &view, "agents-profile-save");
    match &picked.borrow()[..] {
        [Pick::AddProfile { name, agent, model, effort, mode, when_to_use }] => {
            assert_eq!((name.as_str(), agent.as_str()), ("Review", "claude"), "the name is kept on one line, trimmed");
            assert_eq!((model.as_deref(), effort.as_deref(), mode.as_deref(), when_to_use.as_deref()), (Some("opus"), None, Some("plan"), None), "only the words that were given");
        }
        other => panic!("one profile is added by the form: {other:?}"),
    }
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-profile-row-review") && !boxes.has("agents-profile-save"), "the row is there and the form is gone");
    assert!(said(cx, &view).contains("  profile Review: Claude Code \u{b7} opus \u{b7} plan [ready] when: -\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn no_name_no_agent_or_a_name_that_is_taken_is_told_in_a_line_and_nothing_is_written(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, PROFILES);
    let (picked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "agents-profile-add");
    // What the Add button does: the form is looked at, and what is wrong with it comes first in a line.
    let submit = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.profile_submit(window, cx))).unwrap();
        drawn(cx, handle);
        said(cx, &view)
    };
    let retype = |cx: &mut TestAppContext, name: &str| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.catalogue.profiles.fields()[0].update(cx, |field, cx| field.clear(window, cx)))).unwrap();
        type_profile(cx, handle, &view, "name", name);
    };
    assert!(submit(cx).contains("  profile form told: Give it a name\n"));
    type_profile(cx, handle, &view, "name", "Fresh");
    assert!(submit(cx).contains("  profile form told: Choose the agent it starts\n"), "{}", said(cx, &view));
    press(cx, handle, &view, "agents-profile-choose-claude");
    retype(cx, "review");
    let seen = submit(cx);
    assert!(seen.contains("  profile form told: A profile called review is there already\n"), "a name is told apart in any case: {seen}");
    // A name that is too long is told too, and typing again takes the line away.
    retype(cx, &"x".repeat(crate::config::MOST_PROFILE_NAME + 1));
    assert!(submit(cx).contains(&format!("  profile form told: A name is at most {} letters\n", crate::config::MOST_PROFILE_NAME)));
    assert!(picked.borrow().is_empty(), "nothing was chosen: {:?}", picked.borrow());
    type_profile(cx, handle, &view, "model", "o");
    assert!(!said(cx, &view).contains("profile form told:"), "typing takes the line away: {}", said(cx, &view));
}

#[gpui_kit::test]
fn return_in_a_field_of_the_form_is_add(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, PROFILES);
    let (picked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "agents-profile-add");
    type_profile(cx, handle, &view, "name", "Ship");
    type_profile(cx, handle, &view, "when", "Before a release");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.profile_choose_agent("codex", cx))).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.catalogue_submit(window, cx))).unwrap();
    match &picked.borrow()[..] {
        [Pick::AddProfile { name, agent, model, when_to_use, .. }] => {
            assert_eq!((name.as_str(), agent.as_str(), model.as_deref()), ("Ship", "codex", None));
            assert_eq!(when_to_use.as_deref(), Some("Before a release"));
        }
        other => panic!("Return in the form adds the profile: {other:?} ({})", said(cx, &view)),
    }
}

#[gpui_kit::test]
fn remove_writes_the_forgetting_by_name_and_the_row_is_gone_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, PROFILES);
    let (picked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "agents-profile-remove-review");
    assert_eq!(*picked.borrow(), [Pick::ForgetProfile("Review".to_string())]);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agents-profile-row-review") && boxes.has("agents-profile-row-quick-fix"), "only that profile went");
    assert!(said(cx, &view).contains("  profiles: 1\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_search_of_the_settings_finds_the_card_by_what_it_is_about(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    for word in ["profiles", "when to use", "preset", "effort"] {
        let rows = found(cx, handle, &view, word);
        assert!(rows.iter().any(|row| row == "agents/Profiles"), "{word} finds the card: {rows:?}");
    }
}

#[gpui_kit::test]
fn under_480_points_the_remove_button_goes_under_the_words_and_stays_inside_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = the_page(cx, PROFILES);
    let wide = drawn(cx, handle);
    let (name, remove) = (wide.at("agents-profile-name-review"), wide.at("agents-profile-remove-review"));
    assert!(remove.x >= name.right() - 1.0, "wide: the button is beside the words: {name:?} {remove:?}");
    let slim = narrow(cx, handle, 440.0, 800.0);
    let (name, remove, add) = (slim.at("agents-profile-name-review"), slim.at("agents-profile-remove-review"), slim.at("agents-profile-add"));
    assert!(remove.y >= name.bottom() && remove.right() <= 440.0, "narrow: the button is under the words and inside the window: {name:?} {remove:?}");
    assert!(add.right() <= 440.0, "so is Add: {add:?}");
}
