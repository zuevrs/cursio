//! A reply that is an example of a format (`reply_sheet.rs`, `chat_ui/reply_say.rs`) in a window of GPUI's test platform, sent from the menu of a Manager to its helpers. The example is pasted in from the
//! middle of a file, so its first line is indented like the others and a quote, a fenced block and a blank line stand among them. Each helper is told it as it was written, whatever the helper is doing
//! (idle, at work and taking a reply behind its turn, or asking something that a reply is no answer to); the helper that refused it is told the very same words when it is tried again in the sheet, and
//! when the sheet is left and opened again over it; and no field of any helper is touched. The Threads are stand-in panes whose program tells what an agent tells; nothing real is started.

use super::*;
use crate::chat::How;
use crate::reply_group::Way;

/// An example of the new format as it is pasted in from the middle of a file: the first line is indented as the others are, and a quote, a fenced block and a blank line stand among them.
const EXAMPLE: &str = "    status: done\n    notes:\n      > the old format\n\n    ```json\n    {\"ok\": true}\n    ```";

/// The example as it stands in the text area: with blank lines before and after it, which no Thread is told.
fn pasted() -> String {
    format!("\n\n{EXAMPLE}\n\n")
}

/// A permission is asked in a Thread, which a reply is no answer to.
fn asks(id: u64) -> Event {
    Event::Ask { id, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into()], shape: Default::default() }
}

/// The person answers the question `id` and the turn ends: the Thread can take a reply again.
fn answered(id: u64) -> Vec<Event> {
    vec![Event::Answered { id, label: Some("Allow".into()), ok: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]
}

/// A turn is at work, begun by a message of the person's.
fn at_work() -> Vec<Event> {
    vec![Event::User { text: "build it".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 2 }]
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

/// The Manager `lead` in front of its three helpers, the Threads alpha, beta and gamma (the panes 701, 702 and 703).
fn with_manager(cx: &mut TestAppContext) -> Opened {
    let lead = thread("lead", 710, "Claude Code", "lead", "s-lead");
    let opened = open(cx, &[lead, alpha(), beta(), gamma()]);
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.session.set_manager_for_test(710, true);
        for helper in [701, 702, 703] {
            ws.session.set_parent_for_test(helper, Some(710));
        }
    });
    opened
}

#[gpui_kit::test]
fn an_example_reaches_each_helper_as_it_was_written_and_the_helper_that_refused_it_is_told_the_same_words_when_tried_again(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = with_manager(cx);
    // The second helper is at work and takes a reply behind its turn, as its own keys would queue a message; each helper has words of its own in its field.
    hear(cx, &opened, 702, at_work());
    let fields = [(701, "first thought"), (702, "second thought"), (703, "third thought")];
    for (pane, words) in fields {
        type_in_field(cx, &opened, pane, words);
    }
    open_for_helpers(cx, &opened, 710);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[0].2, sheet.rows[1].2), (Stand::Free, Stand::AtWork(Way::Queue)), "the helpers are listed with how each would take it, before anything is said");
    write(cx, &opened, &pasted());
    assert_eq!(words_of(cx, &opened), Some(pasted()), "the text area holds what was pasted, as it was");
    // Between the look and the press the third helper begins to ask something: a reply is no answer to it, so it is refused alone and nothing is said in it.
    hear(cx, &opened, 703, vec![Event::Started, asks(5)]);
    send(cx, &opened);
    assert_eq!(
        said(),
        [("s-alpha".to_string(), EXAMPLE.to_string()), ("s-beta".to_string(), EXAMPLE.to_string())],
        "each helper that took it was told the example with the indent of its first line, its quote, its fence and its blank line, and without the blank lines round it"
    );
    // The server read both messages. Each helper is told apart: the one at work has it behind its turn, and the one that asked has nothing.
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    let asking = Delivery::Refused(Why::Block(Block::Asking));
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Queued, asking]);
    // The question is answered and the person picks the refused helper for another try: it alone is told, with the same words, and the two that have the reply are not told again.
    hear(cx, &opened, 703, answered(5));
    ChatView::forget_told();
    press_row(cx, &opened, 2);
    press_again(cx, &opened);
    assert_eq!(said(), [("s-gamma".to_string(), EXAMPLE.to_string())], "the try again says the example as the first try did, to that helper alone");
    line_says(cx, &opened, 703, Outcome::Heard);
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Queued, Delivery::Acknowledged]);
    for (pane, words) in fields {
        assert_eq!(draft_of(cx, &opened, pane), words, "the field of the helper {pane} is as the person left it");
    }
}

#[gpui_kit::test]
fn the_example_comes_back_as_it_went_for_the_helper_that_refused_it_and_is_told_to_that_helper_alone(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = with_manager(cx);
    open_for_helpers(cx, &opened, 710);
    write(cx, &opened, &pasted());
    hear(cx, &opened, 703, vec![Event::Started, asks(5)]);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    let asking = Delivery::Refused(Why::Block(Block::Asking));
    assert_eq!(deliveries(&seen(cx, &opened)), [Delivery::Acknowledged, Delivery::Acknowledged, asking]);
    // The sheet is left, the question is answered, and the Manager's menu lists its helpers again: the example is back as it went, and only the helper that did not get it is ticked.
    key(cx, &opened, "escape");
    assert!(is_shut(cx, &opened));
    hear(cx, &opened, 703, answered(5));
    ChatView::forget_told();
    open_for_helpers(cx, &opened, 710);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.restored, ticks(&sheet)), (1, vec![false, false, true]));
    assert_eq!(words_of(cx, &opened).as_deref(), Some(EXAMPLE), "the words that come back are the ones that were told, with the indent of their first line");
    assert!(said().is_empty(), "opening the sheet tells no helper anything: {:?}", said());
    send(cx, &opened);
    assert_eq!(said(), [("s-gamma".to_string(), EXAMPLE.to_string())], "only the helper that did not get it is told, and with the same words");
}
