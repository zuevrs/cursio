//! The form of a profile has the menus of the page of one agent for its model, its effort and its mode (b2925, design69 item 10, his A991b `d69_place = B`): the entries are what the
//! agent listed and what its card names, a pick is a word of the profile that Add writes, and another agent has other words. The card stays as it was in the rest (a name, the agent,
//! when to use it). Each window has the list of agents that the test says: nothing is read, written or run, and no agent is asked for its models (what it listed is told by hand).

use super::agents_profiles::{press, the_page, type_profile};
use super::keyboard_page::touch;
use super::*;
use crate::vendors::VendorId;

/// A press on the chip of a menu of the form, and on the entry of its list that has this word.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, menu: &str, entry: &str) -> Drawn {
    touch(cx, handle, view, &format!("select-{menu}"));
    click(cx, handle, &format!("{menu}-{entry}"));
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_model_the_effort_and_the_mode_are_picked_from_menus_that_the_page_of_the_agent_has_and_add_writes_the_words_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    // What the agent listed is kept by the process, and the window's lock gives it back as it found it when the test ends.
    crate::testkit::small_jobs::forget("claude");
    crate::small_jobs::read("claude", vec![("opus".to_string(), "Opus".to_string()), ("sonnet".to_string(), "Sonnet".to_string())]);
    let (picked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "agents-profile-add");
    type_profile(cx, handle, &view, "name", "Review");
    press(cx, handle, &view, "agents-profile-choose-claude");
    let boxes = drawn(cx, handle);
    for menu in ["model", "effort", "mode"] {
        assert!(boxes.has(&format!("select-agents-profile-{menu}")), "the form has a menu for the {menu}: {:?}", boxes.0.keys().filter(|name| name.contains("profile")).collect::<Vec<_>>());
    }
    let seen = said(cx, &view);
    assert!(seen.contains("profile form: agent claude, name \"Review\", model \"\", effort \"\", mode \"\", when \"\", ready\n"), "nothing is said: the agent's own is what stands: {seen}");
    // The three words that the page of the agent offers.
    let level = VendorId::Claude.spec().terminal_picks.effort.as_ref().and_then(|flag| flag.levels.first()).copied().expect("the card of Claude Code names its levels of effort");
    choose(cx, handle, &view, "agents-profile-model", "opus");
    choose(cx, handle, &view, "agents-profile-effort", &level.to_lowercase());
    choose(cx, handle, &view, "agents-profile-mode", "plan");
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("model \"opus\", effort \"{level}\", mode \"plan\", when \"\", ready\n")), "{seen}");
    assert!(picked.borrow().is_empty(), "nothing is written until Add is pressed: {:?}", picked.borrow());
    press(cx, handle, &view, "agents-profile-save");
    match &picked.borrow()[..] {
        [Pick::AddProfile { name, agent, model, effort, mode, when_to_use }] => {
            assert_eq!((name.as_str(), agent.as_str()), ("Review", "claude"));
            assert_eq!((model.as_deref(), effort.as_deref(), mode.as_deref(), when_to_use.as_deref()), (Some("opus"), Some(level), Some("plan"), None), "the words that were picked");
        }
        other => panic!("one profile is added by the form: {other:?}"),
    }
}

#[gpui_kit::test]
fn the_default_entry_takes_a_word_out_and_another_agent_has_other_words_and_none_of_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    let (picked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "agents-profile-add");
    type_profile(cx, handle, &view, "name", "Careful");
    press(cx, handle, &view, "agents-profile-choose-claude");
    choose(cx, handle, &view, "agents-profile-mode", "plan");
    assert!(said(cx, &view).contains("mode \"plan\""), "{}", said(cx, &view));
    choose(cx, handle, &view, "agents-profile-mode", "default");
    assert!(said(cx, &view).contains("mode \"\""), "the agent's own default is no word: {}", said(cx, &view));
    choose(cx, handle, &view, "agents-profile-mode", "plan");
    // Another agent offers other words: what was picked for the first is not carried over to it, and its Mode is one menu of the modes of its card.
    press(cx, handle, &view, "agents-profile-choose-codex");
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("profile form: agent codex, name \"Careful\", model \"\", effort \"\", mode \"\", when \"\", ready\n"), "{seen}");
    assert!(boxes.has("select-agents-profile-mode") && !boxes.has("select-agents-profile-approval") && !boxes.has("select-agents-profile-sandbox"), "one Mode: {:?}", boxes.0.keys().filter(|name| name.contains("profile")).collect::<Vec<_>>());
    choose(cx, handle, &view, "agents-profile-mode", "read-only");
    press(cx, handle, &view, "agents-profile-save");
    match &picked.borrow()[..] {
        [Pick::AddProfile { agent, model, effort, mode, .. }] => {
            assert_eq!((agent.as_str(), model.as_deref(), effort.as_deref(), mode.as_deref()), ("codex", None, None, Some("read-only")));
        }
        other => panic!("one profile is added by the form: {other:?}"),
    }
}

/// Which stop of the form has the keyboard: `name`, the menu of a part, `when`, or `nowhere`.
fn stop_with_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> &'static str {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let [name, when] = view.catalogue.profiles.fields();
            if name.read(cx).focus.is_focused(window) {
                return "name";
            }
            if when.read(cx).focus.is_focused(window) {
                return "when";
            }
            ["model", "effort", "mode"].into_iter().find(|part| view.stop(&format!("agents-profile-{part}"), cx).is_focused(window)).unwrap_or("nowhere")
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn tab_goes_from_the_name_through_the_menus_of_the_agent_to_the_line_that_says_when_and_shift_tab_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    press(cx, handle, &view, "agents-profile-add");
    press(cx, handle, &view, "agents-profile-choose-claude");
    // A press on the box of the name puts the keyboard in it, as the press on the agent took it away.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let focus = view.catalogue.profiles.fields()[0].read(cx).focus.clone();
            window.focus(&focus, cx);
        })
    })
    .unwrap();
    assert_eq!(stop_with_the_keyboard(cx, handle, &view), "name", "the keyboard begins in the name");
    let mut walked = Vec::new();
    for _ in 0..5 {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.profile_tab(false, window, cx))).unwrap();
        walked.push(stop_with_the_keyboard(cx, handle, &view));
    }
    assert_eq!(walked, ["model", "effort", "mode", "when", "name"], "the menus are on the way, and the walk comes round");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.profile_tab(true, window, cx))).unwrap();
    assert_eq!(stop_with_the_keyboard(cx, handle, &view), "when", "and Shift-Tab goes back");
}