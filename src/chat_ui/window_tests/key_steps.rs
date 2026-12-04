//! The key that steps the mode of an agent from the field of the Thread (b3576): Shift-Tab asks the agent for the next mode of its list, going round to the first after the last and asked of the
//! agent as the menu asks it (`Input::Set`), so the answer that comes back is the one the chips already take. The mode that asks about nothing is never stepped into. Where the agent has no
//! mode the key does what it did. No agent runs: its settings are told by hand and what the window asks of it is read with `said_so`.

use super::menus_and_slash::{claude_settings, slash_setting, slash_window};
use super::*;

pub(super) fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

pub(super) fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

/// The modes of an agent that can also run with no question asked, in the order that it lists them, with `current` on.
fn with_bypass(current: &str) -> Event {
    let modes = [("default", "Default"), ("acceptEdits", "Accept Edits"), ("bypassPermissions", "Bypass Permissions"), ("plan", "Plan")];
    Event::Settings { items: vec![slash_setting("mode", "Mode", "mode", current, &modes)] }
}

/// An agent that lists its models and nothing else: no mode to step.
fn models_only() -> Event {
    Event::Settings { items: vec![slash_setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1")])] }
}

/// A window of the app's own keys with the agent told, drawn, and the keyboard in the field to write in, where it is when a Thread opens.
pub(super) fn in_the_field(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = slash_window(cx, said);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// What the agent says after it took a change: its settings as they stand now.
pub(super) fn agent_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, settings: Event) {
    terminal.update(cx, |terminal, cx| terminal.hears(&[settings], cx));
    view.update(cx, |view, cx| view.sync(cx));
    cx.run_until_parked();
}

/// A key, through the window's own input path, and what it began run before this returns.
pub(super) fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn shift_tab_in_the_field_asks_the_agent_for_the_next_mode_and_goes_round_to_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, vec![hello(), claude_settings("default")]);
    for (now, next) in [("default", "acceptEdits"), ("acceptEdits", "plan"), ("plan", "default")] {
        agent_says(cx, &terminal, &view, claude_settings(now));
        forget_told();
        key(cx, handle, "shift-tab");
        assert_eq!(said_so(), vec![set("mode", next)], "Shift-Tab with `{now}` on asks for `{next}`");
    }
}

#[gpui_kit::test]
fn shift_tab_never_steps_into_the_mode_that_asks_about_nothing_and_leaves_it_for_the_next_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, vec![hello(), with_bypass("acceptEdits")]);
    key(cx, handle, "shift-tab");
    assert_eq!(said_so(), vec![set("mode", "plan")], "from `acceptEdits` it goes to `plan`, and not to the bypass that stands between them in the agent's list");
    // Where the person put the mode there himself (the menu is the way), the key takes it off, to the one that follows in the list.
    agent_says(cx, &terminal, &view, with_bypass("bypassPermissions"));
    forget_told();
    key(cx, handle, "shift-tab");
    assert_eq!(said_so(), vec![set("mode", "plan")], "from the bypass the key goes on to `plan`");
}

#[gpui_kit::test]
fn shift_tab_where_the_agent_lists_no_mode_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = in_the_field(cx, vec![hello(), models_only()]);
    key(cx, handle, "shift-tab");
    assert_eq!(said_so(), Vec::<chat::Input>::new(), "no mode, nothing to ask");
}
