//! The live cards of the Diagnostics page in a window (`diagnostics_live.rs`, b1708): that all four are closed when the page is opened and a closed card is one row that says how it stands, what the
//! events card lists and what its `Copy` and `Clear` do, that the GPU card keeps nothing while it is closed and tells the shares once two readings are in, that the connections card lists the
//! sessions that are open, that the console sends only questions and says why it did not send the rest, and that the one search finds each card by the words a person would type. Nothing
//! here asks the session server, reads the GPU or starts a timer: a test says what the readings found (`live_gpu_in`) and what the server answered (`console_answered`), as the page's own tick and its
//! thread do in the background. The stream of events is one for each test (`diag_live::events`), so a test that empties it is not heard by another. What a card says in words is not pinned here: a
//! test reads the state of a card from the dump (`said`), from the ink of its line and from the figures in it.

use super::*;
use crate::diag_live::{calls, events, gpu};
use crate::session::Condition;
use crate::settings_ui::diagnostics_live::{reply_lines, LiveView, REPLY_LINES};
use crate::settings_ui::diagnostics_page::Ink;
use gpui_kit::ClipboardItem;
use std::time::{Duration, Instant};

const CARDS: [&str; 4] = ["diagnostics-live-events", "diagnostics-live-gpu", "diagnostics-live-links", "diagnostics-live-console"];

fn home() -> String {
    crate::os_paths::home_dir().to_string_lossy().into_owned()
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// The page does `change` to its own view, in its window.
fn apply(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, change: impl FnOnce(&mut SettingsView, &mut Window, &mut Context<SettingsView>)) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| change(view, window, cx))).expect("the window is open");
}

/// The button of a card is pressed, as a person scrolls to it and presses it.
fn tap(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    super::cursor_rows::into_view(cx, handle, view, name);
    click(cx, handle, name);
    drawn(cx, handle)
}

/// The rows that the search lists for what was typed.
fn search_titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, String)> {
    apply(cx, handle, view, |view, window, cx| {
        view.search.update(cx, |field, cx| field.clear(window, cx));
        view.type_search(typed, window, cx);
    });
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, ..)| (*page, title.to_string())).collect())
}

/// The line that a card says under its title, and the ink it is in.
fn summary(cx: &mut TestAppContext, view: &Entity<SettingsView>, card: LiveView) -> (String, Ink) {
    cx.update(|cx| view.read(cx).live_summary(card))
}

fn reading(at: Instant, busy: Option<u32>, clients: &[(u32, &str, u64)]) -> gpu::Reading {
    gpu::Reading { at, busy, clients: clients.iter().map(|(pid, name, nanos)| gpu::Client { pid: *pid, name: name.to_string(), nanos: *nanos }).collect() }
}

/// The lines of the dump that begin with `start`.
fn lines_of(seen: &str, start: &str) -> Vec<String> {
    seen.lines().filter(|line| line.starts_with(start)).map(str::to_string).collect()
}

#[gpui_kit::test]
fn the_four_cards_stand_closed_before_the_report_and_a_closed_card_has_only_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    events::clear();
    let boxes = drawn(cx, handle);
    for name in CARDS {
        assert!(boxes.has(name), "{name} is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-live")).collect::<Vec<_>>());
    }
    for gone in ["diagnostics-events-copy", "diagnostics-events-clear", "diagnostics-console-send", "diagnostics-console-field", "diagnostics-console-copy"] {
        assert!(!boxes.has(gone), "{gone} is drawn while its card is closed");
    }
    for pair in CARDS.windows(2) {
        assert!(boxes.at(pair[0]).bottom() <= boxes.at(pair[1]).y + 0.5, "{} is over {}", pair[0], pair[1]);
    }
    // The pin that the cards stand before the report is DELETED with the calm page (a pin of look, rule 8): the report is in the card and the cards are behind `More`.
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics live: events closed, gpu closed, connections closed, console closed\n"), "{seen}");
    // A closed card says how it stands without reading anything, and what it says follows what happened.
    for card in LiveView::ALL {
        assert!(!summary(cx, &view, card).0.is_empty(), "{card:?} says nothing under its title");
    }
    let before = summary(cx, &view, LiveView::Events).0;
    events::record(events::Kind::Window, "the window woke");
    let after = summary(cx, &view, LiveView::Events).0;
    assert_ne!(before, after, "the line of the events moves with the events");
}

#[gpui_kit::test]
fn the_events_card_lists_the_newest_first_and_copy_has_every_event_without_a_token_and_clear_empties_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    events::clear();
    for number in 0..15 {
        events::record_at(1_700_000_000 + number, events::Kind::Link, &format!("event number {number}"));
    }
    events::record_at(1_700_000_100, events::Kind::Agent, &format!("claude in {}/project said Authorization: Bearer abcdefghijklmnopqrstuvwxyz012345", home()));
    let newest = events::clock(&crate::zone::Zone::local(), 1_700_000_100);
    let (says, ink) = summary(cx, &view, LiveView::Events);
    assert!(says.contains("16") && says.contains(&newest), "the count and the time of the newest are said: {says}");
    assert_eq!(ink, Ink::Quiet);
    tap(cx, handle, &view, "diagnostics-live-events");
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics live: events open, gpu closed"), "{seen}");
    assert!(!seen.contains("abcdefghijklmnopqrstuvwxyz012345"), "a token is taken out before an event is kept: {seen}");
    let listed = lines_of(&seen, "  diagnostics event: ");
    assert_eq!(listed.len(), 12, "the card lists the newest twelve: {listed:?}");
    assert!(listed[0].starts_with("  diagnostics event: agent claude in "), "the newest is first: {}", listed[0]);
    assert!(listed[11].ends_with("event number 4"), "and the twelfth is the fifth oldest: {}", listed[11]);
    assert!(!seen.contains("event number 3\n"), "the older ones are not listed");
    // Copy has all sixteen, the oldest first, with the home as a tilde and no token.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("diagnostics-events-copy") && boxes.has("diagnostics-events-clear"), "{:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-events")).collect::<Vec<_>>());
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    tap(cx, handle, &view, "diagnostics-events-copy");
    let copied = clipboard(cx).expect("the events were copied");
    let lines: Vec<&str> = copied.lines().collect();
    assert_eq!(lines.len(), 16, "{copied}");
    assert!(lines[0].ends_with("event number 0") && lines[15].contains("claude in "), "{copied}");
    assert!(!copied.contains("abcdefghijklmnopqrstuvwxyz012345"), "a token is taken out: {copied}");
    if home().len() > 1 {
        assert!(!copied.contains(&home()) && copied.contains("~/project"), "the home folder is written ~: {copied}");
    }
    drawn(cx, handle);
    // Clear empties the list, and with nothing to copy there is no button for it.
    tap(cx, handle, &view, "diagnostics-events-clear");
    assert!(events::recent().is_empty());
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics events kept: 0\n"), "{seen}");
    assert!(lines_of(&seen, "  diagnostics event: ").is_empty(), "{seen}");
    // The button of the card closes it.
    let boxes = tap(cx, handle, &view, "diagnostics-live-events");
    assert!(said(cx, &view).contains("events closed"), "{}", said(cx, &view));
    assert!(!boxes.has("diagnostics-events-clear"));
}

#[gpui_kit::test]
fn the_gpu_card_keeps_nothing_while_it_is_closed_and_tells_the_shares_when_two_readings_are_in(cx: &mut TestAppContext) {
    if !gpu::available() {
        return;
    }
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    let start = Instant::now();
    let first = reading(start, Some(40), &[(1, "WindowServer", 1_000_000_000), (2, "Cursio", 0)]);
    let second = reading(start + Duration::from_secs(1), Some(40), &[(1, "WindowServer", 1_250_000_000), (2, "Cursio", 100_000_000)]);
    // A reading that comes while the card is closed is let go.
    apply(cx, handle, &view, |view, _, _| view.live_gpu_in(Some(first.clone())));
    tap(cx, handle, &view, "diagnostics-live-gpu");
    assert!(said(cx, &view).contains("  diagnostics gpu: reading\n"), "nothing was kept while it was closed: {}", said(cx, &view));
    apply(cx, handle, &view, |view, _, _| {
        view.live_gpu_in(Some(first.clone()));
        view.live_gpu_in(Some(second.clone()));
    });
    drawn(cx, handle);
    let (says, ink) = summary(cx, &view, LiveView::Gpu);
    assert!(says.contains("40"), "how busy the device is is said: {says}");
    assert_eq!(ink, Ink::Quiet);
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics gpu: busy 40%\n"), "{seen}");
    assert_eq!(lines_of(&seen, "  diagnostics gpu program: "), ["  diagnostics gpu program: WindowServer 25%", "  diagnostics gpu program: Cursio 10%"], "the biggest first: {seen}");
    // A device that is nearly full is worth a look.
    let hot = reading(start + Duration::from_secs(2), Some(95), &[(1, "WindowServer", 1_250_000_000)]);
    apply(cx, handle, &view, |view, _, _| view.live_gpu_in(Some(hot.clone())));
    assert_eq!(summary(cx, &view, LiveView::Gpu).1, Ink::Care);
    // A reading of nothing is said, and a card that is closed forgets all.
    apply(cx, handle, &view, |view, _, _| view.live_gpu_in(None));
    assert!(said(cx, &view).contains("  diagnostics gpu: silent\n"), "{}", said(cx, &view));
    assert_eq!(summary(cx, &view, LiveView::Gpu).1, Ink::Care);
    tap(cx, handle, &view, "diagnostics-live-gpu");
    tap(cx, handle, &view, "diagnostics-live-gpu");
    assert!(said(cx, &view).contains("  diagnostics gpu: reading\n"), "closed and opened again, it has read nothing: {}", said(cx, &view));
}

#[gpui_kit::test]
fn the_connections_card_lists_each_session_that_is_open_and_how_it_stands(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    let session = crate::session::stand_in_session("card-computer");
    tap(cx, handle, &view, "diagnostics-live-links");
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics connection: card-computer; up; 0 panes\n"), "{seen}");
    crate::session::stand_in_condition(&session, Condition::Mending { tries: 2 });
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics connection: card-computer; mending; 0 panes\n"), "{seen}");
    assert_eq!(summary(cx, &view, LiveView::Links).1, Ink::Care, "a link that is being mended needs a look");
    drop(session);
    assert!(!said(cx, &view).contains("card-computer"), "a session that is gone is not listed");
}

#[gpui_kit::test]
fn the_console_sends_only_questions_and_says_why_it_did_not_send_the_rest(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    let boxes = tap(cx, handle, &view, "diagnostics-live-console");
    for name in ["diagnostics-console-field", "diagnostics-console-send", "diagnostics-console-template-list", "diagnostics-console-template-runs"] {
        assert!(boxes.has(name), "{name} is not drawn: {:?}", boxes.0.keys().filter(|key| key.starts_with("diagnostics-console")).collect::<Vec<_>>());
    }
    let refused = |cx: &mut TestAppContext| -> String { lines_of(&said(cx, &view), "  diagnostics console refused: ").first().cloned().unwrap_or_default() };
    // Nothing typed.
    tap(cx, handle, &view, "diagnostics-console-send");
    assert_eq!(refused(cx), "  diagnostics console refused: empty");
    // A request that changes something is named and not sent.
    apply(cx, handle, &view, |view, window, cx| view.console_put("Shutdown", window, cx));
    tap(cx, handle, &view, "diagnostics-console-send");
    assert_eq!(refused(cx), "  diagnostics console refused: not allowed: Shutdown");
    // A text that is no request says where the reader stopped.
    apply(cx, handle, &view, |view, window, cx| view.console_put("{\"Nonsense\":{}}", window, cx));
    tap(cx, handle, &view, "diagnostics-console-send");
    assert!(refused(cx).starts_with("  diagnostics console refused: not a request: unknown variant `Nonsense`"), "{}", refused(cx));
    // A text that is too long is not read.
    apply(cx, handle, &view, |view, window, cx| view.console_put(&"x".repeat(calls::MOST_REQUEST + 1), window, cx));
    tap(cx, handle, &view, "diagnostics-console-send");
    assert_eq!(refused(cx), "  diagnostics console refused: too long");
    assert!(!said(cx, &view).contains("diagnostics console call:"), "nothing was sent: {}", said(cx, &view));
    // A template clears what was said against the line before it.
    tap(cx, handle, &view, "diagnostics-console-template-list");
    assert_eq!(refused(cx), "", "{}", said(cx, &view));
}

#[gpui_kit::test]
fn every_refusal_has_words_of_its_own_and_the_ones_that_name_a_thing_say_it(cx: &mut TestAppContext) {
    let _ = cx;
    let all = [calls::Refusal::Empty, calls::Refusal::TooLong, calls::Refusal::NotARequest("where it stopped".to_string()), calls::Refusal::NotAllowed("Shutdown".to_string())];
    let words: Vec<String> = all.iter().map(SettingsView::console_refusal_words).collect();
    assert_eq!(words.iter().collect::<std::collections::BTreeSet<_>>().len(), 4, "{words:?}");
    assert!(words[1].contains(&calls::MOST_REQUEST.to_string()), "the limit is said: {}", words[1]);
    assert!(words[2].contains("where it stopped"), "the reader's own words are said: {}", words[2]);
    assert!(words[3].contains("Shutdown"), "the kind that was refused is named: {}", words[3]);
}

#[gpui_kit::test]
fn a_template_puts_its_request_in_the_line_and_a_call_waits_for_its_answer_and_keeps_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    tap(cx, handle, &view, "diagnostics-live-console");
    tap(cx, handle, &view, "diagnostics-console-template-runs");
    assert_eq!(cx.update(|cx| view.read(cx).console_text(cx)).as_deref(), Some("{\"Runs\":{\"news\":false}}"));
    tap(cx, handle, &view, "diagnostics-console-send");
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics console: 1 calls\n") && seen.contains("  diagnostics console call: Runs waiting\n"), "{seen}");
    let (says, _) = summary(cx, &view, LiveView::Console);
    assert!(says.contains('1'), "the number of the requests is said: {says}");
    // Another press while a call is out sends nothing more.
    tap(cx, handle, &view, "diagnostics-console-send");
    assert!(said(cx, &view).contains("  diagnostics console: 1 calls\n"));
    // The answer comes in.
    let id = cx.update(|cx| view.read(cx).console_newest(cx)).expect("a call");
    let answer = calls::Answer { ok: true, why: String::new(), text: format!("{{\n  \"Runs\": [],\n  \"in\": \"{}/folder\"\n}}", home()) };
    apply(cx, handle, &view, |view, _, _| view.console_answered(id, "Runs", Ok(answer), Duration::from_millis(12)));
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics console call: Runs answered\n"), "{seen}");
    assert_eq!(summary(cx, &view, LiveView::Console).1, Ink::Good);
    assert!(boxes.has("diagnostics-console-copy"), "an answer can be copied");
    // Copy puts what was sent and what came back on the clipboard, with the home as a tilde.
    tap(cx, handle, &view, "diagnostics-console-copy");
    let copied = clipboard(cx).expect("the reply was copied");
    assert!(copied.starts_with("{\"Runs\":{\"news\":false}}\n{\n"), "{copied}");
    if home().len() > 1 {
        assert!(copied.contains("~/folder") && !copied.contains(&home()), "{copied}");
    }
    // Another call fails, and says why.
    tap(cx, handle, &view, "diagnostics-console-template-list");
    tap(cx, handle, &view, "diagnostics-console-send");
    let id = cx.update(|cx| view.read(cx).console_newest(cx)).expect("a call");
    apply(cx, handle, &view, |view, _, _| view.console_answered(id, "List", Err("no session server is running".to_string()), Duration::from_millis(3)));
    let seen = said(cx, &view);
    assert!(seen.contains("  diagnostics console call: List failed: no session server is running\n"), "{seen}");
    let (says, ink) = summary(cx, &view, LiveView::Console);
    assert!(says.contains('2') && ink == Ink::Care, "two requests were sent and the last one failed: {says}");
    // Clear lets the calls that are over go.
    drawn(cx, handle);
    tap(cx, handle, &view, "diagnostics-console-clear");
    assert!(said(cx, &view).contains("  diagnostics console: 0 calls\n"));
}

#[gpui_kit::test]
fn the_server_answers_with_an_error_and_the_call_is_failed_with_the_servers_words_and_the_stream_says_what_became_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    events::clear();
    tap(cx, handle, &view, "diagnostics-live-console");
    apply(cx, handle, &view, |view, window, cx| view.console_put("\"List\"", window, cx));
    tap(cx, handle, &view, "diagnostics-console-send");
    let id = cx.update(|cx| view.read(cx).console_newest(cx)).expect("a call");
    let answer = calls::Answer { ok: false, why: "no pane 9".to_string(), text: "{\n  \"Error\": {}\n}".to_string() };
    apply(cx, handle, &view, |view, _, _| view.console_answered(id, "List", Ok(answer), Duration::from_millis(5)));
    assert!(said(cx, &view).contains("  diagnostics console call: List failed: no pane 9\n"), "{}", said(cx, &view));
    let recorded: Vec<events::Event> = events::recent().into_iter().filter(|event| event.kind == events::Kind::Call).collect();
    assert_eq!(recorded.len(), 2, "the call was sent and it failed: {recorded:?}");
    assert!(recorded.iter().all(|event| event.words.contains("List")), "{recorded:?}");
    assert!(recorded[1].words.contains("no pane 9"), "the stream says why it failed: {recorded:?}");
}

#[gpui_kit::test]
fn the_one_search_finds_each_card_by_the_words_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    for (query, card) in [
        ("gpu", LiveView::Gpu),
        ("graphics share", LiveView::Gpu),
        ("event stream", LiveView::Events),
        ("connections", LiveView::Links),
        ("ssh link", LiveView::Links),
        ("api console", LiveView::Console),
        ("json request", LiveView::Console),
    ] {
        let hits = search_titles(cx, handle, &view, query);
        assert!(hits.contains(&(Page::Diagnostics, card.title().to_string())), "{query:?}: {hits:?}");
    }
}

#[gpui_kit::test]
fn a_tick_of_a_test_reads_no_gpu_and_starts_no_timer_so_nothing_runs_behind_a_test(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    tap(cx, handle, &view, "diagnostics-live-gpu");
    apply(cx, handle, &view, |view, _, cx| view.live_tick(cx));
    assert!(!cx.update(|cx| view.read(cx).live_is_running()), "no timer and no reading is out in a test");
    assert!(said(cx, &view).contains("gpu open"), "{}", said(cx, &view));
}

#[test]
fn a_long_reply_shows_its_first_lines_and_counts_the_rest() {
    let long = (1..=REPLY_LINES + 7).map(|number| format!("line {number}")).collect::<Vec<_>>().join("\n");
    let (shown, left) = reply_lines(&long);
    assert_eq!((shown.len(), left), (REPLY_LINES, 7));
    assert_eq!(shown.first().map(String::as_str), Some("line 1"));
    assert_eq!(shown.last().map(String::as_str), Some(format!("line {REPLY_LINES}").as_str()));
    assert_eq!(reply_lines("one\ntwo"), (vec!["one".to_string(), "two".to_string()], 0));
    assert_eq!(reply_lines(""), (Vec::new(), 0));
}

#[gpui_kit::test]
fn copy_reply_has_every_line_of_an_answer_that_the_card_cut(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    tap(cx, handle, &view, "diagnostics-live-console");
    apply(cx, handle, &view, |view, window, cx| view.console_put("\"List\"", window, cx));
    tap(cx, handle, &view, "diagnostics-console-send");
    let id = cx.update(|cx| view.read(cx).console_newest(cx)).expect("a call");
    let lines = REPLY_LINES + 30;
    let text = (1..=lines).map(|number| format!("line {number}")).collect::<Vec<_>>().join("\n");
    let answer = calls::Answer { ok: true, why: String::new(), text };
    apply(cx, handle, &view, |view, _, _| view.console_answered(id, "List", Ok(answer), Duration::from_millis(7)));
    drawn(cx, handle);
    tap(cx, handle, &view, "diagnostics-console-copy");
    let copied = clipboard(cx).expect("the reply was copied");
    assert!(copied.contains("line 1\n") && copied.contains(&format!("line {lines}\n")), "{copied}");
    assert_eq!(copied.lines().count(), lines + 1, "what was sent, then every line of the answer");
}

#[gpui_kit::test]
fn the_line_of_the_console_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The cards stand behind `More` of the calm page: a script opens it first.
    super::diagnostics::open_more(cx, handle, &view);
    tap(cx, handle, &view, "diagnostics-live-console");
    let field = cx.update(|cx| view.read(cx).console_field().cloned()).expect("the card made its line when it was opened");
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    assert_ne!(dark, light);
    for told in [light, dark] {
        apply(cx, handle, &view, |view, _, cx| view.set_theme(told, cx));
        assert_eq!(cx.update(|cx| field.read(cx).theme()), told, "the line of the console is in the scheme that the window changed to");
    }
}
