//! omp's `/context` as a door in the window: the row of the ring's tray and the button of the Usage window ask omp what its context is made of (parity study A, X10: omp answers `/context`
//! itself, with no turn of the model, as the lines of a command's reply that the Thread draws as the card of the command). Claude Code has them too, since its answer is read into the breakdown of the
//! tray; both only where the agent advertises the command.
//! No agent runs: what the window says to the agent is read from `said_so`.

use super::model_notes::{press, seen};
use super::*;
use crate::testkit::acp::omp_rpc::with_test_omp_agent_dir;

/// A Thread of `who` in the folder `/w` with one turn done, its context 80 per cent full (the ring stands in the bar), and the commands that the agent advertises.
fn thread(cx: &mut TestAppContext, who: &str, advertised: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) },
        Event::Commands { items: advertised.iter().map(|name| chat::Command { name: (*name).into(), about: String::new(), hint: None }).collect() },
        Event::Usage { used: 80_000, size: 100_000, cost: None },
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

fn said_text(text: &str) -> chat::Input {
    chat::Input::Say { text: text.to_string(), files: Vec::new() }
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    let home = crate::testkit::scratch::fresh("omp-context-door");
    cx.update_window(handle, |_, window, cx| with_test_omp_agent_dir(&home, || write_and_send(view, text, window, cx))).unwrap();
    cx.run_until_parked();
}

fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Option<String> {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_tray_of_omps_ring_asks_for_the_breakdown_above_the_row_that_compacts(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = thread(cx, "omp", &["compact", "context"]);
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    let (parts, compact) = (open.get("chat-usage-parts").copied(), open.get("chat-usage-compact").copied());
    let (parts, compact) = (parts.expect("the row of the breakdown is in the tray of omp"), compact.expect("omp compacts, and the row that sums the context up stays"));
    assert!(parts.1 < compact.1, "the breakdown only looks, and the row that changes the context is the last in the tray: {parts:?} {compact:?}");
    forget_told();
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/context")], "omp is told the command as it would be typed, and answers in the Thread");
}

#[gpui_kit::test]
fn there_is_no_breakdown_row_where_the_agent_is_not_omp_or_claude_or_does_not_advertise_the_command(cx: &mut TestAppContext) {
    // Mended to the new fact: Claude Code is not in this list any more (its `/context` is read into the breakdown, so its tray has the row: `the_tray_of_claude_codes_ring_asks_the_same_way`); a Hermes
    // Agent that advertises a `/context` of its own has it as the agent's, and no row of the window's takes its place.
    for (who, advertised) in [("Claude Code", &["compact"][..]), ("omp", &["compact"][..]), ("Hermes", &["context"][..])] {
        let (_guard, handle, _terminal, _view) = thread(cx, who, advertised);
        press(cx, handle, "chat-usage");
        let open = seen(cx, handle);
        assert!(open.contains_key("chat-usage-used"), "{who}: the tray is open: {:?}", names_with(&open, "chat-usage"));
        assert!(!open.contains_key("chat-usage-parts"), "{who} with {advertised:?}: no breakdown row: {:?}", names_with(&open, "chat-usage"));
    }
}

#[gpui_kit::test]
fn the_tray_of_claude_codes_ring_asks_the_same_way_and_nothing_is_said_before_the_press(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = thread(cx, "Claude Code", &["compact", "context"]);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-parts"), "Claude Code's answer is read, so its tray has the row: {:?}", names_with(&open, "chat-usage"));
    assert!(said_so().is_empty(), "opening the tray asks the agent nothing: {:?}", said_so());
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/context")], "the agent is told the command as it would be typed, once");
}

#[gpui_kit::test]
fn the_usage_window_of_omp_has_a_breakdown_button_that_closes_it_and_asks_omp(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "omp", &["compact", "context"]);
    forget_told();
    typed(cx, handle, &view, "/usage");
    let said = report(cx, handle, &view).expect("the window is open");
    assert!(said.starts_with("picker omp-usage: Usage"), "{said}");
    assert!(said.contains("buttons [Context breakdown, Ask omp, Close]"), "the breakdown first, then omp's own words on /usage: {said}");
    assert!(said_so().is_empty(), "opening the window asks nothing: {:?}", said_so());
    press(cx, handle, "omp-usage-ask-context");
    assert!(report(cx, handle, &view).is_none(), "the window goes away, as it does for the button of omp's own words");
    assert_eq!(said_so(), [said_text("/context")]);
}

#[gpui_kit::test]
fn the_usage_window_has_no_breakdown_button_where_omp_does_not_advertise_the_command(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "omp", &["compact"]);
    typed(cx, handle, &view, "/usage");
    let said = report(cx, handle, &view).expect("the window is open");
    assert!(said.contains("buttons [Ask omp, Close]"), "{said}");
}
