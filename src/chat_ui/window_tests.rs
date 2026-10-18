//! The chat window over a real pane and a real session, in GPUI's test context: what the field, the files and the picks do when what
//! was said could not be sent, and when a message is taken back into the field. No agent runs: the program of the pane is told by hand.

use super::slots::Slot;
use super::*;
use crate::chat::Event;
use crate::session::Session;
use crate::wire::PaneInfo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};

/// A file that goes along with a message, in a folder of this run's own.
fn a_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-chat-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, name).unwrap();
    path
}

pub(super) use crate::probe::WindowGuard;
use crate::probe::lock_window;

/// A chat window over the pane of an agent that is ready and has said `said` (the conversation is told from its beginning). The
/// session is one of this process; when `up` is false it is let go of at once, so that it is down as a far computer's is when its link
/// drops, and what is said to it goes nowhere.
pub(super) fn chat_window(
    cx: &mut TestAppContext,
    up: bool,
    said: Vec<Event>,
) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let guard = lock_window();
    let _ = std::fs::remove_dir_all(crate::scrollsave::drafts_folder(&crate::config::data_dir()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ctx_dir = crate::chat::context_dir();
        let _ = std::fs::create_dir_all(&ctx_dir);
        let _ = std::fs::set_permissions(&ctx_dir, std::fs::Permissions::from_mode(0o700));
    }
    let session = Session::connect(false).expect("a server inside the test");
    if !up {
        session.close();
    }
    let info = PaneInfo {
        id: 3,
        pid: 1,
        cols: 80,
        rows: 24,
        scrollback: 100,
        process: "cursio".into(),
        cwd: None,
        title: None,
        exited: None,
        status: None,
        name: None,
        ports: Vec::new(),
        parent: None,
        children: Vec::new(),
        manager: false,
        tab: None,
    };
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
        // The stand-in session has no pane 3 on its server: unregistering the sink before the server's
        // "no such pane" reply arrives keeps the "session reads" OS thread from waking GPUI's test scheduler.
        session.unregister(info.id);
        let mut events = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
        events.extend(said);
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        let (handle, view) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                if !view.draft(cx).is_empty() {
                    view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                }
                view.mentions = Default::default();
                view
            })
        })
        .expect("a window");
        (guard, handle, terminal, view)
    })
}

/// The notes of the window's own that the conversation holds.
fn notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn what_is_written_stays_in_the_field_with_its_files_while_the_link_to_the_session_server_is_down(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, false, Vec::new());
    let file = a_file("down.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&file), cx);
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "fix the build", "the words are where they were written");
            assert_eq!(view.attached(), [file.to_str().unwrap()], "and so are the files");
            assert!(view.recall.said.is_empty(), "what was not sent is not what was sent");
            assert!(!view.spoke);
            // Trying again says it once more and not a third and a fourth time.
            view.send(window, cx);
            view.send(window, cx);
            assert_eq!(view.draft(cx), "fix the build");
        });
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the chat says that it did not go, once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_is_sent_leaves_the_field_with_its_files(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let file = a_file("up.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&file), cx);
            view.composer.update(cx, |input, cx| input.set_value("fix the build", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "", "the field is empty once the words are sent");
            assert!(view.attached().is_empty());
            assert_eq!(view.recall.said, ["fix the build"]);
        });
        assert!(notes(&terminal, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_stop_an_answer_and_a_message_said_again_that_did_not_go_say_so_and_the_picks_are_kept(cx: &mut TestAppContext) {
    let ask = Event::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Which parts?".into(),
        details: vec![],
        offers: vec!["Docs".into(), "Tests".into(), "Lint".into()],
        shape: chat::Shape { multi: true, ..chat::Shape::default() },
    };
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![Event::Working { doing: Some("thinking".into()), secs: 0 }, ask]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask_sync(window, cx);
            view.ask_act(ask_card::Act::Row(0), window, cx);
            view.ask_act(ask_card::Act::Row(2), window, cx);
            view.ask_act(ask_card::Act::Send, window, cx);
            assert_eq!(view.ask.draft.picks, [0, 2], "what was picked is still picked");
            assert!(!view.ask.draft.sent, "an answer that did not go is not waited for");
            assert_eq!(view.ask.draft.failed, Some("Not sent: reconnecting"));
            view.say_again("once more".into(), Vec::new(), cx);
            assert!(!view.spoke);
            view.stop(cx);
        });
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrow_of_a_message_keeps_what_is_attached_to_the_draft_and_adds_the_files_of_the_message(cx: &mut TestAppContext) {
    let old = a_file("old.txt");
    let said = vec![Event::User { text: "an older question".into(), queued: false, files: vec![old.to_str().unwrap().into()] }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let draft = a_file("draft.txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&draft), cx);
            view.composer.update(cx, |input, cx| input.set_value("my draft", window, cx));
            view.revert_to_here(0, false, window, cx);
            assert_eq!(view.draft(cx), "an older question");
            assert_eq!(view.attached(), [draft.to_str().unwrap(), old.to_str().unwrap()], "the files of the draft stay, those of the message come on top");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_the_arrow_put_aside_comes_back_with_command_z(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "an older question".into(), queued: false, files: Vec::new() }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("my draft", window, cx));
            view.revert_to_here(0, false, window, cx);
            assert_eq!(view.draft(cx), "an older question");
        });
        window.render_frame(cx);
        window.press("cmd-z", cx);
        assert_eq!(view.read(cx).draft(cx), "my draft", "the draft is in the history of the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_buttons_of_what_the_user_said_are_in_the_corner_of_its_box_with_its_time_and_keep_their_names_and_their_size(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // Said after the window was opened: the window saw it come, so it knows the time of it.
        let said = [
            Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::User { text: "and the tests".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done too.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        let boxes = boxes_drawn();
        for ix in [0, 3] {
            for name in ["msg-box", "msg-copy", "msg-revert", "msg-time"] {
                assert!(all.contains(&format!("{name}-{ix}:")), "missing {name}-{ix} in:\n{all}");
            }
            for name in ["msg-edit", "msg-again", "msg-fork", "msg-quote"] {
                assert!(!all.contains(&format!("{name}-{ix}:")), "his message has no {name}-{ix}, and the window drew one:\n{all}");
            }
            let (card, time, copy, arrow) = (boxes[&format!("msg-box-{ix}")], boxes[&format!("msg-time-{ix}")], boxes[&format!("msg-copy-{ix}")], boxes[&format!("msg-revert-{ix}")]);
            // In the box, at the bottom right: the time, then the buttons, the arrow last, none outside the box.
            for (name, one) in [("time", time), ("copy", copy), ("arrow", arrow)] {
                assert!(one.0 >= card.0 - 1.0 && one.0 + one.2 <= card.0 + card.2 + 1.0, "{name} is inside the box, across: {one:?} in {card:?}");
                assert!(one.1 >= card.1 - 1.0 && one.1 + one.3 <= card.1 + card.3 + 1.0, "{name} is inside the box, down: {one:?} in {card:?}");
            }
            assert!(time.0 + time.2 <= copy.0 + 1.0 && copy.0 + copy.2 <= arrow.0 + 1.0, "time, copy, arrow from left to right: {time:?} {copy:?} {arrow:?}");
            let gap_at_right = card.0 + card.2 - (arrow.0 + arrow.2);
            assert!((gap_at_right - CORNER_RIGHT).abs() <= 1.5, "the arrow is {CORNER_RIGHT} points from the right edge of the box, got {gap_at_right}");
            for (name, one) in [("copy", copy), ("arrow", arrow)] {
                assert!((one.2 - STRIP).abs() <= 1.0 && (one.3 - STRIP).abs() <= 1.0, "the {name} button keeps its size, got {one:?}");
            }
            // The box is one line of words and its padding: the corner takes no height of its own, and the room kept for it at the end of
            // the line is no second line.
            let one_line = 2.0 * S2 + PROSE * PROSE_LINE;
            assert!((card.3 - one_line).abs() <= 2.0, "the box of a short message is {one_line} high with its corner, got {card:?}");
        }
        // The buttons are shown for good only under the last turn that is over.
        let weak = view.downgrade();
        let first = Item::User { text: "fix the build".into(), queued: false, files: Vec::new() };
        let last = Item::User { text: "and the tests".into(), queued: false, files: Vec::new() };
        assert!(!strip_facts(0, &first, &weak, cx).expect("facts").for_good, "an older turn shows its corner when it is pointed at");
        assert!(strip_facts(3, &last, &weak, cx).expect("facts").for_good, "the last turn that is over has it for good");
        let send = boxes["chat-send"];
        assert!((send.2 - SEND).abs() <= 1.0 && (send.3 - SEND).abs() <= 1.0, "the box of Send does not move while the button inside it grows, got {send:?}");
        // What was said by the agent has no pill: its buttons are a row of their own, and its time is a line.
        assert!(!all.contains("msg-time-1:") || boxes["msg-time-1"].3 <= STRIP + 2.0, "the time of an answer is a line, not a pill");
    })
    .unwrap();
}

/// A message of `count` lines, none of which says anything that the stand-in agents of the scripts act on.
fn a_message_of_lines(count: usize) -> String {
    (1..=count).map(|n| format!("line {n}: tidy the notes for this release")).collect::<Vec<_>>().join("\n")
}

/// The boxes of a window as they are drawn now: two frames, the second after the first has forgotten what it named.
fn frames_of(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn a_message_of_more_than_three_and_a_half_lines_is_cut_with_its_corner_and_a_press_opens_it_and_a_second_press_cuts_it_again(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done too.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let cut = 2.0 * S2 + user_box::CUT_HEIGHT;
        let long = boxes["msg-box-0"];
        assert!((long.3 - cut).abs() <= 2.0, "words of 40 lines are cut at three and a half: the box is {cut} high, got {long:?}");
        assert!(boxes.contains_key("msg-fold-0"), "a cut box has a press target");
        assert!(!boxes.contains_key("msg-fold-3"), "a short message has nothing to open: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!((boxes["msg-box-3"].3 - (2.0 * S2 + PROSE * PROSE_LINE)).abs() <= 2.0, "a short message is as high as its line: {:?}", boxes["msg-box-3"]);
        // The corner stays while the box is cut: its buttons are in the box, at the bottom (no time: a window that was opened on a history does not know it).
        for name in ["msg-copy-0", "msg-revert-0"] {
            let one = boxes[name];
            assert!(one.1 >= long.1 - 1.0 && one.1 + one.3 <= long.1 + long.3 + 1.0, "{name} is in the cut box: {one:?} in {long:?}");
            assert!(one.1 > long.1 + long.3 / 2.0, "{name} is at the bottom of the cut box: {one:?} in {long:?}");
        }
        // A press does this while the agent works (an idle chat edits the message instead: see `edit_box`); the box is turned over by its fold.
        view.update(cx, |view, cx| view.toggle(&user_box::key(0), 0, cx));
        assert!(view.read(cx).is_open(&user_box::key(0), false), "a press opens it");
        let opened = frames_of(window, cx);
        assert!(opened["msg-box-0"].3 >= 40.0 * PROSE * PROSE_LINE, "open, the box holds its 40 lines: {:?}", opened["msg-box-0"]);
        assert!(opened["msg-box-3"].1 > opened["msg-box-0"].1 + 40.0 * PROSE * PROSE_LINE, "what follows is pushed down: {:?} {:?}", opened["msg-box-0"], opened["msg-box-3"]);
        let corner_open = opened["msg-revert-0"];
        assert!(corner_open.1 + corner_open.3 <= opened["msg-box-0"].1 + opened["msg-box-0"].3 + 1.0 && corner_open.1 > opened["msg-box-0"].1 + 40.0 * PROSE * PROSE_LINE - 2.0 * STRIP, "the corner is at the foot of the open box: {corner_open:?}");
        view.update(cx, |view, cx| view.toggle(&user_box::key(0), 0, cx));
        assert!(!view.read(cx).is_open(&user_box::key(0), false), "a second press cuts it again");
        let again = frames_of(window, cx);
        assert!((again["msg-box-0"].3 - cut).abs() <= 2.0, "cut again: {:?}", again["msg-box-0"]);
        // A press on a button of the corner is the button's own: the box does not open under it.
        let arrow = again["msg-copy-0"];
        click_named(window, cx, "msg-copy-0");
        assert!(!view.read(cx).is_open(&user_box::key(0), false), "Copy did not open the box that it is in: {arrow:?}");
        assert!(view.read(cx).editing.is_none(), "nor did it edit the message that it is in: {arrow:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn opening_a_box_does_not_move_what_is_on_the_screen_of_a_reader_who_scrolled_up(cx: &mut TestAppContext) {
    let mut said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        // The reader is somewhere in the middle: the user's message 30 is on the screen, and the long one is far above it.
        let row = view.read(cx).list_row_of(30).expect("a row");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        let before = frames_of(window, cx);
        let still = frames_of(window, cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the reader is not at the end");
        let place = before.get("msg-box-30").copied().expect("the message is on the screen");
        assert_eq!(still["msg-box-30"], place, "nothing moves between two frames of a conversation at rest");
        view.update(cx, |view, cx| view.toggle(&user_box::key(0), 0, cx));
        let after = frames_of(window, cx);
        let _ = frames_of(window, cx);
        let after = frames_of(window, cx).get("msg-box-30").copied().unwrap_or(after["chat"]);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "opening a box above does not take the reader to the end");
        assert!((after.1 - place.1).abs() <= 1.0, "what is on the screen did not move when a box above it was opened: {place:?} then {after:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_box_of_his_message_is_as_wide_as_the_column_less_the_inset_and_stands_at_its_right_edge(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    for width in [360.0f32, 520.0, 860.0, 1200.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let (list, card) = (boxes["chat-transcript"], boxes["msg-box-0"]);
            // The rows are set in by `S4` on each side, and the column is no wider than `COLUMN`, in the middle of what is left.
            let column = COLUMN.min(list.2 - 2.0 * S4);
            assert!((card.2 - (column - user_box::INSET)).abs() <= 1.5, "the box is the column ({column}) less the inset ({}) at {width}px, got {card:?} in {list:?}", user_box::INSET);
            let right = list.0 + list.2 / 2.0 + column / 2.0;
            assert!((card.0 + card.2 - right).abs() <= 1.5, "the box stands at the right edge of the column at {width}px: {card:?} in {list:?}");
            assert_eq!(user_box::INSET, 32.0, "the inset is the column's margin on both sides");
        })
        .unwrap();
    }
}

/// The boxes that the window drew, by the name that a script knows them by: x, y, width, height.
fn boxes_drawn() -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    crate::probe::all()
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(": ")?;
            let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
            Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
        })
        .collect()
}

/// A setting of the session, as an agent sends it: what it is called, which kind it is, what it is now and the words that says.
fn setting(id: &str, name: &str, category: &str, current: &str, shown: &str) -> chat::Setting {
    chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: vec![chat::Choose { value: current.into(), name: shown.into(), note: String::new(), group: String::new() }],
        note: String::new(),
    }
}

/// How much two boxes (x, y, width, height) have in common in width and in height: they lie over one another when both are above zero.
fn shared(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> (f32, f32) {
    ((a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0), (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1))
}

/// How many rows boxes stand in: a top that is further from the one before than half a chip begins another.
fn rows_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, names: &[&String]) -> usize {
    let mut tops: Vec<f32> = names.iter().map(|name| boxes[*name].1).collect();
    tops.sort_by(f32::total_cmp);
    tops.iter().fold((0usize, f32::MIN), |(rows, last), top| if top - last > CHIP / 2.0 { (rows + 1, *top) } else { (rows, last) }).0
}

/// The controls of the bar under the field, by the names a script knows them by.
fn bar_names(boxes: &Boxes) -> Vec<&String> {
    boxes
        .keys()
        .filter(|name| {
            matches!(name.as_str(), "chat-attach" | "chat-voice" | "chat-send" | "chat-stop" | "chat-usage" | "chat-more") || name.starts_with("chat-setting-")
        })
        .collect()
}

/// The controls of the bar as a script knows them, in the order that the bar keeps them when the room is short (`slots::Slot::keeping`): the
/// send, the model, the `+`, the mode, the voice, the ring, and then the other settings.
const KEEPING: [&str; 8] = [
    "chat-send",
    "chat-setting-model",
    "chat-attach",
    "chat-setting-mode",
    "chat-voice",
    "chat-usage",
    "chat-setting-sandbox",
    "chat-setting-approval",
];

/// What holds of the bar at any width that has one row of it: every control is as high as the send, and the round ones as wide (the stop,
/// which is smaller, is in the middle of the row), 8 in from the sides and the foot of the card, 4 from the next at the left and at the right, none over another and
/// none out of the card; and what ends the bar is the ring, the voice and the send, in that order. Returns the controls, from the left.
fn assert_the_bar(boxes: &Boxes, when: &str) -> Vec<String> {
    let field = boxes["chat-field"];
    let names = bar_names(boxes);
    assert_eq!(rows_of(boxes, &names), 1, "the bar is one row {when}: {names:?}");
    let mut bar: Vec<(&String, _)> = names.iter().map(|name| (*name, boxes[*name])).collect();
    bar.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    let middle = field.1 + field.3 - field::BOTTOM - slots::HEIGHT / 2.0;
    let right_of_the_bar = |name: &str| matches!(name, "chat-usage" | "chat-voice" | "chat-send" | "chat-stop");
    for (at, (name, b)) in bar.iter().enumerate() {
        let high = if name.as_str() == "chat-stop" { STOP_TARGET } else { slots::HEIGHT };
        assert!((b.3 - high).abs() <= 0.5, "{name} is {} high, not {high} {when}: {b:?}", b.3);
        // The round buttons keep their size, whatever the pane: the send and the stop are what a hand aims at.
        if matches!(name.as_str(), "chat-attach" | "chat-voice" | "chat-send" | "chat-stop" | "chat-more") {
            assert!((b.2 - high).abs() <= 0.5, "{name} is {} wide, not {high} {when}: {b:?}", b.2);
        }
        assert!((b.1 + b.3 / 2.0 - middle).abs() <= 0.5, "{name} is not in the middle of the row, {} from the foot of the card, {when}: {b:?} {field:?}", field.1 + field.3 - (b.1 + b.3));
        assert!(b.0 >= field.0 + field::SIDE_CONTROLS - 0.5 && b.0 + b.2 <= field.0 + field.2 - field::SIDE_CONTROLS + 0.5, "{name} is not 8 in from the sides of the card {when}: {b:?} {field:?}");
        if let Some((next, n)) = bar.get(at + 1) {
            let space = n.0 - (b.0 + b.2);
            assert!(space >= slots::GAP - 0.5, "{name} and {next} are {space} apart {when}");
            if right_of_the_bar(name) == right_of_the_bar(next) {
                assert!((space - slots::GAP).abs() <= 0.5, "{name} and {next} are {space} apart, not {} {when}", slots::GAP);
            }
        }
    }
    let (first, last) = (bar.first().unwrap().1, bar.last().unwrap().1);
    assert!((first.0 - (field.0 + field::SIDE_CONTROLS)).abs() <= 0.5, "the bar begins 8 from the card's edge {when}: {first:?} {field:?}");
    assert!((field.0 + field.2 - field::SIDE_CONTROLS - (last.0 + last.2)).abs() <= 0.5, "the bar ends 8 from the card's edge {when}: {last:?} {field:?}");
    assert!(matches!(bar.last().unwrap().0.as_str(), "chat-send" | "chat-stop"), "the send ends the bar {when}: {bar:?}");
    let place = |name: &str| bar.iter().position(|(known, _)| known.as_str() == name);
    for pair in [("chat-usage", "chat-voice"), ("chat-voice", "chat-send"), ("chat-usage", "chat-send")] {
        if let (Some(a), Some(b)) = (place(pair.0), place(pair.1)) {
            assert!(a < b, "{} stands before {} {when}", pair.0, pair.1);
        }
    }
    bar.into_iter().map(|(name, _)| name.clone()).collect()
}

#[gpui_kit::test]
fn the_bar_under_the_field_keeps_each_chip_as_wide_as_its_words_and_puts_the_ones_that_do_not_fit_behind_the_overflow(cx: &mut TestAppContext) {
    // Names of the length that the agents give, and not the longest: the test's text is wider than a real one (0.6 of the size for every byte),
    // and a pane of 860 points, whose bar is at most 764, has room for all of the five settings and the ring.
    let items = vec![
        setting("mode", "Mode", "mode", "auto", "Auto"),
        setting("model", "Model", "model", "opus", "Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High"),
        setting("sandbox", "Sandbox", "other", "ws", "ws"),
        setting("approval", "Approval", "other", "ask", "ask"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    // By appearance and width: which of the controls the bar has.
    let mut standing = std::collections::BTreeMap::new();
    // By appearance and name: how wide the chip was each time it was drawn, and whether it was the one that may be cut (the model, when
    // all that is beside it is the overflow and the send).
    let mut wide: std::collections::BTreeMap<(String, String), Vec<(f32, bool)>> = std::collections::BTreeMap::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 440.0, 520.0, 860.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    cx.notify();
                });
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes = boxes_drawn();
                let when = format!("at {width}px, {appearance:?}");
                let bar = assert_the_bar(&boxes, &when);
                // How much the model thinks is in the chip of the model: the effort has no chip of its own.
                assert!(!bar.iter().any(|name| name == "chat-setting-effort"), "the effort has no chip of its own {when}: {bar:?}");
                // What is kept is what comes first in the order of keeping: what is left out is the end of that order, and nothing is
                // left out of the middle of it. The overflow is there when something is left out, and only then.
                let kept: Vec<&str> = KEEPING.iter().copied().filter(|name| boxes.contains_key(*name)).collect();
                assert_eq!(kept, KEEPING[..kept.len()].to_vec(), "what is kept comes first in the order of keeping {when}: {bar:?}");
                assert!(kept.len() >= 2, "the send and the model are always there {when}: {bar:?}");
                assert_eq!(boxes.contains_key("chat-more"), kept.len() < KEEPING.len(), "the overflow stands where something is behind it, and only there {when}: {bar:?}");
                let cut_allowed = kept.len() == 2;
                if cut_allowed {
                    let (model, more, send) = (boxes["chat-setting-model"], boxes["chat-more"], boxes["chat-send"]);
                    assert!(
                        (more.0 - (model.0 + model.2) - slots::GAP).abs() <= 0.5 && (send.0 - (more.0 + more.2) - slots::GAP).abs() <= 0.5,
                        "a model that has all of the row is the whole of what is left of it, with the overflow and the send after it {when}: {model:?} {more:?} {send:?}"
                    );
                }
                for name in ["chat-setting-mode", "chat-setting-model", "chat-model-level", "chat-setting-sandbox", "chat-setting-approval"] {
                    if let Some(b) = boxes.get(name) {
                        wide.entry((format!("{appearance:?}"), name.to_string())).or_default().push((b.2, cut_allowed && name == "chat-setting-model"));
                    }
                }
                // What the chip of the model says of how much it thinks is inside the chip.
                let (model, level) = (boxes["chat-setting-model"], boxes["chat-model-level"]);
                assert!(level.0 >= model.0 && level.0 + level.2 <= model.0 + model.2, "the level is inside the chip of the model {when}: {level:?} {model:?}");
                standing.insert((format!("{appearance:?}"), width as u32), kept.len());
            })
            .unwrap();
        }
    }
    for appearance in ["Dark", "Light"] {
        // A chip is as wide as its words every time it is drawn: the one that the widest pane gives it, and no narrower where it is drawn in a
        // narrow pane. The chip of the model is the one that can be cut, where it has all of the row, and then it is the name that gives way.
        for name in ["chat-setting-mode", "chat-setting-model", "chat-model-level", "chat-setting-sandbox", "chat-setting-approval"] {
            let drawn = wide.get(&(appearance.to_string(), name.to_string())).unwrap_or_else(|| panic!("{name} was never drawn: {standing:?} {:?}", wide.keys().collect::<Vec<_>>()));
            let natural = drawn.iter().map(|(width, _)| *width).fold(f32::MIN, f32::max);
            let least = if name == "chat-model-level" { 20.0 } else { 60.0 };
            assert!(natural >= least, "{appearance}: {name} has room for its words in the widest pane: {natural}");
            for (at, (width, may_be_cut)) in drawn.iter().enumerate() {
                assert!((width - natural).abs() <= 1.0 || *may_be_cut, "{appearance}: {name} is squeezed, the {at}th time it is drawn: {width} against {natural}");
            }
        }
        // The narrower the pane, the fewer controls are kept, and never one that a narrower pane kept and this one does not.
        let at = |width: u32| standing[&(appearance.to_string(), width)];
        assert!(at(360) <= at(440) && at(440) <= at(520) && at(520) <= at(860), "{appearance}: what is kept grows with the pane: {:?}", [at(360), at(440), at(520), at(860)]);
        assert!(at(360) < at(860), "{appearance}: a pane of 360 points has less in its bar than one of 860: {:?}", [at(360), at(860)]);
        assert_eq!(at(860), KEEPING.len(), "{appearance}: a wide pane has room for all of it, and nothing is behind the overflow");
    }
}

#[gpui_kit::test]
fn the_overflow_lists_what_the_bar_has_no_room_for_as_the_menus_of_those_controls_in_the_order_of_the_bar(cx: &mut TestAppContext) {
    let items = vec![
        setting("mode", "Mode", "mode", "auto", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
        setting("approval", "Approval", "other", "ask", "on-request"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 360.0);
        let behind: Vec<&str> = KEEPING.iter().copied().filter(|name| !shut.contains_key(*name)).collect();
        for name in ["chat-setting-sandbox", "chat-setting-approval", "chat-usage", "chat-voice"] {
            assert!(behind.contains(&name), "{name} has no room in a pane of 360 points: {behind:?}");
        }
        let more = shut["chat-more"];
        // The press on the overflow opens a list over it.
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        // What each control that is behind the overflow is in the list: the rows of its own menu, by the names that a script knows them by.
        let rows_of_control = |name: &str| -> Vec<&'static str> {
            match name {
                "chat-attach" => vec!["chat-more-attach"],
                "chat-setting-mode" => vec!["chat-more-mode", "chat-setting-mode-auto"],
                "chat-setting-sandbox" => vec!["chat-setting-sandbox-ws"],
                "chat-setting-approval" => vec!["chat-setting-approval-ask"],
                "chat-usage" => vec!["chat-usage-used", "chat-usage-window", "chat-usage-full", "chat-usage-compact"],
                "chat-voice" => vec!["chat-more-voice"],
                _ => vec![],
            }
        };
        let mut want = Vec::new();
        // In the order of the bar, not the order of keeping.
        for name in ["chat-attach", "chat-setting-mode", "chat-setting-sandbox", "chat-setting-approval", "chat-usage", "chat-voice"] {
            for row in rows_of_control(name) {
                assert_eq!(open.contains_key(row), behind.contains(&name), "{row} is in the list exactly when {name} is behind the overflow: {:?}", names_with(&open, "chat-"));
                if behind.contains(&name) {
                    want.push(row);
                }
            }
        }
        let mut listed: Vec<(&str, f32)> = want.iter().map(|row| (*row, open[*row].1)).collect();
        listed.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(listed.iter().map(|(row, _)| *row).collect::<Vec<_>>(), want, "the list is in the order of the bar, from the top");
        // What is in the bar is not in the list: the model has its own chip and no row here.
        assert!(names_with(&open, "chat-setting-model-").is_empty(), "the model is not behind the overflow: {:?}", names_with(&open, "chat-"));
        // The list opens upward, over the button that opened it: its first row is the top of it, and the rows that are below the fold of
        // a list that scrolls are laid out further down, under the button, so the last of them says nothing.
        let first = open[listed[0].0];
        assert!(first.1 + first.3 <= more.1 + 1.0, "the list opens over the overflow: its first row is at {first:?}, the button is at {more:?}");
        window.press("escape", cx);
    })
    .unwrap();
    // The list is gone after the update that pressed Escape, not in it.
    cx.update_window(handle, |_, window, cx| {
        let shut_again = drawn_again(window, cx);
        assert!(names_with(&shut_again, "chat-more-").is_empty() && !shut_again.contains_key("chat-usage-used"), "the list goes with Escape: {:?}", names_with(&shut_again, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_overflow_is_there_only_while_something_is_behind_it_and_a_control_that_fits_is_not_listed_twice(cx: &mut TestAppContext) {
    // The three chips that a session of Claude Code has: a pane of 860 points has room for all of them, with the ring.
    let items = vec![
        setting("mode", "Mode", "mode", "default", "Default"),
        setting("model", "Model", "model", "sonnet", "Claude Sonnet"),
        setting("effort", "Effort", "thought_level", "default", "Default"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        let bar = assert_the_bar(&boxes, "at 860px");
        assert_eq!(bar, ["chat-attach", "chat-setting-model", "chat-setting-mode", "chat-usage", "chat-voice", "chat-send"], "all of it, in the order of the bar");
        assert!(!boxes.contains_key("chat-more"), "nothing is behind the overflow, so there is none: {bar:?}");
        // The ring is a round button with the ring in it, as high as the bar, and is in the card.
        let (ring, field) = (boxes["chat-usage"], boxes["chat-field"]);
        assert!((ring.2 - slots::HEIGHT).abs() <= 0.5 && (ring.3 - slots::HEIGHT).abs() <= 0.5, "the ring is as big as the bar is high: {ring:?}");
        assert!(ring.1 >= field.1 && ring.1 + ring.3 <= field.1 + field.3, "the ring is in the card, not in the strip under it: {ring:?} {field:?}");
        // A press on it opens the menu of the context, with the one thing to do about it, and the controls that fit do not stand in a list.
        click_on(window, cx, "chat-usage");
        let open = drawn_again(window, cx);
        for row in ["chat-usage-used", "chat-usage-window", "chat-usage-full", "chat-usage-compact"] {
            assert!(open.contains_key(row), "{row} is in the menu of the ring: {:?}", names_with(&open, "chat-"));
        }
        assert!(open["chat-usage-used"].1 + open["chat-usage-used"].3 <= ring.1 + 1.0, "the menu opens over the ring: {:?} {ring:?}", open["chat-usage-used"]);
        window.press("escape", cx);
    })
    .unwrap();
    // A narrow pane has the same ring behind the overflow, with the same rows, and no ring of its own in the bar.
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 360.0);
        assert!(!boxes.contains_key("chat-usage") && boxes.contains_key("chat-more"), "the ring has no room in 360 points: {:?}", bar_names(&boxes));
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-usage-used") && open.contains_key("chat-usage-compact"), "the overflow lists the menu of the ring: {:?}", names_with(&open, "chat-"));
    })
    .unwrap();
}

/// A button that a plugin puts in the footer, as the window hands it to a chat.
fn plugin_button(plugin: &str, action: &str, title: &str) -> ComposerAction {
    ComposerAction {
        plugin: plugin.into(),
        plugin_name: plugin.to_uppercase(),
        action: action.into(),
        title: title.into(),
        icon: crate::assets::ZAP,
        probe: format!("composer-plugin-{plugin}-{action}"),
    }
}

#[gpui_kit::test]
fn a_button_that_a_plugin_put_in_the_footer_stands_after_the_settings_goes_behind_the_overflow_and_sends_nothing(cx: &mut TestAppContext) {
    let items = vec![
        setting("mode", "Mode", "mode", "default", "Default"),
        setting("model", "Model", "model", "sonnet", "Claude Sonnet"),
        setting("effort", "Effort", "thought_level", "default", "Default"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::<(String, String)>::new()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAction { plugin, action } = event {
                listening.borrow_mut().push((plugin.clone(), action.clone()));
            }
        })
        .detach()
    });
    let before = cx.update(|cx| terminal.read(cx).chat().unwrap().items.len());
    // A chat that has no plugin's button is the bar that it always was.
    cx.update_window(handle, |_, window, cx| {
        let plain = drawn_at(window, cx, 860.0);
        assert_eq!(names_with(&plain, "composer-plugin-"), Vec::<String>::new(), "no plugin, no button: {:?}", names_with(&plain, "chat-"));
        assert_eq!(assert_the_bar(&plain, "at 860px"), ["chat-attach", "chat-setting-model", "chat-setting-mode", "chat-usage", "chat-voice", "chat-send"]);
    })
    .unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.set_plugin_actions(vec![plugin_button("demo", "review", "Review this")], cx)));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        let (mode, button, ring) = (boxes["chat-setting-mode"], boxes["composer-plugin-demo-review"], boxes["chat-usage"]);
        assert!((button.2 - slots::HEIGHT).abs() <= 0.5 && (button.3 - slots::HEIGHT).abs() <= 0.5, "round, and as high as the bar: {button:?}");
        assert!((button.0 - (mode.0 + mode.2) - slots::GAP).abs() <= 0.5, "4 points after the last setting: {mode:?} {button:?}");
        assert!(button.0 + button.2 + slots::GAP <= ring.0 + 0.5, "and before the ring: {button:?} {ring:?}");
        assert!(!boxes.contains_key("chat-more"), "it has room, so nothing is behind the overflow: {:?}", bar_names(&boxes));
        // The names of the others stand as they stood, in the same row.
        assert_eq!(assert_the_bar(&boxes, "at 860px with a button"), ["chat-attach", "chat-setting-model", "chat-setting-mode", "chat-usage", "chat-voice", "chat-send"]);
        click_on(window, cx, "composer-plugin-demo-review");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [("demo".to_string(), "review".to_string())], "the press is told to the window, which runs the plugin's command");
    // The press typed nothing and sent nothing for the person.
    cx.update(|cx| {
        let chat = view.read(cx);
        assert_eq!(chat.draft(cx), "", "nothing in the field");
        assert!(chat.recall.said.is_empty() && !chat.spoke, "nothing was sent");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), before, "and the conversation is as it was");
    });
    // In a pane of 360 points the button is the first to go behind the overflow, and the list has it, with the plugin's name.
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 360.0);
        assert!(!shut.contains_key("composer-plugin-demo-review") && shut.contains_key("chat-more"), "no room in 360 points: {:?}", bar_names(&shut));
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-more-plugin-demo-review"), "the overflow lists it: {:?}", names_with(&open, "chat-"));
        click_on(window, cx, "chat-more-plugin-demo-review");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().len(), 2, "the row of the list does what the button does");
    assert_eq!(heard.borrow()[1], ("demo".to_string(), "review".to_string()));
    cx.update(|cx| assert!(view.read(cx).recall.said.is_empty(), "and still nothing was sent"));
    // What a plugin puts in the field is added to what is there, on a line of its own, and is not sent.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.add_text("Review the diff", window, cx);
            assert_eq!(view.draft(cx), "Review the diff", "a field with nothing in it has the words and nothing before them");
            view.add_text("and the tests", window, cx);
            assert_eq!(view.draft(cx), "Review the diff\n\nand the tests", "the next words come after, never in place of what is written");
            assert!(view.recall.said.is_empty() && !view.spoke, "and none of it is sent");
        });
    })
    .unwrap();
    // A chat that is told that the plugin is gone has no button and no row.
    cx.update(|cx| view.update(cx, |view, cx| view.set_plugin_actions(Vec::new(), cx)));
    cx.update_window(handle, |_, window, cx| {
        let gone = drawn_at(window, cx, 860.0);
        assert!(names_with(&gone, "composer-plugin-").is_empty(), "{:?}", names_with(&gone, "composer-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_bar_too_narrow_for_the_model_the_overflow_and_the_send_has_a_second_row_for_the_model_alone(cx: &mut TestAppContext) {
    let items = vec![
        setting("mode", "Mode", "mode", "auto", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        // A pane of 300 points is where a second row is the last resort and not the rule: the model is cut, and the row is one.
        let one = drawn_at(window, cx, 300.0);
        assert_eq!(assert_the_bar(&one, "at 300px"), ["chat-setting-model", "chat-more", "chat-send"], "the model, the overflow and the send are what 300 points keep");
        let two = drawn_at(window, cx, 180.0);
        let (field, model, more, send) = (two["chat-field"], two["chat-setting-model"], two["chat-more"], two["chat-send"]);
        assert_eq!(bar_names(&two).len(), 3, "the model, the overflow and the send are all that a pane of 180 points has: {:?}", bar_names(&two));
        assert_eq!(rows_of(&two, &bar_names(&two)), 2, "the model has a row of its own: {model:?} {more:?} {send:?}");
        assert!(model.1 + model.3 + slots::GAP <= more.1 + 0.5 && (more.1 - send.1).abs() <= 0.5, "under it the overflow and the send share a row: {model:?} {more:?} {send:?}");
        assert!((model.0 - (field.0 + field::SIDE_CONTROLS)).abs() <= 0.5 && model.0 + model.2 <= field.0 + field.2 - field::SIDE_CONTROLS + 0.5, "the model is the row's width at most: {model:?} {field:?}");
        assert!((field.0 + field.2 - field::SIDE_CONTROLS - (send.0 + send.2)).abs() <= 0.5, "the send is 8 from the right edge: {send:?} {field:?}");
        assert!((field.1 + field.3 - field::BOTTOM - (send.1 + send.3)).abs() <= 0.5, "and 8 from the foot: {send:?} {field:?}");
        // The card is taller by the second row and the room between: as much as `field` says.
        let taller = field.3 - one["chat-field"].3;
        let want = field::height(field::REST_ROWS, 2, field::LINE) - field::height(field::REST_ROWS, 1, field::LINE);
        assert!((taller - want).abs() <= 0.5 && want == slots::HEIGHT + slots::GAP, "the second row adds {want} to the card: {taller}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_control_that_goes_behind_the_overflow_is_not_found_where_it_was(cx: &mut TestAppContext) {
    let said = vec![Event::Settings { items: five_settings() }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let before = drawn_at(window, cx, 860.0);
        let leaving = ["chat-attach", "chat-opt-mode", "chat-setting-mode", "chat-usage", "chat-context-ring", "chat-voice"];
        for name in leaving {
            assert!(before.contains_key(name), "{name} stands in a pane of 860 points: {:?}", bar_names(&before));
        }
        // The pane narrows. What the bar has no room for now is not drawn, and a script that asks for it is not to be told where it was:
        // what was known of the frame before is kept here, as the app keeps it.
        window.resize(gpui_kit::size(px(360.0), px(820.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let after = boxes_drawn();
        for name in leaving {
            assert!(!after.contains_key(name), "{name} is not in a pane of 360 points, and is still known at {:?}", after.get(name));
        }
        assert!(after.contains_key("chat-more") && after.contains_key("chat-send") && after.contains_key("chat-setting-model"), "what is kept is known: {:?}", bar_names(&after));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_strip_names_the_computer_of_a_remote_session_and_a_long_name_neither_widens_the_chip_past_its_limit_nor_leaves_the_strip(
    cx: &mut TestAppContext,
) {
    let said = vec![Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let long = "a-very-long-name-of-a-computer-in-the-rack-of-the-office-number-seventeen";
    for width in [360.0f32, 520.0, 860.0] {
        let measure = |cx: &mut TestAppContext, local: bool, machine: Option<&str>| {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    view.local = local;
                    view.set_machine(machine.map(str::to_string), cx);
                });
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes = boxes_drawn();
                (boxes.get("chat-footer-env").copied(), boxes.get("chat-footer-bar").copied(), boxes.get("chat-usage").copied(), boxes["chat-field"])
            })
            .unwrap()
        };
        let (here, ..) = measure(cx, true, None);
        assert!(here.is_none(), "a local session does not draw chat-footer-env at {width}px: {here:?}");
        let (Some(named), Some(strip), ring, field) = measure(cx, false, Some(long)) else {
            panic!("a remote session draws chat-footer-env in a strip at {width}px");
        };
        let (Some(short), ..) = measure(cx, false, Some("devbox")) else {
            panic!("a remote session draws chat-footer-env at {width}px");
        };
        assert!(named.0 >= strip.0 - 1.0 && named.0 + named.2 <= strip.0 + strip.2 + 1.0, "the chip of a long name stays in the strip at {width}px: {named:?} {strip:?}");
        // The ring is not in the strip: where the bar has room for it, it is in the card over the strip.
        if let Some(ring) = ring {
            assert!(ring.1 >= field.1 && ring.1 + ring.3 <= field.1 + field.3 && field.1 + field.3 <= strip.1 + 1.0, "the ring is in the card, over the strip, at {width}px: {ring:?} {field:?} {strip:?}");
        } else {
            assert!(width < 860.0, "a pane of {width}px has room for the ring in its bar");
        }
        assert!(named.2 <= COMPUTER_MAX + 80.0, "a long name is cut: the chip is {} wide at {width}px", named.2);
        assert!(named.2 > short.2 && short.2 > 0.0, "the chip holds the name it was given: {} against {} at {width}px", named.2, short.2);
    }
}

#[gpui_kit::test]
fn the_chips_of_a_session_are_not_squeezed_in_a_narrow_pane_and_no_row_of_work_lies_over_another(cx: &mut TestAppContext) {
    // What the layout lint of the scripts met in a pane of 360 points: the model (with how much it thinks inside its chip) and the mode of
    // an agent, with its voice and send beside them; and tools that are at work, and one that failed, which are the rows that have a bar at
    // their left edge.
    let items = vec![
        setting("mode", "Mode", "mode", "default", "Default"),
        setting("model", "Model", "model", "deepseek-official", "deepseek-official"),
        setting("effort", "Effort", "thought_level", "high", "High"),
    ];
    let began = |id: &str, title: &str| Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None };
    let said = vec![
        Event::Settings { items },
        Event::User { text: "run the checks".into(), queued: false, files: Vec::new() },
        began("t1", "Run cargo check"),
        Event::ToolEnded { id: "t1".into(), title: "Run cargo check".into(), ok: false, details: vec![Detail::Output("error: boom\n".into())], stopped: false },
        began("t2", "Run cargo test"),
        began("t3", "Run cargo clippy"),
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let chips = ["chat-setting-mode", "chat-setting-model", "chat-model-level"];
    let mut natural = std::collections::BTreeMap::new();
    // The widest pane first: what each chip needs for its words is what it is there.
    for width in [900.0f32, 439.0, 400.0, 360.0, 320.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                // The run of work after the message is open, so that its rows are laid out.
                view.folds.insert(1, true);
                cx.notify();
            });
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let (all, boxes) = (crate::probe::all(), boxes_drawn());
            let field = boxes["chat-field"];
            // One row at every width, in the card, none over another: what does not fit is behind the overflow, and the widest pane has
            // the attach, the two chips, the voice and the send.
            let bar = assert_the_bar(&boxes, &format!("at {width}px"));
            let kept = bar.iter().filter(|name| name.as_str() != "chat-more").count();
            assert_eq!(boxes.contains_key("chat-more"), kept < 5, "the overflow is there where something is behind it, at {width}px: {bar:?}");
            if width >= 900.0 {
                assert_eq!(bar.len(), 5, "the attach, two chips, the voice and the send at {width}px: {bar:?}");
            }
            for name in chips {
                // A chip that is not in the bar is behind the overflow, and the widest pane has them all.
                let Some(&chip) = boxes.get(name) else {
                    assert!(width < 900.0 && name != "chat-setting-model", "{name} is drawn at {width}px: {bar:?}");
                    continue;
                };
                let needed = *natural.entry(name).or_insert(chip.2);
                // The chip of the model is the one that can be wider than the row of a narrow pane: then it is the whole of what is left
                // of the row (the overflow and the send are after it), its name has given way, and its level (a box of its own, as wide as
                // it needs) has not.
                let fills_the_row = name == "chat-setting-model" && bar == ["chat-setting-model", "chat-more", "chat-send"];
                assert!(chip.2 + 1.0 >= needed || fills_the_row, "{name} is squeezed at {width}px: {} wide where its words need {needed}", chip.2);
                assert!(chip.0 >= field.0 - 1.0 && chip.0 + chip.2 <= field.0 + field.2 + 1.0, "{name} sticks out of the card at {width}px: {chip:?} {field:?}");
            }
            // The rows of work are boxes of their own: the bar at the left edge of the one that runs or failed is no box that a script knows,
            // so it is not one that lies in the box of its row.
            assert!(!all.contains("chat-tool-bar-"), "the bar of a card is a decoration, with no name:\n{all}");
            let rows: Vec<&String> = boxes
                .keys()
                .filter(|name| name.strip_prefix("chat-tool-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit())))
                .collect();
            assert!(rows.len() >= 3, "the three tools have their rows at {width}px: {rows:?}");
            for (at, name) in rows.iter().enumerate() {
                for other in &rows[at + 1..] {
                    let (dx, dy) = shared(boxes[*name], boxes[*other]);
                    assert!(dx <= 1.0 || dy <= 1.0, "{name} and {other} overlap by {dx}x{dy} at {width}px");
                }
            }
        })
        .unwrap();
    }
    // The chips are one row where the pane is wide and where it is narrow: they do not wrap and are not squeezed. In 360 points the voice, the
    // mode, or both have no room, and are behind the overflow; the wide pane has all of it, and no overflow.
    let mut rows = Vec::new();
    for width in [900.0f32, 360.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            rows.push((rows_of(&boxes, &bar_names(&boxes)), boxes.contains_key("chat-more"), boxes.contains_key("chat-voice")));
        })
        .unwrap();
    }
    assert_eq!(rows, [(1, false, true), (1, true, false)], "one row in a wide pane and in 360 points, where the voice is behind the overflow: {rows:?}");
}

#[gpui_kit::test]
fn an_answer_has_its_copy_first_and_its_time_at_the_far_end_and_a_turn_that_went_well_ends_in_no_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // Said after the window was opened: the window saw it come, so it knows the time of it. 0 the user, 1 the answer, 2 the end.
        let turn = [
            Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&turn, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let (all, boxes) = (crate::probe::all(), boxes_drawn());
        for name in ["msg-copy-1", "chat-copy-1", "msg-time-1", "chat-footer-2"] {
            assert!(all.contains(&format!("{name}:")), "missing {name} in:\n{all}");
        }
        let (copy, alias, time) = (boxes["msg-copy-1"], boxes["chat-copy-1"], boxes["msg-time-1"]);
        assert_eq!(copy, alias, "the one copy under an answer has both names");
        assert!(time.0 > copy.0 + 300.0, "the time is at the far end of the strip, away from the copy: {time:?} {copy:?}");
        assert!(time.3 <= STRIP + 1.0, "the time is a line, and no pill: {time:?}");
        // The end of a turn that went well says nothing of its own: no second copy, no second time, and no height.
        assert!(boxes["chat-footer-2"].3 <= 1.0, "the end of a turn that went well is no row: {:?}", boxes["chat-footer-2"]);
        // One that did not go well keeps its line, with the way to try again.
        let failed = [
            Event::User { text: "again".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Could not.".into(), fresh: true },
            Event::Done { how: How::Failed, words: "failed".into(), secs: 3 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&failed, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let (all, boxes) = (crate::probe::all(), boxes_drawn());
        assert!(all.contains("chat-retry:"), "a turn that failed can be said again, in:\n{all}");
        assert!(boxes["chat-footer-5"].3 >= 20.0, "the end of a turn that failed is a line: {:?}", boxes["chat-footer-5"]);
        assert!(boxes["chat-footer-2"].3 <= 1.0, "the first turn still ends in no row: {:?}", boxes["chat-footer-2"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn three_tries_of_one_question_show_one_question_and_one_line_that_counts_the_failures_with_the_newest_error_in_full(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // A try, as the program tells it: the question, and how it ended. `Try again` says the same words once more, and the program tells them
        // again as a question of their own.
        let try_once = || {
            [
                Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
                Event::Done { how: How::Failed, words: "it failed: Connection reset by peer (ECONNRESET)".into(), secs: 1 },
            ]
        };
        let draw = |window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.sync(cx));
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            (crate::probe::all(), view.read(cx).errors_describe(cx))
        };
        // The first failure is the newest error, in full, with its button.
        terminal.update(cx, |terminal, cx| terminal.hears(&try_once(), cx));
        let (all, errors) = draw(window, cx);
        assert_eq!(errors, ["error 1: The connection was lost | Try again | more"]);
        assert!(all.contains("chat-error-line-1:") && all.contains("chat-retry:") && !all.contains("chat-error-count-"), "{all}");
        // Tried again, and it failed: the first is one line, `Failed once`, and the question is not there twice.
        terminal.update(cx, |terminal, cx| terminal.hears(&try_once(), cx));
        let (all, errors) = draw(window, cx);
        assert_eq!(errors, ["error 1: Failed once", "error 3: The connection was lost | Try again | more"]);
        assert!(all.contains("chat-error-count-1:") && !all.contains("chat-error-line-1:") && all.contains("chat-error-line-3:"), "{all}");
        // Tried again, and it failed: the two before it are one line, `Failed 2 times`, the newest error is under it, and there is one question.
        terminal.update(cx, |terminal, cx| terminal.hears(&try_once(), cx));
        let (all, errors) = draw(window, cx);
        assert_eq!(
            errors,
            [
                "error 1: folded into the line that counts the failures",
                "error 3: Failed 2 times",
                "error 5: The connection was lost | Try again | more",
            ]
        );
        assert!(all.contains("chat-error-count-3:") && all.contains("chat-error-line-5:"), "{all}");
        assert!(!all.contains("chat-error-line-1:") && !all.contains("chat-error-line-3:") && !all.contains("chat-error-count-1:"), "{all}");
        assert_eq!(all.matches("chat-retry:").count(), 1, "the newest error owns the one button: {all}");
        let boxes = boxes_drawn();
        assert!(boxes["chat-error-count-3"].1 < boxes["chat-error-line-5"].1, "the count stands over the newest error: {boxes:?}");
        // The three questions are in the log, which is what the program counts; only the first has a row.
        let view = view.read(cx);
        let questions: Vec<usize> = (0..view.slots.len()).filter(|&at| matches!(view.terminal.read(cx).chat().unwrap().items[at], Item::User { .. })).collect();
        assert_eq!(questions, [0, 2, 4]);
        let shown: Vec<bool> = questions.iter().map(|&at| view.slots[at].shown != Shown::Hidden).collect();
        assert_eq!(shown, [true, false, false], "one question, said once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_a_conversation_that_begins_again_leaves_behind_in_the_window_is_let_go_of(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "one".into(), queued: false, files: Vec::new() },
        Event::Said { text: "two".into(), fresh: true },
        Event::User { text: "three".into(), queued: false, files: Vec::new() },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for ix in 0..3 {
                view.strips.borrow_mut().insert(ix, cx.focus_handle());
            }
            view.copied = Some((2, Instant::now()));
        });
        // The program begins again, with one message.
        let again = [
            Event::Reset,
            Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) },
            Event::User { text: "fresh".into(), queued: false, files: Vec::new() },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            assert!(view.strips.borrow().is_empty(), "the focus handles of messages that are gone are let go of");
            assert!(view.copied.is_none(), "and a tick of Copied is not left for the message that has that place now");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_too_long_for_the_program_to_take_stays_in_the_field_and_the_chat_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // More than half of what the program takes as one command, as words.
    let long = "word ".repeat(40_000);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(long.clone(), window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), long, "what is refused is not taken out of the field");
            assert!(view.recall.said.is_empty());
        });
        let said = notes(&terminal, cx);
        assert!(said.len() == 1 && said[0].starts_with("not sent"), "{said:?}");
        // A message of a size that is taken goes.
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("word ".repeat(10_000), window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn composer_and_timeline_layout_holds_at_360_520_and_860_in_dark_and_light(cx: &mut TestAppContext) {
    let said = vec![
        Event::Settings { items: five_settings() },
        Event::Usage { used: 42_000, size: 100_000, cost: None },
        Event::User { text: "check the build and update the parser".into(), queued: false, files: Vec::new() },
        Event::Thought { text: "First I should inspect `src/main.rs` and run tests.".into() },
        Event::ToolBegan {
            id: "t1".into(),
            title: "Read src/main.rs".into(),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Read src/main.rs".into(),
            ok: true,
            details: vec![Detail::File("src/main.rs".into()), Detail::Output("1\tfn main() {}\n".into())],
            stopped: false,
        },
        Event::ToolBegan {
            id: "t2".into(),
            title: "Run cargo check --locked".into(),
            kind: "execute".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t2".into(),
            title: "Run cargo check --locked".into(),
            ok: true,
            details: vec![Detail::Output("Finished release\n".into())],
            stopped: false,
        },
        // A long answer before the plan: the card of the plan is far below the start of the conversation, where this test stands, so the
        // plan is over the field (it stands in for its card only while the card is out of sight) and docks with the queued lines.
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Plan {
            steps: vec![
                Step { what: "Read src/main.rs".into(), status: StepStatus::Done },
                Step { what: "Verify parser output".into(), status: StepStatus::Doing },
            ],
        },
        Event::Said { text: "Everything compiled cleanly.".into(), fresh: true },
        Event::Working { doing: Some("verifying".into()), secs: 3 },
        Event::User { text: "and then run the unit tests".into(), queued: true, files: Vec::new() },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    // By appearance and width: how high the card is.
    let mut field_heights = std::collections::BTreeMap::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    view.set_theme(Theme::new(appearance), cx);
                    // Open the run of work at index 1 so the timeline items inside it are laid out. While a turn is at work the end of the
                    // list rests above the card with room under it, which takes the start of this short conversation out of sight at the
                    // narrow widths: the test is of what the rows measure, so it stands at the beginning.
                    view.folds.insert(1, true);
                    view.list.update(cx, |list, cx| list.scroll_to_item(0, cx));
                    cx.notify();
                });
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes: std::collections::BTreeMap<String, (f32, f32, f32, f32)> = crate::probe::all()
                    .lines()
                    .filter_map(|line| {
                        let (name, rest) = line.split_once(": ")?;
                        let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                        Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
                    })
                    .collect();
                let chat_box = boxes.get("chat").expect("chat pane bounds");
                let field_box = boxes.get("chat-field").expect("chat-field bounds");
                let (field_left, field_top, field_w, field_h) = *field_box;
                let field_right = field_left + field_w;
                assert!(field_w <= COLUMN + 1.0, "composer width {field_w} exceeds COLUMN at {width}px");
                if width >= 860.0 {
                    assert!((field_w - COLUMN).abs() <= 2.0, "composer width {field_w} should equal COLUMN at {width}px");
                }
                // What docks onto `chat-field` (the plan, then the queued lines) has its left edge and its width: the card has no frame, so
                // what is measured is its own edge, and a strip is a tone and has no stroke of its own to take a point of the width. One
                // docks flush onto the next, and a queued line is as far in from the edge as the card's own words are.
                let when = format!("at {width}px, {appearance:?}");
                for docked in ["plan-strip", "plan-toggle", "chat-queued-strip"] {
                    as_wide_as_the_card(&boxes, docked, &when);
                }
                assert!(gap(boxes["plan-strip"], boxes["chat-queued-strip"]).abs() < 0.5, "the queued lines dock flush under the plan {when}: {boxes:?}");
                assert!(gap(boxes["chat-queued-strip"], *field_box).abs() < 0.5, "the card docks flush under the queued lines {when}: {boxes:?}");
                let more = boxes["queue-more-0"];
                assert!(
                    (field_left + field_w - S3 - (more.0 + more.2)).abs() < 0.5,
                    "a queued line ends {} from the card's right edge, as far as the card's own words do ({S3}) {when}",
                    field_left + field_w - (more.0 + more.2)
                );
                // The empty card is a line of text over a row of controls, as `field.rs` counts them: the controls do not wrap in a narrow
                // pane, what does not fit is behind the overflow. What is suggested or attached stands above the text, inside the card; it
                // is whatever room lies between the top and the text.
                let bar_rows = rows_of(&boxes, &bar_names(&boxes));
                assert_eq!(bar_rows, 1, "the bar is one row at {width}px, {appearance:?}: {:?}", bar_names(&boxes));
                let above_text = boxes["chat-input"].1 - field_top - field::TOP;
                assert!(above_text >= -0.5, "the text starts under the top of the card at {width}px: {above_text}");
                let want = field::height(field::REST_ROWS, bar_rows, field::LINE) + above_text;
                assert!(
                    (field_h - want).abs() <= 0.5,
                    "the card is {field_h} high with {bar_rows} rows of controls and {above_text} above the text at {width}px, {appearance:?}, and should be {want}"
                );
                field_heights.insert((format!("{appearance:?}"), width as u32), field_h);
                // Composer controls stay horizontally inside `chat-field` and do not overlap each other: with five settings, the ring and
                // the working agent's stop in a pane of 360, the model, the overflow and the stop are what there is room for at least.
                let composer_names: Vec<String> = assert_the_bar(&boxes, &when);
                for must in ["chat-setting-model", "chat-stop", "chat-more"] {
                    assert!(composer_names.iter().any(|name| name == must), "{must} is in the bar at {width}px, {appearance:?}: {composer_names:?}");
                }
                let kept = composer_names.iter().filter(|name| name.as_str() != "chat-more").count();
                assert_eq!(composer_names.iter().any(|name| name == "chat-more"), kept < 8, "the overflow is there where something is behind it: {composer_names:?}");
                for (i, name) in composer_names.iter().enumerate() {
                    let b = boxes[name];
                    let (left, right) = (b.0, b.0 + b.2);
                    assert!(
                        left >= field_left - 1.0 && right <= field_right + 1.0,
                        "{name} [{left}..{right}] sticks out of chat-field [{field_left}..{field_right}] at {width}px"
                    );
                    for other in &composer_names[i + 1..] {
                        let o = boxes[other];
                        let dx = (b.0 + b.2).min(o.0 + o.2) - b.0.max(o.0);
                        let dy = (b.1 + b.3).min(o.1 + o.3) - b.1.max(o.1);
                        assert!(dx <= 1.0 || dy <= 1.0, "{name} and {other} overlap by {dx}x{dy} at {width}px");
                    }
                }
                // Timeline items inside the open run preserve the 16pt indent from the fold row and stay inside `chat`.
                let fold_box = boxes.get("chat-fold-1").expect("chat-fold-1 bounds");
                let thought_box = boxes.get("chat-thought-1").expect("chat-thought-1 bounds");
                let tool_box = boxes.get("chat-tool-2").expect("chat-tool-2 bounds");
                assert!(
                    (thought_box.0 - fold_box.0 - 16.0).abs() <= 1.0,
                    "thought inside run is indented by 16pt from fold row"
                );
                assert!(
                    (tool_box.0 - fold_box.0 - 16.0).abs() <= 1.0,
                    "tool inside run is indented by 16pt from fold row"
                );
                assert!(
                    tool_box.0 + tool_box.2 <= chat_box.0 + chat_box.2 + 1.0,
                    "tool row stays inside chat pane at {width}px"
                );
            })
            .unwrap();
        }
    }
    // The five settings do not make the card taller in a narrow pane than in a wide one by more than a row of controls (they make it no
    // taller at all: what does not fit is behind the overflow, and the card has the one row of controls that it was given, asserted above).
    for appearance in ["Dark", "Light"] {
        let at = |width: u32| field_heights[&(appearance.to_string(), width)];
        for width in [360, 520] {
            assert!(at(width) <= at(860) + slots::HEIGHT + slots::GAP + 0.5, "{appearance}: the card at {width}px is {} high, and {} at 860", at(width), at(860));
            assert!((at(width) - at(860)).abs() <= 0.5, "{appearance}: the card is as high at {width}px as at 860: {} and {}", at(width), at(860));
        }
    }
}

/// The five settings of the layout test, as a session lists them: words long enough that a narrow pane has to wrap the chips.
fn five_settings() -> Vec<chat::Setting> {
    vec![
        setting("mode", "Mode", "mode", "auto", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
        setting("approval", "Approval", "other", "ask", "on-request"),
    ]
}

/// `rows` short lines, each of which is one row of the field.
fn written(rows: usize) -> String {
    (1..=rows).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
}

/// The boxes the window draws with `text` in the field. The field takes its height from what is written when the text is laid out, a
/// frame after it was set: the window is drawn twice before the boxes are forgotten, and once after.
fn drawn_with(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(text, window, cx)));
    window.render_frame(cx);
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// Whether two boxes (x, y, width, height) are the same one, to a hundredth of a point.
fn same_box(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 0.01 && (a.1 - b.1).abs() <= 0.01 && (a.2 - b.2).abs() <= 0.01 && (a.3 - b.3).abs() <= 0.01
}

#[gpui_kit::test]
fn the_field_is_one_line_over_its_controls_when_empty_and_grows_a_line_for_each_row_written_up_to_ten(cx: &mut TestAppContext) {
    // The three chips that a session of Claude Code has, with the attach, the voice and the send: one row of controls in a pane of 860.
    let items = vec![
        setting("mode", "Mode", "mode", "default", "Default"),
        setting("model", "Model", "model", "sonnet", "Claude Sonnet"),
        setting("effort", "Effort", "thought_level", "default", "Default"),
    ];
    let said = vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let mut seen = Vec::new();
        for rows in [0usize, 1, 5, 10, 14] {
            let boxes = drawn_with(&view, &written(rows), window, cx);
            let field = boxes["chat-field"];
            let bar = bar_names(&boxes);
            let control_rows = rows_of(&boxes, &bar);
            assert_eq!(control_rows, 1, "the controls are one row in a pane of 860 points: {bar:?}");
            let want = field::height(rows, control_rows, field::LINE);
            assert!((field.3 - want).abs() <= 0.5, "{rows} rows are written: the card is {} high and should be {want}", field.3);
            let (input, transcript) = (boxes["chat-input"], boxes["chat-transcript"]);
            let shown = rows.clamp(field::REST_ROWS, field::MAX_ROWS) as f32 * field::LINE;
            assert!((input.3 - shown).abs() <= 0.5, "the text is {} high for {rows} rows of {}: the kit leaves nothing above or under it", input.3, field::LINE);
            seen.push((rows, field, transcript));
        }
        let height_of = |rows: usize| seen.iter().find(|(at, ..)| *at == rows).map(|(_, field, _)| field.3).unwrap();
        assert!(height_of(0) <= 76.5 && height_of(1) <= 76.5, "an empty field is a line over its controls, not {} high", height_of(0));
        assert!(height_of(5) <= 154.5, "five rows written make a card of {}", height_of(5));
        assert!((height_of(14) - height_of(10)).abs() <= 0.5, "past ten rows the text scrolls and the card stays {}, not {}", height_of(10), height_of(14));
        // The card stays on the foot of the pane and grows upwards, and the transcript above it gives up what the card takes.
        let (_, base_field, base_transcript) = seen[0];
        for (rows, field, transcript) in &seen {
            assert!(((field.1 + field.3) - (base_field.1 + base_field.3)).abs() <= 0.5, "the foot of the card moved with {rows} rows: {field:?} against {base_field:?}");
            assert!(((transcript.3 + field.3) - (base_transcript.3 + base_field.3)).abs() <= 1.0, "the transcript does not give up what the card takes with {rows} rows: {transcript:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_ring_is_drawn_over_the_edge_of_the_field_only_while_the_keyboard_has_it_and_takes_no_room(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        let draw = |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            boxes_drawn()
        };
        let press = |window: &mut Window, cx: &mut App| {
            let keystroke = gpui_kit::Keystroke::parse("right").unwrap();
            let key = gpui_kit::KeyDownEvent { keystroke, is_held: false, prefer_character_input: false };
            window.dispatch_event(gpui_kit::PlatformInput::KeyDown(key), cx);
        };
        let point = |window: &mut Window, cx: &mut App| {
            let moved = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(10.0), px(10.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
            window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        };

        // The pane opened with the focus in the field and nothing but the mouse was used: a field that is pointed at has no ring.
        let rest = draw(window, cx);
        assert!(focus.is_focused(window), "the field has the focus when the pane opens");
        assert!(!rest.contains_key("chat-ring"), "a field that opened with the focus has no ring: {:?}", rest.keys().collect::<Vec<_>>());

        // A key: the ring is drawn over the edge of the card, and nothing inside the card moved for it.
        press(window, cx);
        let typed = draw(window, cx);
        let card = typed["chat-field"];
        let ring = typed.get("chat-ring").copied().expect("the keyboard has the field: its ring is drawn");
        assert!((ring.0 - (card.0 + 1.0)).abs() <= 0.5 && (ring.1 - (card.1 + 1.0)).abs() <= 0.5, "the ring is at the edge of the card: {ring:?} in {card:?}");
        assert!((ring.2 - (card.2 - 2.0)).abs() <= 0.5 && (ring.3 - (card.3 - 2.0)).abs() <= 0.5, "the ring is the card's size, less its own line: {ring:?} in {card:?}");
        for name in ["chat-field", "chat-input", "chat-send"] {
            assert!(same_box(rest[name], typed[name]), "{name} moved for the ring: {:?} then {:?}", rest[name], typed[name]);
        }

        // The mouse is used: the ring is gone, and the field keeps the focus.
        point(window, cx);
        assert!(!draw(window, cx).contains_key("chat-ring"), "pointing at anything takes the ring away");
        assert!(focus.is_focused(window), "the field keeps the focus: only the ring is gone");

        // A key brings it back, and a field that lost the focus has none, whatever was typed last.
        press(window, cx);
        assert!(draw(window, cx).contains_key("chat-ring"), "a key brings the ring back");
        window.blur(cx);
        assert!(!focus.is_focused(window));
        assert!(!draw(window, cx).contains_key("chat-ring"), "a field that lost the focus has no ring");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_click_round_the_one_line_of_text_gives_the_field_the_focus(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let focus = view.read(cx).focus.clone();
        let draw = |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            boxes_drawn()
        };
        let click = |window: &mut Window, cx: &mut App, x: f32, y: f32| {
            let position = gpui_kit::point(px(x), px(y));
            let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
            let down = gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false };
            window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
            let up = gpui_kit::MouseUpEvent { button, position, modifiers, click_count: 1 };
            window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
        };
        let boxes = draw(window, cx);
        let (card, input) = (boxes["chat-field"], boxes["chat-input"]);
        let middle = card.0 + card.2 / 2.0;

        // The twelve points above the text are the card's, not the text's: a click there is still a click on the field.
        window.blur(cx);
        assert!(!focus.is_focused(window));
        click(window, cx, middle, card.1 + field::TOP / 2.0);
        assert!(focus.is_focused(window), "a click above the text gives the field the focus");

        // So are the eight between the text and the controls.
        window.blur(cx);
        assert!(!focus.is_focused(window));
        click(window, cx, middle, input.1 + input.3 + field::GAP / 2.0);
        assert!(focus.is_focused(window), "a click between the text and the controls gives the field the focus");
        assert!(!draw(window, cx).contains_key("chat-ring"), "a click is the mouse: the focus it gives has no ring");
    })
    .unwrap();
}

#[gpui_kit::test]
fn inline_hunk_accept_reject_and_turn_changes_summary_bar_work_in_window(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-hunk-win-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let file_path = dir.join("src/parser.rs");
    std::fs::write(
        &file_path,
        "pub fn parse(input: &str) {\n    step_one_v2(input);\n}\n\npub fn finish() {\n    step_two_v2();\n}\n",
    )
    .unwrap();

    let said = vec![
        Event::Hello {
            who: "Claude Code".into(),
            cwd: dir.to_string_lossy().into_owned(),
            ready: true,
            session: Some("s-hunks".into()),
        },
        Event::User { text: "update parser".into(), queued: false, files: Vec::new() },
        Event::ToolBegan {
            id: "t42".into(),
            title: "Edit src/parser.rs".into(),
            kind: "edit".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t42".into(),
            title: "Edit src/parser.rs".into(),
            ok: true,
            details: vec![
                Detail::File("src/parser.rs".into()),
                Detail::Same("pub fn parse(input: &str) {".into()),
                Detail::Removed("    step_one_v1(input);".into()),
                Detail::Added("    step_one_v2(input);".into()),
                Detail::Same("}".into()),
                Detail::Skip(2),
                Detail::Same("pub fn finish() {".into()),
                Detail::Removed("    step_two_v1();".into()),
                Detail::Added("    step_two_v2();".into()),
                Detail::Same("}".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Updated both steps.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            // An edit is a line until it is pressed: its hunks are in what it opens to.
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-hunk-accept-t42-0:"), "missing chat-hunk-accept-t42-0 in:\n{all}");
        assert!(all.contains("chat-hunk-reject-t42-0:"), "missing chat-hunk-reject-t42-0 in:\n{all}");
        assert!(all.contains("chat-hunk-accept-t42-1:"), "missing chat-hunk-accept-t42-1 in:\n{all}");
        assert!(all.contains("chat-hunk-reject-t42-1:"), "missing chat-hunk-reject-t42-1 in:\n{all}");
        assert!(all.contains("turn-changes-3:"), "missing turn-changes-3 in:\n{all}");
        assert!(all.contains("turn-keep-all-3:"), "missing turn-keep-all-3 in:\n{all}");
        assert!(all.contains("turn-revert-3:"), "missing turn-revert-3 in:\n{all}");
        assert!(all.contains("turn-open-changes-3:"), "missing turn-open-changes-3 in:\n{all}");

        // Rejecting hunk 0 reverts only hunk 0 on disk.
        view.update(cx, |view, cx| {
            view.reject_hunk("t42".into(), 0, 1, cx);
            assert_eq!(view.hunk_state("t42", 0), chat_tools::HunkState::Rejected);
            assert_eq!(view.hunk_state("t42", 1), chat_tools::HunkState::Pending);
        });
        let content_after_reject0 = std::fs::read_to_string(&file_path).unwrap();
        assert_eq!(
            content_after_reject0,
            "pub fn parse(input: &str) {\n    step_one_v1(input);\n}\n\npub fn finish() {\n    step_two_v2();\n}\n"
        );

        // Reverting the turn reverts the remaining non-rejected hunk (hunk 1).
        view.update(cx, |view, cx| {
            view.revert_turn_changes(3, window, cx);
            assert_eq!(view.turn_change_state(3), chat_tools::HunkState::Rejected);
            assert_eq!(view.hunk_state("t42", 1), chat_tools::HunkState::Rejected);
        });
        let content_after_turn_revert = std::fs::read_to_string(&file_path).unwrap();
        assert_eq!(
            content_after_turn_revert,
            "pub fn parse(input: &str) {\n    step_one_v1(input);\n}\n\npub fn finish() {\n    step_two_v1();\n}\n"
        );
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn his_message_has_the_arrow_and_no_pencil_no_send_again_and_no_fork_where_the_answer_has_the_fork(cx: &mut TestAppContext) {
    let said = vec![
        Event::Forkable { can: true },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        for name in ["msg-copy-0", "msg-revert-0", "msg-fork-1"] {
            assert!(all.contains(&format!("{name}:")), "missing {name} in:\n{all}");
        }
        for name in ["msg-edit-0", "msg-again-0", "msg-fork-0", "msg-quote-0", "msg-quote-1", "msg-edit-1", "msg-again-1", "msg-revert-1"] {
            assert!(!all.contains(&format!("{name}:")), "unexpected {name} in:\n{all}");
        }
        assert!(view.read(cx).terminal.read(cx).chat().is_some_and(|log| log.can_fork), "the agent can fork, and still his message has no fork");
    })
    .unwrap();
}

#[gpui_kit::test]
fn revert_to_here_rolls_back_transcript_and_checkpoints_with_dirty_conflict_pill(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-revert-win-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file_path = dir.join("app.rs");
    std::fs::write(&file_path, "fn main() {\n    v2();\n}\n").unwrap();

    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-rev".into()) },
        Event::Forkable { can: true },
        Event::User { text: "First turn".into(), queued: false, files: Vec::new() },
        Event::Said { text: "First reply.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "Second turn with edit".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t-edit".into(), title: "Editing app.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t-edit".into(),
            title: "Edited app.rs".into(),
            ok: true,
            details: vec![
                Detail::File("app.rs".into()),
                Detail::Same("fn main() {".into()),
                Detail::Removed("    v1();".into()),
                Detail::Added("    v2();".into()),
                Detail::Same("}".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Second reply.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        // User messages expose msg-revert-{ix} and no fork; assistant messages expose msg-fork-{ix} without msg-revert-{ix}.
        assert!(all.contains("msg-revert-0:"), "missing msg-revert-0 in:\n{all}");
        assert!(!all.contains("msg-fork-0:"), "his message has no fork, in:\n{all}");
        assert!(!all.contains("msg-revert-1:"), "unexpected msg-revert-1 in:\n{all}");
        assert!(all.contains("msg-fork-1:"), "missing msg-fork-1 in:\n{all}");
        assert!(all.contains("msg-revert-3:"), "missing msg-revert-3 in:\n{all}");
        assert!(!all.contains("msg-fork-3:"), "his message has no fork, in:\n{all}");
        assert!(!all.contains("msg-revert-5:"), "unexpected msg-revert-5 in:\n{all}");
        assert!(all.contains("msg-fork-5:"), "missing msg-fork-5 in:\n{all}");
        // Synthesized model/agent switch chip is present.
        assert!(all.contains("chat-setting-model:"), "missing chat-setting-model in:\n{all}");

        // Make app.rs dirty on disk so `Revert to here` triggers the conflict confirmation pill first.
        std::fs::write(&file_path, "fn main() {\n    dirty_edit();\n}\n").unwrap();
        view.update(cx, |view, cx| {
            view.revert_to_here(3, false, window, cx);
            let (_, _, conflicts) = view.revert_confirm.as_ref().expect("dirty file should trigger confirmation pill");
            assert!(conflicts[0].contains("Revert transcript only"), "expected transcript-only note in conflict: {conflicts:?}");
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all_confirm = crate::probe::all();
        assert!(all_confirm.contains("revert-confirm-3:"), "missing revert-confirm-3 in:\n{all_confirm}");
        assert!(all_confirm.contains("revert-cancel-3:"), "missing revert-cancel-3 in:\n{all_confirm}");
        // The question is under the box of his message, and the buttons of it are in the box.
        let drawn = boxes_drawn();
        let (card, pill) = (drawn["msg-box-3"], drawn["revert-confirm-3"]);
        assert!(pill.1 >= card.1 + card.3 - 1.0, "the question is under the box: {pill:?} under {card:?}");

        // Restore clean post-turn file content and revert to turn 1 (the first assistant reply, keeping items 0..3).
        std::fs::write(&file_path, "fn main() {\n    v2();\n}\n").unwrap();
        view.update(cx, |view, cx| {
            view.revert_to_here(1, false, window, cx);
            assert!(view.revert_confirm.is_none());
        });
        assert_eq!(std::fs::read_to_string(&file_path).unwrap(), "fn main() {\n    v1();\n}\n");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3, "transcript rolled back to end of turn 1");
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn queued_message_editor_and_env_diagnostics_pill_work_in_window(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-queue".into()) },
        Event::User { text: "Running turn".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        Event::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() },
        Event::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(!all.contains("chat-env-pill:"), "chat-env-pill is gone in:\n{all}");
        assert!(!all.contains("chat-env-"), "chat-env-* rows are gone in:\n{all}");
        assert!(!all.contains("chat-footer-env:"), "a local chat has no chat-footer-env in:\n{all}");
        assert!(!all.contains("chat-footer-branch:"), "chat-footer-branch is gone in:\n{all}");
        assert!(all.contains("chat-find-open:"), "missing chat-find-open in:\n{all}");
        // A row of the queue offers the one next thing and a menu for the rest; what the menu holds is drawn when it is open.
        for i in [0, 1] {
            assert!(all.contains(&format!("queue-send-now-{i}:")), "missing queue-send-now-{i} in:\n{all}");
            assert!(all.contains(&format!("queue-more-{i}:")), "missing queue-more-{i} in:\n{all}");
        }

        // Reordering: move item 1 up to 0.
        view.update(cx, |view, cx| {
            view.queue_move(1, 0, cx);
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items[1], Item::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() });
            assert_eq!(log.items[2], Item::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() });
        }

        // The program tells of the move that was made, which the window had made already.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::QueueMoved { from: 1, to: 0 }], cx));
        // Send now on the message at place 1 ("First queued follow-up") is said to the program, which moves it to the front and tells the
        // window; the window moves nothing by itself.
        view.update(cx, |view, cx| {
            view.queue_send_now(1, "First queued follow-up".into(), cx);
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items[1], Item::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() });
        }
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::QueueMoved { from: 1, to: 0 }], cx));
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items.len(), 3, "both queued items remain in transcript across Send now");
            assert_eq!(log.items[1], Item::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() });
            assert_eq!(log.items[2], Item::User { text: "Second queued follow-up".into(), queued: true, files: Vec::new() });
        }
        view.update(cx, |view, cx| {
            view.queue_move(1, 0, cx);
        });

        // Editing item 0 pulls it out of the queue and into the composer.
        view.update(cx, |view, cx| {
            view.queue_edit(0, "Second queued follow-up".into(), Vec::new(), window, cx);
            assert_eq!(view.composer.read(cx).value().as_ref(), "Second queued follow-up");
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            assert_eq!(log.items.len(), 2);
            assert_eq!(log.items[1], Item::User { text: "First queued follow-up".into(), queued: true, files: Vec::new() });
        }

        // Removing the remaining queued item clears the queue.
        view.update(cx, |view, cx| {
            view.unqueue(0, "First queued follow-up".into(), cx);
        });
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_local_chat_with_nothing_to_report_has_no_strip_and_a_remote_chat_draws_its_computer_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.contains_key("chat-env-pill"), "chat-env-pill is gone: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-footer-bar"), "an empty local chat with no tools has no strip: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-find-open"), "the find button stays in the header");

        view.update(cx, |view, cx| {
            view.local = false;
            view.set_machine(Some("devbox".to_string()), cx);
        });
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-footer-bar"), "a remote chat draws the strip");
        assert!(boxes.contains_key("chat-footer-env"), "a remote chat draws chat-footer-env");
    })
    .unwrap();
}

#[gpui_kit::test]
fn dashed_context_suggestion_pills_attach_file_and_insert_error_and_working_spinner_renders(cx: &mut TestAppContext) {
    let choose = |value: &str, name: &str| chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() };
    let said = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-suggest".into()) },
        Event::Settings {
            items: vec![chat::Setting {
                id: "mode".into(),
                name: "Mode".into(),
                category: "mode".into(),
                current: "plan".into(),
                choices: vec![choose("default", "Default"), choose("plan", "Plan Mode"), choose("auto", "Auto")],
                note: String::new(),
            }],
        },
        Event::User { text: "Check chat_ui".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("Running checks".into()), secs: 2 },
        Event::ToolBegan {
            id: "t-read".into(),
            title: "Read src/chat_ui.rs".into(),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t-read".into(),
            title: "Read src/chat_ui.rs".into(),
            ok: true,
            details: vec![Detail::File("src/chat_ui.rs".into())],
            stopped: false,
        },
        Event::ToolBegan {
            id: "t-exec".into(),
            title: "cargo test --locked".into(),
            kind: "execute".into(),
            parent: None,
            agent: None,
            args: None,
        },
        Event::ToolEnded {
            id: "t-exec".into(),
            title: "cargo test --locked".into(),
            ok: false,
            details: vec![Detail::Exit(101)],
            stopped: false,
        },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| {
            assert_eq!(view.active_mode_tone(cx), ModeTone::Plan);
            view.set_suggested_files(vec!["src/chat_ui.rs".into(), "src/chat.rs".into()], cx);
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-suggest-file-0:"), "missing chat-suggest-file-0 in:\n{all}");
        assert!(all.contains("chat-suggest-file-1:"), "missing chat-suggest-file-1 in:\n{all}");
        assert!(all.contains("chat-suggest-error:"), "missing chat-suggest-error in:\n{all}");
        assert!(all.contains("chat-stop:"), "missing chat-stop in:\n{all}");
        assert!(!all.contains("chat-stop-spinner:"), "working stop button has no second spinner in:\n{all}");

        let boxes: std::collections::BTreeMap<String, (f32, f32, f32, f32)> = all
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
            })
            .collect();
        let stop_box = boxes.get("chat-stop").expect("chat-stop bounds");
        assert!((stop_box.2 - 24.0).abs() <= 1.0 && (stop_box.3 - 24.0).abs() <= 1.0, "expected 24x24 circular stop button, got {stop_box:?}");

        // Clicking `chat-suggest-file-0` attaches `src/chat_ui.rs` into `self.files` and turns it into `chat-file-0`.
        let (x, y) = crate::probe::centre("chat-suggest-file-0").expect("chat-suggest-file-0 position");
        let pos = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: pos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: pos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert_eq!(view.read(cx).attached(), vec!["src/chat_ui.rs".to_string()]);
        let after_attach = crate::probe::all();
        assert!(after_attach.contains("chat-file-0:"), "expected solid attached chat-file-0 after clicking suggestion:\n{after_attach}");

        // Clicking `chat-suggest-error` inserts the failed command into the composer draft and dismisses the error pill.
        let (ex, ey) = crate::probe::centre("chat-suggest-error").expect("chat-suggest-error position");
        let epos = gpui_kit::point(px(ex), px(ey));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: epos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: epos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(view.read(cx).draft(cx).contains("cargo test --locked"), "draft should include failed command: {}", view.read(cx).draft(cx));
        assert!(!crate::probe::all().contains("chat-suggest-error:"), "error suggestion pill should be dismissed after click");
    })
    .unwrap();
}

#[gpui_kit::test]
fn todos_phase_drawer_and_subagents_roster_render_and_steer_cancel_in_window(cx: &mut TestAppContext) {
    use crate::acp::plan::{AgentStatus, Glance, Phase, Subagent, Todo, TodoStatus};

    let phases = vec![
        Phase {
            name: "Phase 1: Setup".into(),
            tasks: vec![
                Todo {
                    content: "Inspect chat_ui".into(),
                    status: TodoStatus::Completed,
                    notes: Vec::new(),
                    blocker: None,
                    details: None,
                },
                Todo {
                    content: "Wire capsule suggestions".into(),
                    status: TodoStatus::InProgress,
                    notes: vec!["Cap at 3 pills".into()],
                    blocker: None,
                    details: Some("Dashed border".into()),
                },
            ],
        },
        Phase {
            name: "Phase 2: Verification".into(),
            tasks: vec![Todo {
                content: "Run integration gate".into(),
                status: TodoStatus::Blocked,
                notes: vec!["Waiting on build lock".into()],
                blocker: Some("lock held".into()),
                details: None,
            }],
        },
    ];
    let subagents = vec![
        Subagent {
            id: "sub-1".into(),
            index: 0,
            agent: "explore".into(),
            source: "bundled".into(),
            description: "Find composer controls".into(),
            status: AgentStatus::Running,
            task: "search".into(),
            assignment: String::new(),
            session_file: None,
            parent_call: None,
            detached: false,
            glance: Some(Glance {
                tool_count: 4,
                tokens: 1850,
                millis: 1200,
                tool: Some("rg".into()),
                intent: Some("Locate composer".into()),
            }),
        },
        Subagent {
            id: "sub-2".into(),
            index: 1,
            agent: "task".into(),
            source: "bundled".into(),
            description: "Verify plan parser".into(),
            status: AgentStatus::Completed,
            task: "verify".into(),
            assignment: String::new(),
            session_file: None,
            parent_call: None,
            detached: false,
            glance: Some(Glance {
                tool_count: 2,
                tokens: 920,
                millis: 600,
                tool: None,
                intent: None,
            }),
        },
    ];

    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::Todos { phases },
        Event::Subagents { items: subagents },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();

        // Todos drawer and phase/task rows are rendered.
        assert!(all.contains("chat-todos-drawer:"), "missing chat-todos-drawer in:\n{all}");
        assert!(all.contains("chat-todos-toggle:"), "missing chat-todos-toggle in:\n{all}");
        assert!(all.contains("chat-todo-phase-0:"), "missing chat-todo-phase-0 in:\n{all}");
        assert!(all.contains("chat-todo-phase-1:"), "missing chat-todo-phase-1 in:\n{all}");
        assert!(all.contains("chat-todo-task-0-0:"), "missing chat-todo-task-0-0 in:\n{all}");
        assert!(all.contains("chat-todo-task-0-1:"), "missing chat-todo-task-0-1 in:\n{all}");
        assert!(all.contains("chat-todo-task-1-0:"), "missing chat-todo-task-1-0 in:\n{all}");

        // Subagents pill, roster, rows, and running subagent steer/cancel buttons are rendered.
        assert!(all.contains("chat-subagents-pill:"), "missing chat-subagents-pill in:\n{all}");
        assert!(all.contains("chat-subagents-roster:"), "missing chat-subagents-roster in:\n{all}");
        assert!(all.contains("chat-subagent-row-sub-1:"), "missing chat-subagent-row-sub-1 in:\n{all}");
        assert!(all.contains("chat-subagent-row-sub-2:"), "missing chat-subagent-row-sub-2 in:\n{all}");
        assert!(all.contains("chat-subagent-steer-sub-1:"), "missing chat-subagent-steer-sub-1 in:\n{all}");
        assert!(all.contains("chat-subagent-cancel-sub-1:"), "missing chat-subagent-cancel-sub-1 in:\n{all}");
        assert!(!all.contains("chat-subagent-steer-sub-2:"), "completed subagent should not have steer button");

        // Clicking `chat-subagent-steer-sub-1` populates the steer prompt in the composer and posts a steering note.
        let (sx, sy) = crate::probe::centre("chat-subagent-steer-sub-1").expect("chat-subagent-steer-sub-1 position");
        let spos = gpui_kit::point(px(sx), px(sy));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: spos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: spos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        assert!(view.read(cx).draft(cx).contains("Steer explore#sub-1"), "draft should contain steer prefix: {}", view.read(cx).draft(cx));

        // Clicking `chat-subagent-cancel-sub-1` posts a cancellation note and transitions sub-1 out of running.
        let (cx_pt, cy_pt) = crate::probe::centre("chat-subagent-cancel-sub-1").expect("chat-subagent-cancel-sub-1 position");
        let cpos = gpui_kit::point(px(cx_pt), px(cy_pt));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: cpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: cpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let after_cancel = crate::probe::all();
        assert!(!after_cancel.contains("chat-subagent-cancel-sub-1:"), "cancelled subagent should no longer show cancel button:\n{after_cancel}");
        let log_desc = terminal.read(cx).chat().unwrap().describe();
        assert!(log_desc.iter().any(|l| l.contains("Stopped subagent explore#sub-1")), "expected cancellation note in {log_desc:?}");

        // Clicking `chat-todos-toggle` collapses the phase tasks, and clicking again re-expands them.
        let (tx, ty) = crate::probe::centre("chat-todos-toggle").expect("chat-todos-toggle position");
        let tpos = gpui_kit::point(px(tx), px(ty));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: tpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: tpos,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    // The body goes the way it came, which takes a moment where motion is wanted (the move runs on the clock of the machine, as the window's
    // frames do, and not on the one of the test): after it, the rows are gone.
    std::thread::sleep(widgets::Dur::DRAWER + widgets::Dur::SLOWER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!crate::probe::all().contains("chat-todo-phase-0:"), "todos drawer should collapse phase rows on toggle");
    })
    .unwrap();
}

#[gpui_kit::test]
fn header_bar_caches_branch_and_mcp_servers_across_renders(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(
        cx,
        true,
        vec![Event::ToolBegan {
            id: "t1".into(),
            title: "mcp__github__search".into(),
            kind: "other".into(),
            parent: None,
            agent: None,
            args: None,
        }],
    );
    handle
        .update(cx, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(view.read(cx).cached_branch.as_ref().map(|(cwd, _)| cwd.as_str()), Some("/w"));
            assert_eq!(view.read(cx).cached_mcp_servers.0, 1);
            assert_eq!(view.read(cx).cached_mcp_servers.1, vec!["github".to_string()]);

            // Appending another MCP tool scans only the newly appended slice.
            terminal.update(cx, |term, cx| {
                term.hears(
                    &[Event::ToolBegan {
                        id: "t2".into(),
                        title: "mcp__exa__web_search".into(),
                        kind: "other".into(),
                        parent: None,
                        agent: None,
                        args: None,
                    }],
                    cx,
                );
            });
            window.render_frame(cx);
            assert_eq!(view.read(cx).cached_mcp_servers.0, 2);
            assert_eq!(
                view.read(cx).cached_mcp_servers.1,
                vec!["github".to_string(), "exa".to_string()]
            );

            // When the chat was started with tools, `cursio mcp` sits first and the Tools chip opens the popover of servers.
            view.update(cx, |view, cx| {
                view.tools = Some("panes and tabs (read only)".into());
                cx.notify();
            });
            let boxes = drawn_boxes(window, cx);
            assert!(boxes.contains_key("chat-footer-tools"));
            assert_eq!(
                view.read(cx).cached_mcp_servers.1,
                vec!["cursio mcp".to_string(), "github".to_string(), "exa".to_string()]
            );
            click_on(window, cx, "chat-footer-tools");
            let boxes = drawn_boxes(window, cx);
            let list = boxes["chat-footer-tools-list"];
            assert!(list.3 >= 3.0 * 28.0 - 1.0, "three servers at 28 pt each: {list:?}");
        })
        .unwrap();
}

#[gpui_kit::test]
fn accept_suggested_file_resolves_relative_path_against_session_cwd(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-suggest-cwd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let target = dir.join("src/widget.rs");
    std::fs::write(&target, "pub fn widget() {}\n").unwrap();

    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    handle
        .update(cx, |_, window, cx| {
            terminal.update(cx, |term, cx| {
                term.hears(
                    &[Event::Hello {
                        who: "Claude".into(),
                        cwd: dir.to_string_lossy().into_owned(),
                        ready: true,
                        session: Some("s1".into()),
                    }],
                    cx,
                );
            });
            view.update(cx, |v, cx| {
                v.suggested_files = vec!["src/widget.rs".into()];
                v.accept_suggested_file("src/widget.rs".into(), cx);
            });
            window.render_frame(cx);
            assert_eq!(view.read(cx).files.len(), 1);
            assert_eq!(view.read(cx).files[0].path, target.to_string_lossy().as_ref());
            assert_eq!(view.read(cx).files[0].size, 19);
        })
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_card_of_a_turn_has_its_places_and_names_and_the_commit_is_over_the_field_only_while_that_card_is_out_of_sight(cx: &mut TestAppContext) {
    let edit = |id: &str, path: &str| {
        [
            Event::ToolBegan { id: id.into(), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: id.into(),
                title: format!("Edited {path}"),
                ok: true,
                details: vec![Detail::File(path.into()), Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())],
                stopped: false,
            },
        ]
    };
    let mut said = vec![Event::User { text: "fix it".into(), queued: false, files: Vec::new() }];
    said.extend(edit("t1", "src/app.rs"));
    said.extend(edit("t2", "web/app.tsx"));
    said.extend([Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    for width in [360.0f32, 860.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            // The card of the turn is on screen: it has the files, the numbers and the three things to do, and nothing over the field says
            // them a second time (not the numbers, which were a pill of their own, and not the commit).
            for gone in ["chat-above-changes", "chat-above-commit"] {
                assert!(!boxes.contains_key(gone), "{gone} is not drawn while the card of the changes is on screen, at {width}px: {:?}", names_with(&boxes, "chat-above"));
            }
            // The line of the turn: its names, the title at the left, and the ways on at the right in the order review, undo all, keep all.
            let at = boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").to_string();
            let card = boxes[&format!("chat-turn-edits-{at}")];
            for old in ["turn-changes", "turn-keep-all", "turn-revert", "turn-open-changes", "chat-review"] {
                assert!(boxes.contains_key(&format!("{old}-{at}")), "{old}-{at} is still there at {width}px");
            }
            let (title, keep, revert, open) = (
                boxes[&format!("turn-changes-{at}")],
                boxes[&format!("turn-edits-keep-{at}")],
                boxes[&format!("turn-edits-revert-{at}")],
                boxes[&format!("turn-edits-open-{at}")],
            );
            assert_eq!(open, boxes[&format!("turn-open-changes-{at}")], "the two names of Review are one control");
            assert!(title.0 < keep.0 || title.1 < keep.1, "the title comes first at {width}px: {title:?} {keep:?}");
            assert!(open.0 + open.2 <= revert.0 + 1.0 && revert.0 + revert.2 <= keep.0 + 1.0, "review, undo all, keep all run left to right at {width}px: {open:?} {revert:?} {keep:?}");
            for (name, control) in [("keep", keep), ("revert", revert), ("review", open)] {
                assert!(control.0 >= card.0 - 1.0 && control.0 + control.2 <= card.0 + card.2 + 1.0, "{name} is in the card at {width}px: {control:?} {card:?}");
                assert!(control.3 <= 28.0, "{name} is a control of the ladder (20, 24, 28, 32) at {width}px: {control:?}");
            }
            // It is open at rest: a row for each file, each as high as a row is, and no row to open more of two files.
            for row in 0..2 {
                let line = boxes[&format!("chat-edit-{at}-{row}")];
                assert!(line.3 >= 24.0 && line.3 <= 40.0, "a file's row is a row at {width}px: {line:?}");
                assert!(line.0 >= card.0 - 1.0 && line.0 + line.2 <= card.0 + card.2 + 1.0);
            }
            assert!(!boxes.contains_key(&format!("chat-edits-more-{at}")), "two files have no row that shows more at {width}px");
            // Pressed, the card is its line alone, and the files are one press away.
            let ix: usize = at.parse().expect("the card is named by the place of its end of turn");
            view.update(cx, |view, cx| view.toggle(&format!("edits-{ix}"), ix, cx));
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            assert!(!boxes.contains_key(&format!("chat-edit-{at}-0")), "the files of the turn are shut when the card is pressed, at {width}px");
            // Open again for the next width.
            view.update(cx, |view, cx| view.toggle(&format!("edits-{ix}"), ix, cx));
        })
        .unwrap();
    }
    // The next turn is a long answer: the card of the changes is scrolled out of sight, and the one thing that it does not have, the
    // commit, is over the field at the left, in the width of the field. The numbers are still not there.
    let next = [
        Event::User { text: "and now tell me about it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&next, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    for width in [360.0f32, 860.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                window.render_frame(cx);
            }
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            let field = boxes["chat-field"];
            assert!(!boxes.contains_key("chat-above-changes"), "the numbers of the changes are in the card and not over the field, at {width}px");
            let commit = *boxes.get("chat-above-commit").unwrap_or_else(|| panic!("the commit is over the field when the card is out of sight, at {width}px: {:?}", names_with(&boxes, "chat-")));
            assert!(commit.1 + commit.3 <= field.1 + 1.0, "the commit is over the field at {width}px: {commit:?} {field:?}");
            assert!(commit.0 >= field.0 - 1.0 && commit.0 + commit.2 <= field.0 + field.2 + 1.0, "it is inside the width of the field at {width}px");
            assert!(commit.0 <= field.0 + 8.0, "it begins at the left of the field at {width}px: {commit:?} {field:?}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_card_of_more_than_five_files_lists_four_and_a_row_like_theirs_that_lists_the_rest(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "touch them all".into(), queued: false, files: Vec::new() }];
    for file in 0..7 {
        let path = format!("src/part{file}.rs");
        said.extend([
            Event::ToolBegan { id: format!("t{file}"), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: format!("t{file}"),
                title: format!("Edited {path}"),
                ok: true,
                details: vec![Detail::File(path.clone()), Detail::Removed("old".into()), Detail::Added("new".into())],
                stopped: false,
            },
        ]);
    }
    said.extend([Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let frames = |window: &mut Window, cx: &mut App| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1400.0)));
        window.bounds_changed(cx);
        let boxes = frames(window, cx);
        let at = boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").to_string();
        let ix: usize = at.parse().expect("the card is named by the place of its end of turn");
        let card = boxes[&format!("chat-turn-edits-{at}")];
        // Four files have a row, and the row after them says how many more there are and looks like a file's row.
        for row in 0..4 {
            assert!(boxes.contains_key(&format!("chat-edit-{at}-{row}")), "file {row} has a row");
        }
        assert!(!boxes.contains_key(&format!("chat-edit-{at}-4")), "the fifth place is the row that shows more, not a file");
        let (file, more) = (boxes[&format!("chat-edit-{at}-3")], boxes[&format!("chat-edits-more-{at}")]);
        let near = |a: f32, b: f32| (a - b).abs() < 0.5;
        assert!(near(more.3, file.3), "the row that shows more is as high as a file's row: {more:?} {file:?}");
        assert!(near(more.3, 28.0), "and it is a row of 28 points: {more:?}");
        assert!(near(more.0, file.0) && near(more.2, file.2), "and as wide, where a file's row is: {more:?} {file:?}");
        assert!(more.1 >= file.1 + file.3 - 1.0, "and it comes after the four: {more:?} {file:?}");
        assert!(more.1 + more.3 <= card.1 + card.3 + 1.0, "and it is in the card: {more:?} {card:?}");
        // Pressed, the other three have a row and the row that showed them is gone.
        view.update(cx, |view, cx| view.toggle(&format!("edits-more-{ix}"), ix, cx));
        let boxes = frames(window, cx);
        for row in 0..7 {
            assert!(boxes.contains_key(&format!("chat-edit-{at}-{row}")), "file {row} has a row once the rest is shown");
        }
        assert!(!boxes.contains_key(&format!("chat-edits-more-{at}")), "the row that shows more is gone once it has");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_prompt_that_is_being_answered_sticks_to_the_top_with_the_drawer_of_todos_docked_under_it(cx: &mut TestAppContext) {
    use crate::acp::plan::{Phase, Todo, TodoStatus};
    let task = |content: &str, status| Todo { content: content.into(), status, notes: Vec::new(), blocker: None, details: None };
    let mut said = Vec::new();
    for turn in 0..6 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {turn}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(16)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said.push(Event::Todos { phases: vec![Phase { name: "Phase 1".into(), tasks: vec![task("One", TodoStatus::Completed), task("Two", TodoStatus::Pending)] }] });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let frames = |window: &mut Window, cx: &mut App| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(520.0)));
        window.bounds_changed(cx);
        // At the end of the conversation, the answer in sight is a long one, and its prompt is above it.
        let boxes = frames(window, cx);
        let (card, revert, drawer) = (boxes["chat-sticky-prompt"], boxes["chat-sticky-revert"], boxes["chat-todos-drawer"]);
        let list = boxes["chat-transcript"];
        assert!(card.1 <= list.1 + 16.0 && card.1 >= list.1, "the card is at the top of the list: {card:?} {list:?}");
        assert!(card.2 <= COLUMN + 1.0, "the card is as wide as a line is read at ease: {card:?}");
        assert!(card.3 <= 4.0 * 19.0 + 40.0, "the card is at most four lines high: {card:?}");
        assert!(revert.0 + revert.2 <= card.0 + card.2 + 1.0 && revert.1 + revert.3 <= card.1 + card.3 + 1.0, "the arrow is in the card: {revert:?} {card:?}");
        assert!(revert.0 > card.0 + card.2 / 2.0 && revert.1 + revert.3 >= card.1 + card.3 - 16.0, "the arrow is at the bottom right of the card: {revert:?} {card:?}");
        assert!(drawer.1 >= card.1 + card.3 - 1.0 && drawer.1 - (card.1 + card.3) <= 8.0, "the drawer is docked under the card: {drawer:?} {card:?}");
        assert!((drawer.0 - card.0).abs() <= 1.0 && (drawer.2 - card.2).abs() <= 1.0, "the drawer is as wide as the card: {drawer:?} {card:?}");
        // At the beginning, the first prompt is in sight where it stands: nothing sticks, and the drawer is at the top alone.
        view.update(cx, |view, cx| {
            view.list.update(cx, |list, cx| {
                list.scroll_to_item(0, cx);
            });
        });
        let boxes = frames(window, cx);
        assert!(!boxes.contains_key("chat-sticky-prompt"), "the prompt can be read where it stands: {:?}", boxes.keys().filter(|name| name.starts_with("chat-sticky")).collect::<Vec<_>>());
        let (drawer, list) = (boxes["chat-todos-drawer"], boxes["chat-transcript"]);
        assert!(drawer.1 <= list.1 + 16.0, "the drawer is at the top of the list on its own: {drawer:?} {list:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_selection_has_a_bar_over_the_pointer_whose_two_ways_quote_and_copy_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let click = |window: &mut Window, cx: &mut App, name: &str| {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(600.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!boxes_drawn().contains_key("chat-selection-menu"), "nothing is selected, so there is no menu");
        // The pointer was let go over the row of the answer (the first row is the question, the second the answer).
        let (top, bottom) = view.read(cx).spans.borrow().span_of(1).expect("the row of the answer was drawn");
        let at = gpui_kit::point(px(400.0), px((top + bottom) / 2.0));
        let select = |view: &mut ChatView, cx: &mut Context<ChatView>| {
            view.picked = Some(cursor::Picked::new("forty-two", at));
            cx.notify();
        };
        view.update(cx, select);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        let menu = boxes["chat-selection-menu"];
        for name in ["chat-selection-quote", "chat-selection-copy"] {
            let button = boxes[name];
            assert!(button.0 >= menu.0 - 1.0 && button.0 + button.2 <= menu.0 + menu.2 + 1.0, "{name} is in the menu: {button:?} {menu:?}");
        }
        assert!(!boxes.contains_key("chat-selection-ask"), "the agent is not asked on his behalf: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(menu.1 + menu.3 <= f32::from(at.y) + 1.0, "the menu floats over the pointer: {menu:?} {at:?}");
        assert!(menu.0 >= 0.0 && menu.0 + menu.2 <= 860.0, "the menu is inside the window: {menu:?}");
        // Quote in reply puts the words, quoted, in the field, and the menu is gone.
        click(window, cx, "chat-selection-quote");
        assert!(view.read(cx).draft(cx).contains("> forty-two"), "the quote is in the field: {:?}", view.read(cx).draft(cx));
        assert!(view.read(cx).picked.is_none(), "the menu is let go of once it was used");
        // A script is told what was drawn last (`controls`): a bar that is gone is not listed where it was, with nothing forgetting it for the script.
        assert!(!crate::probe::all().contains("chat-selection-"), "the controls list no bar once it is gone:\n{}", crate::probe::all());
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!boxes_drawn().contains_key("chat-selection-menu"), "the menu is gone");
        // Copy puts them on the clipboard.
        view.update(cx, select);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        click(window, cx, "chat-selection-copy");
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("forty-two"));
        assert!(view.read(cx).picked.is_none());
    })
    .unwrap();
}

/// What `Spans` says of a row is where the row is: the release of a drag is judged by it (`look_at_selection`), and his one line of words is
/// no more than one row high. (The mark that records a row was an absolute child with no inset, which stands where it would have stood in the
/// flow: under the row, one row's height too low.)
#[gpui_kit::test]
fn a_row_is_recorded_where_it_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        for (item, name) in [(0, "msg-box-0"), (1, "chat-said-1"), (3, "msg-box-3"), (4, "chat-said-4")] {
            let (top, bottom) = view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn"));
            let drawn = boxes[name];
            assert!(top <= drawn.1 + 1.0 && drawn.1 + drawn.3 <= bottom + 1.0, "{name} is in the row of its item {item}: {drawn:?} in {top}..{bottom}");
            let middle = drawn.1 + drawn.3 / 2.0;
            assert_eq!(view.read(cx).spans.borrow().row_at(middle), Some(item), "the row at the height of {name}");
        }
    })
    .unwrap();
}

/// A conversation of sixteen turns with a bar of the selection up over the answer of the one that was scrolled to: where the list is when
/// the bar comes up, and the point (over the answer's row) that it floats at.
fn a_bar_over_a_long_conversation(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> gpui_kit::Point<gpui_kit::Pixels> {
    let _ = frames_of(window, cx);
    let row = view.read(cx).list_row_of(31).expect("a row");
    view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
    let _ = frames_of(window, cx);
    let (top, bottom) = view.read(cx).spans.borrow().span_of(31).expect("the answer is in sight");
    let at = gpui_kit::point(px(400.0), px((top + bottom) / 2.0));
    view.update(cx, |view, cx| {
        view.picked = Some(cursor::Picked::new("Paragraph 10", at));
        cx.notify();
    });
    let boxes = frames_of(window, cx);
    assert!(boxes.contains_key("chat-selection-menu"), "the bar is up over the answer: {:?}", boxes.keys().collect::<Vec<_>>());
    at
}

fn sixteen_turns() -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

#[gpui_kit::test]
fn the_bar_over_a_selection_goes_when_the_list_scrolls_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, sixteen_turns());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = a_bar_over_a_long_conversation(&view, window, cx);
        // At rest it stays: nothing moved, so the words are where the bar was put.
        let _ = frames_of(window, cx);
        assert!(view.read(cx).picked.is_some(), "the bar stays while the list is still");
        // The list is scrolled by a row: the words are somewhere else, and the bar over a point of the window says nothing of them.
        let row = view.read(cx).list_row_of(33).expect("a row");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        let boxes = frames_of(window, cx);
        assert!(view.read(cx).picked.is_none(), "the list scrolled and the bar is let go of");
        assert!(!boxes.contains_key("chat-selection-menu"), "and it is not drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_takes_the_bar_away_and_is_not_the_stop_of_the_agent_until_it_is_gone(cx: &mut TestAppContext) {
    let mut said = sixteen_turns();
    said.extend([Event::Started, Event::Working { doing: Some("Inspecting".into()), secs: 2 }]);
    // The server is down, so that a stop that is told is a note that says it did not go (see `notes`).
    let (_guard, handle, terminal, view) = chat_window(cx, false, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = a_bar_over_a_long_conversation(&view, window, cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        window.press("escape", cx);
        assert!(view.read(cx).picked.is_none(), "Escape takes the bar away");
        assert!(notes(&terminal, cx).is_empty(), "and it did not stop the agent: {:?}", notes(&terminal, cx));
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-selection-menu"), "the bar is gone");
        // With no bar it is the stop, as it was.
        window.press("escape", cx);
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the next Escape stops the agent");
    })
    .unwrap();
}

/// A project folder of this run's own, with a source file that has one function in it.
fn a_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-chat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/lib.rs"), "/// Offers.\npub fn offer_me() {\n}\n").unwrap();
    std::fs::write(dir.join("README.md"), "hello").unwrap();
    dir
}

#[gpui_kit::test]
fn an_at_offers_more_than_files_and_what_is_chosen_goes_along_with_the_message_as_a_pill(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("mentions");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    view.update(cx, |view, _| view.set_terminal_source(std::rc::Rc::new(|_, _| Some(("zsh".to_string(), "$ cargo test\nok\n".to_string())))));
    let write = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text(text, window, cx))).unwrap();
        cx.run_until_parked();
    };
    let offered = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows));
    write(cx, "see @");
    // The files are read away from the keys; the offers are made again when they are there.
    assert_eq!(offered(cx).unwrap(), ["@terminal", "@folder:", "@symbol:", "@url:", "README.md", "lib.rs"]);
    // The terminal that is nearest goes along as a pill with its name, and the words stay in the field.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "see @terminal ");
        assert_eq!(view.files.len(), 1);
        let pill = view.files[0].pill.clone().expect("a pill");
        assert_eq!((pill.kind, pill.label.as_str()), (context::Kind::Terminal, "zsh"));
        let kept = std::fs::read_to_string(&view.files[0].path).unwrap();
        assert!(kept.starts_with("# Terminal: zsh\n") && kept.ends_with("$ cargo test\nok\n"), "{kept}");
        assert!(view.files[0].path.contains("cursio-context/terminal-"), "{}", view.files[0].path);
    });
    // A function is named by `@symbol:`: the source is read once, and what is chosen is the function with its comment.
    write(cx, "and @symbol:offer");
    assert_eq!(offered(cx).unwrap(), ["offer_me"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.files.len(), 2);
        assert_eq!(view.files[1].pill.as_ref().map(|pill| (pill.kind, pill.label.as_str())), Some((context::Kind::Symbol, "offer_me")));
        assert_eq!(std::fs::read_to_string(&view.files[1].path).unwrap(), "// src/lib.rs:1-3  (fn offer_me)\n/// Offers.\npub fn offer_me() {\n}\n");
        assert!(view.mentions.reading.is_empty(), "nothing is waited for any more");
    });
    // A folder is named by what is typed of it; the files that it has go along as a list.
    write(cx, " and @folder:sr");
    assert_eq!(offered(cx).unwrap(), ["src/"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        let folder = view.files.iter().find_map(|file| file.pill.as_ref().filter(|pill| pill.kind == context::Kind::Folder)).expect("a pill for the folder");
        assert_eq!(folder.label, "src/");
    });
    // The pills are drawn as controls of their own, each with a way to take it back.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let drawn = crate::probe::all();
        for name in ["chat-context-0:", "chat-context-1:", "chat-context-2:"] {
            assert!(drawn.contains(name), "{name} is drawn:\n{drawn}");
        }
        assert!(!drawn.contains("chat-file-0:"), "a mention is not a file");
        view.update(cx, |view, cx| view.detach(0, cx));
        assert_eq!(view.read(cx).files.len(), 2, "the pill is taken back");
    })
    .unwrap();
    // A message goes along with what its mentions named.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.update(|cx| assert!(view.read(cx).files.is_empty() && view.read(cx).draft(cx).is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn what_a_mention_could_not_read_is_said_in_the_chat_and_a_message_waits_for_what_is_read(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("mentions-failed");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    // No terminal is near: it is not offered, and asking for it by hand says so.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.add_text("see @", window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(!view.read(cx).offers().unwrap().0.contains(&"@terminal".to_string())));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.read_terminal(cx))).unwrap();
    cx.update(|cx| assert_eq!(notes(&terminal, cx), ["@terminal: there is no terminal beside this thread"]));
    // A message is held back while what a mention names is read, and goes when it is.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.mentions.reading.push((context::Kind::Url, "https://example.com".into()));
            view.composer.update(cx, |input, cx| input.set_value("summarise it", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "summarise it", "it waits");
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(crate::probe::all().contains("chat-context-reading-0:"), "the pill that waits is drawn");
        view.update(cx, |view, cx| {
            view.mentions.reading.clear();
            view.send(window, cx);
            assert_eq!(view.draft(cx), "", "and goes once there is nothing to wait for");
        });
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_slash_offers_the_skills_of_every_agent_with_whose_they_are_and_a_foreign_one_goes_along_as_its_file(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("skills");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    // The folders of the agents are read from the home of whoever runs this, which is not what a test is about: the skills are put where
    // they would have been read into.
    let skill = dir.join("ship.md");
    std::fs::write(&skill, "Ship it").unwrap();
    view.update(cx, |view, _| {
        view.mentions.skilling = false;
        view.mentions.skills = Some(Arc::new(vec![
            chat_offer::Skill { name: "ship".into(), about: "Ship it".into(), badge: "Cursor".into(), path: skill.clone(), foreign: true },
            chat_offer::Skill { name: "review".into(), about: "Review a change".into(), badge: "Claude".into(), path: dir.join("review.md"), foreign: false },
        ]));
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        // What the window does for the thread comes first (a thread with no settings and no message yet has these four), then the skills.
        assert_eq!(view.read(cx).offers().unwrap().0, ["/compact", "/new", "/diff", "/checkpoint", "/ship", "/review"]);
        let mut drawn = false;
        for _ in 0..4 {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            if crate::probe::all().contains("offer-0:") {
                drawn = true;
                break;
            }
        }
        assert!(drawn, "the rows are drawn");
        // The one of another agent's goes along as its file; the one of this agent's is only a word.
        view.update(cx, |view, cx| view.offer_accept(Some(4), window, cx));
        assert_eq!(view.read(cx).draft(cx), "/ship ");
        assert_eq!(view.read(cx).attached(), [skill.to_str().unwrap()]);
        view.update(cx, |view, cx| {
            view.detach(0, cx);
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.add_text("/rev", window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/review"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).draft(cx), "/review ");
        assert!(view.read(cx).attached().is_empty(), "this agent knows its own skill by its name");
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_strip_under_the_field_has_the_checkpoints_of_a_project_on_a_branch_and_a_click_on_it_is_told_to_the_window(cx: &mut TestAppContext) {
    // A folder that has a branch as git keeps one: the branch is read from its HEAD, and no program is started for it.
    let dir = std::env::temp_dir().join(format!("cursio-chat-footer-checkpoints-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let hello = |cwd: String| Event::Hello { who: "Claude".into(), cwd, ready: true, session: Some("s-footer".into()) };
    let said = vec![hello(dir.to_string_lossy().into_owned()), Event::Usage { used: 42_000, size: 100_000, cost: None }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let asked = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let counted = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::Checkpoints) {
                counted.set(counted.get() + 1);
            }
        })
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(600.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        let plain = boxes_drawn();
        assert!(
            !plain.contains_key("chat-footer-checkpoints") && !plain.contains_key("chat-footer-bar"),
            "a thread on a branch that has changed nothing has nothing under its field: {:?}",
            plain.keys().filter(|name| name.starts_with("chat-footer")).collect::<Vec<_>>()
        );
        // A turn that changed files is kept: there is something to put back, and the chip is there.
        let turn = [
            Event::User { text: "fix it".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Checkpoint { turn: 1, scope: "chat".into(), root: dir.to_string_lossy().into_owned(), files: 1 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&turn, cx));
        view.update(cx, |view, cx| view.sync(cx));
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(!boxes.contains_key("chat-footer-branch"), "the branch chip is gone from the strip");
        assert!(!boxes.contains_key("chat-footer-env"), "a local chat does not draw chat-footer-env");
        let footer: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-footer")).collect();
        let named = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn; the strip has {footer:?}"));
        let (chip, strip, ring) = (named("chat-footer-checkpoints"), named("chat-footer-bar"), named("chat-usage"));
        assert!(chip.0 >= strip.0 - 1.0 && chip.0 + chip.2 <= strip.0 + strip.2 + 1.0, "it is inside the strip: {chip:?} {strip:?}");
        assert!(ring.1 + ring.3 <= strip.1, "the ring is in the bar of the card, over the strip and not in it: {ring:?} {strip:?}");
        assert!((chip.1 + chip.3 / 2.0 - (strip.1 + strip.3 / 2.0)).abs() <= 2.0, "it is on the line of the strip: {chip:?} {strip:?}");

        let (x, y) = crate::probe::centre("chat-footer-checkpoints").expect("the chip is drawn");
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(asked.get(), 1, "one click tells the window once");

    // The session goes on in a folder that is in no repository: there is nothing to keep checkpoints of, and the chip is gone.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("/w".to_string())], cx));
        view.update(cx, |view, cx| view.sync(cx));
        for _ in 0..2 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(!boxes.contains_key("chat-footer-env"), "a local chat has no chat-footer-env: {:?}", boxes.keys().filter(|name| name.starts_with("chat-footer")).collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-footer-checkpoints"), "a folder with no branch has no checkpoints to open");
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A click on the control that a script knows by this name, through the window's real input path.
fn click_on(window: &mut Window, cx: &mut App, name: &str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                window.render_frame(cx);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
            button: gpui_kit::MouseButton::Left,
            position,
            modifiers: gpui_kit::Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// The window at the width a chat is read at, drawn until it settles, and the boxes of what is named in it.
fn drawn_boxes(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(860.0), px(760.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// What the agent says when it asks leave for a call: that it began, and the question.
fn permission(id: u64, title: &str, kind: &str, details: Vec<Detail>) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: format!("call-{id}"), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::Ask {
            id,
            what: AskKind::Permission,
            title: title.into(),
            details,
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: chat::Shape::default(),
        },
    ]
}

#[gpui_kit::test]
fn always_allow_answers_the_ask_and_the_later_ones_of_its_kind_and_nothing_that_could_do_more(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }];
    said.extend(permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]));
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    // The ask has the button, named by its number, and there is no chip before anything was allowed.
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-ask-session-1"), "{:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-ask-1-0") && boxes.contains_key("chat-ask-1-2"), "the agent's own buttons are as they were");
        assert!(!boxes.contains_key("chat-footer-allow-reset"), "nothing is allowed yet");
        click_on(window, cx, "chat-ask-session-1");
        let view = view.read(cx);
        assert!(view.session_allowed_tools.contains("execute:cargo test"), "{:?}", view.session_allowed_tools);
        assert!(view.govern.answered.contains(&1), "its own ask was answered");
    })
    .unwrap();
    // The agent heard it. Of the asks that come together, the one for the same program is answered at once and the other is not.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            let mut told = vec![Event::Answered { id: 1, label: Some("Allow once".into()), ok: true }];
            told.extend(permission(2, "cargo test -p cursio", "execute", vec![Detail::Output("$ cargo test -p cursio".into())]));
            told.extend(permission(3, "rm -rf target", "execute", vec![Detail::Output("$ rm -rf target".into())]));
            terminal.hears(&told, cx);
            // What the pane does at the end of what it heard.
            cx.notify();
        });
    });
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.govern.answered.contains(&2), "the same program is answered for the user");
        assert!(!view.govern.answered.contains(&3), "another command is asked about");
        assert_eq!(view.govern.auto, 1);
    });
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-footer-allow-reset"), "the chip says that something is allowed: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-ask-session-3"), "a command that deletes has no such button");
        let (chip, strip) = (boxes["chat-footer-allow-reset"], boxes["chat-footer-bar"]);
        assert!(chip.0 >= strip.0 - 1.0 && chip.0 + chip.2 <= strip.0 + strip.2 + 1.0, "the chip is in the strip: {chip:?} {strip:?}");
        // One click on the chip and everything is asked about again.
        click_on(window, cx, "chat-footer-allow-reset");
        assert!(view.read(cx).session_allowed_tools.is_empty());
    })
    .unwrap();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&permission(4, "cargo test", "execute", vec![Detail::Output("$ cargo test".into())]), cx);
            cx.notify();
        });
    });
    cx.update(|cx| assert!(!view.read(cx).govern.answered.contains(&4), "after the reset it is asked again"));
}

#[gpui_kit::test]
fn always_allow_is_not_offered_for_a_call_that_names_a_private_file_or_goes_outside_the_project(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "tidy up".into(), queued: false, files: Vec::new() }];
    said.extend(permission(1, "Read .env", "read", Vec::new()));
    said.extend(permission(2, "rm -rf target", "execute", vec![Detail::Output("$ rm -rf target".into())]));
    said.extend(permission(3, "Edit /etc/hosts", "edit", vec![Detail::File("/etc/hosts".into()), Detail::Added("x".into())]));
    said.extend(permission(4, "Edit src/a.rs", "edit", vec![Detail::File("/w/src/a.rs".into()), Detail::Added("x".into())]));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        // Four asks do not fit in the window: what is in the log is asked, and the last, which is in sight, is drawn.
        let place = |id: u64, cx: &App| {
            view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Ask(ask) if ask.id == id)).unwrap()
        };
        for id in 1..=3 {
            assert_eq!(view.read(cx).allowance(place(id, cx), cx), None, "ask {id} is not safe to give for a session");
        }
        assert_eq!(view.read(cx).allowance(place(4, cx), cx), Some(("edit".to_string(), 0)), "a change inside the project is");
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-ask-session-4") && boxes.contains_key("chat-ask-4-0"), "{:?}", boxes.keys().filter(|name| name.starts_with("chat-ask")).collect::<Vec<_>>());
        for id in 1..=3 {
            assert!(!boxes.contains_key(&format!("chat-ask-session-{id}")), "ask {id} has no such button, where it is drawn");
        }
        // What is not allowed for the session is never answered for the user, whatever else is.
        view.update(cx, |view, cx| {
            view.session_allowed_tools.insert("edit".to_string());
            view.auto_allow(cx);
        });
        let view = view.read(cx);
        assert!(view.govern.answered.contains(&4) && !view.govern.answered.contains(&1) && !view.govern.answered.contains(&2) && !view.govern.answered.contains(&3));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_that_changed_files_its_plan_does_not_speak_of_says_so_and_a_click_accepts_them_into_the_plan(cx: &mut TestAppContext) {
    let edit = |id: &str, path: &str| {
        vec![
            Event::ToolBegan { id: id.into(), title: format!("Edit {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: id.into(), title: format!("Edit {path}"), ok: true, details: vec![Detail::File(path.into()), Detail::Added("x".into())], stopped: false },
        ]
    };
    let step = |what: &str| Step { what: what.into(), status: StepStatus::Done };
    let mut said = vec![
        Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
        Event::Plan { steps: vec![step("Move the lexer into src/lexer.rs"), step("Fix its tests")] },
    ];
    said.extend(edit("e1", "/w/src/lexer.rs"));
    said.extend(edit("e2", "/w/src/network.rs"));
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let reviewed = std::rc::Rc::new(std::cell::Cell::new(0));
    let heard = reviewed.clone();
    cx.update(|cx| cx.subscribe(&view, move |_, event: &ChatEvent, _| if matches!(event, ChatEvent::Review) { heard.set(heard.get() + 1) }).detach());
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Footer { .. })).unwrap());
    cx.update_window(handle, |_, window, cx| {
        let strays = view.read(cx).strays_of(footer, cx).expect("a file went outside the plan");
        assert_eq!(strays.pending, ["/w/src/network.rs"], "the lexer is the plan's, the network is not");
        let boxes = drawn_boxes(window, cx);
        let banner = boxes["chat-drift-banner"];
        for name in ["chat-drift-accept", "chat-drift-changes"] {
            let button = boxes[name];
            assert!(button.0 >= banner.0 - 1.0 && button.0 + button.2 <= banner.0 + banner.2 + 1.0, "{name} is in the banner: {button:?} {banner:?}");
        }
        assert!(boxes.contains_key(&format!("chat-footer-{footer}")), "it is in the row of the footer");
        // Open in Changes asks the window for the list of changes (heard once the click is over) and leaves the banner as it is.
        click_on(window, cx, "chat-drift-changes");
        assert!(crate::probe::all().contains("chat-drift-banner:"));
    })
    .unwrap();
    assert_eq!(reviewed.get(), 1, "the list of changes was asked for");
    cx.update_window(handle, |_, window, cx| {
        // Accept into Plan: the banner is a quiet line that says how many files were accepted.
        click_on(window, cx, "chat-drift-accept");
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.contains_key("chat-drift-banner") && !boxes.contains_key("chat-drift-accept"), "the banner is gone");
        assert!(boxes.contains_key("chat-drift-accepted"), "a line says what was accepted");
        let strays = view.read(cx).strays_of(footer, cx).expect("what was accepted is remembered");
        assert!(strays.pending.is_empty() && strays.accepted == 1);
    })
    .unwrap();
    assert_eq!(reviewed.get(), 1, "and accepting is not a review");
}

#[gpui_kit::test]
fn a_turn_with_no_plan_has_nothing_to_drift_from(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "fix it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "e1".into(), title: "Edit /w/src/a.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e1".into(), title: "Edit /w/src/a.rs".into(), ok: true, details: vec![Detail::File("/w/src/a.rs".into()), Detail::Added("x".into())], stopped: false },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let footer = view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Footer { .. })).unwrap();
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key(&format!("turn-changes-{footer}")), "the card of the changes is there: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.keys().any(|name| name.starts_with("chat-drift-")), "but no banner");
        assert!(view.read(cx).strays_of(footer, cx).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_mode_a_chat_holds_is_what_handoff_choice_says_and_no_handoff_pill_or_bar_is_drawn(cx: &mut TestAppContext) {
    use crate::acp::plan::{Phase, Todo, TodoStatus};
    use crate::handoff::HandoffMode;
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-handoff") || name == "chat-footer-handoff"), "{:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
    let todo = Todo { content: "Split the lexer".into(), status: TodoStatus::InProgress, blocker: None, notes: Vec::new(), details: None };
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
                    Event::Said { text: "Starting with the lexer.".into(), fresh: true },
                    Event::Todos { phases: vec![Phase { name: "Parser".into(), tasks: vec![todo] }] },
                    Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
            cx.notify();
        });
    });
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(
            !boxes.keys().any(|name| name.starts_with("chat-handoff") || name == "chat-footer-handoff"),
            "a chat with a message in it draws no hand-off pill or bar: {:?}",
            boxes.keys().collect::<Vec<_>>()
        );
        assert_eq!(view.read(cx).handoff_choice(cx).0, HandoffMode::Full, "what nobody chose carries all of it, as it always did");
        // Plan & To-dos Only: the to-dos go along, the changes do not, and still no pill or bar is drawn.
        view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::PlanOnly, cx));
        let (mode, extras) = view.read(cx).handoff_choice(cx);
        assert_eq!(mode, HandoffMode::PlanOnly);
        assert_eq!(extras.todos.len(), 1);
        assert_eq!(extras.diff, None);
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-handoff") || name == "chat-footer-handoff"), "{:?}", boxes.keys().collect::<Vec<_>>());
        view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::Full, cx));
        assert_eq!(view.read(cx).handoff_choice(cx).0, HandoffMode::Full);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_model_menu_lists_its_models_and_has_no_rows_to_switch_agent(cx: &mut TestAppContext) {
    let model = chat::Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: "sonnet".into(),
        choices: vec![
            chat::Choose { value: "sonnet".into(), name: "Claude Sonnet".into(), note: String::new(), group: String::new() },
            chat::Choose { value: "opus".into(), name: "Claude Opus".into(), note: String::new(), group: String::new() },
        ],
        note: String::new(),
    };
    let (_guard, handle, _terminal, _view) = chat_window(
        cx,
        true,
        vec![
            Event::Settings { items: vec![model] },
            Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
        ],
    );
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.click(("setting", 0usize), cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(boxes.contains_key("chat-setting-model-sonnet") && boxes.contains_key("chat-setting-model-opus"), "the models are in the menu: {boxes:?}");
        assert!(
            !boxes.keys().any(|name| name.starts_with("chat-setting-agent-")),
            "the model menu has no rows to switch agent: {:?}",
            boxes.keys().collect::<Vec<_>>()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn summary_and_git_diff_reads_the_changes_of_the_folder_away_from_the_keys_and_again_when_a_turn_has_ended(cx: &mut TestAppContext) {
    use crate::handoff::HandoffMode;
    let said = vec![
        Event::User { text: "change the readme".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Changed it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, _handle, terminal, view) = chat_window(cx, true, said);
    let dir = a_project("handoff-changes");
    let git = |args: &[&str]| {
        let ran = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("git runs");
        assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "first"]);
    std::fs::write(dir.join("README.md"), "hello again").unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    // The whole of it carries no changes, and nothing is read for it.
    cx.update(|cx| assert_eq!(view.read(cx).handoff_choice(cx).1.diff, None));
    cx.update(|cx| view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::SummaryAndDiff, cx)));
    cx.run_until_parked();
    let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("the changes were read");
    assert!(diff.contains("+hello again") && diff.contains("README.md"), "{diff}");
    // A turn that ends after it was read has it read again, and it is what the next turn left.
    std::fs::write(dir.join("src/lib.rs"), "pub fn changed() {}\n").unwrap();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::User { text: "and the library".into(), queued: false, files: Vec::new() },
                    Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
            cx.notify();
        });
    });
    cx.run_until_parked();
    let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("they were read again");
    assert!(diff.contains("+pub fn changed() {}"), "{diff}");
    // Getting ready for the door reads the changes again; a mode that does not carry the changes has none of them.
    std::fs::write(dir.join("src/lib.rs"), "pub fn changed_again() {}\n").unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
    cx.run_until_parked();
    let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("prepare_handoff read them");
    assert!(diff.contains("+pub fn changed_again() {}"), "{diff}");
    cx.update(|cx| {
        view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::PlanOnly, cx));
        assert_eq!(view.read(cx).handoff_choice(cx).1.diff, None);
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_chat_on_another_computer_does_not_read_a_folder_of_this_one_for_its_changes(cx: &mut TestAppContext) {
    use crate::handoff::HandoffMode;
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }]);
    let dir = a_project("handoff-far");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    view.update(cx, |view, _| view.local = false);
    cx.update(|cx| view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::SummaryAndDiff, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        let (mode, extras) = view.read(cx).handoff_choice(cx);
        assert_eq!((mode, extras.diff), (HandoffMode::SummaryAndDiff, None), "the brief says that they could not be read, and says nothing of another folder");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn stop_resolves_open_ask_as_not_answered_and_ends_with_stopped_and_try_again_keeps_recall(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s-stop".into()) },
        Event::User { text: "run the migration".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Ask {
            id: 42,
            what: chat::AskKind::Permission,
            title: "Run migration".into(),
            details: vec![Detail::Output("sqlx migrate run".into())],
            offers: vec!["Allow once".into(), "Reject".into()],
            shape: chat::Shape::default(),
        },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // Initial prompt from replay is in Recall.
        view.update(cx, |view, _| {
            assert_eq!(view.recall.said, ["run the migration"]);
        });
        // Stopping the turn resolves the open ask with `label: None, ok: false` and renders `chat-stopped-line-2`.
        let stopped = [Event::Done { how: How::Stopped, words: "cancelled".into(), secs: 2 }];
        terminal.update(cx, |terminal, cx| terminal.hears(&stopped, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            let log = view.terminal.read(cx).chat().unwrap();
            match &log.items[1] {
                Item::Ask(ask) => assert_eq!(ask.answer, Some(chat::Answer { label: None, ok: false })),
                other => panic!("expected Item::Ask, got {other:?}"),
            }
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-stopped-line-2:"), "missing chat-stopped-line-2 in:\n{all}");
        assert!(all.contains("chat-retry:"), "stopped turn offers Try again in:\n{all}");

        // Now fail a turn with a long error and verify `chat-error-more-4` and `Try again` preserving `Recall`.
        let failed = [
            Event::User { text: "deploy to staging".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Done {
                how: How::Failed,
                words: format!("it failed: Connection reset by peer [request_id: req_019abcdef01] {}", "detail ".repeat(40)),
                secs: 1,
            },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&failed, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            assert_eq!(view.recall.said, ["run the migration", "deploy to staging"]);
            assert_eq!(view.recall.older("", 0).as_deref(), Some("deploy to staging"));
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-error-line-4:"), "missing chat-error-line-4 in:\n{all}");
        assert!(all.contains("chat-error-more-4:"), "missing chat-error-more-4 in:\n{all}");
        assert!(all.contains("chat-retry:"), "missing chat-retry in:\n{all}");
        assert!(all.contains("chat-error-copy-request-id:"), "missing chat-error-copy-request-id in:\n{all}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_for_an_agent_that_takes_none_is_offered_as_its_path_and_a_large_file_is_refused(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-pics".into()) },
        Event::Takes { image: false },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let dir = std::env::temp_dir().join(format!("cursio-attach-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (shot, huge, note) = (dir.join("shot.png"), dir.join("huge.bin"), dir.join("note.txt"));
    std::fs::write(&shot, [0x89, b'P', b'N', b'G']).unwrap();
    std::fs::write(&note, "hello").unwrap();
    std::fs::File::create(&huge).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let text = |path: &std::path::Path| path.to_string_lossy().into_owned();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&[shot.clone(), huge.clone(), note.clone()], cx));
        view.update(cx, |view, _| {
            // Only the file goes along; the picture is offered as its path, and the large one is refused.
            assert_eq!(view.attached(), vec![text(&note)]);
            assert_eq!(view.path_offers, vec![text(&shot)]);
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            let said: Vec<&str> = log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.as_str()) } else { None }).collect();
            assert!(said.contains(&"Cursor Agent takes no pictures, so shot.png was not attached"), "{said:?}");
            assert!(said.contains(&"huge.bin is larger than 50 MB, so it was not attached"), "{said:?}");
        }
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(crate::probe::all().contains("chat-path-offer-0:"), "the offer is a pill over the field:\n{}", crate::probe::all());
        // Taking the offer puts the path in the words, and the offer is gone.
        view.update(cx, |view, cx| {
            view.use_path_offer(0, window, cx);
            assert_eq!(view.composer.read(cx).value().as_ref(), text(&shot));
            assert!(view.path_offers.is_empty());
        });
        // An agent that takes pictures is given the picture as any file.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Takes { image: true }], cx));
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&shot), cx);
            assert_eq!(view.attached(), vec![text(&note), text(&shot)]);
            assert!(view.path_offers.is_empty());
        });
    })
    .unwrap();
    std::fs::remove_dir_all(&dir).ok();
}

#[gpui_kit::test]
fn composer_draft_persists_across_chat_view_reopen_with_caret_at_end_and_clears_on_send(cx: &mut TestAppContext) {
    let sess_id = format!("s-draft-restore-{}", std::process::id());
    let (_guard, handle, terminal, view) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-draft".into(),
            ready: true,
            session: Some(sess_id.clone()),
        }],
    );

    // 1. Type a draft in the first ChatView and save on blur/type.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_text("half-typed prompt\nsecond line", window, cx);
            assert_eq!(view.draft(cx), "half-typed prompt\nsecond line");
        });
    })
    .unwrap();

    // 2. Open a fresh ChatView over the same session/terminal (as after a window crash and reopen):
    //    the draft is restored into the composer with the caret at the end.
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view2.update(cx, |view2, cx| {
            assert_eq!(view2.draft(cx), "half-typed prompt\nsecond line");
            let cursor = view2.composer.read(cx).cursor();
            assert_eq!(
                cursor,
                "half-typed prompt\nsecond line".len(),
                "caret is placed at the end of the restored draft"
            );
            // 3. Sending the message clears the draft both in the composer and on disk.
            view2.send(window, cx);
            assert_eq!(view2.draft(cx), "");
        });
    })
    .unwrap();

    // 4. Reopening a third ChatView now starts with an empty composer.
    let view3 = cx
        .update_window(handle, |_, window, cx| {
            cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view3.read(cx).draft(cx), "");
    });
}

#[gpui_kit::test]
fn two_threads_in_one_folder_never_share_a_draft(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-same-folder".into(),
            ready: true,
            session: Some("s-thread-1".into()),
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.type_text("unsent draft in thread one", window, cx);
            assert_eq!(view.draft(cx), "unsent draft in thread one");
        });
    })
    .unwrap();

    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info2 = PaneInfo {
        id: 4,
        pid: 1,
        cols: 80,
        rows: 24,
        scrollback: 100,
        process: "cursio".into(),
        cwd: Some("/w-same-folder".into()),
        title: None,
        exited: None,
        status: None,
        name: None,
        ports: Vec::new(),
        parent: None,
        children: Vec::new(),
        manager: false,
        tab: None,
    };
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| Terminal::attach(&session, &info2, theme.term, cx));
            terminal2.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w-same-folder".into(),
                            ready: true,
                            session: Some("s-thread-2".into()),
                        },
                    ],
                    cx,
                );
            });
            cx.new(|cx| ChatView::new(terminal2, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "", "a second Thread in the same folder starts empty");
        assert_eq!(view1.read(cx).draft(cx), "unsent draft in thread one");
    });
}

#[gpui_kit::test]
fn a_restart_with_the_old_pane_id_restores_the_old_draft(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-revive".into(),
            ready: true,
            session: None,
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.type_text("draft before server restart", window, cx);
            assert_eq!(view.draft(cx), "draft before server restart");
        });
    })
    .unwrap();

    // After a restart, the new Terminal gets a fresh pane id (19) and `revive: Some(3)`, and `Terminal::new`
    // launches the shell before `ChatView::new` reads `term.revive`.
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 19, Some(PathBuf::from("/w-revive")), None, 100, theme.term, cx);
                t.revive = Some(3);
                t.set_size(80, 24, 8.0, 16.0);
                t.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w-revive".into(),
                            ready: true,
                            session: None,
                        },
                    ],
                    cx,
                );
                t
            });
            assert_eq!(terminal2.read(cx).revive, Some(3), "launch keeps revive readable for ChatView::new");
            cx.new(|cx| ChatView::new(terminal2, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "draft before server restart");
    });
}

#[gpui_kit::test]
fn draft_and_attached_files_survive_a_switch(cx: &mut TestAppContext) {
    let first = a_file("first_switch.rs");
    let second = a_file("second_switch.txt");
    let (_guard, handle, terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-switch".into(),
            ready: true,
            session: Some("s-switch-1".into()),
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.attach(&[first.clone(), second.clone()], cx);
            view.type_text("review these two attached files", window, cx);
            assert_eq!(view.draft(cx), "review these two attached files");
            assert_eq!(view.attached(), [first.to_str().unwrap(), second.to_str().unwrap()]);
        });
        // As `Workspace::drop_pane` does when switching Thread -> Terminal: flush draft, then close the old pane.
        view1.read(cx).draft_save_now(cx);
        terminal1.read(cx).close();
    })
    .unwrap();

    // Switching back Terminal -> Thread spawns a new pane (id 24) resuming the same session.
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 24, Some(PathBuf::from("/w-switch")), None, 100, theme.term, cx);
                t.resumes("s-switch-1".into());
                t.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w-switch".into(),
                            ready: true,
                            session: Some("s-switch-1".into()),
                        },
                        Event::Resumed { loaded: true, told: 0 },
                    ],
                    cx,
                );
                t
            });
            cx.new(|cx| ChatView::new(terminal2, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "review these two attached files");
        assert_eq!(
            view2.read(cx).attached(),
            [first.to_str().unwrap(), second.to_str().unwrap()],
            "attached files survive the Thread -> Terminal -> Thread switch"
        );
    });
}

#[gpui_kit::test]
fn a_close_within_300ms_of_the_last_key_keeps_the_last_key(cx: &mut TestAppContext) {
    let (_guard, handle, terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-fast-close".into(),
            ready: true,
            session: Some("s-fast-close".into()),
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.type_text("almost done", window, cx);
            // Simulate a keystroke that updated the composer and started the 300 ms debounce timer (`draft_touch`)
            // without yet flushing the last character to disk.
            view.composer.update(cx, |input, cx| {
                input.set_value("almost done!", window, cx);
            });
            view.draft_edited = true;
            view.draft_touch(cx);
            assert!(view.draft_task.is_some(), "the 300 ms debounce timer is still pending");
        });
        // Flush on pane close / quit before 300 ms elapses.
        view1.read(cx).draft_save_now(cx);
        terminal1.read(cx).close();
    })
    .unwrap();

    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            cx.new(|cx| ChatView::new(terminal1.clone(), theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "almost done!", "the last key before close is kept");
    });
}

#[gpui_kit::test]
fn header_bar_has_no_pins_chip_even_when_a_pins_file_for_the_session_exists(cx: &mut TestAppContext) {
    let pins_dir = crate::config::data_dir().join("pins");
    std::fs::create_dir_all(&pins_dir).unwrap();
    let hash = crate::sha256::hex(b"Claude\ns1");
    let pins_file = pins_dir.join(format!("claude-{}.json", &hash[..16]));
    std::fs::write(
        &pins_file,
        r#"{"agent":"Claude","session":"s1","pins":[{"key":"u85944171f73967e8.0","first":"Pinned item","at":1}]}"#,
    )
    .unwrap();
    let said = vec![
        Event::User { text: "Pinned item".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Reply to it.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-find-open:"), "expected the header_bar's Find button in:\n{all}");
        assert!(!all.contains("chat-pins:"), "unexpected chat-pins chip in:\n{all}");
        assert!(!all.contains("msg-pin-0:"), "unexpected msg-pin-0 in:\n{all}");
    })
    .unwrap();
    let _ = std::fs::remove_file(&pins_file);
}

#[gpui_kit::test]
fn message_strip_has_one_copy_button_and_no_copy_more_caret(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "What is in app.rs?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "## Summary\n\nTake **care** of `app.rs`.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("msg-copy-0:"), "missing msg-copy-0 on user message in:\n{all}");
        assert!(!all.contains("msg-copy-more-0:"), "unexpected msg-copy-more-0 on user message in:\n{all}");
        assert!(all.contains("msg-copy-1:"), "missing msg-copy-1 on answer in:\n{all}");
        assert!(all.contains("chat-copy-1:"), "missing chat-copy-1 on answer in:\n{all}");
        assert!(!all.contains("msg-copy-more-1:"), "unexpected msg-copy-more-1 on answer in:\n{all}");
    })
    .unwrap();
}

/// What the row of the footer draws for each of the agents, as the pure model of it (`chat_options::footer`) says it: ONE chip for the
/// model, with how much it thinks inside it (after its name, and only where the agent has a level to say) and the caret always; a chip
/// for the mode only where the agent has modes; a chip of its own for every other setting; and no chip for how much it thinks.
#[gpui_kit::test]
fn footer_chips_today_for_each_of_the_seven_agents_real_payloads(cx: &mut TestAppContext) {
    // Each entry is `(agent_label, who, settings_after_learn_settings, says_level, has_mode)`: whether the chip of the model has how much it
    // thinks after its name, and whether the agent has a chip for its mode (one that has no modes has none, and no gap where it would be).
    // The words are `level_words`' to say: see `the_chip_of_the_model_says_how_much_it_thinks_...` in `chat_ui.rs`.
    use crate::chat_options::fixtures;
    let mut claude_low = fixtures::learned(&fixtures::claude_code());
    claude_low.iter_mut().find(|setting| setting.id == "effort").expect("Claude Code has an effort").current = "low".into();
    let cases = vec![
        ("omp (DeepSeek-V4.1-Flash, non-reasoning)", "omp", fixtures::learned(&fixtures::omp_non_reasoning()), false, true),
        ("omp (GLM-5.3-FlashX, reasoning)", "omp", fixtures::learned(&fixtures::omp_reasoning()), true, true),
        ("Claude Code (claude-agent-acp), Default effort", "Claude", fixtures::learned(&fixtures::claude_code()), false, true),
        ("Claude Code (claude-agent-acp), Low effort", "Claude", claude_low, true, true),
        ("Codex (codex-acp)", "Codex", fixtures::learned(&fixtures::codex()), true, true),
        ("Cursor Agent (parameterized select effort)", "Cursor", fixtures::learned(&fixtures::cursor_select()), true, true),
        ("OpenCode (opencode acp)", "OpenCode", fixtures::learned(&fixtures::opencode()), false, true),
        ("Pi (pi-acp without duplicate thinking mode)", "Pi", fixtures::learned(&fixtures::pi()), true, false),
        ("dsh (@deepseek-ai/dsh-acp after flattened groups)", "dsh", fixtures::learned(&fixtures::dsh()), false, true),
    ];

    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        for (agent, who, items, says_level, has_mode) in cases {
            terminal.update(cx, |terminal, cx| {
                let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
                terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
            });
            let footer = crate::chat_options::footer(who, &items);
            let entries = view.update(cx, |view, cx| {
                cx.notify();
                view.settings_row(cx).expect("settings_row returns Some for non-empty settings")
            });
            let picks = entries.iter().filter(|entry| matches!(entry.slot(), Slot::Model | Slot::Mode)).count();
            let chips = entries.iter().filter(|entry| matches!(entry.slot(), Slot::Other(_))).count();
            assert_eq!(picks, 1 + usize::from(has_mode), "{agent}: the model, and the mode where the agent has modes");
            assert_eq!(chips, footer.others.len(), "{agent}: a chip for each of the other settings, and for no other");
            drop(entries);

            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            let chip = *boxes.get("chat-setting-model").unwrap_or_else(|| panic!("{agent}: no chip of the model in {boxes:?}"));
            // The name of the model, then how much it thinks where there is a level to say, then the caret: all inside the one chip.
            let name = *boxes.get("chat-model-name").unwrap_or_else(|| panic!("{agent}: the chip of the model has no name in {boxes:?}"));
            assert!(chip.0 <= name.0 + 0.5 && name.0 + name.2 <= chip.0 + chip.2, "{agent}: the name is inside the chip: {name:?} {chip:?}");
            assert_eq!(boxes.contains_key("chat-model-level"), says_level, "{agent}: how much it thinks is said after the name where it has a level: {boxes:?}");
            let words_end = match boxes.get("chat-model-level") {
                Some(level) => {
                    assert!(level.0 >= name.0 + name.2 - 0.5 && level.0 + level.2 <= chip.0 + chip.2, "{agent}: the level is after the name, inside the chip: {level:?} {name:?} {chip:?}");
                    level.0 + level.2
                }
                None => name.0 + name.2,
            };
            assert!(chip.0 + chip.2 - words_end >= 12.0, "{agent}: the caret is always there, after the words: the chip ends {} after them", chip.0 + chip.2 - words_end);
            // How much it thinks is not a chip of its own, under whatever id the agent gives it.
            if let Some(id) = footer.model.as_ref().and_then(|model| model.levels_id.as_ref()) {
                assert!(!boxes.contains_key(&format!("chat-setting-{id}")), "{agent}: how much it thinks (`{id}`) has no chip of its own: {boxes:?}");
            }
            // The mode is a chip where the agent has modes, and is nothing where it has none.
            assert_eq!(boxes.contains_key("chat-opt-mode"), has_mode, "{agent}: the mode has a chip only where the agent has modes: {boxes:?}");
            assert_eq!(boxes.contains_key("chat-setting-mode"), has_mode, "{agent}: and the chip is named by its setting: {boxes:?}");
            // On the screen: the model, then the mode, then the others, each after the one before.
            let mut order = vec![("model".to_string(), chip)];
            if has_mode {
                order.push(("mode".to_string(), boxes["chat-opt-mode"]));
            }
            for other in &footer.others {
                let name = format!("chat-setting-{}", other.id);
                let there = *boxes.get(&name).unwrap_or_else(|| panic!("{agent}: no chip {name} in {boxes:?}"));
                order.push((name, there));
            }
            for pair in order.windows(2) {
                assert!(pair[0].1.0 + pair[0].1.2 <= pair[1].1.0 + 1.0, "{agent}: {} stands before {}: {:?} {:?}", pair[0].0, pair[1].0, pair[0].1, pair[1].1);
            }
        }
    })
    .unwrap();
}

/// How much of the plan is left, as the chip after the model says it: there for an agent that has told (after the model and before the mode,
/// the first thing the bar gives up where the room is short), and nowhere for one that has not, or when nothing was told.
#[gpui_kit::test]
fn the_chip_of_how_much_is_left_is_after_the_model_where_the_agent_has_told_and_is_not_there_where_it_has_not(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    let part = |percent: u32| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace: crate::limits::Pace::On, resets_in: "31m".into(), at: "13:29".into() };
    let told = crate::limits::Said { five: Some(part(8)), week: Some(part(45)), resets: Some("13:29".into()), old: None };
    let hello = |who: &str| Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    cx.update_window(handle, |_, window, cx| {
        let drawn = |window: &mut Window, cx: &mut App| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            boxes_drawn()
        };
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }], cx));

        // Nothing was told: no chip, and the model and the mode are as they were.
        let none = drawn(window, cx);
        assert!(!none.contains_key("chat-plan-left"), "an agent that has told nothing has no chip: {none:?}");
        assert!(none.contains_key("chat-model-picker") && none.contains_key("chat-opt-mode"), "{none:?}");

        // Claude Code has told: the chip stands after the model's chip and before the mode's, in the same row, as high as they are.
        let told_now = crate::limits::told_in_test("Claude Code", told.clone());
        let all = drawn(window, cx);
        let at = |name: &str| all.get(name).copied().unwrap_or_else(|| panic!("`{name}` is drawn: {all:?}"));
        let (chip, model, mode) = (at("chat-plan-left"), at("chat-model-picker"), at("chat-opt-mode"));
        assert!(model.0 + model.2 <= chip.0 + 1.0, "after the model: {model:?} {chip:?}");
        assert!(chip.0 + chip.2 <= mode.0 + 1.0, "and before the mode: {chip:?} {mode:?}");
        assert!(((chip.1 + chip.3 / 2.0) - (model.1 + model.3 / 2.0)).abs() <= 1.0, "in the row of the model: {chip:?} {model:?}");
        assert!((chip.3 - model.3).abs() <= 1.0, "as high as a chip of the bar: {chip:?} {model:?}");
        assert!((40.0..110.0).contains(&chip.2), "as wide as `55% left` and a chip's padding: {chip:?}");

        // Where the room is short the chip is the first to go and the model stays.
        window.resize(gpui_kit::size(px(340.0), px(760.0)));
        window.bounds_changed(cx);
        let narrow = drawn(window, cx);
        assert!(narrow.contains_key("chat-model-picker"), "the model stays: {narrow:?}");
        assert!(!narrow.contains_key("chat-plan-left"), "the chip has given way to it: {narrow:?}");
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);

        // An agent that tells nothing has no chip, whatever another has told.
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Cursor Agent"), Event::Settings { items: fixtures::learned(&fixtures::cursor_select()) }], cx));
        let other = drawn(window, cx);
        assert!(other.contains_key("chat-model-picker"), "{other:?}");
        assert!(!other.contains_key("chat-plan-left"), "Cursor Agent tells nothing of its plan: {other:?}");
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }], cx));
        assert!(drawn(window, cx).contains_key("chat-plan-left"), "Claude Code again has it");

        // What was told is no more: the chip is gone.
        drop(told_now);
        assert!(!drawn(window, cx).contains_key("chat-plan-left"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn pi_footer_does_not_duplicate_thinking_level_as_a_mode_chip(cx: &mut TestAppContext) {
    let items = crate::chat_options::fixtures::learned(&crate::chat_options::fixtures::pi());
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![Event::Settings { items }]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        // What pi calls its modes are its thinking levels: the agent has no mode, so no chip and no gap where one would be, and the level
        // is where it belongs, in the chip of the model.
        assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-setting-mode"), "the thinking levels of pi are not a mode: {boxes:?}");
        assert!(boxes.contains_key("chat-model-level"), "the thinking level of pi is in the chip of the model: {boxes:?}");
        assert!(!boxes.contains_key("chat-setting-thought_level"), "and has no chip of its own: {boxes:?}");
    })
    .unwrap();
}

/// What the probe knows is what is drawn: a level that the chip stops saying (the agent is back at its own Default) and the chip of a mode that
/// the agent stops having (the next agent has none) are not found where they were. The tests above clear the probe before they look; a scripted
/// run does not, and found `chat-model-level` still there after the level had gone.
#[gpui_kit::test]
fn a_level_or_a_mode_that_the_footer_no_longer_has_is_not_known_to_the_probe_any_more(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    let mut low = fixtures::learned(&fixtures::claude_code());
    low.iter_mut().find(|setting| setting.id == "effort").expect("Claude Code has an effort").current = "low".into();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Settings { items: low }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(boxes.contains_key("chat-model-level") && boxes.contains_key("chat-opt-mode"), "Claude Code at Low has a level and a mode: {boxes:?}");
        // The agent goes back to its own Default: nothing is said after the name, and nothing says it is still there.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }], cx));
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(!boxes.contains_key("chat-model-level"), "a level that is not said any more is not known: {boxes:?}");
        assert!(boxes.contains_key("chat-model-name") && boxes.contains_key("chat-opt-mode"), "the name and the mode stay: {boxes:?}");
        // The next agent is Pi, which has no mode: its chip and its setting are gone, and its level is in the chip of the model.
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Pi".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) };
            terminal.hears(&[hello, Event::Settings { items: fixtures::learned(&fixtures::pi()) }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-setting-mode"), "a mode that the agent has no more is not known: {boxes:?}");
        assert!(!boxes.contains_key("chat-setting-effort-default"), "the rows of a menu that is not open are not known: {boxes:?}");
        assert!(boxes.contains_key("chat-model-level"), "Pi has its level in the chip of the model: {boxes:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chip_of_the_model_that_is_wider_than_the_row_gives_up_its_name_and_never_how_much_it_thinks(cx: &mut TestAppContext) {
    // The longest names that agents have: an omp model with its notes, and one of forty characters; each with a level that the agent says.
    let names = [("llm-router/deepseek", "DeepSeek-V4.1-Flash (auto, off-peak)"), ("a-40-character-model-name-from-a-gateway", "a-40-character-model-name-from-a-gateway")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    for (value, name) in names {
        let items = vec![
            setting("mode", "Mode", "mode", "default", "Default"),
            setting("model", "Model", "model", value, name),
            setting("thinking", "Thinking", "thought_level", "medium", "Medium"),
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx));
        let mut natural = None;
        // The widest pane first: what the words need is what the chip is there. 240 is narrower than any pane there is, and is there to make
        // the row too narrow for the chip (the row has room for the mark, the level and the caret there, and for little of the name).
        for width in [900.0f32, 480.0, 360.0, 300.0, 240.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes = boxes_drawn();
                let (field, chip) = (boxes["chat-field"], boxes["chat-setting-model"]);
                let (words, level) = (boxes["chat-model-name"], boxes["chat-model-level"]);
                let (natural_words, natural_level, natural_chip) = *natural.get_or_insert((words.2, level.2, chip.2));
                assert!(chip.0 >= field.0 - 1.0 && chip.0 + chip.2 <= field.0 + field.2 + 1.0, "{name}: the chip sticks out of the card at {width}px: {chip:?} {field:?}");
                assert!(level.0 + level.2 <= chip.0 + chip.2 + 0.5 && level.0 >= words.0 + words.2 - 0.5, "{name}: the level is after the name and inside the chip at {width}px: {level:?} {words:?} {chip:?}");
                // How much it thinks is never cut: it is as wide as its words are in a wide pane.
                assert!((level.2 - natural_level).abs() <= 1.0, "{name}: the level is cut at {width}px: {} wide where its words need {natural_level}", level.2);
                // The chip is as wide as its words, unless the row is narrower than they are: then it is the whole of what is left of the
                // row (the overflow and the send are after it, 4 apart, and end the row) and the name is what gave way.
                let (more, send) = (boxes.get("chat-more").copied().unwrap_or_default(), boxes["chat-send"]);
                let whole_row = boxes.contains_key("chat-more")
                    && (more.0 - (chip.0 + chip.2) - slots::GAP).abs() <= 0.5
                    && (send.0 - (more.0 + more.2) - slots::GAP).abs() <= 0.5;
                if chip.2 + 1.0 < natural_chip {
                    assert!(whole_row, "{name}: the chip is squeezed at {width}px, and is not the whole of its row: {chip:?} where its words need {natural_chip}");
                    assert!(words.2 + 1.0 < natural_words, "{name}: it is the name that gives way at {width}px: {} against {natural_words}", words.2);
                } else {
                    assert!((words.2 - natural_words).abs() <= 1.0, "{name}: the name is cut at {width}px where the row has room for the chip: {} against {natural_words}", words.2);
                }
                if width >= 480.0 {
                    assert!(chip.2 + 1.0 >= natural_chip, "{name}: a pane of {width}px has room for the whole chip: {} against {natural_chip}", chip.2);
                }
                if width <= 300.0 {
                    assert!(words.2 + 1.0 < natural_words, "{name}: the name has given way in a pane of {width}px: {} against {natural_words}", words.2);
                }
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn the_menu_of_the_chip_of_the_model_has_the_models_then_how_much_it_thinks_and_no_agents(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // The menu of every other chip is the menu of its setting; the model's is the one that has the level in it.
    let items = fixtures::learned(&fixtures::claude_code());
    let at = items.iter().position(|setting| setting.id == "model").expect("Claude Code has a model");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![Event::Settings { items: items.clone() }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.click(("setting", at), cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in the open menu: {boxes:?}")).1;
        // Every model, the one in use checked; every level, named by the id of its setting; and nothing after them (going on with another
        // agent is the door of the head's name).
        let (first_model, last_model) = (top("chat-setting-model-default"), top("chat-setting-model-haiku"));
        let (first_level, last_level) = (top("chat-setting-effort-default"), top("chat-setting-effort-max"));
        assert!(first_model < last_model && last_model < first_level, "the models, then the levels: {first_model} {last_model} {first_level}");
        assert!(first_level < last_level, "the levels are in their order: {first_level} {last_level}");
        assert!(!boxes.keys().any(|name| name.starts_with("chat-setting-agent-")), "the model's menu has no rows to switch agent: {boxes:?}");
        assert!(!boxes.contains_key("chat-model-levels-note"), "an agent that has levels to choose says nothing of them: {boxes:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_with_nothing_to_choose_has_its_name_in_the_chip_of_the_model_as_a_label_that_opens_nothing(cx: &mut TestAppContext) {
    // An agent that says nothing of its models or of how much it thinks: the chip has its name, and a press on it opens no menu, since
    // the agents are not in it any more (the door of the head's name is the way to another one).
    let items: Vec<chat::Setting> = Vec::new();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, 0);
    let (picker, name) = (boxes.get("chat-model-picker").expect("the chip is there"), boxes.get("chat-model-name").expect("with the agent's name"));
    assert!(name.0 >= picker.0 && name.0 + name.2 <= picker.0 + picker.2 + 0.5, "the name is inside the chip: {name:?} {picker:?}");
    assert!(picker.0 + picker.2 - (name.0 + name.2) <= S2 + 1.0, "no caret after the name, only the room of the chip: {name:?} {picker:?}");
    assert!(!boxes.contains_key("chat-model-level"), "and nothing after it: the agent says nothing of thinking: {boxes:?}");
    assert!(names_with(&boxes, "chat-setting-model-").is_empty() && names_with(&boxes, "chat-setting-agent-").is_empty(), "the press opened no row: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-thinking") && !boxes.contains_key("chat-model-search"), "and no part of a menu: {boxes:?}");
}

/// A press and a let-go at the middle of the control that a script knows by `name`. The elements of this window are not registered with the
/// kit's observation by their ids, so a test finds them by the name that they were drawn under: the frame is drawn again first, so that
/// what it knows is where things are now.
fn click_named(window: &mut Window, cx: &mut App, name: &str) {
    let _ = frames_of(window, cx);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// Three turns of a conversation as the window hears it: his message, the answer, the end of the turn and, where `kept`, the line of the files
/// that the turn changed (what it can be taken back by). With those lines his messages are the items 0, 4 and 8; without, 0, 3 and 6.
fn three_turns(kept: bool) -> Vec<Event> {
    let mut said = Vec::new();
    for (n, words) in ["first", "second", "third"].into_iter().enumerate() {
        said.push(Event::User { text: words.into(), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        if kept {
            said.push(Event::Checkpoint { turn: n as u32 + 1, scope: "chat".into(), root: "/nowhere/project".into(), files: 1 });
        }
    }
    said
}

/// What the box that edits his message says now: its message, its words and where the caret is in them (none when it is closed).
fn the_edit_of(view: &Entity<ChatView>, cx: &App) -> Option<(usize, String, usize)> {
    let view = view.read(cx);
    let edit = view.editing.as_ref()?;
    let field = edit.field.read(cx);
    Some((edit.ix, field.value().to_string(), field.cursor()))
}

#[gpui_kit::test]
fn a_press_on_his_message_opens_the_box_that_edits_it_in_its_own_place_and_what_is_written_under_the_conversation_stays(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx)));
        let at_rest = frames_of(window, cx);
        assert!(at_rest.keys().all(|name| !name.starts_with("msg-edit")), "nothing is open at rest: {:?}", at_rest.keys().collect::<Vec<_>>());
        let card = at_rest["msg-box-3"];
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx), Some((3, "second".to_string(), "second".len())), "a press opens the message, the caret at the end of its words");
        let open = frames_of(window, cx);
        for name in ["msg-edit-box-3", "msg-edit-send-3", "msg-edit-cancel-3", "msg-box-0", "msg-box-6"] {
            assert!(open.contains_key(name), "missing {name} in {:?}", open.keys().collect::<Vec<_>>());
        }
        assert!(!open.contains_key("msg-box-3"), "the box that edits stands where the card stood, not beside it");
        let edit = open["msg-edit-box-3"];
        assert!((edit.0 - card.0).abs() <= 1.5 && (edit.2 - card.2).abs() <= 1.5, "as wide as the card was, and where it stood: {edit:?} for {card:?}");
        assert!((edit.1 - card.1).abs() <= 1.5, "it begins at the top that the card had: {edit:?} for {card:?}");
        // The words stand where they stood: the box is the card and one row of buttons more, for the text area's own padding is let out over
        // the box's (else the words would drop by it, and a box of one line would be sixteen points higher).
        assert!(((edit.3 - card.3) - (PILL + S2)).abs() <= 3.0, "the box is the card and the row of buttons under its words: {edit:?} for {card:?}");
        let (send, cancel) = (open["msg-edit-send-3"], open["msg-edit-cancel-3"]);
        for button in [send, cancel] {
            assert!(
                button.0 >= edit.0 && button.0 + button.2 <= edit.0 + edit.2 + 1.0 && button.1 >= edit.1 && button.1 + button.3 <= edit.1 + edit.3 + 1.0,
                "the buttons are inside the box: {button:?} in {edit:?}"
            );
        }
        assert!(send.0 > cancel.0 && send.1 > edit.1 + edit.3 / 2.0, "Cancel and then Send, at the bottom right: {cancel:?} {send:?} in {edit:?}");
        assert!(edit.0 + edit.2 - (send.0 + send.2) < 2.0 * S4, "Send is at the right edge of the box: {send:?} in {edit:?}");
        assert_eq!(view.read(cx).draft(cx), "half a thought", "what was written under the conversation is not touched");
        assert!(!open.contains_key("msg-edit-note-3"), "there is no quiet line under the box: {:?}", open.get("msg-edit-note-3"));
        // Another is opened by the way in, not by a press: the first one is as he said it again.
        view.update(cx, |view, cx| {
            assert!(view.open_edit(6, window, cx));
        });
        let last = frames_of(window, cx);
        assert!(last.contains_key("msg-edit-box-6") && !last.contains_key("msg-edit-box-3"), "one box at a time: {:?}", last.keys().collect::<Vec<_>>());
        assert!(!last.contains_key("msg-edit-note-6"), "no quiet line under the box: {:?}", last.keys().collect::<Vec<_>>());
        assert!(last.contains_key("msg-box-3"), "the one that was open is as he said it again");
    })
    .unwrap();
}

/// His words are selected as the agent's are: a drag along them leaves a selection and the bar over it, which quotes them, and the drag is
/// no press, so it opens no box (see `edit_box::is_a_click`); a press that is none, after it, still does.
#[gpui_kit::test]
fn a_drag_over_his_words_selects_them_and_brings_the_bar_that_quotes_them_and_opens_no_box(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let card = frames_of(window, cx)["msg-box-3"];
        let y = card.1 + card.3 / 2.0;
        // From inside his words to past their end, along their line.
        window.drag(gpui_kit::point(px(card.0 + 18.0), px(y)), gpui_kit::point(px(card.0 + 200.0), px(y)), cx);
        assert!(view.read(cx).his_selects(), "his words took the selection");
        assert!(!gpui_kit::base::TextSelection::has_selection(window, cx), "and the window's own selection has none of it");
    })
    .unwrap();
    // The bar is looked for once the release has had its say: in the next turn of the window.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let words = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).expect("the bar is up over his words");
        assert!(!words.trim().is_empty() && "second".contains(words.trim()), "it holds his words and no others: {words:?}");
        assert_eq!(the_edit_of(&view, cx), None, "a drag is not a press: it opens no box");
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-selection-menu"), "the bar is drawn");
        click_named(window, cx, "chat-selection-quote");
        assert!(view.read(cx).draft(cx).starts_with("> "), "the quote is in the field: {:?}", view.read(cx).draft(cx));
        assert!(view.read(cx).picked.is_none(), "and the bar is gone");
        // A press after it, with nothing selected any more, is still the press that edits the message.
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.0), Some(3), "a press, after it, still opens the box");
    })
    .unwrap();
}

/// A drag over several rows is judged where it is let go (the row under the pointer, `Spans::row_at`): over a tool's row there is no bar,
/// whatever was selected on the way.
#[gpui_kit::test]
fn a_drag_that_is_let_go_over_a_tool_row_brings_no_bar(cx: &mut TestAppContext) {
    let began = |id: &str, title: &str| Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None };
    let said = vec![
        Event::User { text: "run the checks".into(), queued: false, files: Vec::new() },
        began("t1", "Run cargo check"),
        Event::ToolEnded { id: "t1".into(), title: "Run cargo check".into(), ok: true, details: vec![Detail::Output("fine\n".into())], stopped: false },
        Event::Said { text: "They pass, and I will tell you what they say about the rest.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let tool = view.read(cx).spans.borrow().span_of(1).expect("the tool was drawn");
        let (_, said) = crate::probe::centre("chat-said-2").expect("the answer is drawn");
        // From the middle of the answer up to the middle of the tool's row, and let go there.
        let from = gpui_kit::point(px(200.0), px(said));
        let to = gpui_kit::point(px(300.0), px((tool.0 + tool.1) / 2.0));
        window.drag(from, to, cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "the words of the answer are selected on the way");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).picked.is_none(), "let go over a tool's row, the drag brings no bar");
        assert!(!frames_of(window, cx).contains_key("chat-selection-menu"));
    })
    .unwrap();
}

/// The kit's selection says what it holds once it has been painted: a drag whose events come one after the other with no frame between
/// them (a script's `drag`, or a flick of the hand within a frame) has no words at the release, and the frames after it have them. The
/// bar waits for them, and then it is there with the words that were selected.
#[gpui_kit::test]
fn a_drag_with_no_frame_between_its_press_and_its_release_has_its_bar_from_the_frames_after_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "say it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let (_, line) = crate::probe::centre("chat-said-1").expect("the answer is drawn");
        let at = |x: f32| gpui_kit::point(px(x), px(line));
        let left = gpui_kit::MouseButton::Left;
        let none = gpui_kit::Modifiers::none();
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: left, position: at(46.0), modifiers: none, click_count: 1, first_mouse: false }), cx);
        for x in [70.0, 100.0, 130.0, 160.0] {
            window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: at(x), pressed_button: Some(left), modifiers: none }), cx);
        }
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: left, position: at(160.0), modifiers: none, click_count: 1 }), cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-selection-menu"), "the frames after the release bring the bar: {:?}", boxes.keys().collect::<Vec<_>>());
        let text = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).unwrap_or_default();
        assert!(!text.is_empty() && "The answer is forty-two, said plainly.".contains(text.as_str()), "the bar holds words that were selected: {text:?}");
        assert!(text.len() < "The answer is forty-two, said plainly.".len(), "and not the whole answer: {text:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn his_message_is_not_edited_while_the_agent_works_and_a_long_one_then_folds_as_it_did(cx: &mut TestAppContext) {
    let mut said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "and the tests".into(), queued: false, files: Vec::new() },
    ];
    said.extend([Event::Started, Event::Working { doing: Some("Inspecting".into()), secs: 2 }]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let busy = frames_of(window, cx);
        assert!(busy.contains_key("msg-fold-0"), "a long message has its press target while the agent works");
        click_named(window, cx, "msg-box-0");
        assert_eq!(the_edit_of(&view, cx), None, "no box opens while the agent works");
        assert!(view.read(cx).is_open(&user_box::key(0), false), "the press folds the long message as it did");
        view.update(cx, |view, cx| assert!(!view.open_edit(0, window, cx), "nor by any other way in"));
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx), None, "nor on the message that the agent works on");
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_and_cancel_close_the_box_and_what_was_written_in_it_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("something else", window, cx));
        });
        window.press("escape", cx);
        assert_eq!(the_edit_of(&view, cx), None, "Escape closes the box");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9, "and nothing was cut");
        assert!(view.read(cx).focus.is_focused(window), "the keyboard is back in the field under the conversation");
        let closed = frames_of(window, cx);
        assert!(closed.contains_key("msg-box-3") && !closed.contains_key("msg-edit-box-3"), "his message is as he said it: {:?}", closed.keys().collect::<Vec<_>>());
        click_named(window, cx, "msg-box-3");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((3, "something else".to_string(), 14)),
            "opened again it holds the changed edit draft"
        );
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("", window, cx));
        });
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-edit-cancel-3");
        assert_eq!(the_edit_of(&view, cx), None, "Cancel closes it too");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((3, "second".to_string(), 6)),
            "emptying the box on purpose cleared the edit draft"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn edit_draft_survives_escape_and_click_at_another_message_and_unchanged_leaves_no_trace(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);

        // 1. An edit that was not changed leaves no trace on Escape.
        click_named(window, cx, "msg-box-0");
        assert_eq!(the_edit_of(&view, cx), Some((0, "first".to_string(), 5)));
        window.press("escape", cx);
        assert!(view.read(cx).edit_drafts.is_empty(), "unchanged edit leaves no edit draft");
        let keys = view.read(cx).current_draft_keys(cx);
        assert!(
            crate::scrollsave::read_chat_draft_in(&crate::config::data_dir(), &keys).is_none(),
            "unchanged edit leaves no file in the draft store"
        );

        // 2. Escape after changing the text keeps it as that message's edit draft.
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("first revised", window, cx));
        });
        window.press("escape", cx);
        assert_eq!(the_edit_of(&view, cx), None);

        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        assert_eq!(the_edit_of(&view, cx), Some((0, "first revised".to_string(), 13)));

        // 3. Clicking another message keeps the first message's edit draft and opens the other message.
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("first revised again", window, cx));
        });
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx), Some((3, "second".to_string(), 6)));
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second revised", window, cx));
        });

        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((0, "first revised again".to_string(), 19)),
            "clicking another message kept the first message's edit draft"
        );
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert_eq!(
            the_edit_of(&view, cx),
            Some((3, "second revised".to_string(), 14)),
            "and switching back kept the second message's edit draft"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn open_edit_survives_a_switch_and_a_restart(cx: &mut TestAppContext) {
    let mut events = vec![Event::Hello {
        who: "Claude".into(),
        cwd: "/w-edit-persist".into(),
        ready: true,
        session: Some("s-edit-persist".into()),
    }];
    events.extend(three_turns(false));
    let (_guard, handle, terminal1, view1) = chat_window(cx, true, events.clone());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view1.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second in flight", window, cx));
        });
        // Flush on Thread -> Terminal switch (`drop_pane`).
        view1.read(cx).draft_save_now(cx);
        terminal1.read(cx).close();
    })
    .unwrap();

    // 1. Switching back Terminal -> Thread (new pane 31, resuming `s-edit-persist`) reopens the edit box with its edited words.
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let (terminal2, view2) = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 31, Some(PathBuf::from("/w-edit-persist")), None, 100, theme.term, cx);
                t.resumes("s-edit-persist".into());
                let mut replay = vec![Event::Reset];
                replay.extend(events.clone());
                replay.push(Event::Resumed { loaded: true, told: 9 });
                t.hears(&replay, cx);
                t
            });
            let view2 = cx.new(|cx| ChatView::new(terminal2.clone(), theme, "Menlo".into(), true, window, cx));
            (terminal2, view2)
        })
        .unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(
            the_edit_of(&view2, cx),
            Some((3, "second in flight".to_string(), 16)),
            "open edit survives the Thread | Terminal switch"
        );
        view2.read(cx).draft_save_now(cx);
        terminal2.read(cx).close();
    })
    .unwrap();

    // 2. Restarting (`revive: Some(31)`) also reopens the edit box with its edited words.
    let view3 = cx
        .update_window(handle, |_, window, cx| {
            let terminal3 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 42, Some(PathBuf::from("/w-edit-persist")), None, 100, theme.term, cx);
                t.revive = Some(31);
                t.set_size(80, 24, 8.0, 16.0);
                let mut replay = vec![Event::Reset];
                replay.extend(events);
                t.hears(&replay, cx);
                t
            });
            cx.new(|cx| ChatView::new(terminal3, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(
            the_edit_of(&view3, cx),
            Some((3, "second in flight".to_string(), 16)),
            "open edit survives a restart"
        );
    });
}

#[gpui_kit::test]
fn the_box_goes_when_a_turn_begins_or_the_message_is_taken_back_or_another_is_opened(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert!(the_edit_of(&view, cx).is_some());
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }], cx)
        });
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(the_edit_of(&view, cx), None, "a turn that began closed the box");
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: "ok".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(view.update(cx, |view, cx| view.open_edit(3, window, cx)));
        view.update(cx, |view, cx| view.revert_to_here(6, false, window, cx));
        assert_eq!(the_edit_of(&view, cx), None, "the arrow on another message closed it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn send_cuts_the_list_before_the_message_and_says_the_edited_words_in_one_step_with_no_frame_that_shows_the_old_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx)));
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second, better", window, cx));
        });
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-edit-send-3");
        // At once: the box is closed, the list ends before the message, and the words were said.
        assert_eq!(the_edit_of(&view, cx), None, "the box closed");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3, "the list was cut before his message: its words go with the cut");
        assert_eq!(view.read(cx).recall.said.last().map(String::as_str), Some("second, better"), "the edited words were said");
        assert_eq!(view.read(cx).recall.said.len(), 4, "once");
        assert_eq!(view.read(cx).draft(cx), "half a thought", "and the field under the conversation was not used for it");
        // The first frame after it shows neither the old message nor the box.
        let first = frames_of(window, cx);
        assert!(!first.contains_key("msg-box-3") && !first.keys().any(|name| name.starts_with("msg-edit")), "no flash of the old message or of the box: {:?}", first.keys().collect::<Vec<_>>());
        assert!(first.contains_key("msg-box-0"), "what was before it stays");
        // The agent echoes what it was told; the list goes on from there.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "second, better".into(), queued: false, files: Vec::new() }], cx));
        let items = terminal.read(cx).chat().unwrap().items.clone();
        assert!(matches!(items.get(3), Some(Item::User { text, .. }) if text == "second, better"), "the new message is the next one: {items:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn return_sends_the_box_and_shift_return_begins_another_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        window.press("shift-enter", cx);
        assert!(the_edit_of(&view, cx).is_some_and(|(_, words, _)| words == "second\n"), "Shift and Return add a line: {:?}", the_edit_of(&view, cx));
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9, "and nothing was sent");
        window.input("again", cx);
        window.press("enter", cx);
    })
    .unwrap();
    // What the field tells of Return reaches the window when the update that pressed it is over.
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(the_edit_of(&view, cx), None, "Return sent it");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3);
        assert_eq!(view.read(cx).recall.said.last().map(String::as_str), Some("second\nagain"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_words_a_script_types_go_to_the_box_where_the_keyboard_is_and_to_the_field_where_it_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.type_text("under ", window, cx));
        assert_eq!(view.read(cx).draft(cx), "under ", "with no box open the words are the field's");
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| view.type_text(" and more", window, cx));
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.1), Some("second and more".to_string()), "with the box open they are added to its words");
        assert_eq!(view.read(cx).draft(cx), "under ", "and the field under the conversation is left as it was");
    })
    .unwrap();
}

#[gpui_kit::test]
fn nothing_is_sent_from_a_box_that_has_nothing_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("  ", window, cx));
        });
        window.press("enter", cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-edit-send-3");
    })
    .unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert!(the_edit_of(&view, cx).is_some(), "the box stays");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 9, "the list is whole");
        assert_eq!(view.read(cx).recall.said.len(), 3, "nothing was said: only the three that were");
    })
    .unwrap();
}

#[gpui_kit::test]
fn where_the_turns_after_it_kept_files_send_asks_first_with_three_buttons_and_each_of_them_does_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.0), Some(4));
        click_named(window, cx, "msg-edit-send-4");
        // Nothing has changed yet: the question comes first, under the box.
        let items = terminal.read(cx).chat().unwrap().items.len();
        assert_eq!(items, 12, "the list is whole until the files are answered");
        assert!(view.read(cx).revert_ask.as_ref().is_some_and(|ask| ask.ix == 4 && ask.then == Then::Send), "the question is asked for this box");
        assert!(the_edit_of(&view, cx).is_some(), "and the box stays under it");
        let asked = frames_of(window, cx);
        for name in ["msg-revert-yes-4", "msg-revert-keep-4", "msg-revert-cancel-4"] {
            assert!(asked.contains_key(name), "missing {name} in {:?}", asked.keys().collect::<Vec<_>>());
        }
        let edit = asked["msg-edit-box-4"];
        assert!(asked["msg-revert-yes-4"].1 >= edit.1 + edit.3 - 1.0, "the question is under the box: {:?} under {edit:?}", asked["msg-revert-yes-4"]);
        let bar = asked["msg-revert-confirm-4"];
        for name in ["msg-revert-yes-4", "msg-revert-keep-4", "msg-revert-cancel-4"] {
            let one = asked[name];
            assert!(one.0 >= bar.0 && one.0 + one.2 <= bar.0 + bar.2 + 1.0, "{name} is inside the question: {one:?} in {bar:?}");
        }
        // Return does not answer it.
        window.press("enter", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "Return picks none of the three");
        assert!(view.read(cx).revert_ask.is_some() && the_edit_of(&view, cx).is_some(), "the question and the box are as they were");
        // Cancel lets the question go and leaves the box with its words.
        click_named(window, cx, "msg-revert-cancel-4");
        assert!(view.read(cx).revert_ask.is_none(), "Cancel lets the question go: {}", view.read(cx).revert_line());
        assert!(the_edit_of(&view, cx).is_some(), "and leaves the box as it was");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12);
        // Keep the files: the list is cut before the message and the words are said.
        click_named(window, cx, "msg-edit-send-4");
        click_named(window, cx, "msg-revert-keep-4");
        assert_eq!(the_edit_of(&view, cx), None, "the box is gone");
        assert!(view.read(cx).revert_ask.is_none());
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 4, "the list ends with the first turn and its line of files");
        assert_eq!(view.read(cx).recall.said.last().map(String::as_str), Some("second"), "the words were said again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn on_another_computer_send_cuts_and_says_without_asking_about_files(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, _| view.local = false);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-edit-send-4");
        assert!(view.read(cx).revert_ask.is_none(), "files on another computer are not asked about");
        assert_eq!(the_edit_of(&view, cx), None);
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 4);
        assert_eq!(view.read(cx).recall.said.last().map(String::as_str), Some("second"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_files_of_his_message_ride_above_its_words_and_each_one_comes_off_with_its_x(cx: &mut TestAppContext) {
    let (one, two) = (a_file("one.txt"), a_file("two.txt"));
    let said = vec![
        Event::User { text: "look at these".into(), queued: false, files: vec![one.to_str().unwrap().into(), two.to_str().unwrap().into()] },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        let open = frames_of(window, cx);
        let (edit, first, second) = (open["msg-edit-box-0"], open["msg-edit-file-0-0"], open["msg-edit-file-0-1"]);
        assert!(first.1 >= edit.1 - 1.0 && first.1 + first.3 <= edit.1 + edit.3 && second.1 + second.3 <= edit.1 + edit.3, "the chips are in the box: {first:?} {second:?} in {edit:?}");
        // Taking one off leaves the other, and that is what is said.
        view.update(cx, |view, cx| {
            view.edit_drop(0, cx);
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("look at the other one", window, cx));
        });
        let one_left = frames_of(window, cx);
        assert!(one_left.contains_key("msg-edit-file-0-0") && !one_left.contains_key("msg-edit-file-0-1"), "one chip is left: {:?}", one_left.keys().collect::<Vec<_>>());
        click_named(window, cx, "msg-edit-send-0");
        let items = terminal.read(cx).chat().unwrap().items.len();
        assert_eq!(items, 0, "the list is cut before the message that was first");
        assert_eq!(the_edit_of(&view, cx), None);
        assert_eq!(view.read(cx).recall.said.last().map(String::as_str), Some("look at the other one"));
        // With neither words nor a file there is nothing to say again.
        view.update(cx, |view, cx| view.edit_send(0, "  ".into(), Vec::new(), window, cx));
        assert_eq!(view.read(cx).recall.said.len(), 2, "the message was said once and the empty one not at all");
    })
    .unwrap();
}

#[gpui_kit::test]
fn opening_the_box_does_not_move_what_is_on_the_screen_of_a_reader_who_scrolled_up(cx: &mut TestAppContext) {
    let mut said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    for n in 0..16 {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let row = view.read(cx).list_row_of(30).expect("a row");
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(row, cx)));
        let _ = frames_of(window, cx);
        let before = frames_of(window, cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the reader is not at the end");
        let place = before.get("msg-box-30").copied().expect("the message is on the screen");
        // The long message, far above the screen, is opened to be edited, and then closed again.
        view.update(cx, |view, cx| assert!(view.open_edit(0, window, cx)));
        for _ in 0..2 {
            let _ = frames_of(window, cx);
        }
        let during = frames_of(window, cx).get("msg-box-30").copied().expect("still on the screen");
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "opening a box above does not take the reader to the end");
        assert!((during.1 - place.1).abs() <= 1.0, "what is on the screen did not move when the box above it opened: {place:?} then {during:?}");
        view.update(cx, |view, cx| view.close_edit(Some(window), cx));
        for _ in 0..2 {
            let _ = frames_of(window, cx);
        }
        let after = frames_of(window, cx).get("msg-box-30").copied().expect("still on the screen");
        assert!((after.1 - place.1).abs() <= 1.0, "nor when it closed: {place:?} then {after:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_box_that_grows_with_its_words_stops_at_ten_rows_and_scrolls_after_them(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: a_message_of_lines(40), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-0");
        let _ = frames_of(window, cx);
        let long = frames_of(window, cx)["msg-edit-box-0"];
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("short", window, cx));
        });
        let _ = frames_of(window, cx);
        let short = frames_of(window, cx)["msg-edit-box-0"];
        assert!(long.3 > short.3 + 5.0 * PROSE * PROSE_LINE, "40 lines are a taller box than one: {long:?} and {short:?}");
        assert!(long.3 <= short.3 + 10.0 * PROSE * PROSE_LINE, "but no more than ten rows taller than a line: {long:?} and {short:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_buttons_in_the_corner_of_his_box_are_their_own_and_open_no_box_and_the_arrow_still_takes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-copy-3");
        assert_eq!(the_edit_of(&view, cx), None, "Copy is not a press on the box");
        click_named(window, cx, "msg-revert-3");
        assert_eq!(the_edit_of(&view, cx), None, "nor is the arrow");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 3, "the arrow cut the list before his message, as it did");
        assert!(view.read(cx).draft(cx).contains("second"), "and put his words in the field: {:?}", view.read(cx).draft(cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_the_prompt_that_sticks_to_the_top_offers_no_edit(cx: &mut TestAppContext) {
    let mut said = Vec::new();
    for turn in 0..6 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {turn}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(16)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(520.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            let _ = frames_of(window, cx);
        }
        assert!(boxes_drawn().contains_key("chat-sticky-prompt"), "the prompt sticks: {:?}", boxes_drawn().keys().collect::<Vec<_>>());
        click_named(window, cx, "chat-sticky-prompt");
        assert_eq!(the_edit_of(&view, cx), None, "a press on the card of the prompt that sticks edits nothing");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrow_on_another_message_closes_the_box_and_asks_its_own_question(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.0), Some(4));
        view.update(cx, |view, cx| view.begin_revert(8, window, cx));
        assert_eq!(the_edit_of(&view, cx), None, "the arrow on the last message closed the box on the second");
        assert!(view.read(cx).revert_ask.as_ref().is_some_and(|ask| ask.ix == 8 && ask.then == Then::Revert), "and asked its own question, of two buttons");
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("msg-revert-yes-8") && asked.contains_key("msg-revert-cancel-8") && !asked.contains_key("msg-revert-keep-8"), "{:?}", asked.keys().collect::<Vec<_>>());
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "nothing was cut");
    })
    .unwrap();
}

// ---- what docks to the card: the roster, the working line, the plan, the queued lines and the list of offers ----------------------

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The window at this width, drawn until it settles, and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, width: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(820.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// What docks to the card, by its name: it is drawn, and it has the card's left edge and the card's width, to the point. The card has no
/// frame, so its edge is the edge of its fill, and nothing that stands over it has a stroke of its own that would take a point of that.
fn as_wide_as_the_card(boxes: &Boxes, name: &str, when: &str) {
    let card = boxes["chat-field"];
    let drawn = *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", boxes.keys().collect::<Vec<_>>()));
    assert!(
        (drawn.0 - card.0).abs() < 0.5 && (drawn.2 - card.2).abs() < 0.5,
        "{name} is at x {} and {} wide, and the card is at x {} and {} wide, {when}",
        drawn.0,
        drawn.2,
        card.0,
        card.2
    );
}

/// How far the top of the box below is under the bottom of the one above it: nothing where the two dock.
fn gap(above: (f32, f32, f32, f32), below: (f32, f32, f32, f32)) -> f32 {
    below.1 - (above.1 + above.3)
}

/// What the agent has said when it is at work with a plan, two agents of its own and two messages that wait for their turn: everything
/// that may stand over the card at once, short of what asks something of the user.
fn at_work_with_everything_over_the_card() -> Vec<Event> {
    use crate::acp::plan::{AgentStatus, Glance, Subagent};
    let agent = |id: &str, what: &str, status: AgentStatus| Subagent {
        id: id.into(),
        index: 0,
        agent: "explore".into(),
        source: "bundled".into(),
        description: what.into(),
        status,
        task: "look".into(),
        assignment: String::new(),
        session_file: None,
        parent_call: None,
        detached: false,
        glance: Some(Glance { tool_count: 2, tokens: 900, millis: 600, tool: None, intent: None }),
    };
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "dock it".into(), queued: false, files: Vec::new() },
        Event::Plan {
            steps: vec![
                Step { what: "Look at the code".into(), status: StepStatus::Done },
                Step { what: "Change it".into(), status: StepStatus::Doing },
                Step { what: "Run the tests".into(), status: StepStatus::Pending },
            ],
        },
        // The agent has gone on with a long answer since: the card of the plan is scrolled out of sight, which is when the plan is over the field.
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Subagents { items: vec![agent("a-1", "Read the parser", AgentStatus::Running), agent("a-2", "Write the tests", AgentStatus::Completed)] },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
        Event::User { text: "a message that waits".into(), queued: true, files: Vec::new() },
        Event::User { text: "and a second one".into(), queued: true, files: Vec::new() },
    ]
}

#[gpui_kit::test]
fn the_roster_the_plan_and_the_queue_are_as_wide_as_the_card_flush_with_it_and_end_in_a_line_where_their_tone_is_the_next_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_with_everything_over_the_card());
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
                let boxes = drawn_at(window, cx, width);
                let card = boxes["chat-field"];
                // As wide as the card, from its left edge to its right.
                for docked in ["chat-subagents-card", "chat-subagents-pill", "chat-subagents-roster", "plan-strip", "plan-toggle", "chat-queued-strip"] {
                    as_wide_as_the_card(&boxes, docked, &when);
                }
                // Over the card in an order: the agents, the working line, the plan, the queued lines, the card. Where a piece is told
                // from the next by the room round it (the agents, the working line) it is 4 points off; where it docks there is none.
                let (roster, edge, plan, queued) = (boxes["chat-subagents-card"], boxes["chat-edge"], boxes["plan-strip"], boxes["chat-queued-strip"]);
                assert!((gap(roster, edge) - S1).abs() < 0.5, "the working line is {} under the agents {when}", gap(roster, edge));
                assert!((gap(edge, plan) - S1).abs() < 0.5, "the plan is {} under the working line {when}", gap(edge, plan));
                assert!(gap(plan, queued).abs() < 0.5, "the queued lines dock flush under the plan {when}: {boxes:?}");
                assert!(gap(queued, card).abs() < 0.5, "the card docks flush under the queued lines {when}: {boxes:?}");
                // The working line is a tone of its own over the pane, with the room of the card's words in front of it.
                assert!((edge.0 - (card.0 + S3)).abs() < 0.5, "the working line is {} in from the card's edge {when}", edge.0 - card.0);
                // The queued lines are as far in from the card's edge as the card's own words are, and the strip ends in a line of one
                // point where it meets the card, which is of its tone.
                let more = boxes["queue-more-0"];
                assert!((card.0 + card.2 - S3 - (more.0 + more.2)).abs() < 0.5, "a queued line ends {} in from the card's edge {when}", card.0 + card.2 - (more.0 + more.2));
                let rule = boxes["chat-queued-divider"];
                assert!(
                    (rule.3 - 1.0).abs() < 0.5 && (rule.0 - card.0).abs() < 0.5 && (rule.2 - card.2).abs() < 0.5 && (rule.1 + rule.3 - card.1).abs() < 0.5,
                    "the queued lines end in a line of one point across the card's width, on the card {when}: {rule:?} over {card:?}"
                );
                assert!(!boxes.contains_key("plan-divider"), "a plan that is shut ends in its line of how far it has come, not in a divider {when}");
                // A plan that is open ends in a divider too: its steps are of the tone of the card, or near it (a strip of 41 over 38).
                view.update(cx, |view, cx| view.toggle_strip(cx));
                let boxes = drawn_at(window, cx, width);
                as_wide_as_the_card(&boxes, "plan-strip", &when);
                let (plan, rule) = (boxes["plan-strip"], boxes["plan-divider"]);
                assert!(
                    (rule.3 - 1.0).abs() < 0.5 && (rule.0 - card.0).abs() < 0.5 && (rule.2 - card.2).abs() < 0.5 && (rule.1 + rule.3 - (plan.1 + plan.3)).abs() < 0.5,
                    "an open plan ends in a line of one point across the card's width {when}: {rule:?} in {plan:?}"
                );
                assert!(gap(plan, boxes["chat-queued-strip"]).abs() < 0.5, "the queued lines dock flush under the open plan {when}");
                view.update(cx, |view, cx| view.toggle_strip(cx));
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn the_plan_is_over_the_field_only_while_its_card_is_out_of_sight_and_is_gone_when_the_plan_is_done(cx: &mut TestAppContext) {
    let plan = |statuses: [StepStatus; 3]| Event::Plan {
        steps: ["Look at the code", "Change it", "Run the tests"].into_iter().zip(statuses).map(|(what, status)| Step { what: what.into(), status }).collect(),
    };
    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        plan([StepStatus::Done, StepStatus::Doing, StepStatus::Pending]),
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let at = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Plan(_))).unwrap());
    // The card of the plan is on screen: it is the one place that says the plan, and nothing over the field says it again.
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key(&format!("chat-plan-{at}")), "the card of the plan is in the conversation: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("plan-strip") && !boxes.contains_key("plan-toggle"), "the plan is not over the field while its card is on screen: {:?}", names_with(&boxes, "plan-"));
    })
    .unwrap();
    // The agent goes on with a long answer: the card is scrolled out of sight, and the plan is over the field, as wide as the card of the field.
    let long = [Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true }];
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&long, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        as_wide_as_the_card(&boxes, "plan-strip", "with the card of the plan out of sight");
        assert!(boxes["plan-strip"].1 + boxes["plan-strip"].3 <= boxes["chat-field"].1 + 1.0, "the plan is over the field");
        // Back at the card, the strip is gone.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(at, cx)));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("plan-strip"), "scrolled to its card, the plan is not over the field: {:?}", names_with(&boxes, "plan-"));
        // Away again, and the plan is done while the agent still writes: the card says that, and nothing over the field does.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("plan-strip"), "away from its card, the plan is over the field again");
        terminal.update(cx, |terminal, cx| terminal.hears(&[plan([StepStatus::Done, StepStatus::Done, StepStatus::Done])], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key("plan-strip") && !boxes.contains_key("plan-toggle"), "a plan that is done is gone from over the field, with no `Plan done`: {:?}", names_with(&boxes, "plan-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_that_ends_a_stopped_turn_is_in_sight_at_the_end_of_the_thread_and_not_when_the_thread_is_scrolled_away_from_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "slow".into(), queued: false, files: Vec::new() },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::ToolBegan { id: "t1".into(), title: "Think hard".into(), kind: "think".into(), parent: None, agent: None, args: None },
        Event::Done { how: How::Stopped, words: "Stopped".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    cx.update_window(handle, |_, window, cx| {
        // At the end of the thread the line that says `Stopped` is on screen, so the head of the pane does not say it too.
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key(&format!("chat-stopped-line-{footer}")), "the line of the stop is drawn: {:?}", names_with(&boxes, "chat-stopped"));
        assert!(view.read(cx).end_in_sight(cx), "the line is in sight at the end of the thread");
        // Scrolled to the start of the thread the line is far away, and the head says the word for it.
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx)));
        let boxes = drawn_at(window, cx, 860.0);
        assert!(!boxes.contains_key(&format!("chat-stopped-line-{footer}")), "the line is not drawn: it is far below");
        assert!(!view.read(cx).end_in_sight(cx), "the line is out of sight when the thread is scrolled away from it");
        // A turn that ended well has no line to wait for: whatever is in sight, the head has no word of the stop to leave to it.
        let next = [
            Event::User { text: "again".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Done.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&next, cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(view.read(cx).end_in_sight(cx), "the last turn was not stopped");
    })
    .unwrap();
}

/// Types an `@` in the field, which opens the list of what can be named, draws the window at this width, lets `then` look at the boxes,
/// and puts the field back as it was.
fn with_the_offers_open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, then: impl FnOnce(&Boxes)) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("@", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, width);
        then(&boxes);
        view.update(cx, |view, cx| {
            view.offer_close(cx);
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_offers_are_as_wide_as_the_card_and_8_points_over_the_working_line_that_is_over_the_plan_and_the_queue(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_with_everything_over_the_card());
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx))).unwrap();
            with_the_offers_open(cx, handle, &view, width, |boxes| {
                as_wide_as_the_card(boxes, "chat-offers", &when);
                // The highest of what stands on the card is the working line (over the plan, over the queue): the list does not run into it.
                let (list, edge) = (boxes["chat-offers"], boxes["chat-edge"]);
                assert!(
                    (edge.1 - (list.1 + list.3) - S2).abs() < 0.5,
                    "the offers end {} over the working line, the highest of what stands on the card, and should end {S2} {when}",
                    edge.1 - (list.1 + list.3)
                );
            });
        }
    }
}

/// An agent that is at work and has nothing to dock to the card but the line that says so.
fn at_work_alone() -> Vec<Event> {
    vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("Editing".into()), secs: 2 },
    ]
}

#[gpui_kit::test]
fn the_working_line_sits_on_the_cards_top_edge_as_far_in_as_the_cards_own_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_alone());
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx));
                let boxes = drawn_at(window, cx, width);
                let (card, edge) = (boxes["chat-field"], boxes["chat-edge"]);
                assert!(!boxes.contains_key("plan-strip") && !boxes.contains_key("chat-queued-strip"), "nothing docks to the card {when}");
                // Its middle is on the card's top edge, and it starts as far in as the card's own words.
                assert!((edge.1 + edge.3 / 2.0 - card.1).abs() < 0.75, "the working line's middle is {} under the card's top {when}", edge.1 + edge.3 / 2.0 - card.1);
                assert!((edge.0 - (card.0 + S3)).abs() < 0.5, "the working line is {} in from the card's edge {when}", edge.0 - card.0);
            })
            .unwrap();
        }
    }
}

#[gpui_kit::test]
fn the_offers_stand_8_points_over_the_working_line_that_is_half_over_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_alone());
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx))).unwrap();
            with_the_offers_open(cx, handle, &view, width, |boxes| {
                as_wide_as_the_card(boxes, "chat-offers", &when);
                // The line is half over the card, so the list stands 8 points over the line and not over the card: it does not run into it.
                let (list, edge) = (boxes["chat-offers"], boxes["chat-edge"]);
                assert!(
                    (edge.1 - (list.1 + list.3) - S2).abs() < 0.5,
                    "the offers end {} over the working line and should end {S2} {when}",
                    edge.1 - (list.1 + list.3)
                );
            });
        }
    }
}

#[gpui_kit::test]
fn the_offers_stand_8_points_over_the_card_when_nothing_is_on_its_edge(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) },
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Said { text: "done".into(), fresh: true },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    for appearance in [Appearance::Dark, Appearance::Light] {
        for width in [360.0f32, 520.0, 860.0] {
            let when = format!("at {width}px, {appearance:?}");
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx))).unwrap();
            with_the_offers_open(cx, handle, &view, width, |boxes| {
                assert!(!boxes.contains_key("chat-edge"), "nothing is at work {when}");
                as_wide_as_the_card(boxes, "chat-offers", &when);
                let (list, card) = (boxes["chat-offers"], boxes["chat-field"]);
                assert!((gap(list, card) - S2).abs() < 0.5, "the offers end {} over the card and should end {S2} {when}", gap(list, card));
            });
        }
    }
}

#[gpui_kit::test]
fn the_menu_of_a_model_that_does_not_think_says_so_after_its_two_levels(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // omp's catalogue marks DeepSeek-V4.1-Flash as a model that does not reason: its menu has an Off and an Auto, and says why.
    let items = fixtures::learned(&fixtures::omp_non_reasoning());
    let at = items.iter().position(|setting| setting.id == "model").expect("omp has a model");
    let (_guard, handle, terminal, _view) = chat_window(cx, true, vec![]);
    terminal.update(cx, |terminal, cx| {
        terminal.hears(&[Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, Event::Settings { items }], cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(!boxes_drawn().contains_key("chat-model-level"), "a model that does not think has no level after its name");
        window.click(("setting", at), cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in the open menu: {boxes:?}")).1;
        let (off, auto, note) = (top("chat-setting-thinking-off"), top("chat-setting-thinking-auto"), top("chat-model-levels-note"));
        assert!(top("chat-setting-model-anthropic-claude-sonnet-4-5") < off && off < auto && auto < note, "the levels, then the note: {off} {auto} {note}");
        assert!(!boxes.keys().any(|name| name.starts_with("chat-setting-agent-")), "and no agents under the note: {boxes:?}");
    })
    .unwrap();
}

// ---- the menus of the model, of how much it thinks, and of the mode -----------------------------------------------------------------
// (what the menus are built from is `chat_options::footer`'s, tested in `chat_options.rs`; these read what the window draws of it: how
// high a row is, what stands before and after what, and what a key does in the open menu. Each menu is opened by a click on its chip.)

/// How high a row of one line is in a menu: what the kit gives every row of it (`min_h` of 26) and what the line of a name at 12.5
/// fits in. A row that is taller than this has a second line.
const LINE_ROW: f32 = 26.0;
/// How high one line of small print in a menu is (a note under the name of a mode, the note under the levels).
const NOTE_LINE: f32 = 15.0;

/// What each of the seven agents says of its settings (omp twice: with a model that reasons and with one that does not), as the window
/// is told it: what to call the case, who the agent is, and the settings, as `learn_settings` made them of its real payload.
fn the_seven() -> Vec<(&'static str, &'static str, Vec<chat::Setting>)> {
    use crate::chat_options::fixtures;
    vec![
        ("omp, a model that does not reason", "omp", fixtures::learned(&fixtures::omp_non_reasoning())),
        ("omp, a model that reasons", "omp", fixtures::learned(&fixtures::omp_reasoning())),
        ("Claude Code", "Claude", fixtures::learned(&fixtures::claude_code())),
        ("Codex", "Codex", fixtures::learned(&fixtures::codex())),
        ("Cursor Agent", "Cursor", fixtures::learned(&fixtures::cursor_select())),
        ("OpenCode", "OpenCode", fixtures::learned(&fixtures::opencode())),
        ("Pi", "Pi", fixtures::learned(&fixtures::pi())),
        ("dsh", "dsh", fixtures::learned(&fixtures::dsh())),
    ]
}

/// A model setting as a stand-in agent says it: a list of `(group, value, name, note)` and the value in use. No agent runs.
fn models_of(list: &[(&str, &str, &str, &str)], current: &str) -> chat::Setting {
    chat::Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: current.into(),
        choices: list
            .iter()
            .map(|(group, value, name, note)| chat::Choose { value: (*value).into(), name: (*name).into(), note: (*note).into(), group: (*group).into() })
            .collect(),
        note: String::new(),
    }
}

/// How much it thinks, as the stand-in says it.
fn levels_of(current: &str) -> chat::Setting {
    let choices = ["low", "medium", "high"]
        .iter()
        .map(|level| chat::Choose { value: (*level).into(), name: level.to_uppercase()[..1].to_string() + &level[1..], note: String::new(), group: String::new() })
        .collect();
    chat::Setting { id: "effort".into(), name: "Effort".into(), category: "thought_level".into(), current: current.into(), choices, note: String::new() }
}

/// The thirty models of a gateway, in groups, as the stand-in of the scripts lists them (`FAKE_MODELS=30`): a few say what they are for.
fn thirty_models() -> chat::Setting {
    let list = [
        ("Anthropic", "anthropic/claude-opus-4-5", "Claude Opus 4.5", "The most capable, for work that has many parts"),
        ("Anthropic", "anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", "Everyday coding"),
        ("Anthropic", "anthropic/claude-haiku-4-5", "Claude Haiku 4.5", "Quick and light"),
        ("Anthropic", "anthropic/claude-sonnet-4", "Claude Sonnet 4", ""),
        ("Anthropic", "anthropic/claude-opus-4-1", "Claude Opus 4.1", ""),
        ("Anthropic", "anthropic/claude-3-7-sonnet-thinking", "Claude 3.7 Sonnet (thinking)", "Shows how it reasons before it answers"),
        ("OpenAI", "openai/gpt-5.2", "GPT-5.2", ""),
        ("OpenAI", "openai/gpt-5.2-mini", "GPT-5.2 mini", "Quick and light"),
        ("OpenAI", "openai/gpt-5.1-codex", "GPT-5.1 Codex", "Tuned for long coding sessions"),
        ("OpenAI", "openai/gpt-5", "GPT-5", ""),
        ("OpenAI", "openai/o3", "o3", "Reasons for a long time on hard problems"),
        ("OpenAI", "openai/o4-mini", "o4-mini", ""),
        ("OpenAI", "openai/gpt-4.1", "GPT-4.1", ""),
        ("Google", "google/gemini-3-pro", "Gemini 3 Pro", ""),
        ("Google", "google/gemini-3-flash", "Gemini 3 Flash", "Quick and light"),
        ("Google", "google/gemini-2.5-pro", "Gemini 2.5 Pro", ""),
        ("Google", "google/gemini-2.5-flash", "Gemini 2.5 Flash", ""),
        ("DeepSeek", "deepseek/deepseek-v4", "DeepSeek V4", ""),
        ("DeepSeek", "deepseek/deepseek-v4-flash", "DeepSeek V4 Flash", "Quick and light"),
        ("DeepSeek", "deepseek/deepseek-reasoner", "DeepSeek R1", "Reasons before it answers"),
        ("DeepSeek", "deepseek/deepseek-chat", "DeepSeek V3", ""),
        ("Qwen", "qwen/qwen3-coder", "Qwen3 Coder", ""),
        ("Qwen", "qwen/qwen3-max", "Qwen3 Max", ""),
        ("Qwen", "qwen/qwq-32b", "QwQ 32B", ""),
        ("Mistral", "mistral/devstral-medium", "Devstral Medium", ""),
        ("Mistral", "mistral/codestral", "Codestral", ""),
        ("Others", "xai/grok-4", "Grok 4", ""),
        ("Others", "xai/grok-code-fast", "Grok Code Fast", "Quick and light"),
        ("Others", "moonshot/kimi-k2", "Kimi K2", ""),
        ("Others", "zai/glm-4.6", "GLM-4.6", ""),
    ];
    assert_eq!(list.len(), 30);
    models_of(&list, "anthropic/claude-sonnet-4-5")
}

/// Which of the settings a chip is for: what the chip is known by to the window (`("setting", at)`).
fn chip_of(items: &[chat::Setting], id: &str) -> usize {
    items.iter().position(|setting| setting.id == id).unwrap_or_else(|| panic!("no setting {id} among {items:?}"))
}

/// Tells the chat which agent it has and what that agent says of its settings, opens the menu of the chip `at` (the menu that is open
/// is closed first), and reads what the open menu draws.
fn open_menu(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting], at: usize) -> Boxes {
    close_menu(window, cx);
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    window.click(("setting", at), cx);
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// What the menu of the chip `at` draws, for a test that opens one menu after another. The menu that is open is closed in an update of
/// its own: a menu is gone after the update that pressed Escape, and a chip that is clicked while the old menu is still there is a click
/// outside it, which closes the one that was to open.
fn menu_boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting], at: usize) -> Boxes {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, terminal, view, who, items, at)
    })
    .unwrap()
}

/// Closes the menu that is open with Escape, as a hand does. Nothing is pressed when no menu is open: a row of a menu is known as
/// `chat-setting-{id}-{value}`, and the chip that opens it as `chat-setting-{id}`, with one dash fewer.
fn close_menu(window: &mut Window, cx: &mut App) {
    let open = names_with(&drawn_again(window, cx), "chat-setting-").iter().any(|name| name.matches('-').count() >= 3);
    if open {
        window.press("escape", cx);
        window.render_frame(cx);
    }
}

/// What the window draws now, once what was drawn before is forgotten.
fn drawn_again(window: &mut Window, cx: &mut App) -> Boxes {
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The names of the boxes that begin with `prefix`, in the order of the screen from the top.
fn names_with(boxes: &Boxes, prefix: &str) -> Vec<String> {
    let mut names: Vec<(&String, f32)> = boxes.iter().filter(|(name, _)| name.starts_with(prefix)).map(|(name, at)| (name, at.1)).collect();
    names.sort_by(|a, b| a.1.total_cmp(&b.1));
    names.into_iter().map(|(name, _)| name.clone()).collect()
}

/// Where the pointer is put, as a hand puts it: over the middle of what is drawn under `name`.
fn point_at(window: &mut Window, cx: &mut App, name: &str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
    window.render_frame(cx);
}

/// The place in the open menu of the row that is lit, which a key lit (a menu has its rows in the order they were given: the field of the
/// search is the first of them when there is one, then the labels and the rows).
fn lit_row(window: &Window) -> Option<usize> {
    let lit: Vec<usize> = gpui_kit::base::test_support::snapshots(window)
        .iter()
        .filter(|row| row.role() == Some(gpui_kit::Role::MenuItem) && row.selected() == Some(true))
        .filter_map(|row| match row.path().last() {
            Some(gpui_kit::ElementId::Integer(at)) => Some(*at as usize),
            _ => None,
        })
        .collect();
    assert!(lit.len() <= 1, "one row is lit at a time: {lit:?}");
    lit.first().copied()
}

#[gpui_kit::test]
fn every_model_in_the_menu_is_one_line_with_a_brain_after_the_name_of_each_that_thinks(cx: &mut TestAppContext) {
    // The values of the models that think, by agent: the one in use where the agent has levels to choose among, and any whose name says
    // that it reasons (`chat_options::model_thinks`). What is said of a model in more words is its tooltip, and is never a second line.
    let thinking: [&[&str]; 8] = [
        &[],
        &["llm-router/glm-5.3-flashx"],
        &["default"],
        &["gpt-5.4", "o3"],
        &["claude-4.5-sonnet"],
        &["anthropic/claude-sonnet-4-5"],
        &["anthropic/claude-sonnet-4-5"],
        &["deepseek/deepseek-chat", "deepseek/deepseek-reasoner"],
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for ((agent, who, items), thinking) in the_seven().into_iter().zip(thinking) {
        let control = crate::chat_options::footer(who, &items).model.expect("every agent has the chip of the model");
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, &control.id));
        assert!(!control.rows.is_empty(), "{agent}: it has models to choose among");
        for row in &control.rows {
            let slug = crate::probe::slug(&row.value, || "value".to_string());
            let name = format!("chat-setting-{}-{slug}", control.id);
            let there = *boxes.get(&name).unwrap_or_else(|| panic!("{agent}: no row {name} in the open menu: {boxes:?}"));
            assert!((there.3 - LINE_ROW).abs() <= 0.5, "{agent}: {name} is one line, {LINE_ROW} high, and is {} high", there.3);
            assert_eq!(row.thinks, thinking.contains(&row.value.as_str()), "{agent}: {}: the model of it says whether it thinks", row.value);
            let brain = boxes.get(&format!("chat-menu-{}-{slug}-brain", control.id)).copied();
            assert_eq!(brain.is_some(), row.thinks, "{agent}: a brain is after the name of {} when it thinks, and only then: {boxes:?}", row.value);
            if let Some(brain) = brain {
                let title = *boxes.get(&format!("chat-menu-{}-{slug}-title", control.id)).unwrap_or_else(|| panic!("{agent}: the name of {} is known: {boxes:?}", row.value));
                assert!((brain.2 - 13.0).abs() <= 0.5 && (brain.3 - 13.0).abs() <= 0.5, "{agent}: the brain is 13 points: {brain:?}");
                let gap = brain.0 - (title.0 + title.2);
                assert!((0.0..=12.0).contains(&gap), "{agent}: the brain is after the name, close to it, {gap} from its end: {brain:?} {title:?}");
                assert!(((brain.1 + brain.3 / 2.0) - (title.1 + title.3 / 2.0)).abs() <= 1.5, "{agent}: the brain is in the middle of the line: {brain:?} {title:?}");
                assert!(brain.0 + brain.2 <= there.0 + there.2 + 0.5, "{agent}: the brain is inside the row: {brain:?} {there:?}");
            }
        }
        // The rows of one group are one under the other with no gap, a line each.
        let tops: Vec<f32> = control.rows.iter().map(|row| boxes[&format!("chat-setting-{}-{}", control.id, crate::probe::slug(&row.value, || "value".to_string()))].1).collect();
        assert!(tops.windows(2).all(|pair| pair[1] > pair[0]), "{agent}: the models are in the order the agent lists them: {tops:?}");
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_group_of_models_is_told_once_by_a_quiet_label_before_its_first_row_and_a_menu_without_groups_has_no_label(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for (agent, who, items) in the_seven() {
        let id = crate::chat_options::footer(who, &items).model.expect("a model").id;
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, &id));
        let labels = names_with(&boxes, "chat-model-group-");
        if who != "dsh" {
            assert!(labels.is_empty(), "{agent}: its models are not in groups, so no label is told: {labels:?}");
            continue;
        }
        // dsh groups its models in DeepSeek (V3, R1) and Anthropic (Sonnet): each label stands once, above the first row of its group.
        assert_eq!(labels, ["chat-model-group-deepseek", "chat-model-group-anthropic"], "{agent}: a label for each group, in the order of the agent");
        let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("{agent}: no {name} in {boxes:?}")).1;
        let (v3, r1, sonnet) = ("chat-setting-model-deepseek-deepseek-chat", "chat-setting-model-deepseek-deepseek-reasoner", "chat-setting-model-anthropic-claude-sonnet-4-5");
        let order = || format!("{:?}", [("deepseek", top("chat-model-group-deepseek")), ("v3", top(v3)), ("r1", top(r1)), ("anthropic", top("chat-model-group-anthropic")), ("sonnet", top(sonnet))]);
        assert!(top("chat-model-group-deepseek") < top(v3) && top(v3) < top(r1), "{agent}: the label is above the first row of its group: {}", order());
        assert!(top(r1) < top("chat-model-group-anthropic") && top("chat-model-group-anthropic") < top(sonnet), "{agent}: and the next label is between the groups: {}", order());
        // A label is a line of its own, no taller than a row, and its words begin where the names of the rows do.
        let (label, title) = (boxes["chat-model-group-deepseek"], boxes["chat-menu-model-deepseek-deepseek-chat-title"]);
        assert!(label.3 <= LINE_ROW + 0.5, "{agent}: a label is a line: {label:?}");
        assert!((label.0 - title.0).abs() <= 0.5, "{agent}: a label begins where the names do: {label:?} {title:?}");
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn what_a_model_is_for_is_the_tooltip_of_its_row_and_a_row_that_has_no_such_words_has_no_tooltip(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // Claude Code says what each of its models is for; Cursor Agent says nothing of its own.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let cases = [("Claude", fixtures::learned(&fixtures::claude_code()), "chat-setting-model-opus", true), ("Cursor", fixtures::learned(&fixtures::cursor_select()), "chat-setting-model-gpt-5-2", false)];
    for (who, items, row, tip) in cases {
        let at = chip_of(&items, "model");
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            let boxes = open_menu(window, cx, &terminal, &view, who, &items, at);
            assert!((boxes[row].3 - LINE_ROW).abs() <= 0.5, "{who}: the row is one line whatever is said of it: {:?}", boxes[row]);
            assert!(!boxes.contains_key("tooltip"), "{who}: nothing is said before the pointer is on a row");
            point_at(window, cx, row);
        })
        .unwrap();
        // The tooltip of the window comes after the pointer has rested on a row.
        rested(cx);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_again(window, cx);
            assert_eq!(boxes.contains_key("tooltip"), tip, "{who}: {row} has a tooltip where the agent says what the model is for, and none where it does not: {boxes:?}");
            if tip {
                let (tooltip, there) = (boxes["tooltip"], boxes[row]);
                assert!(tooltip.0 >= there.0 + there.2 - 1.0 || tooltip.0 + tooltip.2 <= there.0 + 1.0 || tooltip.1 + tooltip.3 <= there.1 + 1.0 || tooltip.1 >= there.1 + there.3 - 1.0, "{who}: the tooltip is not over its row: {tooltip:?} {there:?}");
                assert!((boxes[row].3 - LINE_ROW).abs() <= 0.5, "{who}: and the row did not grow a line for it: {:?}", boxes[row]);
            }
            close_menu(window, cx);
        })
        .unwrap();
    }
}

/// The pointer put at a point of the window, as a hand puts it, and the frame that follows.
fn point_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
    window.render_frame(cx);
}

/// Waited for, as a hand rests: past the half second GPUI keeps before it builds a tooltip and the tenth of one that the window adds,
/// and past the time that the tooltip is kept out of sight by the clock of the window's motion (`widgets::now`), which is not the test's.
fn rested(cx: &mut TestAppContext) {
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// A bar of 360 points that has the sandbox, the approval, the ring and the voice behind its three dots.
fn crowded_bar() -> Vec<Event> {
    let items = vec![
        setting("mode", "Mode", "mode", "auto", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
        setting("approval", "Approval", "other", "ask", "on-request"),
    ];
    vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }]
}

#[gpui_kit::test]
fn the_dots_have_no_tooltip_over_the_list_they_opened_whether_the_press_came_before_the_tooltip_or_after(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, crowded_bar());
    // The control: a pointer that rests on the dots with nothing pressed is told what they are.
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 360.0);
        point_at(window, cx, "chat-more");
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("tooltip"), "a pointer at rest on the dots is told what they are: {:?}", names_with(&boxes, ""));
        // A press after the tooltip came: the list opens, and the window takes the tooltip away with the press.
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the press opened the list: {:?}", names_with(&open, "chat-"));
        assert!(!open.contains_key("tooltip"), "the tooltip is gone with the press: {:?}", names_with(&open, ""));
        window.press("escape", cx);
        point_to(window, cx, 4.0, 4.0);
    })
    .unwrap();
    rested(cx);
    // A press that came before the tooltip did: the pointer arrives and the press is on it at once, as a hand clicks what it aims at.
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key("chat-setting-sandbox-ws") && !shut.contains_key("tooltip"), "the list is shut and the pointer is away: {:?}", names_with(&shut, ""));
        point_at(window, cx, "chat-more");
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the press opened the list: {:?}", names_with(&open, "chat-"));
    })
    .unwrap();
    // GPUI builds the tooltip half a second after the pointer came, and the list is open then.
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the list is still open: {:?}", names_with(&open, "chat-"));
        assert!(!open.contains_key("tooltip"), "the dots say nothing over the list they opened: {:?}", names_with(&open, ""));
        window.press("escape", cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_tooltip_of_the_dots_does_not_come_back_as_their_list_closes_under_a_pointer_that_has_not_moved_and_comes_when_it_has_rested_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, crowded_bar());
    // The press that opens the list and the press that shuts it, one after the other, with the pointer where it came: GPUI is still
    // waiting for the half second after which it builds the tooltip, and the list is shut by then.
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 360.0);
        point_at(window, cx, "chat-more");
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the first press opened the list: {:?}", names_with(&open, "chat-"));
        click_on(window, cx, "chat-more");
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key("chat-setting-sandbox-ws"), "the second press shut it: {:?}", names_with(&shut, "chat-"));
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("tooltip"), "no tooltip at the moment the list closes, under a pointer that has not moved: {:?}", names_with(&boxes, ""));
        // The pointer goes away and comes back to the dots, a little off the place where it pressed, and rests.
        point_to(window, cx, 4.0, 4.0);
        let (x, y) = crate::probe::centre("chat-more").expect("the dots are drawn");
        point_to(window, cx, x + 3.0, y);
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("tooltip"), "the dots say what they are once the pointer has gone and rested on them again: {:?}", names_with(&boxes, ""));
    })
    .unwrap();
}

#[gpui_kit::test]
fn how_much_it_thinks_is_a_part_of_the_menu_of_the_model_with_one_line_levels_and_the_note_of_omp_under_them(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // Claude Code: five levels, none of them needing a note.
    let items = fixtures::learned(&fixtures::claude_code());
    let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, chip_of(&items, "model"));
    let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in {boxes:?}")).1;
    assert!(top("chat-setting-model-haiku") < top("chat-model-thinking") && top("chat-model-thinking") < top("chat-setting-effort-default"), "the models, a label, the levels");
    let levels = names_with(&boxes, "chat-setting-effort-");
    assert_eq!(levels, ["default", "low", "medium", "high", "max"].map(|level| format!("chat-setting-effort-{level}")), "every level, in the agent's order");
    for level in &levels {
        assert!((boxes[level].3 - LINE_ROW).abs() <= 0.5, "{level} is one line: {:?}", boxes[level]);
    }
    assert!(names_with(&boxes, "chat-setting-agent-").is_empty(), "the agents are not in this menu: the name of the agent is the door to them: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-levels-note"), "an agent that has levels to choose among says nothing of them");
    assert!(boxes["chat-model-thinking"].3 <= LINE_ROW + 0.5, "the label is a line: {:?}", boxes["chat-model-thinking"]);
    // omp with a model that does not reason: an Off and an Auto, and under them the note, small, on at most two lines.
    let items = fixtures::learned(&fixtures::omp_non_reasoning());
    let boxes = menu_boxes(cx, handle, &terminal, &view, "omp", &items, chip_of(&items, "model"));
    let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in {boxes:?}")).1;
    assert!(top("chat-model-thinking") < top("chat-setting-thinking-off") && top("chat-setting-thinking-off") < top("chat-setting-thinking-auto"), "the label, then the levels");
    assert!(top("chat-setting-thinking-auto") < top("chat-model-levels-note"), "the note is under the levels");
    let note = boxes["chat-model-levels-note"];
    assert!(note.3 <= 2.0 * NOTE_LINE + 0.5 && note.3 >= NOTE_LINE - 0.5, "the note is one or two lines of small print, none cut: {note:?}");
    // An agent with no setting for how much it thinks has no such part: no label, no level, no note.
    let items = vec![models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", "")], "a")];
    let boxes = menu_boxes(cx, handle, &terminal, &view, "omp", &items, 0);
    assert!(boxes.contains_key("chat-setting-model-a") && boxes.contains_key("chat-setting-model-b"), "its models are there: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-thinking") && !boxes.contains_key("chat-model-levels-note"), "and no part for how much it thinks: {boxes:?}");
    assert!(names_with(&boxes, "chat-setting-effort-").is_empty() && names_with(&boxes, "chat-setting-thinking-").is_empty(), "no level: {boxes:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_label_and_the_note_among_the_levels_cannot_be_chosen_and_a_level_can(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // The link is down, so that a choice that was made shows as a note of the window that it did not go; a click on the label of the
    // levels or on the note under them is no choice and leaves the menu as it was.
    let items = fixtures::learned(&fixtures::omp_non_reasoning());
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    // Each step is an update of the window: a menu is closed after the update that chose in it.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, &terminal, &view, "omp", &items, chip_of(&items, "model"));
        click_on(window, cx, "chat-model-thinking");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-setting-thinking-off"), "the menu is still open after a click on the label of the levels: {boxes:?}");
        assert!(notes(&terminal, cx).is_empty(), "and nothing was asked of the agent: {:?}", notes(&terminal, cx));
        click_on(window, cx, "chat-model-levels-note");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-setting-thinking-off"), "the menu is still open after a click on the note: {boxes:?}");
        assert!(notes(&terminal, cx).is_empty(), "and nothing was asked of the agent: {:?}", notes(&terminal, cx));
        click_on(window, cx, "chat-setting-thinking-auto");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "a level is a choice: the agent is asked");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-setting-thinking-off"), "and the menu is closed by it: {boxes:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_search_is_there_with_thirty_models_and_not_with_three_and_the_rest_of_the_menu_looks_the_same(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // Each step is a window update of its own: what the menu does when it opens and when a word is typed (the keyboard goes to the
    // field, the menu is made again for the words) is done after the update it was begun in.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let three = fixtures::learned(&fixtures::omp_non_reasoning());
    let items = vec![thirty_models(), levels_of("medium")];
    // Three: omp's own list. No field.
    let few = menu_boxes(cx, handle, &terminal, &view, "omp", &three, chip_of(&three, "model"));
    assert!(!few.contains_key("chat-model-search"), "three models are no list to search: {few:?}");
    // Thirty: the same menu with a field at its head.
    let many = menu_boxes(cx, handle, &terminal, &view, "omp", &items, chip_of(&items, "model"));
    let field = *many.get("chat-model-search").unwrap_or_else(|| panic!("thirty models have a field to search in: {many:?}"));
    let first = "chat-model-group-anthropic";
    assert!(field.1 + field.3 <= many[first].1 + 1.0, "the field is at the head, above the first label: {field:?} {:?}", many[first]);
    // The same rows: as high, and in the same place from the left; the same labels; the same part for how much it thinks.
    let (a, b) = (few["chat-setting-model-llm-router-deepseek"], many["chat-setting-model-anthropic-claude-opus-4-5"]);
    assert!((a.3 - b.3).abs() <= 0.5 && (a.0 - b.0).abs() <= 0.5, "a row of three and a row of thirty look the same: {a:?} {b:?}");
    assert!(many["chat-model-thinking"].3 <= LINE_ROW + 0.5 && (many["chat-model-thinking"].3 - few["chat-model-thinking"].3).abs() <= 0.5, "and so does the label of the part for thinking");
    assert!((many["chat-setting-effort-low"].3 - LINE_ROW).abs() <= 0.5, "and the levels: {:?}", many["chat-setting-effort-low"]);
    assert!((field.3 - 28.0).abs() <= 0.5 && field.0 >= b.0 - 1.0, "the field is a line like the rest, in the column of the rows: {field:?} {b:?}");
    // The keyboard is in the field when the menu has opened: what is typed is what is searched for.
    cx.update_window(handle, |_, window, cx| window.input("gemini", cx)).unwrap();
    let narrowed = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    let rows = names_with(&narrowed, "chat-setting-model-");
    let gemini = ["gemini-3-pro", "gemini-3-flash", "gemini-2-5-pro", "gemini-2-5-flash"].map(|model| format!("chat-setting-model-google-{model}"));
    assert_eq!(rows, gemini, "typing narrows the list to what has the word, in the order of the agent");
    assert_eq!(names_with(&narrowed, "chat-model-group-"), ["chat-model-group-google"], "a group that has no row left has no label, and one that has keeps it");
    assert!(narrowed.contains_key("chat-model-search"), "the field stays: {narrowed:?}");
    // A menu that is narrowed has the rows that match and nothing else: Enter takes a model, and nothing that is not one can be lit.
    assert!(
        !narrowed.contains_key("chat-model-thinking") && names_with(&narrowed, "chat-setting-effort-").is_empty(),
        "no levels while words are typed: {narrowed:?}"
    );
    // What is left is as high and as wide as a row is, and no row has moved from its column, though the row that was checked is gone
    // from the list (the menu keeps the place of the check, and is as wide as it was).
    assert!(
        rows.iter().all(|row| (narrowed[row].3 - LINE_ROW).abs() <= 0.5 && (narrowed[row].0 - b.0).abs() <= 0.5 && (narrowed[row].2 - b.2).abs() <= 0.5),
        "the rows that are left are the rows they were: {:?} against a row of the whole list {b:?}",
        rows.iter().map(|row| narrowed[row]).collect::<Vec<_>>()
    );
    // A word that nothing has says so, and has no row to choose.
    cx.update_window(handle, |_, window, cx| window.input(" zzz", cx)).unwrap();
    let nothing = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(names_with(&nothing, "chat-setting-model-").is_empty() && nothing.contains_key("chat-model-nothing"), "a query that nothing has: {nothing:?}");
    assert!(names_with(&nothing, "chat-setting-").iter().all(|name| name.matches('-').count() < 3), "and nothing to choose: {nothing:?}");
    // The words taken back, the whole menu is back: thirty models and the levels.
    cx.update_window(handle, |_, window, cx| {
        for _ in 0.."gemini zzz".len() {
            window.press("backspace", cx);
        }
    })
    .unwrap();
    let back = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(names_with(&back, "chat-setting-model-").len(), 30, "every model is back: {back:?}");
    assert!(back.contains_key("chat-model-thinking") && names_with(&back, "chat-setting-effort-").len() == 3, "and so is the rest of the menu: {back:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn in_the_search_the_arrows_move_over_the_rows_and_not_the_labels_enter_chooses_the_lit_row_and_escape_closes_the_menu(cx: &mut TestAppContext) {
    // The link is down, so that a choice shows as the note of the window that it did not go: it says that something was chosen, and
    // the row that was lit says what.
    let items = vec![thirty_models(), levels_of("medium")];
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    let at = chip_of(&items, "model");
    // The menu in the order it was given (0 is the field): [0 field] [1 label Google] [2 Gemini 3 Pro] ...; each step is an update of the
    // window, since what a menu does for a key or a word is done after the update it was begun in.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, &terminal, &view, "omp", &items, at);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(matches!(lit_row(window), None | Some(0)), "no row is lit before a word is typed or a key pressed: the first is not chosen for the user ({:?})", lit_row(window));
        window.input("flash", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        // Flash is in three models of two groups: [1 Google] [2 Gemini 3 Flash] [3 Gemini 2.5 Flash] [4 DeepSeek] [5 DeepSeek V4 Flash].
        let boxes = drawn_again(window, cx);
        assert_eq!(names_with(&boxes, "chat-model-group-"), ["chat-model-group-google", "chat-model-group-deepseek"]);
        assert_eq!(names_with(&boxes, "chat-setting-model-").len(), 3, "three models have the word: {boxes:?}");
        assert_eq!(lit_row(window), Some(2), "the first row that is left is lit, as Enter is to take it");
        window.press("down", cx);
        assert_eq!(lit_row(window), Some(3), "down goes to the next row");
        window.press("down", cx);
        assert_eq!(lit_row(window), Some(5), "and over the label of the group, which is no row");
        window.press("up", cx);
        assert_eq!(lit_row(window), Some(3), "up goes back");
        assert!(notes(&terminal, cx).is_empty(), "nothing is chosen by moving");
        window.press("enter", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "Enter chooses the row that is lit");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-model-search"), "and closes the menu: {boxes:?}");
        // Escape closes it with nothing chosen.
        open_menu(window, cx, &terminal, &view, "omp", &items, at);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| window.input("grok", cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert_eq!(names_with(&boxes, "chat-setting-model-"), ["chat-setting-model-xai-grok-4", "chat-setting-model-xai-grok-code-fast"]);
        window.press("escape", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-model-search") && names_with(&boxes, "chat-setting-model-").is_empty(), "Escape closes the menu: {boxes:?}");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "and chooses nothing");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_a_script_types_is_for_the_search_while_the_menu_has_the_keyboard_and_for_the_message_when_it_has_not(cx: &mut TestAppContext) {
    // The `type` step of a script says words as an input method does: to whatever has the keyboard. With the menu of the model open that
    // is the field of its search, and the message that is being written is not where the words go; and once the menu is shut, they are.
    let items = vec![thirty_models(), levels_of("medium")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    menu_boxes(cx, handle, &terminal, &view, "omp", &items, chip_of(&items, "model"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("flash", window, cx))).unwrap();
    let narrowed = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(names_with(&narrowed, "chat-setting-model-").len(), 3, "the words went into the search: {narrowed:?}");
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).draft(cx), "", "and none of them into the message");
        close_menu(window, cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-model-search"), "the menu is shut: {boxes:?}");
        view.update(cx, |view, cx| view.type_text("hello", window, cx));
    })
    .unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "hello", "with the menu shut the words are the message's");
        assert!(view.read(cx).model_search.as_ref().is_none_or(|field| field.upgrade().is_none()), "and the field of the search went with its menu");
    })
    .unwrap();
}

#[gpui_kit::test]
fn each_mode_is_a_dot_and_its_name_on_one_line_with_its_note_under_it_on_two_lines_at_most_and_none_cut(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // The notes by length: the longest one of all the seven is omp's Plan, which is two lines in this menu and was cut in the old one.
    let mut longest: Option<(usize, f32, String)> = None;
    let mut widest = 0.0f32;
    for (agent, who, items) in the_seven() {
        let Some(mode) = crate::chat_options::footer(who, &items).mode else {
            assert_eq!(who, "Pi", "{agent}: only Pi has no mode");
            continue;
        };
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, &mode.id));
        for row in &mode.rows {
            let slug = crate::probe::slug(&row.value, || "value".to_string());
            let (line, dot, title) = (format!("chat-setting-{}-{slug}", mode.id), format!("chat-menu-{}-{slug}-dot", mode.id), format!("chat-menu-{}-{slug}-title", mode.id));
            let (line, dot, title) = (boxes[&line], boxes[&dot], boxes[&title]);
            // The dot is before the name and in the middle of its line, and the name is one line.
            assert!(dot.0 + dot.2 <= title.0 + 0.5, "{agent}: {}: the dot is before the name: {dot:?} {title:?}", row.value);
            assert!(((dot.1 + dot.3 / 2.0) - (title.1 + title.3 / 2.0)).abs() <= 1.5, "{agent}: {}: the dot is in the middle of the line of the name: {dot:?} {title:?}", row.value);
            assert!(title.3 <= 22.0, "{agent}: {}: the name is one line: {title:?}", row.value);
            widest = widest.max(line.2);
            let note = boxes.get(&format!("chat-menu-{}-{slug}-note", mode.id)).copied();
            assert_eq!(note.is_some(), !row.note.is_empty(), "{agent}: {}: a note is under the name where the agent has words for it: {boxes:?}", row.value);
            let Some(note) = note else { continue };
            assert!(note.1 >= title.1 + title.3 - 0.5, "{agent}: {}: the note is under the name: {note:?} {title:?}", row.value);
            assert!((note.0 - title.0).abs() <= 0.5, "{agent}: {}: and begins where the name does: {note:?} {title:?}", row.value);
            assert!(
                note.3 >= NOTE_LINE - 0.5 && note.3 <= 2.0 * NOTE_LINE + 0.5,
                "{agent}: {}: the note of {} characters is one or two lines of small print, none cut: note {note:?} row {line:?} title {title:?}",
                row.value,
                row.note.chars().count()
            );
            assert!(note.0 + note.2 <= line.0 + line.2 + 0.5, "{agent}: {}: the note stays in its row: {note:?} {line:?}", row.value);
            if longest.as_ref().is_none_or(|(chars, ..)| row.note.chars().count() > *chars) {
                longest = Some((row.note.chars().count(), note.3, format!("{agent}: {}", row.value)));
            }
        }
    }
    let (chars, height, which) = longest.expect("the seven have notes");
    assert!(height > NOTE_LINE + 0.5 && height <= 2.0 * NOTE_LINE + 0.5, "the longest note ({which}, {chars} characters) is whole on two lines: {height} high");
    assert!((200.0..=360.0).contains(&widest), "the menu is as wide as its rows need, between 260 and 360 with its padding: a row is {widest} wide");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_menu_that_is_shut_leaves_no_box_of_its_rows_to_be_found_by_a_script(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // What a script lists (`controls`) is what was drawn last, and only the chat's own render says what is not drawn any more: it forgets
    // names by their beginnings. The name, the dot, the note and the brain of a row have names of their own, and they must go with the menu
    // as its rows do: a shut menu was found with its notes below the window (where the layout lint of the scripts looked) and a script
    // could still "see" `chat-menu-mode-plan-title` after Plan was chosen.
    let parts = |boxes: &Boxes| -> Vec<String> {
        boxes.keys().filter(|name| ["-dot", "-title", "-note", "-brain"].iter().any(|part| name.contains(part))).cloned().collect()
    };
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let claude = fixtures::learned(&fixtures::claude_code());
    let omp = fixtures::learned(&fixtures::omp_reasoning());
    for (agent, who, items, setting) in [("Claude Code's model and its levels", "Claude", &claude, "model"), ("Claude Code's mode", "Claude", &claude, "mode"), ("omp's mode", "omp", &omp, "mode")] {
        let open = menu_boxes(cx, handle, &terminal, &view, who, items, chip_of(items, setting));
        assert!(!parts(&open).is_empty(), "{agent}: the open menu has the parts of its rows: {open:?}");
        cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
        // The menu is gone after the update that pressed Escape; the chat is drawn again after it, as it is after anything it is told.
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        let shut = boxes_drawn();
        assert!(names_with(&shut, "chat-setting-").iter().all(|name| name.matches('-').count() < 3), "{agent}: no row of the shut menu is left: {shut:?}");
        assert!(parts(&shut).is_empty(), "{agent}: the shut menu leaves the parts of its rows: {:?}", parts(&shut));
    }
}

#[gpui_kit::test]
fn the_pill_under_the_box_is_not_known_where_it_was_once_it_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        // A file that the person changed after the turn: going on would overwrite it, and the pill asks before.
        view.update(cx, |view, cx| {
            view.revert_confirm = Some((4, 0, vec!["a.txt".to_string()]));
            cx.notify();
        });
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("revert-confirm-4") && asked.contains_key("revert-cancel-4"), "the pill is drawn: {:?}", asked.keys().collect::<Vec<_>>());
        click_named(window, cx, "revert-cancel-4");
        assert!(view.read(cx).revert_confirm.is_none(), "Cancel on the pill lets it be");
        assert!(the_edit_of(&view, cx).is_some(), "and leaves the box with its words");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "and the list whole");
        // A script reads what was last drawn: what is gone must not be listed, or it is clicked where it was.
        let after = boxes_drawn();
        assert!(!after.contains_key("revert-confirm-4") && !after.contains_key("revert-cancel-4"), "the pill that is gone is still known: {:?}", after.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_ring_round_the_box_is_drawn_while_the_keyboard_is_in_its_words_and_not_after_it_left(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let ringed = |view: &Entity<ChatView>, cx: &App| view.read(cx).editing.as_ref().map(|edit| edit.keyed);
        assert_eq!(ringed(&view, cx), None, "nothing is open at rest");
        click_named(window, cx, "msg-box-3");
        let _ = frames_of(window, cx);
        assert_eq!(ringed(&view, cx), Some(true), "the keyboard is in the words of the box that opened, so the ring is drawn");
        // The keyboard goes to the field under the conversation: the box stays open, and the ring is not drawn round it.
        view.update(cx, |view, cx| {
            let field = view.focus.clone();
            window.focus(&field, cx);
        });
        let _ = frames_of(window, cx);
        assert_eq!(ringed(&view, cx), Some(false), "no ring while the keyboard is elsewhere");
        assert!(the_edit_of(&view, cx).is_some(), "and the box is still open");
        // Back in the words, the ring is back.
        view.update(cx, |view, cx| {
            let words = view.editing.as_ref().expect("open").field.clone();
            words.update(cx, |input, cx| input.focus(window, cx));
        });
        let _ = frames_of(window, cx);
        assert_eq!(ringed(&view, cx), Some(true), "the keyboard came back to the words");
    })
    .unwrap();
}

#[gpui_kit::test]
fn revert_to_here_and_edit_send_emit_restart_from_when_local_and_not_when_remote(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    // What each `RestartFrom` carried: how many items are kept and what is said again (words and files), if anything.
    type Said = Option<(String, Vec<String>)>;
    let restarts: std::rc::Rc<std::cell::RefCell<Vec<(usize, Said)>>> = Default::default();
    let recorded = restarts.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RestartFrom { keep, say } = event {
                recorded.borrow_mut().push((*keep, say.clone()));
            }
        })
        .detach();
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        // Local revert emits RestartFrom { keep: 6, say: None }.
        view.update(cx, |view, cx| view.revert_to_here(6, false, window, cx));
        // Local edit_send emits RestartFrom { keep: 3, say: Some(("second revised", vec!["/tmp/a.rs"])) }.
        view.update(cx, |view, cx| view.edit_send(3, "second revised".into(), vec!["/tmp/a.rs".into()], window, cx));
    })
    .unwrap();
    assert_eq!(
        restarts.borrow().as_slice(),
        &[(6, None), (3, Some(("second revised".into(), vec!["/tmp/a.rs".into()])))]
    );
    // Remote (`!local`) neither revert_to_here nor edit_send emits RestartFrom.
    restarts.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&three_turns(false), cx));
        view.update(cx, |view, cx| {
            view.local = false;
            view.sync(cx);
            view.revert_to_here(6, false, window, cx);
            view.edit_send(3, "remote edit".into(), Vec::new(), window, cx);
        });
    })
    .unwrap();
    assert!(restarts.borrow().is_empty(), "remote chat does not emit RestartFrom: {:?}", restarts.borrow());
}


/// What a note says is the chat's own small words, set as the library sets text, so a drag along it selects it as it does the agent's
/// words; a note alone brings no bar over the selection (see `selection::bar_for`), since there is nothing to quote or ask of it.
#[gpui_kit::test]
fn a_drag_along_a_note_selects_its_words_and_brings_no_bar(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Note { text: "Undo is not available here: this folder is not a git repository.".into(), bad: false },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let note = frames_of(window, cx).get("chat-note-1").copied().expect("the note is drawn, and named by the place that it has");
        let y = note.1 + note.3 / 2.0;
        // Along its line, from its start to a little past the middle.
        window.drag(gpui_kit::point(px(note.0 + 1.0), px(y)), gpui_kit::point(px(note.0 + 160.0), px(y)), cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "the words of a note are selected by a drag, as the agent's are");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).picked.is_none(), "a note alone brings no bar");
    })
    .unwrap();
}

// ---- the footer of Codex 2.2.2, one family of chips (chat_footer_codex)

#[gpui_kit::test]
fn codex_2_2_2_has_its_model_and_its_mode_in_the_bar_and_what_is_as_it_is_by_default_only_behind_the_three_dots(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    let items = fixtures::learned(&fixtures::codex_new());
    let said = vec![Event::Settings { items }, Event::User { text: "split the parser".into(), queued: false, files: Vec::new() }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        // The model, and the mode that edits without asking with its quiet marker, and the three dots for what is as it is by default.
        for name in ["chat-setting-model", "chat-setting-mode", "chat-opt-mode-mark", "chat-more"] {
            assert!(shut.contains_key(name), "{name} is in the bar: {:?}", names_with(&shut, "chat-"));
        }
        for name in ["chat-setting-collaboration_mode", "chat-setting-fast-mode", "chat-opt-fast-mode-mark"] {
            assert!(!shut.contains_key(name), "{name} is as it is by default and not in the bar: {:?}", names_with(&shut, "chat-"));
        }
        let (model, mode, mark) = (shut["chat-setting-model"], shut["chat-setting-mode"], shut["chat-opt-mode-mark"]);
        assert_eq!((model.3, mode.3), (slots::HEIGHT, slots::HEIGHT), "the chips are one height");
        assert!((mark.2 - 6.0).abs() < 0.5 && (mark.3 - 6.0).abs() < 0.5, "the marker is a small dot: {mark:?}");
        assert!(mark.0 >= mode.0 && mark.0 + mark.2 <= mode.0 + mode.2, "and it is in the chip of the mode: {mark:?} {mode:?}");

        // The three dots list what is not in the bar, each as its own menu in the order of the agent: a choice with its words once at its head,
        // and Fast mode as one row that is a switch, with what it is for said under its name once.
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        for row in ["chat-setting-collaboration_mode-default", "chat-setting-collaboration_mode-plan", "chat-setting-fast-mode-switch"] {
            assert!(open.contains_key(row), "{row} is in the list: {:?}", names_with(&open, "chat-"));
        }
        assert!(
            !open.contains_key("chat-setting-fast-mode-true") && !open.contains_key("chat-setting-fast-mode-false"),
            "a switch is one row: there is no On and no Off: {:?}",
            names_with(&open, "chat-")
        );
        assert_eq!(names_with(&open, "chat-menu-fast-mode-switch-note"), ["chat-menu-fast-mode-switch-note"], "what Fast mode is for is said once");
        assert!(open.contains_key("chat-menu-collaboration_mode-note"), "and what the collaboration mode is for, once, under its name");
        let (collaboration, fast) = (open["chat-setting-collaboration_mode-default"], open["chat-setting-fast-mode-switch"]);
        assert!(collaboration.1 < fast.1, "in the order of the agent, the collaboration mode first: {collaboration:?} {fast:?}");
        window.press("escape", cx);

        // Fast mode turned on: it is in the bar, a short word with the marker, and the other is still not.
        let mut on = fixtures::learned(&fixtures::codex_new());
        on.iter_mut().find(|setting| setting.id == "fast-mode").unwrap().current = "true".into();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: on }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let lit = drawn_again(window, cx);
        assert!(lit.contains_key("chat-setting-fast-mode") && lit.contains_key("chat-opt-fast-mode-mark"), "Fast mode is on: {:?}", names_with(&lit, "chat-"));
        assert!(!lit.contains_key("chat-setting-collaboration_mode"), "the collaboration mode is not: {:?}", names_with(&lit, "chat-"));
        let (fast, mode) = (lit["chat-setting-fast-mode"], lit["chat-setting-mode"]);
        assert_eq!((fast.3, fast.1), (mode.3, mode.1), "it is a chip like the mode: as high, on the same row");
        assert!(fast.0 > mode.0 + mode.2, "after the mode, in the order of the agent: {fast:?} {mode:?}");
        assert!(fast.2 < 100.0, "a short word and not `Fast mode: On`: {fast:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn chat_rows_overlap_never_draws_sticky_prompt_over_short_turns_or_inter_turn_notes(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "@claude coordinate the team.".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Understood.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { scope: "s1".into(), root: "/tmp".into(), turn: 1, files: 0 },
        Event::Note { text: "Started claude in a new pane beside this one.".into(), bad: false },
        Event::Note { text: "Subagent pane 1048577 (reviewer) is waiting for you.".into(), bad: false },
        Event::User {
            text: "[cursio] pane 1048577 (reviewer) is waiting for the person: Question: Ship it?\nWait for or handle this subagent.".into(),
            queued: false,
            files: Vec::new(),
        },
        Event::Said { text: "Noted.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { scope: "s1".into(), root: "/tmp".into(), turn: 2, files: 0 },
        Event::Note { text: "Subagent pane 1048578 (fixer) failed (exit 1).".into(), bad: true },
        Event::User {
            text: "[cursio] pane 1048578 (fixer) failed (exit 1).\nLast lines:\n...\nDecide whether to retry, inspect, or report.".into(),
            queued: false,
            files: Vec::new(),
        },
        Event::Said { text: "Noted.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let check_height = |window: &mut Window, cx: &mut App, h: f32| {
        window.resize(gpui_kit::size(px(1018.0), px(h)));
        window.bounds_changed(cx);
        let mut boxes = Default::default();
        for _ in 0..3 {
            boxes = frames_of(window, cx);
        }
        // Collect vertical spans of all visible message boxes, answers, and sticky prompt card.
        let mut rows: Vec<_> = boxes
            .iter()
            .filter(|(name, b)| {
                b.3 > 0.0
                    && (*name == "chat-sticky-prompt"
                        || name.starts_with("msg-box-")
                        || name.starts_with("chat-said-"))
            })
            .map(|(name, b)| (name.as_str(), *b))
            .collect();
        rows.sort_by(|a, b| a.1.1.partial_cmp(&b.1.1).unwrap());
        for pair in rows.windows(2) {
            let (name_a, a) = pair[0];
            let (name_b, b) = pair[1];
            assert!(
                a.1 + a.3 <= b.1 + 1.0,
                "at window height {h}, {name_a} ({a:?}) overlaps {name_b} ({b:?})"
            );
        }
    };
    cx.update_window(handle, |_, window, cx| {
        // Height 230 gives a ~195px transcript in standalone ChatView (matching `golden_manager_feed_chat` / `apart-a3.png`);
        // heights 310 and 395 give ~275px and ~360px transcripts (matching `apart-a4.png` and taller).
        check_height(window, cx, 230.0);
        check_height(window, cx, 310.0);
        check_height(window, cx, 395.0);
    })
    .unwrap();
}

/// A drag that begins in a note and is let go over the answer under it takes the words of both, the note's first: the notes are rows of
/// the list like the others, and the selection goes over the rows in the order that they stand in. The bar is the answer's, where the
/// drag was let go, and it holds all that was selected.
#[gpui_kit::test]
fn a_drag_from_a_note_down_over_the_answer_takes_the_words_of_both_in_order(cx: &mut TestAppContext) {
    let note = "Undo is not available here: this folder is not a git repository.";
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Note { text: note.into(), bad: false },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let at = boxes.get("chat-note-1").copied().expect("the note is drawn, and named by the place that it has");
        let (_, line) = crate::probe::centre("chat-said-2").expect("the answer is drawn");
        // From the first letter of the note to the middle of the answer's line.
        window.drag(gpui_kit::point(px(at.0 + 1.0), px(at.1 + at.3 / 2.0)), gpui_kit::point(px(at.0 + 160.0), px(line)), cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "both are selected");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let words = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).expect("the bar is up over the answer, where the drag was let go");
        let (first, second) = (words.find("not a git repository"), words.find("The answer"));
        assert!(first.is_some() && second.is_some() && first < second, "the note's words and then the answer's, in order: {words:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_suggestion_is_a_quiet_one_line_chip_with_a_cross_that_turns_it_away_and_changes_nothing_else(cx: &mut TestAppContext) {
    // A command of many lines that failed, as a heredoc is, and a file that was read: what the field offers to add.
    let heredoc = "python3 - <<'PY'\nimport os\nprint(os.getcwd())\nPY";
    let said = vec![
        Event::Hello { who: "Codex".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-quiet".into()) },
        Event::User { text: "Check it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "t-read".into(), title: "Read src/chat_ui.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t-read".into(), title: "Read src/chat_ui.rs".into(), ok: true, details: vec![Detail::File("src/chat_ui.rs".into())], stopped: false },
        Event::ToolBegan { id: "t-exec".into(), title: heredoc.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t-exec".into(), title: heredoc.into(), ok: false, details: vec![Detail::Exit(1)], stopped: false },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let seen = drawn_at(window, cx, 860.0);
        let chip = *seen.get("chat-suggest-error").unwrap_or_else(|| panic!("the failed command is offered: {:?}", names_with(&seen, "chat-")));
        // One line: the chip is as high as a pill is, and the command in it is a line of its words, not the lines of a heredoc.
        assert!((chip.3 - PILL).abs() <= 0.5, "the chip is {} high, not {PILL}: {chip:?}", chip.3);
        let command = seen["chat-suggest-error-command"];
        assert!(command.3 < 20.0, "the command is one line, not {} high: {command:?}", command.3);
        assert!(chip.2 <= SUGGESTION_MAX + 0.5, "and the chip is no wider than a chip is: {chip:?}");
        // The cross is at the end of the chip, in it, and as high as it.
        let cross = seen["chat-suggest-error-dismiss"];
        assert!(cross.0 > chip.0 + chip.2 / 2.0 && cross.0 + cross.2 <= chip.0 + chip.2 + 0.5, "the cross is at the end of the chip: {cross:?} {chip:?}");
        assert!((cross.3 - PILL).abs() <= 0.5, "{cross:?}");
        assert!(seen.contains_key("chat-suggest-file-0") && seen.contains_key("chat-suggest-file-0-dismiss"), "the file has its chip and its cross: {:?}", names_with(&seen, "chat-suggest"));

        // The cross turns the failed command away: no chip, nothing added to the draft, and the file's chip is as it was.
        click_on(window, cx, "chat-suggest-error-dismiss");
        let after = drawn_again(window, cx);
        assert!(!after.contains_key("chat-suggest-error") && !after.contains_key("chat-suggest-error-dismiss"), "the chip is gone: {:?}", names_with(&after, "chat-suggest"));
        assert_eq!(view.read(cx).draft(cx), "", "a cross adds nothing to the draft");
        assert!(after.contains_key("chat-suggest-file-0"), "and takes only what it is the cross of: {:?}", names_with(&after, "chat-suggest"));

        // And the file's cross turns the file away without attaching it.
        click_on(window, cx, "chat-suggest-file-0-dismiss");
        let last = drawn_again(window, cx);
        assert!(!last.contains_key("chat-suggest-file-0"), "{:?}", names_with(&last, "chat-suggest"));
        assert!(view.read(cx).attached().is_empty(), "a cross does not attach the file");
    })
    .unwrap();
}

// ---- R43: the commands of the window's own after a `/` ----

thread_local! {
    /// What `ChatView::tell` was asked to say to the agent, in order: no agent runs here, and nothing else shows what the window said.
    static TOLD: std::cell::RefCell<Vec<chat::Input>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Called by `ChatView::tell` itself, before it sends.
pub(super) fn told(input: &chat::Input) {
    TOLD.with(|told| told.borrow_mut().push(input.clone()));
}

/// What was said to the agent since `forget_told`.
pub(super) fn said_so() -> Vec<chat::Input> {
    TOLD.with(|told| told.borrow().clone())
}

pub(super) fn forget_told() {
    TOLD.with(|told| told.borrow_mut().clear());
}

/// A setting as an agent lists it, with the values that it may have.
fn slash_setting(id: &str, name: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> chat::Setting {
    chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, name)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

/// What a session of Claude says it can change: its models, how much it thinks, and its modes (one of them is plan).
fn claude_settings(mode: &str) -> Event {
    Event::Settings {
        items: vec![
            slash_setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1"), ("haiku", "Claude Haiku 4.5")]),
            slash_setting("effort", "Thinking", "thought_level", "high", &[("low", "Low"), ("medium", "Medium"), ("high", "High")]),
            slash_setting("mode", "Mode", "mode", mode, &[("default", "Default"), ("acceptEdits", "Accept Edits"), ("plan", "Plan")]),
        ],
    }
}

/// A conversation with one finished turn in it.
fn one_turn() -> Vec<Event> {
    vec![
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The notes of the window's own that say something quietly (not an error).
fn quiet_notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A window of an agent that is up, with no skills: the folders of the agents are read from the home of whoever runs the test, which is
/// not what these are about.
fn slash_window(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    view.update(cx, |view, _| {
        view.mentions.skilling = false;
        view.mentions.skills = Some(Arc::new(Vec::new()));
    });
    (guard, handle, terminal, view)
}

/// What the window asks of its owner, by short names: a test reads them in order, once the update that asked is over (GPUI hands an
/// event to its listeners when the outermost update ends, not before).
fn watch_events(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (std::rc::Rc<std::cell::RefCell<Vec<String>>>, impl Sized + use<>) {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            let name = match event {
                ChatEvent::NewChat => "new".to_string(),
                ChatEvent::OpenTerminal => "terminal".to_string(),
                ChatEvent::Review => "review".to_string(),
                ChatEvent::Checkpoints => "checkpoints".to_string(),
                ChatEvent::ForkFrom(ix) => format!("fork {ix}"),
                ChatEvent::RestartFrom { keep, say } => format!("restart {keep} {}", say.is_some()),
                _ => "other".to_string(),
            };
            kept.borrow_mut().push(name);
        })
    });
    (seen, listening)
}

fn write_and_send(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        view.send(window, cx);
    });
}

#[gpui_kit::test]
fn a_typed_model_that_names_one_is_switched_and_is_never_said_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/model opus", window, cx);
        assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "opus".into() }], "the model is switched and no word of it is said");
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as a message that was sent empties it");
        assert_eq!(quiet_notes(&terminal, cx), ["Model set to Claude Opus 4.1."]);
        assert_eq!(view.read(cx).recall.said, ["/model opus"], "and the arrow up brings it back");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_model_that_many_fit_is_chosen_from_the_list_under_the_field_and_nothing_is_said_before(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // Three fit `claude`: the words stay in the field, the three are listed, and nothing is switched or said.
        write_and_send(&view, "/model claude", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "/model claude");
        assert_eq!(view.read(cx).offers().unwrap().0, ["Claude Sonnet 4.5", "Claude Opus 4.1", "Claude Haiku 4.5"]);
        // The second is chosen: the model is set, and the list and the field are done with.
        view.update(cx, |view, cx| view.offer_accept(Some(1), window, cx));
        assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "opus".into() }]);
        assert_eq!(view.read(cx).draft(cx), "");
        assert!(view.read(cx).offers().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_model_row_of_the_menu_lists_the_models_and_how_much_they_think(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/mod", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/model", "/mode", "/models", "/modelpreset"], "the window's two, then the screens of the agent's that begin so");
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).draft(cx), "/model ", "the command asks which, and is not run");
        assert_eq!(view.read(cx).offers().unwrap().0, ["Claude Sonnet 4.5", "Claude Opus 4.1", "Claude Haiku 4.5", "Low", "Medium", "High"]);
        assert!(said_so().is_empty());
        // How much it thinks is among them, and is set in the same way.
        view.update(cx, |view, cx| view.offer_accept(Some(3), window, cx));
        assert_eq!(said_so(), [chat::Input::Set { id: "effort".into(), value: "low".into() }]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_new_thread_is_asked_for_by_the_window_and_the_word_is_not_said(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/new", window, cx);
        assert!(said_so().is_empty(), "nothing goes to the agent: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
    assert_eq!(*seen.borrow(), ["new"]);
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/clear", window, cx)).unwrap();
    assert_eq!(*seen.borrow(), ["new", "new"], "clear is the other name of it");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn a_command_of_the_agents_screen_that_is_typed_is_never_said_to_the_model_and_the_thread_says_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/settings", window, cx);
        assert!(said_so().is_empty(), "`/settings` does not reach the model: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "");
        assert_eq!(quiet_notes(&terminal, cx), ["/settings is a screen of Claude's terminal. Choose it from the / menu to open it."]);
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "a typed command is not a choice in the list: the terminal is not opened behind the person's back");
}

#[gpui_kit::test]
fn a_command_of_the_agents_screen_that_is_chosen_in_the_list_opens_the_terminal(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/set", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/settings", "/setup"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
    assert_eq!(*seen.borrow(), ["terminal"]);
}

#[gpui_kit::test]
fn an_agent_with_no_terminal_of_its_own_has_nowhere_to_go_for_a_screen_and_no_new_thread(cx: &mut TestAppContext) {
    let mut said = vec![Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: true, session: Some("s-dsh".into()) }];
    said.extend(one_turn());
    let (_guard, handle, terminal, view) = slash_window(cx, said);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/settings", window, cx);
        write_and_send(&view, "/new", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(quiet_notes(&terminal, cx), ["/settings is not available in a thread with dsh.", "dsh has no terminal to start a new thread in."]);
        // Choosing the row in the list says the same, and opens nothing.
        view.update(cx, |view, cx| view.add_text("/the", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/theme"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(quiet_notes(&terminal, cx).last().map(String::as_str), Some("/theme is not available in a thread with dsh."));
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "nothing was opened or started: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn undo_takes_the_last_message_back_into_the_field_and_the_conversation_goes_back_to_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    let at = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::User { .. })).unwrap());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/undo", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "first", "his words are back in the field, to be changed and said again");
    })
    .unwrap();
    assert_eq!(*seen.borrow(), [format!("restart {at} false")], "the agent starts again from before the message, with nothing to say");
}

#[gpui_kit::test]
fn diff_checkpoint_and_fork_are_asked_of_the_window_by_name_and_by_their_other_names(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    let at = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::User { .. })).unwrap());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        for text in ["/diff", "/changes", "/checkpoint", "/fork"] {
            write_and_send(&view, text, window, cx);
        }
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
    assert_eq!(*seen.borrow(), ["review".to_string(), "review".to_string(), "checkpoints".to_string(), format!("fork {at}")], "a fork is of the last message");
}

#[gpui_kit::test]
fn plan_switches_the_mode_of_the_agent_both_ways_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/plan", window, cx);
        assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "plan".into() }]);
        // The agent has said that it is in plan mode now: the same word goes back.
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_settings("plan")], cx));
        write_and_send(&view, "/plan", window, cx);
        assert_eq!(said_so()[1], chat::Input::Set { id: "mode".into(), value: "default".into() });
        assert_eq!(quiet_notes(&terminal, cx), ["Plan mode on.", "Plan mode off."]);
        // With words after it, plan mode is on and the words wait in the field to be said.
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_settings("default")], cx));
        write_and_send(&view, "/plan add a retry", window, cx);
        assert_eq!(said_so()[2], chat::Input::Set { id: "mode".into(), value: "plan".into() });
        assert_eq!(view.read(cx).draft(cx), "add a retry");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_command_of_the_window_that_this_thread_cannot_run_says_why_and_is_not_said_either(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // No fast mode in this thread, and no message yet to go back to.
        write_and_send(&view, "/fast", window, cx);
        write_and_send(&view, "/undo", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(quiet_notes(&terminal, cx), ["Claude has no fast mode to switch.", "There is no message yet to go back to."]);
        // Words that name no model leave the field as it is, and say so.
        write_and_send(&view, "/model zzz", window, cx);
        assert_eq!(view.read(cx).draft(cx), "/model zzz");
        assert_eq!(quiet_notes(&terminal, cx).last().map(String::as_str), Some("No model has these words."));
        assert!(said_so().is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_is_not_the_windows_goes_to_the_agent_as_it_was_typed(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default"), Event::Commands { items: commands }]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        for text in ["/review the diff", "/compact keep the tests", "hello /model", "/model\nuse opus"] {
            write_and_send(&view, text, window, cx);
        }
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/review the diff", "/compact keep the tests", "hello /model", "/model\nuse opus"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_bare_slash_lists_three_parts_with_a_quiet_head_over_each_and_the_rows_keep_their_names(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    let mut said = vec![claude_settings("default"), Event::Commands { items: commands }];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        view.update(cx, |view, cx| view.add_text("/", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().unwrap().0;
        assert_eq!(rows, ["/model", "/thinking", "/mode", "/plan", "/compact", "/new", "/fork", "/undo", "/diff", "/checkpoint", "/review"]);
        let mut drawn = false;
        for _ in 0..4 {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            if crate::probe::all().contains("offer-0:") {
                drawn = true;
                break;
            }
        }
        assert!(drawn, "the rows are drawn, under the names that they had");
        assert!(crate::probe::all().contains("chat-offers:"), "and the list under its own");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_whose_agent_ended_has_its_band_where_the_field_was_and_the_list_above_it_does_not_move(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let before = cx.update_window(handle, |_, window, cx| drawn_boxes(window, cx)).unwrap();
    assert!(before.contains_key("chat-field") && !before.contains_key("chat-ended"), "{before:?}");
    // The program of the pane ends: the engine says so.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Note { text: "the agent ended (exit code 3)".into(), bad: true }, Event::Over], cx)
        })
    });
    let after = cx.update_window(handle, |_, window, cx| drawn_boxes(window, cx)).unwrap();
    // The band is the card of the field, where it was, as wide and as high; what the field drew is not drawn.
    assert!(same_box(before["chat-field"], after["chat-ended"]), "the field {:?}, the band {:?}", before["chat-field"], after["chat-ended"]);
    for name in ["chat-field", "chat-input", "chat-edge", "chat-pill"] {
        assert!(!after.contains_key(name), "{name} is not drawn while the band stands in the field's place: {after:?}");
    }
    // The list above it, the row under it and the head of the pane stay where they were.
    assert!(same_box(before["chat-transcript"], after["chat-transcript"]), "{:?} then {:?}", before["chat-transcript"], after["chat-transcript"]);
    if let (Some(then), Some(now)) = (before.get("chat-footer-bar"), after.get("chat-footer-bar")) {
        assert!(same_box(*then, *now), "{then:?} then {now:?}");
    }
    // One line and two buttons, no pill that says the same: the old pill is the band now.
    assert!(after.contains_key("chat-ended-line") && after.contains_key("chat-ended-resume") && after.contains_key("chat-ended-terminal"), "{after:?}");
    let (band, line) = (after["chat-ended"], after["chat-ended-line"]);
    assert!(line.0 >= band.0 && line.1 >= band.1 && line.0 + line.2 <= band.0 + band.2 && line.1 + line.3 <= band.1 + band.3, "{line:?} in {band:?}");
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).state_line(cx), "ended: Claude stopped (exit code 3)")).unwrap();
}

#[gpui_kit::test]
fn stop_returns_waiting_messages_to_composer_after_existing_text(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(
        cx,
        true,
        vec![
            Event::User { text: "running turn".into(), queued: false, files: Vec::new() },
            Event::Working { doing: Some("thinking".into()), secs: 0 },
            Event::User { text: "first waiting".into(), queued: true, files: Vec::new() },
            Event::User { text: "second waiting".into(), queued: true, files: Vec::new() },
        ],
    );
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, cx| {
            v.composer.update(cx, |input, cx| input.set_value("already typed", window, cx));
            v.empty = false;
        });
        terminal.update(cx, |t, cx| {
            t.hears(
                &[
                    Event::Unqueued { at: 0 },
                    Event::Unqueued { at: 0 },
                    Event::QueueDropped {
                        texts: vec!["first waiting".into(), "second waiting".into()],
                    },
                    Event::Working { doing: None, secs: 0 },
                ],
                cx,
            );
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _window, cx| {
        view.read_with(cx, |v, cx| {
            let expected = "already typed\n\nfirst waiting\n\nsecond waiting";
            assert_eq!(v.draft(cx), expected);
            assert_eq!(v.composer.read(cx).cursor_position(), super::end_of(expected));
        });
        terminal.read_with(cx, |t, _| {
            let queued = t
                .chat()
                .unwrap()
                .items
                .iter()
                .filter(|item| matches!(item, crate::chat::Item::User { queued: true, .. }))
                .count();
            assert_eq!(queued, 0, "waiting strip must be empty after Stop");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_empty_room_is_left_out_while_the_list_of_offers_is_over_it_and_is_back_when_the_list_is_gone(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    // A conversation that nothing was said in: the room has its mark, its name and its starters, and a list of offers would cut the mark.
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default"), Event::Commands { items: commands }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(1000.0), px(760.0)));
        window.bounds_changed(cx);
        let before = frames_of(window, cx);
        assert!(before.contains_key("chat-state-room"), "the room is drawn before anything is typed: {:?}", names_with(&before, "chat-"));
        assert!(!before.contains_key("chat-offers"), "and no list is");
        view.update(cx, |view, cx| view.add_text("/", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = frames_of(window, cx);
        assert!(open.contains_key("chat-offers"), "the list is drawn: {:?}", names_with(&open, "chat-"));
        assert!(!open.contains_key("chat-state-room"), "the room is not drawn behind it, to be cut: {:?}", names_with(&open, "chat-state"));
        view.update(cx, |view, cx| view.offer_close(cx));
        let gone = frames_of(window, cx);
        assert!(!gone.contains_key("chat-offers"), "the list is gone");
        assert!(gone.contains_key("chat-state-room"), "and the room is back: {:?}", names_with(&gone, "chat-"));
    })
    .unwrap();
}
