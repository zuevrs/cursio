//! The breakdown of the context in the window: what the tray of the ring draws of what the agent gave, the press that opens the report over the Thread, and the keys that bring the person back to the
//! Thread as he left it. No agent runs: what the window says to the agent is read from `said_so`, and what an agent would have told is told to the Thread by hand.

use super::model_notes::{press, seen};
use super::*;
use crate::chat::parts::{Basis, Category, Known, Measure, Scope, Snapshot, Source};

fn part(id: &str, name: &str, tokens: u64) -> Category {
    Category { id: id.into(), name: name.into(), tokens: Some(tokens), measure: Measure::Estimated, items: Vec::new() }
}

/// What Claude Code said when it was asked what a context of 80 thousand tokens in a window of 100 thousand is made of.
fn said_by_claude(at: u64) -> Snapshot {
    Snapshot {
        at,
        basis: Basis { who: Some("Claude Code".into()), session: Some("live-0001".into()), model: None },
        source: Source::ClaudeContext,
        scope: Scope::Window,
        window: Some(100_000),
        total: Some(80_000),
        free: Some(20_000),
        buffer: None,
        categories: vec![
            part(Known::SYSTEM_PROMPT, "System prompt", 12_000),
            part(Known::TOOLS, "System tools", 20_000),
            part(Known::RULES, "Memory files", 8_000),
            part(Known::CONVERSATION, "Messages", 40_000),
        ],
        partial: false,
    }
}

/// How a Thread stands in the test: with a breakdown of what its context holds that is current, or one that a message of the person has made older, or none.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Given {
    Nothing,
    Current,
    Older,
}

/// A Thread of `who` in the folder `/w` with one turn done, its context 80 per cent full, and the commands that the agent advertises.
fn thread(cx: &mut TestAppContext, who: &str, advertised: &[&str], given: Given) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) },
        Event::Commands { items: advertised.iter().map(|name| chat::Command { name: (*name).into(), about: String::new(), hint: None }).collect() },
        Event::Usage { used: 80_000, size: 100_000, cost: None },
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    if given != Given::Nothing {
        events.push(Event::ContextParts { parts: said_by_claude(1_000), older: false });
    }
    if given == Given::Older {
        events.push(Event::User { text: "second".into(), queued: false, files: Vec::new() });
        events.push(Event::Said { text: "Another answer.".into(), fresh: true });
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

fn said_text(text: &str) -> chat::Input {
    chat::Input::Say { text: text.to_string(), files: Vec::new() }
}

fn report_is_up(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.run_until_parked();
    cx.update(|cx| view.read(cx).report.is_some())
}

/// The names of what the tray draws of the parts: the pieces of the bar and the rows of the legend.
fn part_names(open: &std::collections::BTreeMap<String, impl Sized>) -> Vec<String> {
    open.keys().filter(|name| name.starts_with("chat-usage-part-") || name.starts_with("chat-usage-seg-")).cloned().collect()
}

fn write_draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(text, window, cx)))).unwrap();
}

fn draft_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

#[gpui_kit::test]
fn the_tray_draws_each_part_the_agent_gave_and_its_report_opens_over_the_thread_and_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["compact", "context"], Given::Current);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    for id in [Known::SYSTEM_PROMPT, Known::TOOLS, Known::RULES, Known::CONVERSATION] {
        assert!(open.contains_key(format!("chat-usage-part-{id}").as_str()), "the legend has a row for {id}: {:?}", part_names(&open));
        assert!(open.contains_key(format!("chat-usage-seg-{id}").as_str()), "and the bar a piece for it: {:?}", part_names(&open));
    }
    assert!(!report_is_up(cx, &view), "the tray alone puts no report up");
    press(cx, handle, "chat-usage-report");
    assert!(report_is_up(cx, &view), "the link of the tray opens the report");
    let shown = seen(cx, handle);
    assert!(shown.contains_key("chat-report-title") && shown.contains_key("chat-report-donut"), "the sheet is drawn with its ring: {:?}", names_with(&shown, "chat-report"));
    assert!(said_so().is_empty(), "opening the tray and the report asks the agent nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn escape_puts_the_report_away_and_the_draft_and_the_agent_are_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["compact", "context"], Given::Current);
    write_draft(cx, handle, &view, "half a message");
    forget_told();
    press(cx, handle, "chat-usage");
    press(cx, handle, "chat-usage-report");
    assert!(report_is_up(cx, &view));
    cx.simulate_keystrokes(handle, "escape");
    assert!(!report_is_up(cx, &view), "Escape is the way back");
    assert_eq!(draft_of(cx, &view), "half a message", "what was being written is where it was");
    assert!(said_so().is_empty(), "nothing was sent, compacted or asked: {:?}", said_so());
}

#[gpui_kit::test]
fn the_back_control_of_the_report_is_the_same_way_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["compact", "context"], Given::Current);
    write_draft(cx, handle, &view, "still here");
    press(cx, handle, "chat-usage");
    press(cx, handle, "chat-usage-report");
    assert!(report_is_up(cx, &view));
    press(cx, handle, "chat-report-back");
    assert!(!report_is_up(cx, &view));
    assert_eq!(draft_of(cx, &view), "still here");
}

#[gpui_kit::test]
fn a_part_of_the_legend_opens_the_report_at_that_part(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["compact", "context"], Given::Current);
    press(cx, handle, "chat-usage");
    press(cx, handle, &format!("chat-usage-part-{}", Known::TOOLS));
    assert!(report_is_up(cx, &view));
    let open = seen(cx, handle);
    assert!(open.contains_key(format!("chat-report-part-{}-body", Known::TOOLS).as_str()), "the part that was pressed is the one that is open: {:?}", names_with(&open, "chat-report-part"));
    assert!(!open.contains_key(format!("chat-report-part-{}-body", Known::RULES).as_str()), "and the others are shut: {:?}", names_with(&open, "chat-report-part"));
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_whose_agent_gave_only_totals_has_no_parts_in_its_tray_and_still_has_a_report(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "Codex", &["compact"], Given::Nothing);
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(part_names(&open).is_empty(), "no part is made up where the agent gave none: {:?}", part_names(&open));
    assert!(open.contains_key("chat-usage-gap"), "the tray says that the agent gave a total and not what it is made of: {:?}", names_with(&open, "chat-usage"));
    assert!(!open.contains_key("chat-usage-parts"), "and offers no lookup that this agent has no command for: {:?}", names_with(&open, "chat-usage"));
    press(cx, handle, "chat-usage-report");
    assert!(report_is_up(cx, &view), "a report is still there to open: the totals and what the Thread's own messages weigh");
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_breakdown_from_before_the_last_message_is_not_drawn_as_current_and_one_press_asks_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["compact", "context"], Given::Older);
    write_draft(cx, handle, &view, "half a message");
    forget_told();
    press(cx, handle, "chat-usage");
    let open = seen(cx, handle);
    assert!(part_names(&open).is_empty(), "an older breakdown is not drawn as what the context is now: {:?}", part_names(&open));
    assert!(open.contains_key("chat-usage-parts"), "the way to ask again is there: {:?}", names_with(&open, "chat-usage"));
    assert!(said_so().is_empty(), "the tray asks nothing by being open: {:?}", said_so());
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/context")], "the command is said once, as it would be typed");
    assert_eq!(draft_of(cx, &view), "half a message", "the draft is not what the lookup is sent from, and is not spent by it");
    // Mended to the new fact: the press leaves the tray open (it used to let it go, and the test opened it again), so the tray that is there says that the lookup is going and has nothing to press a second time.
    let open = seen(cx, handle);
    assert!(open.contains_key("chat-usage-title"), "the tray is still open: {:?}", names_with(&open, "chat-usage"));
    assert!(!open.contains_key("chat-usage-parts"), "the lookup is going, and there is no link to press again: {:?}", names_with(&open, "chat-usage"));
    assert_eq!(said_so(), [said_text("/context")], "no second lookup while the first is out: {:?}", said_so());
}

#[gpui_kit::test]
fn an_answer_that_comes_for_the_lookup_is_drawn_and_the_older_one_goes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "Claude Code", &["compact", "context"], Given::Older);
    press(cx, handle, "chat-usage");
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    // The agent answers the way an agent does, with the Thread told of it.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::ContextParts { parts: said_by_claude(2_000), older: false }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
    // Mended to the new fact: the tray stayed open on the press, so the answer is drawn in the tray that is there (the test used to open it again).
    let open = seen(cx, handle);
    assert!(open.contains_key(format!("chat-usage-part-{}", Known::TOOLS).as_str()), "the answer is drawn: {:?}", names_with(&open, "chat-usage"));
}

#[gpui_kit::test]
fn a_lookup_whose_turn_ends_without_a_breakdown_says_so_and_is_not_sent_again_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "Claude Code", &["compact", "context"], Given::Nothing);
    forget_told();
    press(cx, handle, "chat-usage");
    press(cx, handle, "chat-usage-parts");
    cx.run_until_parked();
    assert_eq!(said_so(), [said_text("/context")], "one look, by the press");
    // The agent takes the turn for it and the tray is drawn while it works.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Working { doing: Some("Thinking".into()), secs: 0 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
    // Mended to the new fact: the tray is still open from the press (it used to be let go and opened again here).
    let open = seen(cx, handle);
    assert!(!open.contains_key("chat-usage-parts"), "while it is out there is nothing to press: {:?}", names_with(&open, "chat-usage"));
    // It answers in a sentence with no table, and the turn is over.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Said { text: "Nothing to report.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
    let open = seen(cx, handle);
    assert!(part_names(&open).is_empty(), "nothing is drawn that was not said: {:?}", part_names(&open));
    assert!(open.contains_key("chat-usage-gap"), "the tray says that it did not come: {:?}", names_with(&open, "chat-usage"));
    assert!(open.contains_key("chat-usage-parts"), "and the way to try again is back: {:?}", names_with(&open, "chat-usage"));
    assert_eq!(said_so(), [said_text("/context")], "nothing was sent again by itself: {:?}", said_so());
}

/// What a pointer must be able to reach in the tray, whatever it says, in either language and whether or not the agent has given its parts: the links that open the report, ask again and compact, the
/// minus and the plus, and every row of the legend are inside what the tray shows, not pushed out past its edge by a line that is longer than the tray (where they were drawn and could not be pressed).
#[gpui_kit::test]
fn every_link_and_row_of_the_tray_is_inside_it_where_a_pointer_can_reach_it(cx: &mut TestAppContext) {
    for (given, russian) in [(Given::Nothing, false), (Given::Current, false), (Given::Older, false), (Given::Nothing, true), (Given::Current, true), (Given::Older, true)] {
        let _speaking = russian.then(|| crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru));
        let _link = crate::terminal::pretend_link_up();
        let (_guard, handle, _terminal, _view) = thread(cx, "Claude Code", &["compact", "context"], given);
        forget_told();
        press(cx, handle, "chat-usage");
        let open = seen(cx, handle);
        let window = cx.update_window(handle, |_, window, _| window.viewport_size()).unwrap();
        let (window_w, window_h) = (f32::from(window.width), f32::from(window.height));
        let pressable: Vec<&String> = open
            .keys()
            .filter(|name| matches!(name.as_str(), "chat-usage-report" | "chat-usage-fold" | "chat-usage-parts" | "chat-usage-compact") || name.starts_with("chat-usage-part-"))
            .collect();
        for needed in ["chat-usage-report", "chat-usage-fold", "chat-usage-parts", "chat-usage-compact"] {
            assert!(pressable.iter().any(|name| name.as_str() == needed), "{given:?} russian {russian}: the tray has {needed}: {:?}", names_with(&open, "chat-usage"));
        }
        for name in pressable {
            let (x, y, w, h) = open[name];
            let shown = crate::probe::visible_part(name).unwrap_or_else(|| panic!("{given:?} russian {russian}: {name} was drawn"));
            assert!((shown[2] - w).abs() < 1.0 && (shown[3] - h).abs() < 1.0, "{given:?} russian {russian}: {name} is cut off by the tray's edge: it stands at {:?} and {:?} of it is shown", (x, y, w, h), shown);
            assert!(x >= 0.0 && y >= 0.0 && x + w <= window_w && y + h <= window_h, "{given:?} russian {russian}: {name} is in the window: {:?} of {window_w} by {window_h}", (x, y, w, h));
        }
        assert!(said_so().is_empty(), "looking at the tray asks the agent nothing: {:?}", said_so());
    }
}

/// The report of an agent that gave only totals has no ring (there is no part to draw one of) and the figures of the tray: a line and one bar. Where the agent can be asked the report has ONE place that
/// asks: the note under the figures where there are no parts or they are from before, and the header's button only where there are parts and nothing says otherwise.
#[gpui_kit::test]
fn a_report_of_totals_has_no_ring_and_the_question_is_asked_in_one_place(cx: &mut TestAppContext) {
    // (who, what it advertises, what the Thread holds of the parts) -> where the sheet asks: the note's link, the header's button, or nowhere.
    let table: [(&str, &[&str], Given, Option<&str>); 4] = [
        ("Claude Code", &["compact", "context"], Given::Nothing, Some("chat-report-ask")),
        ("Claude Code", &["compact", "context"], Given::Older, Some("chat-report-ask")),
        ("Claude Code", &["compact", "context"], Given::Current, Some("chat-report-refresh")),
        ("Codex", &["compact"], Given::Nothing, None),
    ];
    for (who, advertised, given, asks_in) in table {
        let (_guard, handle, _terminal, view) = thread(cx, who, advertised, given);
        forget_told();
        press(cx, handle, "chat-usage");
        press(cx, handle, "chat-usage-report");
        assert!(report_is_up(cx, &view), "{who} {given:?}: the report is up");
        let shown = seen(cx, handle);
        assert!(shown.contains_key("chat-report-title"), "{who} {given:?}: {:?}", names_with(&shown, "chat-report"));
        // A ring is the parts that the agent named: with none there is the line of the figures and the bar of the tray.
        assert_eq!(shown.contains_key("chat-report-donut"), given != Given::Nothing, "{who} {given:?}: {:?}", names_with(&shown, "chat-report"));
        assert_eq!(shown.contains_key("chat-report-bar"), given == Given::Nothing, "{who} {given:?}: {:?}", names_with(&shown, "chat-report"));
        assert!(shown.contains_key("chat-report-used"), "{who} {given:?}: the count is said once, over the bar or beside the ring");
        let asking: Vec<&str> = ["chat-report-ask", "chat-report-refresh"].into_iter().filter(|name| shown.contains_key(*name)).collect();
        assert_eq!(asking, asks_in.into_iter().collect::<Vec<_>>(), "{who} {given:?}: one place to ask, or none where the agent cannot be asked");
        assert!(said_so().is_empty(), "{who} {given:?}: showing the report asks the agent nothing: {:?}", said_so());
    }
}
