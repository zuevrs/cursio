//! `Fork from here` and `Go back to here` follow what the session of the Thread can do from a message (`chat_branch`): the strip under a message offers a move only where it can be made,
//! and the arrow and the box that edits a message are refused before a row is cut or a word of the field is touched where the window has no way to follow them.
//!
//! Nothing here starts an agent: the Thread is told by hand what a session would tell it, and the window says what only it knows (a program to start the agent again, a fork at a message)
//! through the source that a workspace gives each Thread (`set_branch_ways_source`).

use super::*;
use crate::chat::{How, Item};
use crate::chat_branch::{Refusal, Way, WindowFacts};
use crate::handoff::HandoffMode;
use std::rc::Rc;

/// The window has a program to start the agent again with, and the agent forks no session at a message of it.
const STARTS: WindowFacts = WindowFacts { at_a_message: false, starts: true, default_mode: HandoffMode::Full, account_moved: false, fork_refused: false };
/// The window has no program to start the agent again with.
const NO_PROGRAM: WindowFacts = WindowFacts { at_a_message: false, starts: false, default_mode: HandoffMode::Full, account_moved: false, fork_refused: false };

/// Two turns that ended well, told by an agent that says it forks its session and/or takes it back as the test says.
fn two_turns(forks: bool, rewinds: bool) -> Vec<Event> {
    vec![
        Event::Forkable { can: forks },
        Event::Rewindable { can: rewinds },
        Event::User { text: "first question".into(), queued: false, files: Vec::new() },
        Event::Said { text: "first answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "second question".into(), queued: false, files: Vec::new() },
        Event::Said { text: "second answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The rows of his messages and the rows of the answers, in the order of the Thread.
fn rows_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> (Vec<usize>, Vec<usize>) {
    cx.update(|cx| {
        let items = &terminal.read(cx).chat().expect("a Thread").items;
        let at = |wanted: fn(&Item) -> bool| items.iter().enumerate().filter(|(_, item)| wanted(item)).map(|(ix, _)| ix).collect::<Vec<usize>>();
        (at(|item| matches!(item, Item::User { .. })), at(|item| matches!(item, Item::Said(_))))
    })
}

/// The names of the controls that a frame of the window draws.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        crate::probe::all()
    })
    .unwrap()
}

/// The window says what only it knows of the session of this Thread.
fn window_says(cx: &mut TestAppContext, view: &Entity<ChatView>, facts: Option<WindowFacts>) {
    cx.update(|cx| {
        view.update(cx, |view, _| {
            if let Some(facts) = facts {
                view.set_branch_ways_source(Rc::new(move |_: &App| Some(facts)));
            }
        })
    });
}

/// What each `RestartFrom` of the Thread said: how many rows are kept.
fn restarts_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<std::cell::RefCell<Vec<usize>>> {
    let seen: Rc<std::cell::RefCell<Vec<usize>>> = Default::default();
    let recorded = seen.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RestartFrom { keep, .. } = event {
                recorded.borrow_mut().push(*keep);
            }
        })
        .detach();
    });
    seen
}

/// The program says something to the Thread, and the Thread reads it.
fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

fn items_len(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

/// The notes that the Thread itself says (what could not be done and why).
fn notes_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| terminal.read(cx).chat().map(|log| log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()).unwrap_or_default())
}

#[gpui_kit::test]
fn the_strip_offers_a_move_only_where_the_session_can_make_it(cx: &mut TestAppContext) {
    // What each kind of session is offered, under the first (earlier) answer, the last answer, and his messages: the two moves and the way that each is made in.
    // (a name, the agent forks its session, the agent takes it back, what the window says, a fork is offered under an earlier answer, under the last, the arrow is offered)
    type Profile = (&'static str, bool, bool, Option<WindowFacts>, bool, bool, bool);
    let table: [Profile; 6] = [
        ("full: forks and takes its session back", true, true, Some(STARTS), true, true, true),
        ("partial: forks, cannot take its session back", true, false, Some(STARTS), true, true, true),
        ("partial: neither", false, false, Some(STARTS), false, false, true),
        ("full, but the window has no program to start it again", true, true, Some(NO_PROGRAM), false, true, true),
        ("partial, and the window has no program to start it again", true, false, Some(NO_PROGRAM), false, true, false),
        ("no word of a window: the buttons are as the Thread alone has them", true, false, None, true, true, true),
    ];
    for (name, forks, rewinds, facts, earlier_fork, last_fork, arrow) in table {
        let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(forks, rewinds));
        window_says(cx, &view, facts);
        let (users, answers) = rows_of(cx, &terminal);
        let all = drawn(cx, handle);
        let has = |name: &str| all.contains(&format!("{name}:"));
        assert_eq!(has(&format!("msg-fork-{}", answers[0])), earlier_fork, "{name}: Fork from here under the first answer, in:\n{all}");
        assert_eq!(has(&format!("msg-fork-{}", answers[1])), last_fork, "{name}: Fork from here under the last answer, in:\n{all}");
        for user in &users {
            assert_eq!(has(&format!("msg-revert-{user}")), arrow, "{name}: the arrow under his message at {user}, in:\n{all}");
        }
        assert!(has(&format!("msg-copy-{}", users[0])), "{name}: Copy is always there, in:\n{all}");
    }
}

#[gpui_kit::test]
fn a_move_that_is_made_from_a_summary_says_so_before_it_is_pressed(cx: &mut TestAppContext) {
    // An agent that forks its session but not at a message: the fork under the last answer is its own, the one under an earlier answer is from a summary. It does not take its
    // session back, so the arrow starts again from a summary.
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, false));
        window_says(cx, &view, Some(STARTS));
        let (users, answers) = rows_of(cx, &terminal);
        let _ = drawn(cx, handle);
        cx.update(|cx| {
            let view = view.read(cx);
            let earlier = view.ways_at(answers[0], cx).expect("the window says");
            let last = view.ways_at(answers[1], cx).expect("the window says");
            assert_eq!(earlier.fork, Ok(Way::Summary));
            assert_eq!(last.fork, Ok(Way::Itself));
            assert_eq!(earlier.back, Ok(Way::Summary));
            assert!(Action::Fork.about_in(Some(&earlier)).is_some_and(|words| words.contains("summary")), "the tip of an earlier fork says it: {:?}", Action::Fork.about_in(Some(&earlier)));
            assert_eq!(Action::Fork.about_in(Some(&last)), Action::Fork.about(), "the agent's own fork says what it always said");
            let back = view.ways_at(users[0], cx).expect("the window says");
            assert!(Action::Revert.about_in(Some(&back)).is_some_and(|words| words.contains("summary")), "the tip of the arrow says it: {:?}", Action::Revert.about_in(Some(&back)));
            assert_eq!(Action::Revert.about(), None, "the arrow names itself and says nothing more where the window has no word (`the_arrow_is_named_and_does_not_explain_itself`)");
        });
    }
    // The agent that takes its own session back has nothing to explain.
    {
        let (_guard, _handle, terminal, view) = chat_window(cx, true, two_turns(true, true));
        window_says(cx, &view, Some(STARTS));
        let (users, _) = rows_of(cx, &terminal);
        cx.update(|cx| {
            let back = view.read(cx).ways_at(users[0], cx).expect("the window says");
            assert_eq!(back.back, Ok(Way::Itself));
            assert_eq!(Action::Revert.about_in(Some(&back)), None);
        });
    }
}

#[gpui_kit::test]
fn nothing_is_offered_while_a_turn_goes_on_or_before_the_session_is_up(cx: &mut TestAppContext) {
    // At work: the arrow was never offered then, and a fork under an earlier answer is no more (the window answers its press with "is at work").
    let mut at_work = two_turns(true, true);
    at_work.push(Event::User { text: "third question".into(), queued: false, files: Vec::new() });
    at_work.push(Event::Started);
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work);
    window_says(cx, &view, Some(STARTS));
    let (users, answers) = rows_of(cx, &terminal);
    let all = drawn(cx, handle);
    for answer in &answers {
        assert!(!all.contains(&format!("msg-fork-{answer}:")), "no fork while a turn goes on, in:\n{all}");
        assert!(all.contains(&format!("msg-copy-{answer}:")), "but its words are still copied, in:\n{all}");
    }
    for user in &users {
        assert!(!all.contains(&format!("msg-revert-{user}:")), "no arrow while a turn goes on, in:\n{all}");
    }
    cx.update(|cx| {
        let ways = view.read(cx).ways_at(users[0], cx).expect("the window says");
        assert_eq!((ways.fork, ways.back), (Err(Refusal::AtWork), Err(Refusal::AtWork)));
    });
}

#[gpui_kit::test]
fn what_the_program_before_said_it_can_do_is_not_offered_until_the_new_session_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, true));
    window_says(cx, &view, Some(STARTS));
    let (users, answers) = rows_of(cx, &terminal);
    let all = drawn(cx, handle);
    assert!(all.contains(&format!("msg-fork-{}:", answers[0])) && all.contains(&format!("msg-revert-{}:", users[0])), "an agent that is up offers both, in:\n{all}");
    // The program begins again over the rows that the Thread has (a Thread that was asleep, or whose agent was started again): it has said nothing yet, and the log still holds what the one before said.
    hears(cx, &terminal, &view, &[Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s2".into()) }]);
    cx.update(|cx| assert!(terminal.read(cx).chat().is_some_and(|log| log.can_fork && log.can_rewind && !log.ready), "the log holds the words of the program before it, and is not ready"));
    let all = drawn(cx, handle);
    for answer in &answers {
        assert!(!all.contains(&format!("msg-fork-{answer}:")), "no fork before the new session is up, in:\n{all}");
    }
    for user in &users {
        assert!(!all.contains(&format!("msg-revert-{user}:")), "no arrow before the new session is up, in:\n{all}");
    }
    cx.update(|cx| {
        let ways = view.read(cx).ways_at(users[0], cx).expect("the window says");
        assert_eq!((ways.fork, ways.back), (Err(Refusal::NotUp), Err(Refusal::NotUp)));
    });
    // The new program is up and says it cannot fork or take its session back: the old words are gone for good, and what is left is from a summary.
    hears(cx, &terminal, &view, &[Event::Forkable { can: false }, Event::Rewindable { can: false }, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }]);
    let all = drawn(cx, handle);
    for answer in &answers {
        assert!(!all.contains(&format!("msg-fork-{answer}:")), "a program that says it cannot fork has no fork under its answers, in:\n{all}");
    }
    for user in &users {
        assert!(all.contains(&format!("msg-revert-{user}:")), "but the arrow is back, from a summary, in:\n{all}");
    }
    cx.update(|cx| {
        let back = view.read(cx).ways_at(users[0], cx).expect("the window says");
        assert_eq!(back.back, Ok(Way::Summary), "going back is from a summary now: the new program cannot take its session back");
    });
}

#[gpui_kit::test]
fn the_arrow_is_refused_before_anything_is_cut_where_the_window_has_no_program_to_start_the_agent_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, false));
    window_says(cx, &view, Some(NO_PROGRAM));
    let restarts = restarts_of(cx, &view);
    let (users, _) = rows_of(cx, &terminal);
    let before = items_len(cx, &terminal);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("a thought that is not sent yet", window, cx)));
        view.update(cx, |view, cx| view.begin_revert(users[1], window, cx));
        assert_eq!(view.read(cx).draft(cx), "a thought that is not sent yet", "the field keeps its words: his message is not put over them");
        assert!(view.read(cx).prior_draft.is_none(), "and none is kept to be put back, since nothing was taken");
        assert!(view.read(cx).revert_ask.is_none(), "no question about files is put either");
    })
    .unwrap();
    let after = items_len(cx, &terminal);
    assert_eq!(after, before + 1, "nothing was cut: the only new row is the note that says why");
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a Thread");
        assert!(log.items.iter().filter(|item| matches!(item, Item::User { .. })).count() == 2, "both of his messages are still there");
    });
    assert_eq!(notes_of(cx, &terminal).last().map(String::as_str), Some(crate::reasons::Reason::NoWayBack.at(crate::reasons::Spot::Note)), "the Thread says why");
    assert!(restarts.borrow().is_empty(), "the window was not asked to start the agent again: {:?}", restarts.borrow());
    assert!(said_so().is_empty(), "nothing was said to the program: {:?}", said_so());
}

#[gpui_kit::test]
fn the_box_that_edits_a_message_stays_as_it_is_where_the_window_cannot_follow_the_edit(cx: &mut TestAppContext) {
    // The agent takes its own session back, so the window needs no program of its own: the edit goes through as ever.
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, true));
        window_says(cx, &view, Some(NO_PROGRAM));
        let restarts = restarts_of(cx, &view);
        let (users, _) = rows_of(cx, &terminal);
        let before = items_len(cx, &terminal);
        forget_told();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.edit_send(users[1], "second question, said again".into(), Vec::new(), window, cx));
        })
        .unwrap();
        assert_eq!(restarts.borrow().as_slice(), &[users[1]], "an agent that rewinds in its own session is restarted by the window's event as before: {:?}", restarts.borrow());
        assert!(items_len(cx, &terminal) < before, "and its list was cut");
    }
    // An agent that cannot: the same edit is refused, and nothing of the Thread or the box is touched.
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, false));
        window_says(cx, &view, Some(NO_PROGRAM));
        let restarts = restarts_of(cx, &view);
        let (users, _) = rows_of(cx, &terminal);
        let before = items_len(cx, &terminal);
        let went = cx
            .update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.edit_commit(users[1], "second question, said again".into(), Vec::new(), false, false, window, cx)))
            .unwrap();
        assert!(!went, "the edit was not made");
        assert_eq!(items_len(cx, &terminal), before + 1, "nothing was cut: the only new row is the note that says why");
        assert_eq!(notes_of(cx, &terminal).last().map(String::as_str), Some(crate::reasons::Reason::NoWayBack.at(crate::reasons::Spot::Note)));
        assert!(restarts.borrow().is_empty(), "no restart was asked for: {:?}", restarts.borrow());
    }
}

#[gpui_kit::test]
fn the_arrow_before_the_session_is_up_is_refused_and_where_a_summary_can_do_it_the_arrow_goes_on(cx: &mut TestAppContext) {
    // Not up yet: refused, and the Thread says so.
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, true));
        window_says(cx, &view, Some(STARTS));
        let restarts = restarts_of(cx, &view);
        let (users, _) = rows_of(cx, &terminal);
        hears(cx, &terminal, &view, &[Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s2".into()) }]);
        let before = items_len(cx, &terminal);
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.begin_revert(users[1], window, cx))).unwrap();
        assert_eq!(items_len(cx, &terminal), before + 1, "only the note that says why is added");
        assert_eq!(notes_of(cx, &terminal).last().map(String::as_str), Some(crate::reasons::Reason::BackNeedsOpenThread.at(crate::reasons::Spot::Note)));
        assert!(restarts.borrow().is_empty(), "no restart was asked for: {:?}", restarts.borrow());
    }
    // Up, and it cannot take its session back: the arrow goes on, from a summary (the window starts the agent again with it).
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, false));
        window_says(cx, &view, Some(STARTS));
        let restarts = restarts_of(cx, &view);
        let (users, _) = rows_of(cx, &terminal);
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.begin_revert(users[1], window, cx))).unwrap();
        assert_eq!(restarts.borrow().as_slice(), &[users[1]], "the window was asked to start the agent again from before his second message");
        cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "second question", "his words are in the field to be changed"));
    }
}

#[gpui_kit::test]
fn a_thread_on_another_computer_is_cut_in_the_window_and_is_not_asked_what_a_summary_would_do(cx: &mut TestAppContext) {
    // Its files and its program are on the other computer: the window cuts the list and tells the program to cut its own, as it always did. No program of this window's is needed for that,
    // so what the window says it has (none) is no reason to refuse, and nothing is said of a summary under it.
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, false));
    window_says(cx, &view, Some(NO_PROGRAM));
    cx.update(|cx| view.update(cx, |view, _| view.local = false));
    let restarts = restarts_of(cx, &view);
    let (users, _) = rows_of(cx, &terminal);
    cx.update(|cx| assert!(view.read(cx).ways_at(users[1], cx).is_none(), "a Thread on another computer is not asked what a summary would do"));
    let before = items_len(cx, &terminal);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.begin_revert(users[1], window, cx))).unwrap();
    assert!(items_len(cx, &terminal) < before, "the list was cut");
    assert!(restarts.borrow().is_empty(), "and the window was not asked to start the agent again: {:?}", restarts.borrow());
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "second question", "his words are in the field"));
}

#[gpui_kit::test]
fn the_question_under_the_arrow_says_where_the_way_back_is_a_summary_and_cancel_leaves_the_thread_and_the_field_as_they_were(cx: &mut TestAppContext) {
    // Turns that kept files make the arrow ask about them first, under the message, before anything is changed. An agent that does not take its own session back starts a new one from a summary,
    // and the question says so before the way on is pressed; letting it go is a refusal that changes nothing: the rows, the field and the program are as they were.
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    window_says(cx, &view, Some(STARTS));
    let restarts = restarts_of(cx, &view);
    let before = items_len(cx, &terminal);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx)));
        click_named(window, cx, "msg-revert-4");
        assert!(view.read(cx).revert_ask.as_ref().is_some_and(|ask| ask.ix == 4 && ask.then == Then::Revert), "the question is asked: {}", view.read(cx).revert_line());
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("msg-revert-note-4"), "the question says how the Thread goes back, in {:?}", asked.keys().collect::<Vec<_>>());
        let note = {
            let item = terminal.read(cx).chat().and_then(|log| log.items.get(4).cloned()).expect("his message");
            super::super::cards::strip_facts(4, &item, &view.downgrade(), cx).and_then(|facts| facts.back_note)
        };
        assert!(note.is_some_and(|words| words.contains("summary")), "and says that it is from a summary: {note:?}");
        click_named(window, cx, "msg-revert-cancel-4");
        assert!(view.read(cx).revert_ask.is_none(), "Cancel lets the question go: {}", view.read(cx).revert_line());
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field keeps what it held");
        assert!(view.read(cx).prior_draft.is_none(), "and none of his message was put over it");
    })
    .unwrap();
    assert_eq!(items_len(cx, &terminal), before, "the list is whole");
    assert!(restarts.borrow().is_empty(), "the window was not asked to start the agent again: {:?}", restarts.borrow());
    assert!(said_so().is_empty(), "nothing was said to the program: {:?}", said_so());
}

#[gpui_kit::test]
fn the_arrow_pressed_while_a_turn_goes_on_is_answered_at_once_and_asks_nothing_about_files(cx: &mut TestAppContext) {
    // The strip under a message does not offer the arrow at work, but the card that pins a message over the list always draws its own. Pressed then, it must not put a question about files
    // that ends in a refusal: the window answers at once (`restart_pane_from` says that the agent is at work) and the Thread and the field stay as they were.
    let mut at_work = three_turns(true);
    at_work.push(Event::User { text: "fourth question".into(), queued: false, files: Vec::new() });
    at_work.push(Event::Started);
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work);
    window_says(cx, &view, Some(STARTS));
    let restarts = restarts_of(cx, &view);
    let before = items_len(cx, &terminal);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx)));
        view.update(cx, |view, cx| view.begin_revert(4, window, cx));
        assert!(view.read(cx).revert_ask.is_none(), "no question about files is put to a Thread that cannot be taken back now: {}", view.read(cx).revert_line());
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field keeps its words");
    })
    .unwrap();
    assert_eq!(restarts.borrow().as_slice(), &[4], "the window is asked, and it is the window that says that the agent is at work");
    assert_eq!(items_len(cx, &terminal), before, "the list is whole");
    assert!(said_so().is_empty(), "nothing was said to the program: {:?}", said_so());
}

#[gpui_kit::test]
fn the_box_that_edits_a_message_says_why_it_closed_where_the_thread_went_down_or_a_turn_began_and_keeps_its_words(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("branch-ways-edit");
    // What happens to the Thread while the box is open, and the sentence that says what became of Send.
    let went_down = vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s2".into()) }];
    let turn_began = vec![Event::User { text: "third question".into(), queued: false, files: Vec::new() }, Event::Started];
    for (name, then, why) in [
        ("the Thread went down", went_down, crate::reasons::Reason::BackNeedsOpenThread),
        ("a turn began", turn_began, crate::reasons::Reason::EditNeedsIdleAgent),
    ] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, true));
        window_says(cx, &view, Some(STARTS));
        let restarts = restarts_of(cx, &view);
        let (users, _) = rows_of(cx, &terminal);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            let _ = frames_of(window, cx);
            assert!(view.update(cx, |view, cx| view.open_edit(users[1], window, cx)), "{name}: the box opens");
            view.update(cx, |view, cx| {
                let field = view.editing.as_ref().expect("open").field.clone();
                field.update(cx, |input, cx| input.set_value("second question, said again", window, cx));
            });
        })
        .unwrap();
        hears(cx, &terminal, &view, &then);
        let before = items_len(cx, &terminal);
        forget_told();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.edit_send(users[1], "second question, said again".into(), Vec::new(), window, cx));
            assert!(view.read(cx).editing.is_none(), "{name}: the box is closed");
            assert_eq!(
                view.read(cx).edit_drafts.get(&users[1]).map(|saved| saved.text.as_str()),
                Some("second question, said again"),
                "{name}: its words are kept for when it is opened again"
            );
        })
        .unwrap();
        assert_eq!(notes_of(cx, &terminal).last().map(String::as_str), Some(why.at(crate::reasons::Spot::Note)), "{name}: the Thread says why");
        assert_eq!(items_len(cx, &terminal), before + 1, "{name}: nothing was cut, and the only new row is the note");
        assert!(restarts.borrow().is_empty(), "{name}: no restart was asked for: {:?}", restarts.borrow());
        assert!(said_so().is_empty(), "{name}: nothing was said to the program: {:?}", said_so());
    }
}

/// Another agent comes up over the rows of the Thread (a Thread that went on with it after the one before; a telling that begins with a `Reset` would make the rows again) and says what it can do.
fn goes_on_with(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, forks: bool, rewinds: bool) {
    let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("{who}-session")) };
    hears(cx, terminal, view, &[hello, Event::Forkable { can: forks }, Event::Rewindable { can: rewinds }]);
}

#[gpui_kit::test]
fn after_a_switch_of_agent_the_fork_under_the_last_answer_is_the_sessions_own_only_where_that_agent_said_it(cx: &mut TestAppContext) {
    // Claude answered two turns and the Thread went on with Codex, which says it forks its session: Codex was told the two turns in a brief and holds none of them word for word.
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, false));
    window_says(cx, &view, Some(STARTS));
    goes_on_with(cx, &terminal, &view, "Codex", true, false);
    let (_, answers) = rows_of(cx, &terminal);
    cx.update(|cx| {
        let last = view.read(cx).ways_at(answers[1], cx).expect("the window says");
        assert_eq!(last.fork, Ok(Way::Summary), "the last answer is Claude's");
        assert!(Action::Fork.about_in(Some(&last)).is_some_and(|words| words.contains("summary")), "the tip says it before the press: {:?}", Action::Fork.about_in(Some(&last)));
    });
    let all = drawn(cx, handle);
    assert!(all.contains(&format!("msg-fork-{}:", answers[1])), "the move is still offered, from a summary, in:\n{all}");
    // Codex answers a turn of its own: that last answer is the one its session holds, and the fork under it is its own.
    let third = [
        Event::User { text: "third question".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "third answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    hears(cx, &terminal, &view, &third);
    let (_, answers) = rows_of(cx, &terminal);
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.ways_at(answers[2], cx).expect("the window says").fork, Ok(Way::Itself), "Codex said the last answer");
        assert_eq!(view.ways_at(answers[1], cx).expect("the window says").fork, Ok(Way::Summary), "an earlier answer is a summary for an agent that forks no further than the whole");
    });
}

#[gpui_kit::test]
fn a_thread_that_went_on_with_an_agent_after_another_is_taken_back_from_a_summary_and_not_in_that_agents_own_session(cx: &mut TestAppContext) {
    // omp says it takes its own session back, but the Thread was Claude's first: omp counts the messages that it was told, and the first two were told in a brief.
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_turns(true, false));
    window_says(cx, &view, Some(STARTS));
    goes_on_with(cx, &terminal, &view, "omp", true, true);
    let (users, _) = rows_of(cx, &terminal);
    cx.update(|cx| {
        assert!(terminal.read(cx).chat().is_some_and(|log| log.can_rewind), "omp said it takes its session back");
        let back = view.read(cx).ways_at(users[0], cx).expect("the window says");
        assert_eq!(back.back, Ok(Way::Summary), "the rows are Claude's: a row is no place in omp's session");
        assert!(Action::Revert.about_in(Some(&back)).is_some_and(|words| words.contains("summary")), "{:?}", Action::Revert.about_in(Some(&back)));
    });
    let all = drawn(cx, handle);
    assert!(all.contains(&format!("msg-revert-{}:", users[0])), "the arrow is offered, from a summary, in:\n{all}");
}

#[gpui_kit::test]
fn an_account_that_moved_under_the_thread_leaves_the_summary_under_the_last_answer_and_the_agents_own_way_back_stays(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, two_turns(true, true));
    let (users, answers) = rows_of(cx, &terminal);
    // The account is the Thread's, then another is turned to, then the first is in use again.
    for (moved, fork, back) in [(false, Way::Itself, Way::Itself), (true, Way::Summary, Way::Itself), (false, Way::Itself, Way::Itself)] {
        window_says(cx, &view, Some(WindowFacts { account_moved: moved, ..STARTS }));
        cx.update(|cx| {
            let view = view.read(cx);
            let last = view.ways_at(answers[1], cx).expect("the window says");
            assert_eq!(last.fork, Ok(fork), "account moved: {moved}");
            assert_eq!(Action::Fork.about_in(Some(&last)).is_some_and(|words| words.contains("summary")), moved, "the tip says a summary where the account moved, and nothing more where it did not");
            assert_eq!(view.ways_at(users[0], cx).expect("the window says").back, Ok(back), "account moved: {moved}");
        });
    }
}
