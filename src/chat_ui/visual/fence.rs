//! The blocks of the chat that a plugin draws (`[[fences]] lang = "..."` in its manifest). A fence whose language a running plugin
//! declares is asked of that plugin (`Request::PluginFence`, which the host turns into the plugin request `fence { lang, code }`), and
//! the answer, a document, is drawn in the card of the block with the same node renderers as a plugin's panel. The plugin has
//! `WAIT` to answer: after it the block stays the code it was written as, with one quiet line that says who could not draw it, and a late
//! answer is dropped. What was answered is kept by the plugin, the language and the code (`tsp::panel::FenceKey`), so the same block is
//! asked once however often a frame builds it.
//!
//! The book is a thread-local, as the previews of the other visuals are: the chat has no line to the window's session, and the window
//! tells it which languages there are and how to ask (`install`), and what came back (`answered`, `expired`). Only a language that a
//! plugin that is running declares makes a block heavier than code is; the languages that Cursio draws itself are never taken over.

use super::Preview;
use crate::chat_ui::ChatView;
use crate::tsp::{Doc, Native, panel::FENCE_CODE, panel::FenceKey};
use gpui_kit::{App, WeakEntity};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a plugin has to draw a block.
pub(crate) const WAIT: Duration = Duration::from_millis(400);

/// How many blocks are kept between frames.
const KEPT: usize = 64;

/// What is asked of a plugin: the window sends it, and the answer comes back by `id`.
pub(crate) struct Ask {
    pub id: u64,
    pub plugin: String,
    pub lang: String,
    pub code: String,
}

/// How the window asks.
pub(crate) type Sender = Rc<dyn Fn(Ask)>;

/// A block as a plugin drew it.
pub(crate) struct Drawn {
    pub plugin: String,
    pub doc: Doc,
}

/// What a block is now.
pub(crate) enum Look {
    Drawn(Arc<Drawn>),
    Waiting,
    Failed,
}

enum State {
    Waiting { id: u64, since: Instant },
    Drawn(Arc<Drawn>),
    Failed,
}

/// A chat that shows a block, and the row it is in: it is measured again when the block is drawn, for a card that is drawn is not as high
/// as its source.
pub(crate) type Watcher = (WeakEntity<ChatView>, usize);

struct Entry {
    key: FenceKey,
    state: State,
    watchers: Vec<Watcher>,
}

/// What the window knows of the blocks that plugins draw.
#[derive(Default)]
pub(crate) struct Book {
    /// The languages that running plugins declare (lowercase), and the plugin of each.
    langs: Vec<(String, String)>,
    entries: Vec<Entry>,
    next: u64,
    sender: Option<Sender>,
}

fn lower(lang: &str) -> String {
    lang.trim().to_ascii_lowercase()
}

impl Book {
    /// The plugin that draws the blocks of a language, when one does.
    pub(crate) fn plugin_of(&self, lang: &str) -> Option<&str> {
        let lang = lower(lang);
        self.langs.iter().find(|(declared, _)| *declared == lang).map(|(_, plugin)| plugin.as_str())
    }

    /// The languages that are declared now: what was kept of a plugin that declares none any more goes, so that one that is started
    /// again is asked again.
    pub(crate) fn set_langs(&mut self, langs: Vec<(String, String)>) {
        self.entries.retain(|entry| langs.iter().any(|(_, plugin)| *plugin == entry.key.plugin));
        self.langs = langs;
    }

    /// What a block is: what was kept of it, or, when it was never asked, a wait and the ask to send. A wait that has lasted `WAIT` is a
    /// failure, whatever comes after. `watcher` is the chat that builds the card, told when what it waits for is known.
    pub(crate) fn look(&mut self, lang: &str, code: &str, now: Instant, watcher: Option<Watcher>) -> Option<(Look, Option<Ask>)> {
        let plugin = self.plugin_of(lang)?.to_string();
        let lang = lower(lang);
        let key = FenceKey::of(&plugin, &lang, code);
        if let Some(at) = self.entries.iter().position(|entry| entry.key == key) {
            let entry = &mut self.entries[at];
            if let State::Waiting { since, .. } = entry.state
                && now.saturating_duration_since(since) >= WAIT
            {
                entry.state = State::Failed;
            }
            let look = match &entry.state {
                State::Waiting { .. } => {
                    if let Some(watcher) = watcher
                        && !entry.watchers.iter().any(|(held, row)| held.entity_id() == watcher.0.entity_id() && *row == watcher.1)
                    {
                        entry.watchers.push(watcher);
                    }
                    Look::Waiting
                }
                State::Drawn(drawn) => Look::Drawn(drawn.clone()),
                State::Failed => Look::Failed,
            };
            return Some((look, None));
        }
        if code.len() > FENCE_CODE {
            self.keep(Entry { key, state: State::Failed, watchers: Vec::new() });
            return Some((Look::Failed, None));
        }
        self.next += 1;
        let id = self.next;
        self.keep(Entry { key, state: State::Waiting { id, since: now }, watchers: watcher.into_iter().collect() });
        Some((Look::Waiting, Some(Ask { id, plugin, lang: lang.clone(), code: code.to_string() })))
    }

    fn keep(&mut self, entry: Entry) {
        self.entries.push(entry);
        if self.entries.len() > KEPT {
            // The oldest that is not waiting for an answer goes.
            if let Some(at) = self.entries.iter().position(|entry| !matches!(entry.state, State::Waiting { .. })) {
                self.entries.remove(at);
            }
        }
    }

    /// A plugin answered the ask `id` with a document, or an error. An answer that comes when the block is no longer waiting (the little
    /// while was over) is dropped. The chats that waited for it are returned.
    pub(crate) fn answered(&mut self, id: u64, result: Result<Native, String>) -> Vec<Watcher> {
        let Some(entry) = self.entries.iter_mut().find(|entry| matches!(entry.state, State::Waiting { id: waiting, .. } if waiting == id)) else {
            return Vec::new();
        };
        entry.state = match result {
            Ok(native) => {
                let mut doc = Doc::default();
                doc.apply_native(&native);
                if doc.is_open() { State::Drawn(Arc::new(Drawn { plugin: entry.key.plugin.clone(), doc })) } else { State::Failed }
            }
            Err(_) => State::Failed,
        };
        std::mem::take(&mut entry.watchers)
    }

    /// The little while of the ask `id` is over: a block that still waits has failed. The chats that waited for it are returned.
    pub(crate) fn expired(&mut self, id: u64, now: Instant) -> Vec<Watcher> {
        let Some(entry) = self.entries.iter_mut().find(|entry| matches!(entry.state, State::Waiting { id: waiting, .. } if waiting == id)) else {
            return Vec::new();
        };
        if let State::Waiting { since, .. } = entry.state
            && now.saturating_duration_since(since) >= WAIT
        {
            entry.state = State::Failed;
            return std::mem::take(&mut entry.watchers);
        }
        Vec::new()
    }
}

thread_local! {
    static BOOK: RefCell<Book> = RefCell::new(Book::default());
}

/// The window says which languages running plugins draw and how a block is asked of them.
pub(crate) fn install(langs: Vec<(String, String)>, sender: Sender) {
    BOOK.with(|book| {
        let mut book = book.borrow_mut();
        book.set_langs(langs);
        book.sender = Some(sender);
    });
}

/// Whether a running plugin draws the blocks of this language.
pub(super) fn declared(lang: &str) -> bool {
    BOOK.with(|book| book.borrow().plugin_of(lang).is_some())
}

/// The card of a block: what the plugin drew, or why the block stays its source. The ask is sent here, once.
pub(super) fn preview(lang: &str, code: &str, row: usize, view: &WeakEntity<ChatView>) -> Preview {
    let now = Instant::now();
    let found = BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let plugin = book.plugin_of(lang).map(str::to_string)?;
        let (look, ask) = book.look(lang, code, now, Some((view.clone(), row)))?;
        Some((plugin, look, ask, book.sender.clone()))
    });
    let Some((plugin, look, ask, sender)) = found else { return Preview::Off(tr!("No plugin draws this").to_string()) };
    if let (Some(ask), Some(send)) = (ask, sender) {
        send(ask);
    }
    match look {
        Look::Drawn(drawn) => Preview::Plugin(drawn),
        Look::Waiting => Preview::Off(tr_f!("{plugin} is drawing\u{2026}", plugin = plugin)),
        Look::Failed => Preview::Off(tr_f!("{plugin} could not draw this", plugin = plugin)),
    }
}

/// What came back from the server for the ask `id`: a document, or why none.
pub(crate) fn answered(id: u64, doc: Option<Native>, error: Option<String>) -> Vec<Watcher> {
    let result = match (doc, error) {
        (Some(doc), _) => Ok(doc),
        (None, error) => Err(error.unwrap_or_else(|| tr!("no answer").to_string())),
    };
    BOOK.with(|book| book.borrow_mut().answered(id, result))
}

/// The little while of the ask `id` has passed.
pub(crate) fn expired(id: u64) -> Vec<Watcher> {
    BOOK.with(|book| book.borrow_mut().expired(id, Instant::now()))
}

/// The chats that waited for a block measure the row of it again, and are drawn.
pub(crate) fn remeasure(watching: Vec<Watcher>, cx: &mut App) {
    for (view, row) in watching {
        view.update(cx, |chat, cx| {
            chat.remeasure_message(row, cx);
            cx.notify();
        })
        .ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn book() -> Book {
        let mut book = Book::default();
        book.set_langs(vec![("kanban".to_string(), "boards".to_string())]);
        book
    }

    fn a_drawing() -> Native {
        let ops: Vec<Value> = vec![json!(["add", "t", "s", null, { "id": "t", "k": "text", "p": { "text": "hello" } }])];
        Native::Snapshot { structured: true, surfaces: vec![crate::tsp::Opened { id: "s".into(), mode: "screen".into(), listen: true, applies: Vec::new(), ops }] }
    }

    #[test]
    fn only_a_language_that_a_running_plugin_declares_is_asked_of_it_and_a_built_in_is_never_taken_over() {
        let book = book();
        assert_eq!(book.plugin_of("kanban"), Some("boards"));
        assert_eq!(book.plugin_of(" Kanban "), Some("boards"));
        assert_eq!(book.plugin_of("rust"), None);
        assert_eq!(super::super::Visual::of_fence("mermaid"), Some(super::super::Visual::Mermaid));
    }

    #[test]
    fn a_block_is_asked_once_and_the_same_code_is_never_asked_again() {
        let mut book = book();
        let now = Instant::now();
        let (look, ask) = book.look("kanban", "todo: a", now, None).expect("declared");
        assert!(matches!(look, Look::Waiting));
        let ask = ask.expect("the first look asks");
        assert_eq!((ask.plugin.as_str(), ask.lang.as_str(), ask.code.as_str()), ("boards", "kanban", "todo: a"));
        let (look, again) = book.look("kanban", "todo: a", now, None).expect("declared");
        assert!(matches!(look, Look::Waiting) && again.is_none(), "the second look waits for the first ask");
        assert!(book.answered(ask.id, Ok(a_drawing())).is_empty());
        let (look, again) = book.look("kanban", "todo: a", now, None).expect("declared");
        assert!(matches!(look, Look::Drawn(drawn) if drawn.plugin == "boards") && again.is_none());
        // Other code is another block, and is asked.
        let (_, other) = book.look("kanban", "todo: b", now, None).expect("declared");
        assert!(other.is_some_and(|other| other.id != ask.id));
    }

    #[test]
    fn a_plugin_that_is_slow_leaves_the_block_its_source_and_a_late_answer_is_dropped() {
        let mut book = book();
        let began = Instant::now();
        let (_, ask) = book.look("kanban", "x", began, None).expect("declared");
        let ask = ask.expect("asked");
        // Before the time is up the block waits; after it, the block has failed, and so it stays.
        assert!(matches!(book.look("kanban", "x", began + WAIT / 2, None), Some((Look::Waiting, None))));
        assert!(book.expired(ask.id, began + WAIT / 2).is_empty(), "too soon to give up");
        book.expired(ask.id, began + WAIT);
        assert!(matches!(book.look("kanban", "x", began + WAIT, None), Some((Look::Failed, None))));
        assert!(book.answered(ask.id, Ok(a_drawing())).is_empty());
        assert!(matches!(book.look("kanban", "x", began + WAIT * 2, None), Some((Look::Failed, None))), "a late answer does not draw it");
    }

    #[test]
    fn an_error_or_an_empty_answer_or_a_block_that_is_too_long_is_a_failure_and_never_a_card() {
        let mut book = book();
        let now = Instant::now();
        let (_, ask) = book.look("kanban", "a", now, None).expect("declared");
        book.answered(ask.expect("asked").id, Err("boom".to_string()));
        assert!(matches!(book.look("kanban", "a", now, None), Some((Look::Failed, None))));
        let (_, ask) = book.look("kanban", "b", now, None).expect("declared");
        book.answered(ask.expect("asked").id, Ok(crate::tsp::panel::closing()));
        assert!(matches!(book.look("kanban", "b", now, None), Some((Look::Failed, None))));
        let long = "x".repeat(FENCE_CODE + 1);
        assert!(matches!(book.look("kanban", &long, now, None), Some((Look::Failed, None))));
    }

    #[test]
    fn what_was_kept_of_a_plugin_that_declares_nothing_any_more_is_forgotten() {
        let mut book = book();
        let now = Instant::now();
        let (_, ask) = book.look("kanban", "a", now, None).expect("declared");
        book.answered(ask.expect("asked").id, Ok(a_drawing()));
        book.set_langs(vec![("kanban".to_string(), "boards".to_string())]);
        assert!(matches!(book.look("kanban", "a", now, None), Some((Look::Drawn(_), None))), "the same plugin keeps what it drew");
        book.set_langs(Vec::new());
        assert!(book.look("kanban", "a", now, None).is_none());
        book.set_langs(vec![("kanban".to_string(), "boards".to_string())]);
        assert!(matches!(book.look("kanban", "a", now, None), Some((Look::Waiting, Some(_)))), "a plugin that comes back is asked again");
    }
}
