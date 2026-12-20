//! A reply that some Threads did not get (`reply_sheet.rs`, `reply_group.rs`, `chat_ui/reply_say.rs`) in a window of GPUI's test platform: the words and the files of a reply that a Thread refused before the
//! line was asked come back when a sheet is opened over that Thread again, only that Thread is ticked (so no Thread that has the reply is told twice), the press is the person's, a Thread that holds the
//! message in its own book is left to its own card, a sheet that is left unsent over a Thread that could take the words lets them go, and no field of any Thread is touched. The Threads are stand-in panes
//! whose program tells what an agent tells; nothing real is started.

use super::*;
use crate::chat::How;

/// A permission is asked in a Thread, which a reply is no answer to; `id` tells two questions of one Thread apart.
fn asks(id: u64) -> Event {
    Event::Ask { id, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into()], shape: Default::default() }
}

/// The person answers the question `id` and the turn ends: the Thread can take a reply again.
fn answered(id: u64) -> Vec<Event> {
    vec![Event::Answered { id, label: Some("Allow".into()), ok: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]
}

/// What each row says of its message, in the order of the rows.
fn deliveries(seen: &Seen) -> Vec<Delivery> {
    seen.rows.iter().map(|row| row.3.clone()).collect()
}

/// Whether each row is ticked, in the order of the rows.
fn ticks(seen: &Seen) -> Vec<bool> {
    seen.rows.iter().map(|row| row.1).collect()
}

/// What the text area of the sheet holds, or none while the sheet is shut.
fn words_of(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    cx.update(|cx| opened.2.read(cx).reply_words(cx))
}

/// The words in the field of the Thread of `pane`.
fn draft_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> String {
    cx.update(|cx| {
        let chat = opened.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
        chat.read(cx).draft(cx)
    })
}

/// The person writes in the field of the Thread of `pane`.
fn type_in_field(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, words: &str) {
    opened
        .1
        .update(cx, |_, window, cx| {
            let chat = opened.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
            chat.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words.to_string(), window, cx)));
        })
        .expect("the window is open");
}

/// How many messages the book of the Thread of `pane` still holds as open: the ones that the line follows, and the ones that it said never left.
fn followed_in(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> usize {
    cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.read(cx).sends().attempts().len())
}

/// A reply with a file for alpha, beta and gamma: between the look and the press gamma begins to ask something, so it alone is refused, before the line is asked, and the other two have the words (the
/// server read both messages). The sheet is then left. Returns the file that went with the words.
fn a_reply_that_gamma_refused(cx: &mut TestAppContext, opened: &Opened) -> PathBuf {
    let file = crate::testkit::scratch::dir("reply-sheet-restore").join("log.txt");
    std::fs::write(&file, "the log").unwrap();
    open_for_tabs(cx, opened, &[701, 702, 703]);
    opened.2.update(cx, |ws, cx| ws.reply_add_for_test(std::slice::from_ref(&file), cx));
    write(cx, opened, WORDS);
    hear(cx, opened, 703, vec![Event::Started, asks(5)]);
    send(cx, opened);
    line_says(cx, opened, 701, Outcome::Heard);
    line_says(cx, opened, 702, Outcome::Heard);
    let asking = Delivery::Refused(Why::Block(Block::Asking));
    assert_eq!(deliveries(&seen(cx, opened)), [Delivery::Acknowledged, Delivery::Acknowledged, asking], "the third is refused alone");
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string()), ("s-beta".to_string(), WORDS.to_string())], "and is told nothing");
    key(cx, opened, "escape");
    assert!(is_shut(cx, opened));
    file
}

#[gpui_kit::test]
fn a_reply_that_one_thread_refused_comes_back_for_that_thread_alone_with_its_words_and_file_and_no_thread_is_told_twice(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    let fields = [(701, "first thought"), (702, "second thought"), (703, "third thought")];
    for (pane, words) in fields {
        type_in_field(cx, &opened, pane, words);
    }
    let file = a_reply_that_gamma_refused(cx, &opened);
    // The question is answered. A sheet over the same Threads has the words and the file back, and only the Thread that did not get them is ticked.
    hear(cx, &opened, 703, answered(5));
    ChatView::forget_told();
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.phase, sheet.restored), (Phase::Writing, 1));
    assert_eq!(rows_of(&sheet), [("alpha", false, Delivery::Waiting), ("beta", false, Delivery::Waiting), ("gamma", true, Delivery::Waiting)]);
    assert_eq!(sheet.files, ["log.txt"]);
    assert_eq!(words_of(cx, &opened).as_deref(), Some(WORDS));
    assert!(said().is_empty(), "opening the sheet tells no Thread anything: {:?}", said());
    // Only the person's press sends it, and only the third Thread is told, with the words and the file as they were.
    send(cx, &opened);
    assert_eq!(said(), [("s-gamma".to_string(), WORDS.to_string())], "no Thread that has the reply is told again");
    let files: Vec<Vec<String>> = ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(_, input)| match input {
            Input::Say { files, .. } => Some(files),
            _ => None,
        })
        .collect();
    assert_eq!(files, vec![vec![file.to_string_lossy().into_owned()]]);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Waiting, Delivery::Waiting, Delivery::Sending]);
    for (pane, words) in fields {
        assert_eq!(draft_of(cx, &opened, pane), words, "the field of the Thread {pane} is as the person left it");
    }
}

#[gpui_kit::test]
fn a_reply_that_came_back_and_was_reached_leaves_nothing_for_the_next_sheet(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    a_reply_that_gamma_refused(cx, &opened);
    hear(cx, &opened, 703, answered(5));
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    assert_eq!(seen(cx, &opened).restored, 1);
    send(cx, &opened);
    line_says(cx, &opened, 703, Outcome::Heard);
    assert_eq!(deliveries(&seen(cx, &opened))[2], Delivery::Acknowledged, "the third Thread has it now");
    key(cx, &opened, "escape");
    // The next sheet is a new reply: nothing came back, every Thread that can take it is ticked as in any new sheet, and no words are in it.
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, deliveries(&sheet), ticks(&sheet)), (0, vec![Delivery::Waiting; 3], vec![true; 3]));
    assert_eq!(words_of(cx, &opened).as_deref(), Some(""));
    assert!(sheet.files.is_empty());
}

#[gpui_kit::test]
fn a_sheet_that_does_not_list_the_thread_leaves_the_words_waiting_and_one_that_lists_it_and_is_left_unsent_lets_them_go(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    a_reply_that_gamma_refused(cx, &opened);
    hear(cx, &opened, 703, answered(5));
    ChatView::forget_told();
    // A sheet over the two Threads that have the reply: nothing comes back for them, and leaving it forgets nothing.
    open_for_tabs(cx, &opened, &[701, 702]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, ticks(&sheet)), (0, vec![true, true]));
    assert_eq!(words_of(cx, &opened).as_deref(), Some(""));
    key(cx, &opened, "escape");
    // A sheet over one that has it and the one that did not: the words come back, and only the one that did not get them is ticked.
    open_for_tabs(cx, &opened, &[701, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.restored, 1);
    assert_eq!(rows_of(&sheet), [("alpha", false, Delivery::Waiting), ("gamma", true, Delivery::Waiting)]);
    assert_eq!(words_of(cx, &opened).as_deref(), Some(WORDS));
    // That sheet is left before the press, while the Thread could take the words: they were the person's to send, and are let go as any words that are not sent are.
    key(cx, &opened, "escape");
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, ticks(&sheet)), (0, vec![true; 3]), "the next sheet is a new one");
    assert_eq!(words_of(cx, &opened).as_deref(), Some(""));
    assert!(sheet.files.is_empty());
    assert!(said().is_empty(), "no sheet was sent: {:?}", said());
}

#[gpui_kit::test]
fn a_thread_that_holds_another_conversation_by_then_is_not_the_one_that_the_words_were_kept_for(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    a_reply_that_gamma_refused(cx, &opened);
    // The pane of the third Thread begins another conversation of its agent.
    hear(cx, &opened, 703, told(&thread("gamma", 703, "omp", "gamma", "s-new")));
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.restored, 0, "the Thread that did not get the words is not the Thread that stands in its pane now");
    assert_eq!(words_of(cx, &opened).as_deref(), Some(""));
    assert!(sheet.files.is_empty());
}

#[gpui_kit::test]
fn a_message_that_the_line_took_and_gave_back_is_left_to_the_card_of_its_thread_and_comes_back_in_no_sheet(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::NotSent);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Refused(Why::NeverLeft)]);
    assert_eq!(followed_in(cx, &opened, 702), 1, "the book of the Thread holds the message, and the card over its field offers it");
    key(cx, &opened, "escape");
    // The words are in the Thread's book, and not in the sheet: a second door for the same message would tell the Thread twice.
    open_for_tabs(cx, &opened, &[701, 702]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, deliveries(&sheet), ticks(&sheet)), (0, vec![Delivery::Waiting; 2], vec![true; 2]));
    assert_eq!(words_of(cx, &opened).as_deref(), Some(""));
    assert_eq!(followed_in(cx, &opened, 702), 1, "and the message is still in the book of the Thread, as the sheet found it");
}

#[gpui_kit::test]
fn a_thread_that_still_asks_comes_back_unticked_and_a_second_refusal_keeps_the_words_again(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    a_reply_that_gamma_refused(cx, &opened);
    ChatView::forget_told();
    // The third Thread still asks its question: its row comes back with its reason and cannot be ticked, so a press sends nothing.
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, sheet.rows[2].2, ticks(&sheet)), (1, Stand::Blocked(Block::Asking), vec![false; 3]));
    send(cx, &opened);
    assert_eq!(seen(cx, &opened).phase, Phase::Writing, "nobody is ticked, so nothing is sent");
    assert!(said().is_empty(), "{:?}", said());
    key(cx, &opened, "escape");
    // The question is answered: the words come back for it, ticked.
    hear(cx, &opened, 703, answered(5));
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    assert_eq!(rows_of(&seen(cx, &opened))[2], ("gamma", true, Delivery::Waiting));
    // Between the look and the press it asks again: it is refused alone, before the line is asked, and no other Thread is told.
    hear(cx, &opened, 703, vec![Event::Started, asks(6)]);
    send(cx, &opened);
    assert!(said().is_empty(), "{:?}", said());
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Waiting, Delivery::Waiting, Delivery::Refused(Why::Block(Block::Asking))]);
    key(cx, &opened, "escape");
    hear(cx, &opened, 703, answered(6));
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, ticks(&sheet)), (1, vec![false, false, true]), "the words are kept again for the Thread that was refused again");
    assert_eq!(words_of(cx, &opened).as_deref(), Some(WORDS));
}

#[gpui_kit::test]
fn the_door_of_a_manager_and_the_door_of_the_tabs_give_each_other_the_words_back(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let lead = thread("lead", 710, "Claude Code", "lead", "s-lead");
    let opened = open(cx, &[lead, alpha(), beta(), gamma()]);
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.session.set_manager_for_test(710, true);
        for helper in [701, 702, 703] {
            ws.session.set_parent_for_test(helper, Some(710));
        }
    });
    open_for_helpers(cx, &opened, 710);
    write(cx, &opened, WORDS);
    hear(cx, &opened, 703, vec![Event::Started, asks(5)]);
    send(cx, &opened);
    assert_eq!(deliveries(&seen(cx, &opened))[2], Delivery::Refused(Why::Block(Block::Asking)));
    key(cx, &opened, "escape");
    ChatView::forget_told();
    // A sheet of the chosen tabs that lists the third Thread has the words, and the Thread still asks: it is listed with its reason and nothing is ticked. Leaving it changes nothing: they still wait.
    open_for_tabs(cx, &opened, &[702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, ticks(&sheet)), (1, vec![false, false]));
    assert_eq!(words_of(cx, &opened).as_deref(), Some(WORDS));
    key(cx, &opened, "escape");
    // The question is answered. The door of the Manager lists its three helpers: the words are back and only the third is ticked, and the press tells it alone.
    hear(cx, &opened, 703, answered(5));
    open_for_helpers(cx, &opened, 710);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, ticks(&sheet)), (1, vec![false, false, true]));
    assert_eq!(words_of(cx, &opened).as_deref(), Some(WORDS));
    send(cx, &opened);
    assert_eq!(said(), [("s-gamma".to_string(), WORDS.to_string())]);
}

#[gpui_kit::test]
fn the_words_that_come_back_are_the_persons_to_go_on_with_and_go_as_they_stand_when_the_person_presses(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    a_reply_that_gamma_refused(cx, &opened);
    hear(cx, &opened, 703, answered(5));
    ChatView::forget_told();
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    // The caret stands after the words that came back: what is typed goes on from there.
    write(cx, &opened, " and the log is attached");
    let edited = format!("{WORDS} and the log is attached");
    assert_eq!(words_of(cx, &opened), Some(edited.clone()));
    send(cx, &opened);
    assert_eq!(said(), [("s-gamma".to_string(), edited)], "the Thread is told the words as they stand, and no other Thread is told");
}
