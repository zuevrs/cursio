//! What one reply that was written for several Threads asks of ONE Thread (`reply_say.rs`, `reply_group`): the words go to the agent alone, as a message of the person's that has the book and the
//! card that every message has, and nothing of the Thread's own field, files, held words, queue or settings is read, sent or changed by it. What cannot go is refused with its reason before anything is said,
//! and a question that waits is never answered by it. No agent runs: what the program of the pane tells is told by hand.

use super::*;
use crate::chat::{AskKind, Input};
use crate::reply_group::{Block, Problem, Seat, Stand, Trouble, Way, Why};
use crate::send_policy::{KeptFile, Moved, Origin, Standing, Who};
use crate::session::{Attempt, Outcome};

const WORDS: &str = "use the new name from now on";
const DRAFT: &str = "half of a thought that is not for the agent yet";

fn hello(who: &str, session: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }
}

fn ask() -> Event {
    Event::Ask { id: 9, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() }
}

/// A plain file of a few words, in a folder that the test has to itself and that goes with it.
fn a_file(name: &str) -> std::path::PathBuf {
    let path = crate::testkit::scratch::dir("reply-door").join(name);
    std::fs::write(&path, "the notes of the reply").unwrap();
    path
}

fn working() -> Vec<Event> {
    vec![Event::Started, Event::Working { doing: Some("thinking".into()), secs: 2 }]
}

/// The window hands the reply to the Thread as it was listed (`who`).
fn reply_as(cx: &mut TestAppContext, view: &Entity<ChatView>, who: &Who, words: &str, files: &[KeptFile]) -> Result<(Attempt, Way), Why> {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            let hand = ReplyHandover { who, words, files, first_choice: false, account_moved: false, tries: 0, replaces: None };
            view.say_in_reply(&hand, cx)
        })
    })
}

/// The reply to the Thread as the list named it a moment ago.
fn reply(cx: &mut TestAppContext, view: &Entity<ChatView>, words: &str) -> Result<(Attempt, Way), Why> {
    let who = view.read_with(cx, |view, cx| view.reply_who(cx));
    reply_as(cx, view, &who, words, &[])
}

/// How the Thread stands as one to write to, as the list reads it.
fn stands(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Stand {
    view.read_with(cx, |view, cx| view.reply_stand(false, false, cx))
}

/// A half-written message: words in the field and a file with them, which a reply must find as it left them.
fn a_draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(DRAFT, window, cx));
            view.empty = false;
            view.files.push(Attached { path: "/w/notes.txt".into(), size: 12, lines: Some(1), pill: None });
        })
    })
    .expect("the window is open");
}

/// What the person has in the Thread's field: the words, how many files, how many held lines.
fn kept(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, usize, usize) {
    view.read_with(cx, |view, cx| (view.draft(cx), view.files.len(), view.held.len()))
}

#[gpui_kit::test]
fn a_reply_goes_to_the_agent_alone_and_leaves_the_draft_the_files_and_the_held_words_as_they_were(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    for who in ["Claude Code", "Codex", "omp"] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello(who, &format!("reply-{who}"))]);
        a_draft(cx, handle, &view);
        let before = kept(cx, &view);
        assert_eq!(before, (DRAFT.to_string(), 1, 0), "{who}: the person's half-written message is in the field");
        forget_told();
        let sent = reply(cx, &view, WORDS);
        assert!(matches!(sent, Ok((_, Way::Turn))), "{who}: a Thread that is up and idle takes it as a turn: {sent:?}");
        match &said_so()[..] {
            [Input::Say { text, files }] => {
                assert_eq!(text, WORDS, "{who}: what the agent was told is what the sheet held, and not the field");
                assert!(files.is_empty(), "{who}: no file of the field goes with a reply: {files:?}");
            }
            other => panic!("{who}: the agent was told one message: {other:?}"),
        }
        assert_eq!(kept(cx, &view), before, "{who}: the field, its file and the held words are as the person left them");
        let book = terminal.read_with(cx, |terminal, _| terminal.sends().records());
        assert_eq!(book.iter().map(|record| (record.origin, record.words.as_str())).collect::<Vec<_>>(), [(Origin::Reply, WORDS)], "{who}: the same book a typed message has");
    }
}

#[gpui_kit::test]
fn a_reply_that_begins_with_an_indent_goes_to_the_agent_and_the_book_with_it_and_without_the_blank_lines_round_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![hello("Codex", "reply-indent")]);
    forget_told();
    // An example that was pasted in from the middle of a file: its lines are indented, one of them is a quote, and blank lines stand round it.
    let sent = reply(cx, &view, "\n    - one\n      > quoted\n\n    - two\n\n");
    assert!(matches!(sent, Ok((_, Way::Turn))), "{sent:?}");
    let told = "    - one\n      > quoted\n\n    - two";
    match &said_so()[..] {
        [Input::Say { text, .. }] => assert_eq!(text, told, "the first line keeps its four spaces, as it does in every other way of saying words"),
        other => panic!("the agent was told one message: {other:?}"),
    }
    let book = terminal.read_with(cx, |terminal, _| terminal.sends().records());
    assert_eq!(book.iter().map(|record| (record.origin, record.words.as_str())).collect::<Vec<_>>(), [(Origin::Reply, told)], "the book of the Thread holds the same words, for the card that offers them again");
}

#[gpui_kit::test]
fn the_files_of_a_reply_are_the_ones_it_was_given_as_they_were_when_they_were_added(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex", "reply-files")]);
    a_draft(cx, handle, &view);
    let path = a_file("reply-notes.txt");
    let (file, picture) = crate::chat_ui::reply_file(&path).expect("a plain file can go");
    assert!(!picture);
    forget_told();
    let who = view.read_with(cx, |view, cx| view.reply_who(cx));
    let sent = reply_as(cx, &view, &who, WORDS, std::slice::from_ref(&file));
    assert!(sent.is_ok(), "{sent:?}");
    match &said_so()[..] {
        [Input::Say { files, .. }] => assert_eq!(files, &[path.to_string_lossy().into_owned()], "the file that was added to the reply, and not the file in the field"),
        other => panic!("one message: {other:?}"),
    }
    // The file changes after it was added: the reply says so and nothing is said.
    std::fs::write(&path, "changed since it was added, and longer").unwrap();
    forget_told();
    let again = reply_as(cx, &view, &who, WORDS, std::slice::from_ref(&file));
    assert!(matches!(again, Err(Why::Files(Trouble::Changed(_)))), "{again:?}");
    assert!(said_so().is_empty(), "nothing was told: {:?}", said_so());
}

#[gpui_kit::test]
fn a_reply_whose_file_is_in_a_folder_that_does_not_answer_is_refused_by_the_name_of_the_file_and_goes_once_the_folder_answers(cx: &mut TestAppContext) {
    use crate::testkit::stuck_disk::{hold_out, until_back};
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![hello("Codex", "reply-silent")]);
    // A folder of this test's own: no other test asks under a place of it.
    let folder = crate::testkit::scratch::fresh("reply-silent");
    let path = folder.join("reply-notes.txt");
    std::fs::write(&path, "the notes of the reply").unwrap();
    let (file, _) = crate::chat_ui::reply_file(&path).expect("a plain file can go");
    let who = view.read_with(cx, |view, cx| view.reply_who(cx));
    // The folder stops answering, for the sheet that adds a file to a reply and for the reply that says it. The file is a real one, so a reply that reads it all the same is the one that goes.
    let (adding, saying) = (crate::stuck_disk::place_of("attach", &folder), crate::stuck_disk::place_of("reply", &folder));
    let (adding_out, saying_out) = (hold_out(&adding), hold_out(&saying));
    match crate::chat_ui::reply_file(&path) {
        Err(said) => assert!(said.contains("reply-notes.txt") && said.contains("took too long"), "the sheet says which file did not go, and why: {said}"),
        Ok(_) => panic!("a file whose folder does not answer is not known to be one that can go"),
    }
    forget_told();
    // The file that was added before is not known to be as it was: the reply is refused by the name of the file, nothing is told, and no record of a message is made.
    let refused = reply_as(cx, &view, &who, WORDS, std::slice::from_ref(&file));
    assert!(matches!(&refused, Err(Why::Files(Trouble::NotAnswering(name))) if name.as_str() == "reply-notes.txt"), "{refused:?}");
    assert!(said_so().is_empty(), "nothing was told to the agent: {:?}", said_so());
    assert!(terminal.read_with(cx, |terminal, _| terminal.sends().records().is_empty()), "and no record of a message was made");
    // A Thread that is another one by now is refused for that, and its disk is not asked about.
    let elsewhere = Who { agent: "no-such-agent".into(), ..who.clone() };
    assert_eq!(reply_as(cx, &view, &elsewhere, WORDS, std::slice::from_ref(&file)).map(|_| ()), Err(Why::Moved(Moved::Agent)));
    assert!(said_so().is_empty(), "nothing was told to the agent: {:?}", said_so());
    adding_out.send(()).unwrap();
    saying_out.send(()).unwrap();
    until_back(&adding);
    until_back(&saying);
    // The folder answers, and the file is as it was when it was added: the same reply goes, once, with its file, and the file can be added to a reply again.
    let sent = reply_as(cx, &view, &who, WORDS, std::slice::from_ref(&file));
    assert!(sent.is_ok(), "{sent:?}");
    assert!(matches!(&said_so()[..], [Input::Say { text, files }] if text == WORDS && files == &[path.to_string_lossy().into_owned()]), "{:?}", said_so());
    assert!(crate::chat_ui::reply_file(&path).is_ok(), "a file whose folder has answered can be added to a reply");
}

#[gpui_kit::test]
fn a_reply_beside_a_turn_at_work_waits_behind_it_and_a_thread_that_steers_by_its_own_setting_takes_it_into_the_turn(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let mut said = vec![hello("Codex", "reply-work")];
    said.extend(working());
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, said);
    assert_eq!(stands(cx, &view), Stand::AtWork(Way::Queue), "what Return does in its own field while the agent works is what the reply does");
    forget_told();
    let sent = reply(cx, &view, WORDS);
    assert!(matches!(sent, Ok((_, Way::Queue))), "{sent:?}");
    assert!(matches!(&said_so()[..], [Input::Say { text, .. }] if text == WORDS), "{:?}", said_so());
    // Set to steer where its agent takes a message into a turn: so does the reply.
    view.update(cx, |view, cx| view.set_send_keys(crate::config::SendWith::Return, crate::config::SendWhileWorking::Steer, cx));
    if matches!(stands(cx, &view), Stand::AtWork(Way::Steer)) {
        forget_told();
        let steered = reply(cx, &view, "and the tests too");
        assert!(matches!(steered, Ok((_, Way::Steer))), "{steered:?}");
        assert!(said_so().iter().any(|input| matches!(input, Input::SendNow { text, .. } if text == "and the tests too")), "{:?}", said_so());
    }
}

#[gpui_kit::test]
fn a_thread_that_asks_something_is_not_written_to_and_yes_is_no_answer_to_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    for who in ["Claude Code", "Codex", "omp"] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello(who, &format!("reply-ask-{who}")), Event::Started, ask()]);
        a_draft(cx, handle, &view);
        assert_eq!(stands(cx, &view), Stand::Blocked(Block::Asking), "{who}");
        forget_told();
        for yes in ["yes", "allow it", "Yes, go ahead and allow it", "approve"] {
            let sent = reply(cx, &view, yes);
            assert_eq!(sent.map(|_| ()), Err(Why::Block(Block::Asking)), "{who}: {yes:?} does not answer a permission that waits on the screen");
        }
        assert!(said_so().is_empty(), "{who}: nothing was told to the agent: {:?}", said_so());
        assert!(terminal.read_with(cx, |terminal, _| terminal.chat().is_some_and(|log| log.asked().is_some())), "{who}: the question still waits for the person");
        assert!(terminal.read_with(cx, |terminal, _| terminal.sends().records().is_empty()), "{who}: and no record of a message was made");
    }
}

#[gpui_kit::test]
fn a_thread_that_is_another_one_since_it_was_listed_is_told_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex", "reply-moved")]);
    let listed = view.read_with(cx, |view, cx| view.reply_who(cx));
    forget_told();
    for (what, moved) in [
        (Who { host: "other".into(), ..listed.clone() }, Moved::Computer),
        (Who { project: "/elsewhere".into(), ..listed.clone() }, Moved::Folder),
        (Who { agent: "no-such-agent".into(), ..listed.clone() }, Moved::Agent),
        (Who { session: Some("another conversation".into()), ..listed.clone() }, Moved::Conversation),
    ] {
        let sent = reply_as(cx, &view, &what, WORDS, &[]);
        assert_eq!(sent.map(|_| ()), Err(Why::Moved(moved)), "{what:?}");
    }
    assert!(said_so().is_empty(), "nothing was said into a Thread that is not the one that was listed: {:?}", said_so());
    // The Thread as it stands is still written to.
    assert!(reply_as(cx, &view, &listed, WORDS, &[]).is_ok());
}

#[gpui_kit::test]
fn words_that_would_run_a_command_or_say_nothing_are_no_reply(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello("omp", "reply-text")]);
    forget_told();
    for words in ["/clear", "!rm -rf /", "#remember this"] {
        assert_eq!(reply(cx, &view, words).map(|_| ()), Err(Why::Text(Problem::Command)), "{words:?}");
    }
    for words in ["", "   ", "\n"] {
        assert_eq!(reply(cx, &view, words).map(|_| ()), Err(Why::Text(Problem::Empty)), "{words:?}");
    }
    assert!(said_so().is_empty(), "nothing was told to the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_that_cannot_take_a_reply_now_says_why_and_a_reply_is_not_kept_for_later(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    {
        // The agent's program has ended.
        let (_guard, _handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex", "reply-over"), Event::Over]);
        assert_eq!(stands(cx, &view), Stand::Blocked(Block::Ended));
        forget_told();
        assert_eq!(reply(cx, &view, WORDS).map(|_| ()), Err(Why::Block(Block::Ended)));
        assert!(said_so().is_empty(), "{:?}", said_so());
    }
    // Words of the person's own wait in it for the agent: a reply does not go before them. (A window of its own: one window is open at a time.)
    let (_guard, _handle, _terminal, waiting) = chat_window(cx, true, vec![hello("Claude Code", "reply-held")]);
    waiting.update(cx, |view, _| view.held.push(held::Held { words: "first".into(), files: Vec::new() }));
    assert_eq!(stands(cx, &waiting), Stand::Blocked(Block::Waiting));
    forget_told();
    assert_eq!(reply(cx, &waiting, WORDS).map(|_| ()), Err(Why::Block(Block::Waiting)));
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_line_that_is_down_refuses_the_reply_and_leaves_no_record_behind(cx: &mut TestAppContext) {
    // No link is pretended: the session of this window is closed, as a far computer's is when its link drops.
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![hello("Codex", "reply-down")]);
    a_draft(cx, handle, &view);
    forget_told();
    let sent = reply(cx, &view, WORDS);
    assert!(matches!(sent, Err(Why::Block(Block::Offline) | Why::NeverLeft)), "{sent:?}");
    assert_eq!(kept(cx, &view), (DRAFT.to_string(), 1, 0), "the words are not put into the field, and the field is not touched");
    assert!(terminal.read_with(cx, |terminal, _| terminal.sends().records().is_empty()), "a reply that never left has no record");
    assert!(!terminal.read_with(cx, |terminal, _| terminal.has_lost_send()), "and is not in the arrow of the lost ones");
}

#[gpui_kit::test]
fn what_the_line_says_of_a_reply_is_what_the_book_of_the_thread_keeps_by_its_attempt(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![hello("Codex", "reply-book")]);
    let (attempt, _) = reply(cx, &view, WORDS).expect("it went");
    let standing = |cx: &mut TestAppContext| terminal.read_with(cx, |terminal, _| terminal.sends().standing_of(attempt).map(|(standing, _)| standing));
    assert_eq!(standing(cx), Some(Standing::Sending), "handed to the line and nothing said of it yet");
    terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, Outcome::Heard, cx));
    assert_eq!(standing(cx), Some(Standing::Accepted), "the server read it");
    // A second reply whose line ends before it is known.
    let (second, _) = reply(cx, &view, "and the docs").expect("it went");
    terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(second, Outcome::Unsure, cx));
    let book = terminal.read_with(cx, |terminal, _| terminal.sends().standing_of(second).map(|(standing, _)| standing));
    assert_eq!(book, Some(Standing::Unknown), "it may have arrived and may not");
    // A third that the line never took.
    let (third, _) = reply(cx, &view, "and the tests").expect("it went");
    terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(third, Outcome::NotSent, cx));
    let book = terminal.read_with(cx, |terminal, _| terminal.sends().standing_of(third).map(|(standing, _)| standing));
    assert_eq!(book, Some(Standing::NotSent), "known not to have arrived");
}

#[gpui_kit::test]
fn a_reply_in_the_words_of_two_waiting_messages_is_told_from_them_by_its_own_row_and_has_its_turn_after_theirs(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let person = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
    let mut said = vec![hello("Codex", "reply-twins"), person("build it", false)];
    said.extend(working());
    // Two messages of the person's wait behind that turn already, in the very words that the reply has.
    said.extend([person(WORDS, true), person(WORDS, true)]);
    let (_guard, _handle, terminal, view) = chat_window(cx, true, said);
    forget_told();
    let (attempt, way) = reply(cx, &view, WORDS).expect("it went");
    assert_eq!(way, Way::Queue, "the turn is at work");
    let place = view.read_with(cx, |view, cx| view.reply_place(attempt, cx));
    assert_eq!(place, Some(4), "after the turn at work and the two that wait");
    terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, Outcome::Heard, cx));
    // The Thread shows it as the third that waits, in the same words as the other two.
    terminal.update(cx, |terminal, cx| terminal.hears(&[person(WORDS, true)], cx));
    view.update(cx, |view, cx| view.sync(cx));
    let standing = terminal.read_with(cx, |terminal, _| terminal.sends().standing_of(attempt).map(|(standing, _)| standing));
    assert_eq!(standing, None, "the book lets go of it as the Thread shows a row for it");
    // The Thread names the row that stands at that place, once: its words are the words of two other rows and tell none of them apart.
    let (seat, name) = view.read_with(cx, |view, cx| view.reply_seat(place, None, cx)).expect("the rows can be read");
    assert_eq!(seat, Seat::Waiting, "its words are on three rows, and it is the last of them");
    let name = name.expect("the row has a name");
    let seat_of = |cx: &mut TestAppContext| view.read_with(cx, |view, cx| view.reply_seat(None, Some(name), cx)).expect("the rows can be read").0;
    // The turns follow one another. The reply waits for as long as a message before it waits, and has its turn with the third.
    for seat in [Seat::Waiting, Seat::Waiting, Seat::Turn] {
        let next = [Event::Done { how: crate::chat::How::Fine, words: String::new(), secs: 2 }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 1 }];
        terminal.update(cx, |terminal, cx| terminal.hears(&next, cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(seat_of(cx), seat);
    }
}

#[gpui_kit::test]
fn a_reply_that_the_person_moves_to_the_front_of_a_queue_of_the_same_words_has_its_turn_first_by_its_own_row(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let person = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
    let mut said = vec![hello("Codex", "reply-moved"), person("build it", false)];
    said.extend(working());
    said.extend([person(WORDS, true), person(WORDS, true)]);
    let (_guard, _handle, terminal, view) = chat_window(cx, true, said);
    forget_told();
    let (attempt, _) = reply(cx, &view, WORDS).expect("it went");
    let place = view.read_with(cx, |view, cx| view.reply_place(attempt, cx));
    terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, Outcome::Heard, cx));
    terminal.update(cx, |terminal, cx| terminal.hears(&[person(WORDS, true)], cx));
    view.update(cx, |view, cx| view.sync(cx));
    let (_, name) = view.read_with(cx, |view, cx| view.reply_seat(place, None, cx)).expect("the rows can be read");
    let name = name.expect("the row has a name");
    let seat_of = |cx: &mut TestAppContext| view.read_with(cx, |view, cx| view.reply_seat(None, Some(name), cx)).expect("the rows can be read").0;
    // The person moves it up, to the front of the queue: it is the same words in the same number of rows, and a count of rows or of turns is no longer what it was.
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::QueueMoved { from: 2, to: 0 }], cx));
    view.update(cx, |view, cx| view.sync(cx));
    assert_eq!(seat_of(cx), Seat::Waiting);
    let next = [Event::Done { how: crate::chat::How::Fine, words: String::new(), secs: 2 }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 1 }];
    terminal.update(cx, |terminal, cx| terminal.hears(&next, cx));
    view.update(cx, |view, cx| view.sync(cx));
    assert_eq!(seat_of(cx), Seat::Turn, "the first turn is its own, whatever number of turns have been had");
}
