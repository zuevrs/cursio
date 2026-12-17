//! The tray of the ring of an agent that says its totals and the parts of its context only when it is asked, omp: the totals it said, one action that asks for more and no sentence beside it, what that press
//! does (one `/context` said to the agent, and the answer drawn in the tray that is open), and what is not drawn: an answer for another session, and a breakdown under an agent that is not the one that gave
//! it. An agent with no command for it has a short note and no action. What an extension of omp's says by itself (`acp::context_parts::omp_status`) is held from the turn's end, so the tray and the report draw it
//! with no press. No agent runs: what the window says to the agent is read from `said_so`, and what omp would have told is told to the Thread by hand.

use super::model_notes::{press, seen};
use super::*;
use crate::chat::parts::{Basis, Category, Known, Measure, Scope, Snapshot, Source};

fn part(id: &str, name: &str, tokens: u64) -> Category {
    Category { id: id.into(), name: name.into(), tokens: Some(tokens), measure: Measure::Estimated, items: Vec::new() }
}

/// What omp said when it was asked what a context of 80 thousand tokens in a window of 100 thousand is made of in the session `session`: the parts that every agent has, and its own slice.
fn said_by_omp(session: &str, at: u64) -> Snapshot {
    Snapshot {
        at,
        basis: Basis { who: Some("omp".into()), session: Some(session.into()), model: None },
        source: Source::OmpContext,
        scope: Scope::Window,
        window: Some(100_000),
        total: None,
        free: Some(20_000),
        buffer: None,
        categories: vec![
            part(Known::SYSTEM_PROMPT, "System prompt", 12_000),
            part(Known::TOOLS, "System tools", 20_000),
            part("x-system-context", "System context", 8_000),
            part(Known::CONVERSATION, "Messages", 40_000),
        ],
        partial: false,
    }
}

/// A Thread of `who` in the folder `/w` with one turn done, its context 80 per cent full (the ring stands in the bar), and the commands that the agent advertises. It has not been asked what its context is made of.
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

/// Tells the Thread what an agent would have said, and lets it take it in.
fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
}

/// The names of the rows of the legend that the tray draws.
fn rows_of(open: &std::collections::BTreeMap<String, impl Sized>) -> Vec<String> {
    open.keys().filter(|name| name.starts_with("chat-usage-part-")).cloned().collect()
}

#[gpui_kit::test]
fn omp_that_was_not_asked_has_its_totals_and_one_action_and_no_sentence_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = thread(cx, "omp", &["compact", "context"]);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-used"), "the bar of the totals is there: {:?}", names_with(&open, "chat-usage"));
    assert!(open.contains_key("chat-usage-parts"), "the one action that asks for more: {:?}", names_with(&open, "chat-usage"));
    assert!(!open.contains_key("chat-usage-gap-words"), "no sentence about what is missing stands beside it: {:?}", names_with(&open, "chat-usage"));
    assert!(rows_of(&open).is_empty(), "nothing is drawn that omp did not say: {:?}", rows_of(&open));
    assert!(said_so().is_empty(), "looking at the tray asks the agent nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn an_agent_with_no_command_for_it_has_a_short_note_and_no_action(cx: &mut TestAppContext) {
    for (who, advertised) in [("Codex", &["compact", "context"][..]), ("omp", &["compact"][..])] {
        let (_guard, handle, _terminal, _view) = thread(cx, who, advertised);
        press(cx, handle, "chat-usage");
        let open = seen(cx, handle);
        assert!(open.contains_key("chat-usage-used"), "{who}: the totals are there: {:?}", names_with(&open, "chat-usage"));
        assert!(open.contains_key("chat-usage-gap-words"), "{who}: it says that it reports totals only: {:?}", names_with(&open, "chat-usage"));
        assert!(!open.contains_key("chat-usage-parts"), "{who}: there is nothing to press for it: {:?}", names_with(&open, "chat-usage"));
    }
}

#[gpui_kit::test]
fn the_press_asks_once_and_the_answer_is_drawn_in_the_tray_that_is_open_with_omps_own_part(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "omp", &["compact", "context"]);
    forget_told();
    press(cx, handle, "chat-usage");
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/context")], "omp is told the command as it would be typed, once");
    let waiting = seen(cx, handle);
    assert!(waiting.contains_key("chat-usage-used"), "the tray stays open on the press, with its totals: {:?}", names_with(&waiting, "chat-usage"));
    assert!(waiting.contains_key("chat-usage-gap-words"), "and says that the question is out: {:?}", names_with(&waiting, "chat-usage"));
    assert!(!waiting.contains_key("chat-usage-parts"), "with nothing to press a second time: {:?}", names_with(&waiting, "chat-usage"));
    hears(cx, &terminal, &view, &[Event::ContextParts { parts: said_by_omp("live-0001", 2_000), older: false }]);
    let answered = seen(cx, handle);
    for id in [Known::SYSTEM_PROMPT, Known::TOOLS, "x-system-context", Known::CONVERSATION] {
        assert!(answered.contains_key(format!("chat-usage-part-{id}").as_str()), "the answer is drawn in the same tray, with a row for {id}: {:?}", rows_of(&answered));
    }
    assert!(answered.contains_key("chat-usage-used") && !answered.contains_key("chat-usage-gap"), "the totals stay and the gap is gone: {:?}", names_with(&answered, "chat-usage"));
    assert_eq!(said_so(), [said_text("/context")], "the answer asked for nothing more");
}

#[gpui_kit::test]
fn an_answer_for_another_session_is_not_drawn_and_one_asked_for_is_still_waited_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "omp", &["compact", "context"]);
    forget_told();
    press(cx, handle, "chat-usage");
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    hears(cx, &terminal, &view, &[Event::ContextParts { parts: said_by_omp("live-0099", 2_000), older: false }]);
    let open = seen(cx, handle);
    assert!(rows_of(&open).is_empty(), "the answer of a session that is not this one draws nothing here: {:?}", rows_of(&open));
    assert!(open.contains_key("chat-usage-used"), "the totals do not move: {:?}", names_with(&open, "chat-usage"));
}

#[gpui_kit::test]
fn the_parts_of_omp_are_not_drawn_under_the_agent_that_the_thread_is_switched_to(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "omp", &["compact", "context"]);
    hears(cx, &terminal, &view, &[Event::ContextParts { parts: said_by_omp("live-0001", 1_000), older: false }]);
    press(cx, handle, "chat-usage");
    let before = seen(cx, handle);
    assert!(before.contains_key(format!("chat-usage-part-{}", Known::TOOLS).as_str()), "omp's own answer is drawn: {:?}", rows_of(&before));
    // The Thread is switched to an agent that says totals only, with the tray still open: it follows the Thread.
    hears(
        cx,
        &terminal,
        &view,
        &[
            Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("live-0002".into()) },
            Event::Commands { items: vec![chat::Command { name: "compact".into(), about: String::new(), hint: None }] },
            Event::Usage { used: 30_000, size: 100_000, cost: None },
        ],
    );
    let mut after = seen(cx, handle);
    if !after.contains_key("chat-usage-used") {
        press(cx, handle, "chat-usage");
        after = seen(cx, handle);
    }
    assert!(rows_of(&after).is_empty(), "what omp said is not what Codex's context is made of: {:?}", rows_of(&after));
    assert!(after.contains_key("chat-usage-gap-words") && !after.contains_key("chat-usage-parts"), "the totals of the new agent have the short note and no action: {:?}", names_with(&after, "chat-usage"));
}

#[gpui_kit::test]
fn a_breakdown_from_before_the_next_message_is_not_drawn_as_current_and_can_be_asked_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "omp", &["compact", "context"]);
    hears(cx, &terminal, &view, &[Event::ContextParts { parts: said_by_omp("live-0001", 1_000), older: false }]);
    hears(
        cx,
        &terminal,
        &view,
        &[
            Event::User { text: "second".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Another answer.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ],
    );
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(rows_of(&open).is_empty(), "a breakdown that a message has made older is not the legend: {:?}", rows_of(&open));
    assert!(open.contains_key("chat-usage-gap-words"), "it says that it is from before the last message: {:?}", names_with(&open, "chat-usage"));
    assert!(open.contains_key("chat-usage-parts"), "and the way to update it is there: {:?}", names_with(&open, "chat-usage"));
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/context")], "the update is asked once, by the press");
}

/// What an extension of omp's said by itself when the turn ended (`acp::context_parts::omp_status`), as the Thread is told it: data that omp estimated, for the session that the Thread is in.
fn said_by_extension(session: &str, at: u64) -> Snapshot {
    Snapshot { source: Source::Agent, total: Some(80_000), ..said_by_omp(session, at) }
}

#[gpui_kit::test]
fn what_an_extension_of_omp_said_is_drawn_in_the_tray_and_the_report_with_nothing_asked_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "omp", &["compact", "context"]);
    hears(cx, &terminal, &view, &[Event::ContextParts { parts: said_by_extension("live-0001", 2_000), older: false }]);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    for id in [Known::SYSTEM_PROMPT, Known::TOOLS, "x-system-context", Known::CONVERSATION] {
        assert!(open.contains_key(format!("chat-usage-part-{id}").as_str()), "the legend has a row for {id} with no press: {:?}", rows_of(&open));
        assert!(open.contains_key(format!("chat-usage-seg-{id}").as_str()), "and the bar a piece for it: {:?}", names_with(&open, "chat-usage-seg"));
    }
    assert!(open.contains_key("chat-usage-used") && !open.contains_key("chat-usage-gap"), "the totals stay and nothing is said to be missing: {:?}", names_with(&open, "chat-usage"));
    press(cx, handle, "chat-usage-report");
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).report.is_some()), "the link of the tray opens the report over the Thread");
    assert!(seen(cx, handle).contains_key("chat-report-title"), "the sheet is drawn");
    assert!(said_so().is_empty(), "looking at the tray and the report asks omp nothing: {:?}", said_so());
}
