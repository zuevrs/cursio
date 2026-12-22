//! A message that a plugin draws with a tree (`plugin_message`), and the blocks of it that are cards (`visual`), in a real Thread. The tree places the answer's own blocks, so a card in a message that a plugin
//! draws is the card that it was: the same number, the same choice of source or drawing, drawn by the same code, asked of the plugin that draws blocks once and not again for a change of who draws the
//! message. What the plugin drew is kept nowhere but in the book that the Thread draws from: it goes when the words change, when the plugin goes or is another, and when it answers late or wrongly, and the
//! words that were written are what is copied all along. No plugin runs: the two books (`message_book` for messages, `visual::fence` for blocks) are told by hand which plugin draws and what it answered.

use super::*;
use crate::chat::How;
use crate::chat_msgs::CopyForm;
use crate::chat_ui::message_book;
use crate::chat_ui::visual::fence::{self, Via};
use crate::plugin_message::Role;
use crate::plugin_message::book::Ask;
use crate::plugin_message::choice::Provider;
use crate::plugin_message::tree;
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The window that the stand-in for the half of a window belongs to.
const WINDOW: u64 = 9_001;

/// A source that holds what a careless hand would lose: a tab, two spaces, a space at the end of a line, a blank line, and letters of other scripts.
const BOARD: &str = "todo: write the guide\n  doing:\tthe tab and  two spaces \n\nunicode: \u{fc}n\u{ef} \u{1f980}\nlast";
const OTHER_BOARD: &str = "todo: another guide\n  doing: other words";
const TABLE: &str = "name,count\napples,3\npears,5";

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;
type Told = Rc<RefCell<Vec<Ask>>>;
type Fenced = Rc<RefCell<Vec<(u64, String, String)>>>;

/// The person asks, and the agent answers `text` and is done.
fn told(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: "show the board".into(), queued: false, files: Vec::new() },
        Event::Said { text: text.to_string(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The same, as an agent tells a Thread again from its beginning when it is opened again or rewound: what was held is gone, and what follows is all of it.
fn told_again(text: &str) -> Vec<Event> {
    let mut events = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    events.extend(told(text));
    events
}

/// `paragraphs` paragraphs of words: twelve and the blocks after them are an answer that Cursio sets in a row for each block.
fn words(paragraphs: usize) -> String {
    (0..paragraphs).map(|n| format!("Paragraph {n} of the answer, a line or two long when it is set in a pane, and no more than that.\n\n")).collect()
}

/// What the agent said: some paragraphs, a board that a plugin draws (`kanban`), and a table that Cursio draws.
fn board_answer(board: &str, paragraphs: usize) -> String {
    format!("{}Here is the board:\n\n```kanban\n{board}\n```\n\nand the numbers:\n\n```csv\n{TABLE}\n```\n\nThat is all of it.", words(paragraphs))
}

/// What a plugin that lays an answer out puts on the screen: a line of its own over the blocks of code that the subject lists, of which it places those whose language `keep` takes.
fn layout(ask: &Ask, keep: impl Fn(&str) -> bool) -> Json {
    let mut children = vec![json!({ "kind": "text", "text": "Boards" })];
    for block in ask.subject["blocks"].as_array().into_iter().flatten() {
        if block["kind"] == "code" && keep(block["lang"].as_str().unwrap_or_default()) {
            children.push(json!({ "kind": "block", "index": block["index"] }));
        }
    }
    json!({ "kind": "col", "children": children })
}

/// What a plugin puts on the screen that places the whole message, as Cursio draws it, under a line of its own.
fn framed() -> Json {
    json!({ "kind": "col", "children": [{ "kind": "text", "text": "Boards" }, { "kind": "body" }] })
}

/// The plugin's answer to `ask`, as the window takes it (`Workspace::plugin_message_answer`): the tree is read, and refused where it is not one; the book is told, the asks that waited go out, and the
/// Threads that waited measure the row again. Whether the answer was taken.
fn give(ask: &Ask, made: Json, cx: &mut App) -> bool {
    let made = tree::parse(&made, ask.blocks).map_err(|refusal| refusal.to_string());
    let moved = message_book::answered(WINDOW, ask.id, made);
    let taken = !moved.watchers.is_empty();
    message_book::send(moved.asks);
    message_book::remeasure(moved.watchers, cx);
    taken
}

/// The plugin that draws answers and the plugin that draws `kanban`, each as the book that the Thread draws from has it, and what each was asked. It leaves the books as it found them.
struct Stand {
    /// What the plugin that draws answers was asked.
    told: Told,
    /// What the plugin that draws `kanban` was asked: the number, the language and the source.
    fenced: Fenced,
    /// The plugin that draws answers, as the window says it.
    provider: RefCell<Provider>,
}

impl Stand {
    fn new() -> Stand {
        let told: Told = Rc::default();
        let sink = told.clone();
        message_book::install(
            WINDOW,
            Rc::new(move |ask| {
                sink.borrow_mut().push(ask.clone());
                true
            }),
        );
        let provider = Provider { id: "layouts".into(), roles: vec![Role::Agent] };
        message_book::set_provider(Some(provider.clone()));
        let fenced: Fenced = Rc::default();
        let sink = fenced.clone();
        let _ = fence::install(
            vec![fence::Provider { lang: "kanban".into(), plugin: "boards".into(), via: Via::Code }],
            Rc::new(move |ask| sink.borrow_mut().push((ask.id, ask.lang, ask.code))),
        );
        Stand { told, fenced, provider: RefCell::new(provider) }
    }

    fn asked(&self) -> Vec<Ask> {
        self.told.borrow().clone()
    }

    /// The window says which plugin draws answers now (`Workspace::plugin_messages_provider`); when that is another than before, the Thread sets its rows again. Whether it was another.
    fn draws(&self, provider: Option<Provider>, view: &Entity<ChatView>, cx: &mut App) -> bool {
        if let Some(provider) = &provider {
            *self.provider.borrow_mut() = provider.clone();
        }
        let changed = message_book::set_provider(provider);
        if changed {
            view.update(cx, |view, cx| view.messages_changed(cx));
        }
        changed
    }

    /// The plugin that was switched off is switched on again, as it was. Whether that was a change.
    fn comes_back(&self, view: &Entity<ChatView>, cx: &mut App) -> bool {
        let provider = self.provider.borrow().clone();
        self.draws(Some(provider), view, cx)
    }

    /// The plugin goes and comes back: what it drew is forgotten and it is asked again, from the start, for what the Thread shows.
    fn asks_again(&self, view: &Entity<ChatView>, cx: &mut App) {
        self.draws(None, view, cx);
        self.comes_back(view, cx);
    }

    /// The newest ask is answered with `make`, and the boxes that the Thread draws then are given back. The little while that a plugin has (`book::WAIT`) is real time and an answer after it is late: on a slow
    /// machine it can pass between the ask and the answer, and then the plugin is asked from the start again, until one answer comes in time.
    fn answers(&self, window: &mut Window, cx: &mut App, view: &Entity<ChatView>, make: &dyn Fn(&Ask) -> Json) -> Boxes {
        for _ in 0..5 {
            let ask = self.told.borrow().last().cloned().expect("the Thread asked the plugin");
            if give(&ask, make(&ask), cx) {
                return frames_of(window, cx);
            }
            self.asks_again(view, cx);
            let _ = frame(window, cx);
        }
        panic!("the plugin was not answered in its little while in five tries");
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        let _ = message_book::leave(WINDOW);
        message_book::set_provider(None);
        let _ = fence::install(Vec::new(), Rc::new(|_| {}));
    }
}

/// One frame of the window at a size where the whole Thread is in view, and the names that it drew.
fn frame(window: &mut Window, cx: &mut App) -> Boxes {
    window.resize(gpui_kit::size(px(860.0), px(1900.0)));
    window.bounds_changed(cx);
    frames_of(window, cx)
}

/// The names of the Thread's own boxes, for the words of a failure.
fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|key| key.starts_with("chat-") || key.starts_with("msg-")).collect()
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    boxes.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", names(boxes)))
}

/// The numbers of the cards of blocks that are drawn, from the top of the window down: the boxes that end in a number, and not a part of a card (`chat-visual-copy-3`).
fn cards_of(boxes: &Boxes) -> Vec<usize> {
    let mut found: Vec<(f32, usize)> = boxes.iter().filter_map(|(name, one)| Some((one.1, name.strip_prefix("chat-visual-")?.parse().ok()?))).collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, id)| id).collect()
}

/// Whether `inner` stands in `outer` from its top to its bottom. A card is let out of the words' edge at the left as every plate of the Thread is, so the sides are not read.
fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.1 >= outer.1 - 1.0 && inner.1 + inner.3 <= outer.1 + outer.3 + 1.0
}

fn drawn_by_plugin(boxes: &Boxes, id: usize) -> bool {
    boxes.contains_key(&format!("chat-visual-plugin-{id}"))
}

fn a_drawing() -> crate::tsp::Native {
    crate::tsp::panel::news(&json!({ "k": "col", "c": [{ "id": "words", "k": "text", "p": { "text": "three cards" } }] })).expect("a document that a panel takes")
}

/// What the clipboard holds after `Copy as Markdown` on message `ix`: what the agent wrote, or nothing.
fn markdown_copy(view: &Entity<ChatView>, ix: usize, cx: &mut App) -> Option<String> {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
    view.update(cx, |view, cx| view.copy_message_as(ix, CopyForm::Markdown, cx));
    cx.read_from_clipboard().and_then(|item| item.text())
}

#[gpui_kit::test]
fn a_block_that_the_tree_places_is_the_card_it_was_and_one_that_it_leaves_out_is_not_drawn(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let text = board_answer(BOARD, 0);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told(&text));
    cx.update_window(handle, |_, window, cx| {
        // Cursio draws the answer until the plugin has: both fences are cards, and the plugin that draws answers is asked once, whatever the number of frames, with the blocks that the answer has.
        let stock = frame(window, cx);
        let _ = frames_of(window, cx);
        let cards = cards_of(&stock);
        assert_eq!(cards.len(), 2, "the board and the table have their cards: {:?}", names(&stock));
        assert!(!stock.contains_key("chat-plugin-said-1"), "nothing is the plugin's until it has answered");
        let asks = stand.asked();
        assert_eq!(asks.len(), 1, "the plugin is asked once: {asks:?}");
        assert_eq!(asks[0].plugin, "layouts");
        assert_eq!(asks[0].subject["role"], "agent", "for what the agent said");
        let blocks: Vec<&Json> = asks[0].subject["blocks"].as_array().expect("blocks").iter().filter(|block| block["kind"] == "code").collect();
        assert_eq!(blocks.iter().map(|block| block["lang"].as_str().unwrap_or_default()).collect::<Vec<_>>(), ["kanban", "csv"], "the subject lists the two blocks of code by language");
        assert_eq!(stand.fenced.borrow().len(), 1, "the board is asked of the plugin that draws blocks, once");

        // The plugin places both blocks under a line of its own: they are in its message, and they are the cards that they were.
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |_| true));
        let said = at(&boxes, "chat-plugin-said-1");
        assert_eq!(cards_of(&boxes), cards, "the same two cards, with the numbers that they had: {:?}", names(&boxes));
        for id in &cards {
            assert!(within(at(&boxes, &format!("chat-visual-{id}")), said), "card {id} is drawn inside the message that the plugin drew: {said:?}");
            assert!(boxes.contains_key(&format!("chat-visual-copy-{id}")), "and has its copy");
        }
        // What the message has of its own stays: the line under it with Copy, and the row that carries its name.
        for name in ["chat-said-1", "msg-strip-1", "msg-copy-1"] {
            assert!(boxes.contains_key(name), "{name} is there as it is when Cursio draws the message: {:?}", names(&boxes));
        }
        // The plugin that draws blocks is not asked again for the change of who draws the message, and when it answers its drawing stands in the card, in the message of the other plugin.
        assert_eq!(stand.fenced.borrow().len(), 1);
        fence::remeasure(fence::answered(stand.fenced.borrow()[0].0, Some(a_drawing()), None), cx);
        let boxes = frames_of(window, cx);
        assert!(drawn_by_plugin(&boxes, cards[0]) && !drawn_by_plugin(&boxes, cards[1]), "only the board is the plugin's drawing: {:?}", names(&boxes));
        assert!(within(at(&boxes, &format!("chat-visual-plugin-{}", cards[0])), at(&boxes, "chat-plugin-said-1")));

        // A plugin that leaves the board out of its tree: the board is not drawn at all, and the table that it places is. (The plugin is asked again, from the start.)
        stand.asks_again(&view, cx);
        let _ = frame(window, cx);
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |lang| lang == "csv"));
        assert_eq!(cards_of(&boxes), [cards[1]], "a block that the tree does not place is not drawn, and the one that it places is the card it was: {:?}", names(&boxes));

        // A plugin that places the whole message gets all of it as Cursio draws it, cards and all, under its line.
        stand.asks_again(&view, cx);
        let _ = frame(window, cx);
        let boxes = stand.answers(window, cx, &view, &|_| framed());
        assert_eq!(cards_of(&boxes), cards, "the whole message has its cards: {:?}", names(&boxes));
        assert!(boxes.contains_key("chat-plugin-said-1"));

        // Whatever was drawn, the words that were written are what is copied.
        assert_eq!(markdown_copy(&view, 1, cx).as_deref(), Some(text.as_str()), "Copy as Markdown is the answer exactly as the agent wrote it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_stays_what_it_was_while_the_answer_goes_on_to_its_end_and_while_the_tree_comes_and_goes(cx: &mut TestAppContext) {
    let stand = Stand::new();
    // Twelve paragraphs and the blocks make an answer that Cursio sets in a row for each block. The board is whole while the agent goes on, and the words after it are still being said.
    let head = format!("{}Here is the board:\n\n```kanban\n{BOARD}\n```\n\nThe numbers are next", words(12));
    let tail = format!(" and then more:\n\n```csv\n{TABLE}\n```\n\nThat is all of it.");
    let said = vec![Event::User { text: "show the board".into(), queued: false, files: Vec::new() }, Event::Started, Event::Said { text: head, fresh: true }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let board = cx
        .update_window(handle, |_, window, cx| {
            let boxes = frame(window, cx);
            let cards = cards_of(&boxes);
            assert_eq!(cards.len(), 1, "the board has its card: {:?}", names(&boxes));
            assert!(stand.asked().is_empty(), "an answer that is being said is asked of no plugin that draws answers");
            assert_eq!(stand.fenced.borrow().len(), 1, "the board is whole, so the plugin that draws blocks is asked for it");
            fence::remeasure(fence::answered(stand.fenced.borrow()[0].0, Some(a_drawing()), None), cx);
            assert!(drawn_by_plugin(&frames_of(window, cx), cards[0]), "the plugin's drawing stands in the place of the code");
            cards[0]
        })
        .unwrap();
    // The person looks at the source of the board.
    cx.update_window(handle, |_, window, cx| super::mentions_and_drafts::click_on(window, cx, &format!("chat-visual-source-{board}"))).unwrap();
    cx.run_until_parked();
    let source = format!("visual-{board}-source");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).is_open(&source, false), "Source shows the code");
        // The agent goes on and the turn ends: the board has the number that it had, is not asked again, and shows what the person chose.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: tail.clone(), fresh: false }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = frame(window, cx);
        assert!(boxes.contains_key(&format!("chat-visual-{board}")) && !drawn_by_plugin(&boxes, board), "the board is the card it was, showing its code: {:?}", names(&boxes));
        assert!(stand.asked().is_empty(), "the answer is still being said");
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    // Done closes the stream before the last words have necessarily appeared. Advance the test clock
    // through the actual reveal frames before inspecting the table at the end of the answer.
    for _ in 0..120 {
        if cx.update(|cx| view.read(cx).reveal.is_idle()) {
            break;
        }
        let step = std::time::Duration::from_millis(16);
        if crate::widgets::step_mode() {
            crate::widgets::advance_clock(step);
        }
        cx.executor().advance_clock(step);
        cx.update(|cx| view.update(cx, |view, cx| view.reveal_frame(cx)));
    }
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).reveal.is_idle());
        let boxes = frame(window, cx);
        assert_eq!(stand.asked().len(), 1, "a whole answer is asked of the plugin that draws answers, once: {:?}", stand.asked());
        let cards = cards_of(&boxes);
        assert_eq!((cards.len(), cards[0]), (2, board), "the board and the table are cards, and the board has the number it had: {:?}", names(&boxes));

        // The plugin places both blocks: the answer is one row, the cards are the ones that they were, and the choice is kept.
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |_| true));
        assert!(boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
        assert_eq!(cards_of(&boxes), cards, "the same cards in the plugin's message");
        assert!(view.read(cx).is_open(&source, false), "the person's choice stays");
        assert!(!drawn_by_plugin(&boxes, board) && boxes.contains_key(&format!("chat-visual-copy-{board}")), "and the board shows its code");
        assert_eq!(stand.fenced.borrow().len(), 1, "the plugin that draws blocks is not asked again");

        // The plugin that draws answers goes: the answer is Cursio's again, a row for each block, and the cards are what they were.
        assert!(stand.draws(None, &view, cx));
        let boxes = frame(window, cx);
        assert!(!boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
        assert_eq!(cards_of(&boxes), cards);
        assert!(view.read(cx).is_open(&source, false) && !drawn_by_plugin(&boxes, board));
        assert_eq!(stand.fenced.borrow().len(), 1, "nor now");
    })
    .unwrap();
    // Preview brings the drawing back, in rows that are no longer the plugin's.
    cx.update_window(handle, |_, window, cx| super::mentions_and_drafts::click_on(window, cx, &format!("chat-visual-preview-{board}"))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(!view.read(cx).is_open(&source, false));
        assert!(drawn_by_plugin(&frames_of(window, cx), board), "the drawing is the one that was made");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_answer_that_is_told_again_in_other_words_is_asked_again_and_the_tree_of_the_old_ones_is_not_drawn_for_it(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(&board_answer(BOARD, 0)));
    cx.update_window(handle, |_, window, cx| {
        let _ = frame(window, cx);
        let old = stand.asked()[0].clone();
        // The Thread is told again from its beginning (a rewind, a record that was mended) and the answer has other words: the ask for the old ones is still out.
        let other = board_answer(OTHER_BOARD, 0);
        terminal.update(cx, |terminal, cx| terminal.hears(&told_again(&other), cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = frame(window, cx);
        let asks = stand.asked();
        assert_eq!(asks.len(), 2, "other words are asked again: {asks:?}");
        assert!(asks[1].id != old.id && asks[1].rev != old.rev, "as another ask, for other words");
        assert_eq!(asks[1].subject["text"], other.as_str(), "which says the words that the Thread has now");
        assert!(boxes.contains_key("chat-said-1") && !boxes.contains_key("chat-plugin-said-1"), "Cursio draws them meanwhile: {:?}", names(&boxes));
        assert_eq!(stand.fenced.borrow().iter().map(|ask| ask.2.clone()).collect::<Vec<_>>(), [BOARD, OTHER_BOARD], "and the other board is asked of the plugin that draws blocks");

        // The plugin answers the old ask now: it is for words that are not here any more, and it is not taken.
        assert!(!give(&old, layout(&old, |_| true), cx), "an answer for the old words is dropped");
        assert!(!frames_of(window, cx).contains_key("chat-plugin-said-1"), "and draws nothing");
        // The answer for the words that are here is taken.
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |_| true));
        assert!(boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
        assert_eq!(markdown_copy(&view, 1, cx).as_deref(), Some(other.as_str()), "and the words that are copied are the new ones, as written");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_plugin_that_goes_or_is_replaced_or_draws_less_has_no_say_when_it_answers_late(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told(&board_answer(BOARD, 0)));
    cx.update_window(handle, |_, window, cx| {
        let _ = frame(window, cx);
        let first = stand.asked()[0].clone();
        // It is switched off while the ask is out: the answer is Cursio's, and what the plugin says after that is not taken.
        assert!(stand.draws(None, &view, cx), "another draws now: none");
        let _ = frame(window, cx);
        assert!(!give(&first, layout(&first, |_| true), cx), "an answer for a plugin that is off is not taken");
        assert!(!frames_of(window, cx).contains_key("chat-plugin-said-1"));
        assert_eq!(stand.asked().len(), 1, "with no plugin nothing is asked");

        // Another plugin is chosen: it is asked for the same answer on its own account, and what the first said late is still not taken.
        let other = Provider { id: "other".into(), roles: vec![Role::Agent] };
        assert!(stand.draws(Some(other.clone()), &view, cx));
        let _ = frame(window, cx);
        let asks = stand.asked();
        assert_eq!((asks.len(), asks[1].plugin.as_str()), (2, "other"), "the plugin that draws now is the one that is asked: {asks:?}");
        assert!(asks[1].id != first.id, "with a number of its own");
        assert!(!give(&first, layout(&first, |_| true), cx), "the number of the plugin that went is not the new plugin's");
        assert!(!frames_of(window, cx).contains_key("chat-plugin-said-1"));
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |_| true));
        assert!(boxes.contains_key("chat-plugin-said-1"), "the plugin that draws now is taken: {:?}", names(&boxes));

        // It registers again as it was: nothing changed, so what it drew stays and nothing is asked again.
        let asked = stand.asked().len();
        assert!(!stand.draws(Some(other.clone()), &view, cx), "the same plugin with the same kinds is no change");
        assert!(frames_of(window, cx).contains_key("chat-plugin-said-1"));
        assert_eq!(stand.asked().len(), asked);

        // It registers again and no longer draws what the agent says: what it drew of that is not kept, and it is asked for none of it.
        assert!(stand.draws(Some(Provider { id: "other".into(), roles: vec![Role::User] }), &view, cx));
        let boxes = frame(window, cx);
        assert!(!boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
        let after = stand.asked();
        assert!(after.len() > asked, "what the person said is still drawn by it, so it is asked for that: {after:?}");
        assert!(after[asked..].iter().all(|ask| ask.subject["role"] == "user"), "and only for that: {:?}", &after[asked..]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_is_opened_again_keeps_the_tree_of_the_same_words_and_is_cursios_when_the_plugin_is_gone(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let text = board_answer(BOARD, 0);
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(&text));
    cx.update_window(handle, |_, window, cx| {
        let _ = frame(window, cx);
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |_| true));
        assert!(boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
        let asked = stand.asked().len();

        // The Thread is told again from its beginning, as a record is read: the person's words, and then the answer. The words are the same, so what the plugin drew is there as soon as they are, unasked.
        let again = told_again(&text);
        terminal.update(cx, |terminal, cx| terminal.hears(&again[..3], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let _ = frame(window, cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&again[3..], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = frame(window, cx);
        assert!(boxes.contains_key("chat-plugin-said-1"), "the same words are drawn as they were: {:?}", names(&boxes));
        assert_eq!(stand.asked().len(), asked, "and the plugin is not asked for them again");

        // Opened again when the plugin is not there (removed, off, not running): the answer is Cursio's, as it was written, and nothing is asked.
        stand.draws(None, &view, cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&told_again(&text), cx));
        view.update(cx, |view, cx| view.sync(cx));
        let boxes = frame(window, cx);
        assert!(boxes.contains_key("chat-said-1") && !boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
        assert_eq!(cards_of(&boxes).len(), 2, "the board and the table have their cards: {:?}", names(&boxes));
        assert_eq!(markdown_copy(&view, 1, cx).as_deref(), Some(text.as_str()), "the words are exactly the ones that were told");
        assert_eq!(stand.asked().len(), asked, "with no plugin nothing is asked");

        // The plugin is back: it is asked for the answer again (what it drew before went with it), and draws it.
        assert!(stand.comes_back(&view, cx));
        let _ = frame(window, cx);
        assert_eq!(stand.asked().len(), asked + 1, "a plugin that is back is asked for the answer once more");
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |_| true));
        assert!(boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_block_that_was_never_closed_is_still_its_code_in_the_tree_and_is_asked_of_no_plugin(cx: &mut TestAppContext) {
    let stand = Stand::new();
    // The turn is over and the words are what the agent got to: the fence of the board was never closed.
    let text = format!("Here is the board:\n\n```kanban\n{BOARD}");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told(&text));
    cx.update_window(handle, |_, window, cx| {
        let stock = frame(window, cx);
        let cards = cards_of(&stock);
        assert_eq!(cards.len(), 1, "the block has its card, showing its code: {:?}", names(&stock));
        assert!(stand.fenced.borrow().is_empty(), "a fence that nobody closed is not a block");
        let boxes = stand.answers(window, cx, &view, &|ask| layout(ask, |_| true));
        assert!(boxes.contains_key("chat-plugin-said-1"), "the answer is the plugin's: {:?}", names(&boxes));
        assert_eq!(cards_of(&boxes), cards, "the block is the card that it was");
        assert!(!drawn_by_plugin(&boxes, cards[0]) && boxes.contains_key(&format!("chat-visual-copy-{}", cards[0])), "showing its code, one press from the clipboard");
        assert!(stand.fenced.borrow().is_empty(), "and it is asked of no plugin that draws blocks, in the tree as in the rows");
        assert_eq!(markdown_copy(&view, 1, cx).as_deref(), Some(text.as_str()), "the words are copied as far as they came");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_tree_with_a_field_that_is_not_known_is_refused_and_the_answer_is_as_it_was_written(cx: &mut TestAppContext) {
    let stand = Stand::new();
    let text = board_answer(BOARD, 0);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told(&text));
    cx.update_window(handle, |_, window, cx| {
        let stock = frame(window, cx);
        let cards = cards_of(&stock);
        let ask = stand.asked()[0].clone();
        // A plugin gives a field that a tree does not have (a tree has no colour to give): the whole tree is refused, in words that say which field.
        let mut made = layout(&ask, |_| true);
        made["colour"] = json!("red");
        let why = tree::parse(&made, ask.blocks).expect_err("a field that is not known is refused").to_string();
        assert!(why.contains("colour"), "{why}");
        assert!(!give(&ask, made, cx), "a refused tree is not taken");
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-plugin-said-1"), "{:?}", names(&boxes));
        assert_eq!(cards_of(&boxes), cards, "the cards are the ones that Cursio drew");
        assert_eq!(markdown_copy(&view, 1, cx).as_deref(), Some(text.as_str()), "and the words are exactly as written");
        assert_eq!(stand.asked().len(), 1, "the plugin is not asked again for the same words");
    })
    .unwrap();
}
