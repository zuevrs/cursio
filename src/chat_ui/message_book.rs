//! The messages that a plugin draws, as the Thread reaches them (`plugin_message`).
//!
//! The window says which plugin draws the messages of Threads (`set_provider`) and how a message is asked of the half that it has of its own (`install`, and `leave` when it is closed); the Thread asks here, when it draws a message that is complete, for the
//! tree of that message, and gets the plugin's tree or Cursio's own drawing (`said_tree`, `user_tree`). The book is a thread-local, as the one of the blocks that plugins draw is (`visual::fence`): the
//! rows of the list are drawn by functions that know no window, and the answers come back to the window and not to a row.
//!
//! What a message is offered as, and what is offered at all, is decided here and nowhere else: a message of the person or of the agent that is complete (not the one that is being written, not one
//! that waits for its turn, not one that is folded into the work of a turn), that has words and is not huge, in a Thread whose session is known, and only while a plugin that draws that kind of message is
//! the one that was chosen and is not held down (`plugin_message::book`). Everything else is Cursio's, and so is every message when no plugin is chosen. An answer is asked for when all of its words are in view:
//! a little after its turn is over, while the pace of the answer lets the last of them in (`reveal`), it is still Cursio's, since the blocks that the subject lists are those that are in view.

use super::*;
use crate::plugin_message::Role;
use crate::plugin_message::book::{Ask, Book, Key, Look, Moved};
use crate::plugin_message::choice::Provider;
use crate::plugin_message::routes::{self, Routes};
use crate::plugin_message::subject::{self, BlockFact, BlockKind, Facts};
use crate::plugin_message::tree::Tree;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

/// A chat that shows a message, and the row it is in: it is measured again when the message's tree comes, for a message that a plugin draws is not as high as the one that Cursio draws.
#[derive(Clone)]
pub(crate) struct Watcher {
    view: WeakEntity<ChatView>,
    row: usize,
}

impl PartialEq for Watcher {
    fn eq(&self, other: &Self) -> bool {
        self.view.entity_id() == other.view.entity_id() && self.row == other.row
    }
}

/// How a window asks a plugin for the tree of a message: it gives the ask to its own half and keeps the time that the ask has, and says whether the half took it. It is called while the book is
/// borrowed, so it never calls back into this file.
pub(crate) type Route = Rc<dyn Fn(&Ask) -> bool>;

#[derive(Default)]
struct State {
    book: Book<Watcher>,
    routes: Routes<Route>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// A window says how a message is asked of the plugin that draws, through the half that it has of its own. Each window has its own, and the window that came last is asked first.
pub(crate) fn install(window: u64, route: Route) {
    STATE.with(|state| state.borrow_mut().routes.install(window, route));
}

/// A window is closed. What was asked through its half is never answered, so it is taken back with no fault for the plugin, and the rows that waited for it draw again; the asks that can go now are
/// for `send`. With no window left nobody draws.
pub(crate) fn leave(window: u64) -> Moved<Watcher> {
    STATE.with(|state| {
        let State { book, routes } = &mut *state.borrow_mut();
        routes::leave(book, routes, window, Instant::now())
    })
}

/// The window says which plugin draws now (none when Cursio does). Whether that is another than before, which is when the rows are made again.
pub(crate) fn set_provider(provider: Option<Provider>) -> bool {
    STATE.with(|state| state.borrow_mut().book.set_provider(provider))
}

/// Sends the asks that can go now, each to the half of the window that came last and has one.
pub(crate) fn send(asks: Vec<Ask>) {
    if asks.is_empty() {
        return;
    }
    STATE.with(|state| {
        let State { book, routes } = &mut *state.borrow_mut();
        routes::send(book, routes, asks, Instant::now(), |route, ask| route(ask));
    });
}

/// What came back from the plugin for the ask `ticket`, from the half of window `window`: a tree, or why there is none. What the half of another window says of the ask is not taken.
pub(crate) fn answered(window: u64, ticket: u64, tree: Result<Tree, String>) -> Moved<Watcher> {
    STATE.with(|state| state.borrow_mut().book.answered_by(window, ticket, tree, Instant::now()))
}

/// The little while of the ask `ticket` has passed.
pub(crate) fn expired(ticket: u64) -> Moved<Watcher> {
    STATE.with(|state| state.borrow_mut().book.expired(ticket, Instant::now()))
}

/// The plugin that draws and why it is held down for messages, when it is.
pub(crate) fn held_down() -> Option<(String, String)> {
    STATE.with(|state| {
        let state = state.borrow();
        let plugin = state.book.provider()?.id.clone();
        Some((plugin, state.book.down()?.to_string()))
    })
}

/// The chats that waited for a tree measure the row of it again, and are drawn.
pub(crate) fn remeasure(watching: Vec<Watcher>, cx: &mut App) {
    for Watcher { view, row } in watching {
        view.update(cx, |chat, cx| {
            chat.remeasure_message(row, cx);
            cx.notify();
        })
        .ok();
    }
}

/// Whether a plugin draws messages of this kind now. With none chosen this is the one look of a thread-local and nothing else, which is what every Thread asks for every row.
fn takes(role: Role) -> bool {
    STATE.with(|state| {
        let state = state.borrow();
        state.book.provider().is_some_and(|provider| provider.draws(role)) && state.book.draws(role, Instant::now())
    })
}

/// A message that is offered to the plugin that draws, and what it is known by: its place and the words it is made of.
pub(super) struct Offer {
    pub role: Role,
    pub key: Key,
    pub rev: u64,
    pub ix: usize,
}

/// The names (not the paths) of the files that went with a message of the person.
fn names_of(files: &[String]) -> Vec<String> {
    files.iter().map(|file| std::path::Path::new(file).file_name().map_or_else(|| file.clone(), |name| name.to_string_lossy().into_owned())).collect()
}

/// The message `ix`, as it is offered when a plugin draws messages of its kind: none when Cursio draws it.
pub(super) fn offer_of(role: Role, session: &str, ix: usize, text: &str, files: &[String]) -> Option<Offer> {
    if session.is_empty() || !takes(role) || !subject::offered(text) {
        return None;
    }
    Some(Offer { role, key: Key { session: subject::session_number(session), ix }, rev: subject::rev_of(role, text, &names_of(files)), ix })
}

/// The message `ix` of a conversation, as the list of rows and the signatures of its rows ask: whether it is offered. `plain` is whether the message stands as a row of its own and not as a line of the
/// work of a turn (`Shown::Plain`), which no tree is drawn in.
pub(super) fn offer(log: &chat::ChatLog, ix: usize, plain: bool) -> Option<Offer> {
    let session = log.session.as_deref()?;
    match log.items.get(ix)? {
        Item::Said(text) if plain && !(log.working.is_some() && ix + 1 == log.items.len()) => offer_of(Role::Agent, session, ix, text, &[]),
        Item::User { text, files, queued: false } => {
            let words = crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words);
            offer_of(Role::User, session, ix, words, files)
        }
        _ => None,
    }
}

/// What a plugin makes of a row, as the signature of the row has it: nothing for a message that Cursio draws, and whether the tree is there for a message that is offered. A row is measured again
/// when its tree comes or goes.
pub(super) fn marker(log: &chat::ChatLog, ix: usize, plain: bool) -> Option<u64> {
    let offer = offer(log, ix, plain)?;
    let drawn = STATE.with(|state| state.borrow().book.drawn(offer.key, offer.rev));
    Some(1 + u64::from(drawn))
}

/// What a plugin is asked of an offered message, and the tree that it gave when it has: the first look sends the ask (once for the message, whatever the number of frames), and until the tree comes,
/// and for good when it does not, the message is Cursio's.
fn look(offer: &Offer, subject: impl FnOnce() -> (serde_json::Value, usize), view: &WeakEntity<ChatView>) -> Option<Arc<Tree>> {
    let watcher = Watcher { view: view.clone(), row: offer.ix };
    let (look, asks) = STATE.with(|state| state.borrow_mut().book.look(offer.key, offer.role, offer.rev, subject, Instant::now(), Some(watcher)));
    send(asks);
    match look {
        Look::Drawn(tree) if !tree.is_stock() => Some(tree),
        _ => None,
    }
}

/// The blocks of an answer, as a plugin is told of them (`plugin_message::subject`): what each is, and its words.
fn block_facts(parts: &[SharedBlock]) -> Vec<BlockFact> {
    let fact = |kind: BlockKind, level: u8, lang: &str, text: String| BlockFact { kind, level, lang: lang.to_string(), text };
    parts
        .iter()
        .take(subject::MAX_BLOCKS + 1)
        .map(|block| match block {
            SharedBlock::Prose(words) => fact(BlockKind::Prose, 0, "", words.to_string()),
            SharedBlock::Heading(level, words) => fact(BlockKind::Heading, *level, "", words.to_string()),
            SharedBlock::Code { lang, code } => fact(BlockKind::Code, 0, lang, code.clone()),
            SharedBlock::Quote(words) => fact(BlockKind::Quote, 0, "", words.to_string()),
            SharedBlock::List(items) => fact(BlockKind::List, 0, "", items.iter().map(|item| format!("{} {}", item.marker, item.text)).collect::<Vec<_>>().join("\n")),
            SharedBlock::Call(words) => fact(BlockKind::Call, 0, "", words.to_string()),
            SharedBlock::Rule => fact(BlockKind::Rule, 0, "", String::new()),
            SharedBlock::Fold { summary, .. } => fact(BlockKind::Fold, 0, "", summary.to_string()),
        })
        .collect()
}

/// The tree that a plugin made for the answer `ix` of the agent, when a plugin draws it and the tree is there. An answer that is being written (`writing`) or whose last words the pace is still
/// letting into view (`reveal`), one that is a line of the work of a turn, one of another Thread than one with a session, and every answer while no plugin draws, are Cursio's.
pub(super) fn said_tree(text: &str, ix: usize, writing: bool, parts: &[SharedBlock], view: &WeakEntity<ChatView>, cx: &App) -> Option<Arc<Tree>> {
    // With no plugin that draws answers this is all that a frame of a Thread does here.
    if writing || !takes(Role::Agent) {
        return None;
    }
    let (session, plain, agent, coming) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat()?;
            let plain = this.slots.get(ix).is_none_or(|slot| matches!(slot.shown, Shown::Plain));
            // The turn can be over while the end of the answer is still coming into view, and then `parts` are the blocks of what is in view. The ask is kept for the whole words, which do
            // not change as the rest comes, so an ask made now would lay out a part of the answer for good: the plugin is asked when the pace has let go (`SaidStore::held`).
            Some((log.session.clone()?, plain, log.author_of(ix).to_string(), this.said_blocks.held(ix)))
        })
        .ok()
        .flatten()?;
    if !plain || coming {
        return None;
    }
    let offer = offer_of(Role::Agent, &session, ix, text, &[])?;
    look(
        &offer,
        || {
            let told = subject::of(&Facts { role: Role::Agent, session: &session, ix, text, blocks: block_facts(parts), files: Vec::new(), agent: &agent });
            (told.json, told.blocks)
        },
        view,
    )
}

/// The tree that a plugin made for what the person said (message `ix`), when a plugin draws it and the tree is there.
pub(super) fn user_tree(text: &str, files: &[String], ix: usize, view: &WeakEntity<ChatView>, cx: &App) -> Option<Arc<Tree>> {
    if !takes(Role::User) {
        return None;
    }
    let session = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| log.session.clone())).ok().flatten()?;
    let offer = offer_of(Role::User, &session, ix, text, files)?;
    look(
        &offer,
        || {
            let told = subject::of(&Facts { role: Role::User, session: &session, ix, text, blocks: Vec::new(), files: names_of(files), agent: "" });
            (told.json, told.blocks)
        },
        view,
    )
}

impl ChatView {
    /// Who draws the messages changed, or the plugin was held down or is asked again: the rows are set again from the first of the conversation, since a message that a plugin draws is one row of its
    /// own and an answer that Cursio cuts into a row for each block is not, and the list is told which rows are not as they were, so that the reader keeps the place that they were at.
    pub(crate) fn messages_changed(&mut self, cx: &mut Context<Self>) {
        let caught_up = self.terminal.read(cx).chat().is_some_and(|log| log.told == self.told) && !self.states.read(cx).hides_the_list(cx);
        if !caught_up {
            // The rows that the list has are of another conversation than the one it will be told, so none is kept (as for a switch of the Thread's own).
            self.slots.clear();
            return;
        }
        self.set_rows_again(cx);
    }
}

#[cfg(test)]
#[path = "message_book_tests.rs"]
mod routes_tests;
