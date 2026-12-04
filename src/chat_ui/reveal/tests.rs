//! The pace of the answer that is being written, round the governor: which answer is paced and which is not, what the rows are made of while it
//! is, and where it lets go. The first group is of the rules alone (a log, the cache of the rows and the times); the second is in a window,
//! where no agent runs and the program of the pane is told by hand. The clock is the test's own.

use super::super::code_blocks::{SaidCache, SaidStore, ensure_said};
use crate::probe;
use super::super::window_tests::chat_window;
use super::*;
use crate::chat::{ChatLog, Event, How};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) fn user() -> Event {
    Event::User { text: "go".into(), queued: false, files: Vec::new() }
}

pub(super) fn said(text: &str, fresh: bool) -> Event {
    Event::Said { text: text.into(), fresh }
}

pub(super) fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

/// Words that end in a space, so that a piece of them never ends in the middle of one.
pub(super) fn words(n: usize) -> String {
    (0..n).map(|k| format!("word{k} ")).collect()
}

pub(super) fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

/// A moment, `ms` after the first one of the test.
pub(super) fn at(ms: u64) -> Instant {
    static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *BASE.get_or_init(Instant::now) + Duration::from_millis(ms)
}

pub(super) fn running(text: &str) -> ChatLog {
    log_of(vec![user(), Event::Started, said(text, true)])
}

// ---- the rules ----

#[test]
fn only_the_last_answer_of_a_turn_that_is_at_work_is_paced() {
    let text = words(60);
    let cache = SaidCache::default();
    let mut pace = Reveal::default();
    pace.advance(&running(&text), &cache, false, true, at(0));
    assert!(!pace.is_idle(), "an answer that is being written is paced");

    for (what, log, away, allowed) in [
        ("an answer that is finished", log_of(vec![user(), Event::Started, said(&text, true), done()]), false, true),
        ("a reader who is away from the end", running(&text), true, true),
        ("motion that is not wanted", running(&text), false, false),
        ("a tool after the answer", log_of(vec![user(), Event::Started, said(&text, true), Event::ToolBegan { id: "t".into(), title: "Read".into(), kind: "read".into(), parent: None, agent: None, args: None }]), false, true),
        ("a thought", log_of(vec![user(), Event::Started, Event::Thought { text: "hm".into() }]), false, true),
        ("the user's own words", log_of(vec![said(&text, true), user()]), false, true),
    ] {
        let cache = SaidCache::default();
        let mut pace = Reveal::default();
        let outcome = pace.advance(&log, &cache, away, allowed, at(0));
        assert!(pace.is_idle(), "{what} is not paced");
        assert!(!outcome.changed && outcome.next.is_none(), "{what}: nothing is asked of the rows or of a frame");
        assert_eq!(cache.cut(), None, "{what}: the rows are made of all that came");
    }
}

#[test]
fn what_the_rows_are_made_of_is_the_cut_and_a_step_that_moves_it_says_so() {
    let text = words(80);
    let log = running(&text);
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    let first = pace.advance(&log, &cache, false, true, at(0));
    let (ix, bytes) = cache.cut().expect("the first words are cut at their place");
    assert_eq!(ix, 1, "the answer is the last item");
    assert!(first.changed && bytes > 0 && bytes < text.len(), "the first words are in view, and not all: {bytes} of {}", text.len());
    // The same step again: the same cut, and the rows are not made again.
    let again = pace.advance(&log, &cache, false, true, at(10));
    assert!(!again.changed, "a frame in the same step moves nothing");
    let (mut last, mut moves) = (bytes, 0);
    for ms in (16..1000).step_by(16) {
        let before = cache.cut();
        let outcome = pace.advance(&log, &cache, false, true, at(ms));
        let (_, now) = cache.cut().expect("it is cut while the turn runs");
        assert!(now >= last, "at {ms} ms: the cut went back from {last} to {now}");
        assert_eq!(outcome.changed, before != cache.cut(), "at {ms} ms: `changed` says whether the cut moved");
        moves += usize::from(now != last);
        last = now;
    }
    assert_eq!(last, text.len(), "all of it is in view in the end");
    assert!((5..=12).contains(&moves), "the rest of it comes in a few steps and not in one: {moves}");
}

#[test]
fn a_burst_is_spread_and_a_frame_is_asked_for_only_while_something_is_to_come() {
    let first = words(8);
    let mut text = first.clone();
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&running(&text), &cache, false, true, at(0));
    // A pause: nothing is to come, and nothing is asked for.
    let quiet = pace.advance(&running(&text), &cache, false, true, at(500));
    assert_eq!(quiet.next, None);
    text.push_str(&words(70));
    let log = running(&text);
    let (mut seen, mut asked) = (Vec::new(), 0);
    for ms in (1000..1600).step_by(16) {
        let outcome = pace.advance(&log, &cache, false, true, at(ms));
        seen.push((ms, cache.cut().unwrap().1));
        asked += usize::from(outcome.next.is_some());
        if ms >= 1400 {
            assert_eq!(outcome.next, None, "at {ms} ms: all is in view and a frame is asked for");
        }
    }
    let total = text.len();
    assert!(seen[0].1 < total / 2, "the burst is not in view in the frame it came in: {seen:?}");
    assert!(seen.windows(2).all(|pair| pair[0].1 <= pair[1].1), "it only goes forward: {seen:?}");
    assert_eq!(seen.last().unwrap().1, total, "and it ends at all of it");
    assert!(asked > 3, "a burst takes some steps");
}

#[test]
fn the_end_of_the_turn_brings_what_is_left_into_view_and_lets_go() {
    let mut text = words(8);
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&running(&text), &cache, false, true, at(0));
    text.push_str(&words(300));
    pace.advance(&running(&text), &cache, false, true, at(1000));
    let before = cache.cut().unwrap().1;
    assert!(before < text.len(), "a burst of some thousand characters is on its way");
    let over = log_of(vec![user(), Event::Started, said(&text, true), done()]);
    let (mut let_go, mut last) = (None, before);
    for ms in (1016..1300).step_by(16) {
        let outcome = pace.advance(&over, &cache, false, true, at(ms));
        if let Some((_, bytes)) = cache.cut() {
            assert!(bytes >= last, "at {ms} ms: the cut went back");
            last = bytes;
        } else if let_go.is_none() {
            let_go = Some(ms);
            assert!(outcome.changed, "the rows are made once more, of all of it");
        }
    }
    let let_go = let_go.expect("the pace lets go");
    assert!(let_go - 1016 <= 150, "the end of the turn was told at 1016 ms and all is in view at {let_go}");
    assert!(pace.is_idle());
}

#[test]
fn a_pace_that_the_page_ends_shows_all_that_came_at_the_next_look_and_lets_go_whatever_the_clock_says() {
    let text = words(400);
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    assert!(!pace.end_at_once(), "no answer is paced: nothing is ended");
    pace.advance(&running(&text), &cache, false, true, at(0));
    pace.advance(&running(&text), &cache, false, true, at(34));
    let (_, begun) = cache.cut().expect("the answer is on its way");
    assert!(begun < text.len() / 2, "{begun} of {}", text.len());
    // The page lands the move of the message: the reader is away from the end from now on, and the clock is where it was (`fix222`).
    assert!(pace.end_at_once());
    let outcome = pace.advance(&running(&text), &cache, true, true, at(34));
    assert!(outcome.changed && outcome.next.is_none(), "all of it is in view at this look, and no frame is asked for");
    assert!(pace.is_idle() && cache.cut().is_none(), "the pace let go and the rows are made of all that came");
    // The next look does not begin it again for a reader who is away.
    let later = pace.advance(&running(&text), &cache, true, true, at(50));
    assert!(pace.is_idle() && !later.changed && cache.cut().is_none());
}

#[test]
fn a_conversation_that_begins_again_lets_go_of_the_pace() {
    let text = words(60);
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&running(&text), &cache, false, true, at(0));
    assert!(!pace.is_idle());
    let outcome = pace.advance(&log_of(vec![Event::Reset]), &cache, false, true, at(100));
    assert!(pace.is_idle() && cache.cut().is_none() && outcome.changed);
}

#[test]
fn an_answer_that_was_in_view_when_the_reader_comes_back_goes_on_from_there() {
    let text = words(120);
    let cache = SaidCache::default();
    // The rows were last made for the first 100 bytes (the reader was away while the rest came).
    ensure_said(&cache, 1, &text[..100]);
    let mut pace = Reveal::default();
    let outcome = pace.advance(&running(&text), &cache, false, true, at(0));
    let (_, bytes) = cache.cut().unwrap();
    assert!(bytes >= 100 && bytes < text.len(), "{bytes}");
    assert!(outcome.next.is_some(), "the rest comes in as a piece does");
}

// ---- in a window ----

pub(super) fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
    })
    .unwrap();
}

/// A frame `ms` of the test's clock after the last one, as the timer of the pace would have asked for it.
pub(super) fn step(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .unwrap();
}

/// How many characters of the last answer the rows are made of, and how many came.
pub(super) fn in_view(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (usize, usize) {
    cx.read(|cx| {
        let this = view.read(cx);
        let log = this.terminal.read(cx).chat().expect("a conversation");
        let ix = log.items.iter().rposition(|item| matches!(item, Item::Said(_))).expect("an answer");
        let Item::Said(text) = &log.items[ix] else { unreachable!() };
        (cut::chars_of(this.said_blocks.shown(ix, text)), cut::chars_of(text))
    })
}

pub(super) fn open_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(640.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_burst_comes_into_view_over_a_few_steps_and_the_timer_is_gone_when_all_is_in_view(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said(&words(8), true)]);
    let (shown, came) = in_view(&view, cx);
    assert!(shown > 0 && shown <= came, "the first words of an answer are in view as they come: {shown} of {came}");
    for _ in 0..6 {
        step(cx, handle, &view, 16);
    }
    assert_eq!(in_view(&view, cx).0, came, "the rest of a first piece is in view after a few steps");
    assert!(cx.read(|cx| !view.read(cx).reveal.is_asleep()), "nothing is to come, so no timer is set");

    tell(cx, handle, &terminal, &view, &[said(&words(70), false)]);
    let (shown, came) = in_view(&view, cx);
    assert!(shown < came / 2, "the burst is not all in view in the frame it came in: {shown} of {came}");
    assert!(cx.read(|cx| view.read(cx).reveal.is_asleep()), "the next step is asked for by a timer");
    assert!(cx.read(|cx| view.read(cx).reveal.waiting()) > came / 2, "most of the burst waits");
    let mut last = shown;
    for _ in 0..30 {
        step(cx, handle, &view, 16);
        let (now, came_now) = in_view(&view, cx);
        assert!(now >= last && now <= came_now, "the cut goes forward and not past what came: {last} -> {now} of {came_now}");
        last = now;
    }
    assert_eq!(last, came, "all of it is in view after half a second");
    assert_eq!(cx.read(|cx| view.read(cx).reveal.waiting()), 0);
    assert!(cx.read(|cx| !view.read(cx).reveal.is_asleep()), "and the timer is gone: a Thread with nothing to come asks for no frame");
    assert!(cx.read(|cx| !view.read(cx).reveal.is_idle()), "the turn still runs, so the answer is still the one that is paced");

    tell(cx, handle, &terminal, &view, &[done()]);
    step(cx, handle, &view, 200);
    assert!(cx.read(|cx| view.read(cx).reveal.is_idle()), "the end of the turn lets go");
    assert_eq!(cx.read(|cx| view.read(cx).said_blocks.cut()), None);
    assert_eq!(in_view(&view, cx).0, came);
}

#[gpui_kit::test]
fn an_answer_that_is_finished_when_the_window_opens_is_not_paced(cx: &mut TestAppContext) {
    let text = words(200);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![user(), Event::Started, said(&text, true), done()]);
    open_at(cx, handle, 860.0);
    step(cx, handle, &view, 16);
    assert!(cx.read(|cx| view.read(cx).reveal.is_idle()), "a session that was restored is shown as it always was");
    let (shown, came) = in_view(&view, cx);
    assert_eq!(shown, came);
}

#[gpui_kit::test]
fn find_counts_the_words_that_came_and_the_rows_are_made_of_those_in_view(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said(&words(8), true)]);
    // The last word of the burst is not in view in the frame it came in, and Find has it.
    tell(cx, handle, &terminal, &view, &[said(&format!("{}needle ", words(70)), false)]);
    let (shown, came) = in_view(&view, cx);
    assert!(shown < came, "the burst is on its way");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.open_find(window, cx);
            view.find_type("needle", window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(cx.read(|cx| view.read(cx).find.count()), 1, "Find searches all that came, as the history rail reads it");
}

#[gpui_kit::test]
fn a_long_answer_is_made_of_the_rows_of_the_blocks_in_view(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said("A first paragraph of the answer.\n\n", true)]);
    // Forty paragraphs at once: the answer is cut into a row for each block, and the rows are of the blocks that are in view.
    let burst: String = (0..40).map(|k| format!("Paragraph {k} says {}\n\n", words(12))).collect();
    tell(cx, handle, &terminal, &view, &[said(&burst, false)]);
    let parts = |cx: &mut TestAppContext| cx.read(|cx| view.read(cx).rows.iter().filter(|row| row.ix == 1).count());
    let at_first = parts(cx);
    assert!((1..40).contains(&at_first), "{at_first} rows of the answer when the burst has come, and the burst is on its way");
    for _ in 0..40 {
        step(cx, handle, &view, 16);
    }
    let at_last = parts(cx);
    assert!(at_last > at_first, "more of the blocks are in view later: {at_first} -> {at_last}");
    assert!(at_last >= 41 - 1, "all the blocks of the answer are rows when all of it is in view: {at_last}");
    assert_eq!(in_view(&view, cx).0, in_view(&view, cx).1);
}

/// The height that the probe of `name` drew in the last frame, in points.
pub(super) fn height_of(name: &str) -> f32 {
    let all = probe::all();
    let rest = all.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).unwrap_or_else(|| panic!("{name} is not drawn"));
    rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok()).nth(3).expect("a height")
}

#[gpui_kit::test]
fn a_short_answer_grows_in_its_one_row_as_its_words_come_into_view(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 420.0);
    tell(cx, handle, &terminal, &view, &[said(&words(6), true)]);
    for _ in 0..6 {
        step(cx, handle, &view, 16);
    }
    let one_line = height_of("chat-said-1");
    // Four short paragraphs at once (under the size that cuts an answer into rows): the row is not as tall as it will be in the frame that they came in.
    let burst: String = (0..4).map(|k| format!("Paragraph {k} says {}\n\n", words(14))).collect();
    tell(cx, handle, &terminal, &view, &[said(&burst, false)]);
    let at_once = height_of("chat-said-1");
    for _ in 0..40 {
        step(cx, handle, &view, 16);
    }
    let whole = height_of("chat-said-1");
    assert!(at_once < whole - 40.0, "the row grows as the words come into view: {one_line} -> {at_once} in the frame that they came -> {whole}");
    assert_eq!(in_view(&view, cx).0, in_view(&view, cx).1);
}

#[gpui_kit::test]
fn copy_gives_what_is_in_view_and_all_of_it_once_it_is_all_in_view(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said(&words(8), true)]);
    tell(cx, handle, &terminal, &view, &[said(&words(70), false)]);
    let (shown, came) = in_view(&view, cx);
    assert!(shown < came);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.copy_message(1, cx))).unwrap();
    let copied = cx.read_from_clipboard().and_then(|item| item.text()).expect("something was copied");
    assert!(copied.chars().count() <= shown, "{} characters were copied and {shown} are in view", copied.chars().count());
    for _ in 0..40 {
        step(cx, handle, &view, 16);
    }
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.copy_message(1, cx))).unwrap();
    let copied = cx.read_from_clipboard().and_then(|item| item.text()).expect("something was copied");
    assert!(copied.chars().count() >= came - 1, "all of it is copied once it is all in view: {} of {came}", copied.chars().count());
}

#[gpui_kit::test]
fn the_list_stays_at_the_end_while_a_long_burst_comes_into_view_and_the_turn_ends_with_its_footer(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said("A first paragraph of the answer.\n\n", true)]);
    // Sixty paragraphs at once: far taller than the pane, so the list is at its end only if it goes with the answer as the answer grows.
    let burst: String = (0..60).map(|k| format!("Paragraph {k} says {}\n\n", words(30))).collect();
    tell(cx, handle, &terminal, &view, &[said(&burst, false)]);
    let at_end = |cx: &mut TestAppContext| cx.read(|cx| !view.read(cx).list.read(cx).is_scrolled_up());
    assert!(at_end(cx), "the list is at its end in the frame that the burst came in");
    assert!(in_view(&view, cx).0 < in_view(&view, cx).1, "the burst is on its way");
    for k in 0..60 {
        step(cx, handle, &view, 16);
        assert!(at_end(cx), "the list goes with the end of the answer as it comes into view (step {k})");
    }
    assert_eq!(in_view(&view, cx).0, in_view(&view, cx).1, "all of it is in view");
    tell(cx, handle, &terminal, &view, &[done()]);
    step(cx, handle, &view, 200);
    assert!(at_end(cx), "the end of the turn leaves the list at its end");
    assert!(probe::all().contains("chat-footer-"), "the end of the turn has its footer row, as it has when the answer is not paced");
}

/// What the probe of the first name that starts with `prefix` drew in the last frame: left, top, width and height, in points.
fn box_of_first(prefix: &str) -> [f32; 4] {
    let all = probe::all();
    let rest = all.lines().find_map(|line| line.strip_prefix(prefix).and_then(|rest| rest.split_once(": ")).map(|(_, boxed)| boxed.to_string()));
    let numbers: Vec<f32> = rest.unwrap_or_else(|| panic!("no probe starts with {prefix}")).split_whitespace().filter_map(|n| n.parse().ok()).collect();
    [numbers[0], numbers[1], numbers[2], numbers[3]]
}

#[gpui_kit::test]
fn the_card_of_the_changes_with_its_undo_all_stands_below_an_answer_that_was_paced(cx: &mut TestAppContext) {
    use crate::chat::Detail;
    // A real folder with a checkpoint of the turn, as the tests of Undo All make one: the card has the button only where the turn can be undone.
    let dir = std::env::temp_dir().join(format!("cursio-reveal-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success(), "git init");
    let (scope, file) = ("chat-reveal-undo", dir.join("a.txt"));
    std::fs::write(&file, "before\n").unwrap();
    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&file, "after\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    let edit = [
        Event::ToolBegan { id: "t1".into(), title: "Edit a.txt".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edit a.txt".into(),
            ok: true,
            details: vec![Detail::File(file.to_string_lossy().into_owned()), Detail::Removed("before".into()), Detail::Added("after".into())],
            stopped: false,
        },
    ];
    tell(cx, handle, &terminal, &view, &edit);
    tell(cx, handle, &terminal, &view, &[said("The file is changed. ", true)]);
    // Four paragraphs at once, under the size that cuts an answer into rows: one row that grows while the turn is still at work.
    let burst: String = (0..4).map(|k| format!("Paragraph {k} says {}\n\n", words(30))).collect();
    tell(cx, handle, &terminal, &view, &[said(&burst, false)]);
    for _ in 0..4 {
        step(cx, handle, &view, 16);
    }
    assert!(in_view(&view, cx).0 < in_view(&view, cx).1, "the answer is still on its way when the turn ends");
    let end = [done(), Event::Checkpoint { turn: 1, scope: scope.into(), root: dir.to_string_lossy().into_owned(), files: 1 }];
    tell(cx, handle, &terminal, &view, &end);
    for _ in 0..30 {
        step(cx, handle, &view, 16);
    }
    assert_eq!(in_view(&view, cx).0, in_view(&view, cx).1, "all of the answer is in view after the end of the turn");
    let all = probe::all();
    assert!(all.contains("chat-turn-edits-"), "the card of the changes is drawn at the end of the turn: {all}");
    assert!(all.contains("turn-revert-"), "Undo All is on the card, as it is when the answer was not paced");
    let said_box = box_of_first("chat-said-");
    let card_box = box_of_first("chat-turn-edits-");
    assert!(card_box[1] >= said_box[1] + said_box[3] - 1.0, "the card stands below the whole answer: card {card_box:?}, answer {said_box:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
