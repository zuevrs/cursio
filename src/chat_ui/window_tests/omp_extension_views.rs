//! What the context extension of Cursio says (`extensions/omp_context.ts`), drawn in the window: the snapshot that the Thread is told for the first line of the recorded life of a Thread
//! (`src/plugins/omp_context/first_reading_told.json`, which `acp/tests/omp_context_producer.rs` keeps equal to what the engine tells for that line) is drawn in the tray of the ring and in the report over
//! the Thread, with all six categories of omp, the free room and the room kept for compacting, and omp is asked nothing. A reading that is of another session is drawn in neither.
//! A Thread of pi, which says its totals and no categories, has the same two views with its totals and no category that pi did not say.

use super::model_notes::{press, seen};
use super::*;
use crate::chat::parts::{Known, Snapshot};

const FIRST_TOLD: &str = include_str!("../../../core/src/plugins/omp_context/first_reading_told.json");

/// The six ids that omp's categories come to in the Thread (`omp_status`): `System context` is omp's own, and has no id of the nine that every agent has.
const SIX: [&str; 6] = [Known::SYSTEM_PROMPT, Known::TOOLS, "x-system-context", Known::RULES, Known::SKILLS, Known::CONVERSATION];

/// What the Thread is told for the first line of the recording, said at the moment `at`.
fn told_first(at: u64) -> Snapshot {
    let mut parts: Snapshot = serde_json::from_str(FIRST_TOLD).expect("the snapshot that the engine tells for the first line");
    parts.at = at;
    parts
}

/// A Thread of omp in the session `s1` of the recording, with one turn done and its ring at 31200 of 200000 (the totals of its own, as omp says them at a turn's end).
fn thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    thread_of(cx, "omp", &["compact", "context"])
}

/// The same Thread for the agent `who`, which advertises the commands `advertised`.
fn thread_of(cx: &mut TestAppContext, who: &str, advertised: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::Commands { items: advertised.iter().map(|name| chat::Command { name: (*name).into(), about: String::new(), hint: None }).collect() },
        Event::Usage { used: 31_200, size: 200_000, cost: None },
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// Tells the Thread what the engine would have told it, and lets it take it in.
fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
}

fn rows_of(open: &std::collections::BTreeMap<String, impl Sized>, prefix: &str) -> Vec<String> {
    open.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

#[gpui_kit::test]
fn the_first_line_of_the_extension_is_drawn_whole_in_the_tray_and_in_the_report_and_asks_omp_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx);
    hears(cx, &terminal, &view, &[Event::ContextParts { parts: told_first(2_000), older: false }]);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    for id in SIX {
        assert!(open.contains_key(format!("chat-usage-part-{id}").as_str()), "the legend has a row for {id} with no press: {:?}", rows_of(&open, "chat-usage-part-"));
        assert!(open.contains_key(format!("chat-usage-seg-{id}").as_str()), "and the bar a piece for it: {:?}", rows_of(&open, "chat-usage-seg-"));
    }
    assert_eq!(rows_of(&open, "chat-usage-part-").len(), SIX.len(), "and no row that omp did not say: {:?}", rows_of(&open, "chat-usage-part-"));
    assert!(open.contains_key("chat-usage-used") && !open.contains_key("chat-usage-gap"), "the totals stay and nothing is said to be missing: {:?}", names_with(&open, "chat-usage"));
    press(cx, handle, "chat-usage-report");
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).report.is_some()), "the link of the tray opens the report over the Thread");
    let report = seen(cx, handle);
    assert!(report.contains_key("chat-report-title"), "the sheet is drawn");
    for id in SIX {
        assert!(report.contains_key(format!("chat-report-part-{id}").as_str()), "the report has a part for {id}: {:?}", rows_of(&report, "chat-report-part-"));
    }
    assert!(report.contains_key("chat-report-room-free"), "it says the free room that omp said: {:?}", rows_of(&report, "chat-report-room"));
    assert!(report.contains_key("chat-report-room-reserve"), "and the room that omp keeps for compacting: {:?}", rows_of(&report, "chat-report-room"));
    assert!(said_so().is_empty(), "looking at the tray and the report asks omp nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn a_reading_of_another_session_than_the_thread_is_drawn_in_neither(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx);
    let mut other = told_first(2_000);
    other.basis.session = Some("s2".into());
    hears(cx, &terminal, &view, &[Event::ContextParts { parts: other, older: false }]);
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(rows_of(&open, "chat-usage-part-").is_empty(), "the reading of s2 draws no row in a Thread of s1: {:?}", rows_of(&open, "chat-usage-part-"));
    assert!(open.contains_key("chat-usage-used"), "the totals of the ring are what they were: {:?}", names_with(&open, "chat-usage"));
}

#[gpui_kit::test]
fn a_thread_of_pi_draws_its_totals_and_no_category_that_pi_did_not_say_in_the_tray_and_the_report(cx: &mut TestAppContext) {
    // pi says the ring (`get_session_stats`) and has no breakdown and no command that asks for one: both views keep to what it said.
    let (_guard, handle, _terminal, view) = thread_of(cx, "pi", &["compact"]);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-used"), "the totals of the ring are there: {:?}", names_with(&open, "chat-usage"));
    assert!(rows_of(&open, "chat-usage-part-").is_empty(), "no category is drawn that pi did not say: {:?}", rows_of(&open, "chat-usage-part-"));
    assert!(!open.contains_key("chat-usage-parts"), "there is nothing to press for in an agent with no command for it: {:?}", names_with(&open, "chat-usage"));
    press(cx, handle, "chat-usage-report");
    cx.run_until_parked();
    assert!(cx.update(|cx| view.read(cx).report.is_some()), "the link of the tray opens the report over the Thread");
    let report = seen(cx, handle);
    assert!(report.contains_key("chat-report-title"), "the sheet is drawn");
    assert_eq!(rows_of(&report, "chat-report-part-"), ["chat-report-part-thread"], "the one part is Cursio's own count of the Thread's messages, which it says it is");
    assert!(rows_of(&report, "chat-report-room").is_empty(), "no free room and no reserve that pi did not say: {:?}", rows_of(&report, "chat-report-room"));
    assert!(said_so().is_empty(), "looking at the tray and the report asks pi nothing: {:?}", said_so());
}
