//! The blocks of an answer that a plugin draws, as the window holds them (`plugin_host::blocks`, and `[[fences]]` of a program). A fence whose language a running plugin draws is asked of that plugin, and the
//! answer, a document, is drawn in the card of the block with the same node renderers as a plugin's panel. A program is asked over the session (`Request::PluginFence`, which the host turns into the plugin
//! request `fence { lang, code }`) and has a little while to answer; a plugin of code is called in the window (`luau_window`) and has as long as its call may run and a little more (`Via`). After that the block
//! stays the code it was written as, with one quiet line that says who could not draw it, and a late answer is dropped. What was answered is kept by the plugin, the language and the code
//! (`tsp::panel::FenceKey`), so the same block is asked once however often a frame builds it.
//!
//! The book is a thread-local, as the previews of the other visuals are: the cards have no line to the window's session, and the window tells it which languages there are and how to ask (`install`), and what
//! came back (`answered`, `expired`). Only a language that ONE running plugin draws makes a block heavier than code is (`plugin_host::blocks::claims`: two that name a language leave it code, and the
//! languages that Cursio draws itself are never taken over). A card that shows a block asks to be told when it is known (`Watcher`): what it is given is the owner of the card and the row it stands in, and
//! a way to wake it, so that the book has no part of the renderer that the card is in. It is told again when the plugin that drew a block goes (`set_langs`), for a row that held a drawing is not as high as
//! its source.

use crate::tsp::{Doc, Native, panel::FENCE_CODE, panel::FenceKey};
use gpui_kit::{App, EntityId};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How a plugin is asked to draw a block, and so how long it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    /// A program, over the session: it has a little while.
    Program,
    /// Code that runs in this window (`luau_window`): its call may run for two seconds (`luau_host::Limits::call`), and the window's half may have a start or a command ahead of it.
    Code,
}

impl Via {
    /// How long a plugin that is asked this way has to draw a block.
    pub(crate) const fn wait(self) -> Duration {
        match self {
            Via::Program => Duration::from_millis(400),
            Via::Code => Duration::from_millis(2500),
        }
    }
}

/// How many blocks are kept between frames.
const KEPT: usize = 64;

/// What is asked of a plugin: the window sends it, and the answer comes back by `id`.
pub(crate) struct Ask {
    pub id: u64,
    pub plugin: String,
    pub lang: String,
    pub code: String,
    pub via: Via,
}

/// How the window asks.
pub(crate) type Sender = Rc<dyn Fn(Ask)>;

/// A language that one running plugin draws, and how the plugin is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Provider {
    pub lang: String,
    pub plugin: String,
    pub via: Via,
}

/// A block as a plugin drew it.
pub(crate) struct Drawn {
    pub plugin: String,
    pub doc: Doc,
}

/// Why a block that was asked of a plugin is not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The source is more than a plugin is given (`plugin_host::blocks::SOURCE_MOST`): it was asked of nobody.
    Long,
    /// The plugin did not answer in time, and a late answer is dropped.
    Late,
    /// The plugin answered with an error, with nothing, or with a document that is not one.
    Plugin,
}

/// What a block is now.
pub(crate) enum Look {
    Drawn(Arc<Drawn>),
    Waiting,
    Failed(Why),
}

enum State {
    Waiting { id: u64, since: Instant, wait: Duration },
    Drawn(Arc<Drawn>),
    Failed(Why),
}

/// What a card that was told something does: it draws again, or, where what it shows changed in height, its row is measured again as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wake {
    Redraw,
    Measure,
}

/// A card that shows a block, and the row it is in: it is measured again when the block is drawn, for a card that is drawn is not as high as its source. The card's owner is whatever holds it (a Thread
/// of the chat, a message that a plugin presents), and `wake` is the owner's own way to do what it is told (`Wake`) to the row.
#[derive(Clone)]
pub(crate) struct Watcher {
    owner: EntityId,
    row: usize,
    wake: Rc<dyn Fn(Wake, &mut App)>,
}

impl Watcher {
    pub(crate) fn new(owner: EntityId, row: usize, wake: Rc<dyn Fn(Wake, &mut App)>) -> Watcher {
        Watcher { owner, row, wake }
    }

    /// Whether this is the card of the same owner in the same row: it is held once.
    pub(crate) fn same(&self, other: &Watcher) -> bool {
        self.owner == other.owner && self.row == other.row
    }
}

struct Entry {
    key: FenceKey,
    state: State,
    watchers: Vec<Watcher>,
}

impl Entry {
    fn watch(&mut self, watcher: Option<Watcher>) {
        if let Some(watcher) = watcher
            && !self.watchers.iter().any(|held| held.same(&watcher))
        {
            self.watchers.push(watcher);
        }
    }
}

/// What the window knows of the blocks that plugins draw.
#[derive(Default)]
pub(crate) struct Book {
    /// The languages that running plugins draw (lowercase), and the plugin of each.
    langs: Vec<Provider>,
    entries: Vec<Entry>,
    next: u64,
    sender: Option<Sender>,
}

fn lower(lang: &str) -> String {
    lang.trim().to_ascii_lowercase()
}

impl Book {
    fn provider_of(&self, lang: &str) -> Option<&Provider> {
        let lang = lower(lang);
        self.langs.iter().find(|provider| provider.lang == lang)
    }

    /// The plugin that draws the blocks of a language, when one does.
    pub(crate) fn plugin_of(&self, lang: &str) -> Option<&str> {
        self.provider_of(lang).map(|provider| provider.plugin.as_str())
    }

    /// The languages that are drawn now: what was kept of a language that no plugin draws any more goes, so that one that is started again is asked again. When the plugins that draw are not the same as
    /// they were (one was turned on, or started again), what was kept of the blocks that did not come out goes too, for the plugin that is there now may draw what the one before could not. The cards
    /// that showed what went are returned, to be measured again: they are drawn again, as the code that they are or as a block that is asked again.
    pub(crate) fn set_langs(&mut self, langs: Vec<Provider>) -> Vec<Watcher> {
        let changed = self.langs != langs;
        let mut gone = Vec::new();
        self.entries.retain_mut(|entry| {
            let drawn_by_one = langs.iter().any(|provider| provider.plugin == entry.key.plugin && provider.lang == entry.key.lang);
            let kept = drawn_by_one && !(changed && matches!(entry.state, State::Failed(_)));
            if !kept {
                gone.append(&mut entry.watchers);
            }
            kept
        });
        self.langs = langs;
        gone
    }

    /// What a block is: what was kept of it, or, when it was never asked, a wait and the ask to send. A wait that has lasted its time is a failure, whatever comes after. `watcher` is the card that shows the block,
    /// told when what it waits for is known and when the plugin that drew it goes.
    pub(crate) fn look(&mut self, lang: &str, code: &str, now: Instant, watcher: Option<Watcher>) -> Option<(Look, Option<Ask>)> {
        let provider = self.provider_of(lang)?.clone();
        let lang = provider.lang.clone();
        let key = FenceKey::of(&provider.plugin, &lang, code);
        if let Some(at) = self.entries.iter().position(|entry| entry.key == key) {
            let entry = &mut self.entries[at];
            if let State::Waiting { since, wait, .. } = entry.state
                && now.saturating_duration_since(since) >= wait
            {
                entry.state = State::Failed(Why::Late);
            }
            entry.watch(watcher);
            let look = match &entry.state {
                State::Waiting { .. } => Look::Waiting,
                State::Drawn(drawn) => Look::Drawn(drawn.clone()),
                State::Failed(why) => Look::Failed(*why),
            };
            return Some((look, None));
        }
        let mut entry = Entry { key, state: State::Failed(Why::Long), watchers: Vec::new() };
        entry.watch(watcher);
        if code.len() > FENCE_CODE {
            self.keep(entry);
            return Some((Look::Failed(Why::Long), None));
        }
        self.next += 1;
        let id = self.next;
        entry.state = State::Waiting { id, since: now, wait: provider.via.wait() };
        self.keep(entry);
        Some((Look::Waiting, Some(Ask { id, plugin: provider.plugin, lang, code: code.to_string(), via: provider.via })))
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

    /// A plugin answered the ask `id` with a document, or an error. An answer that comes when the block is no longer waiting (the little while was over) is dropped. The cards that waited for it are returned.
    pub(crate) fn answered(&mut self, id: u64, result: Result<Native, String>) -> Vec<Watcher> {
        let Some(entry) = self.entries.iter_mut().find(|entry| matches!(entry.state, State::Waiting { id: waiting, .. } if waiting == id)) else {
            return Vec::new();
        };
        entry.state = match result {
            Ok(native) => {
                let mut doc = Doc::default();
                doc.apply_native(&native);
                if doc.is_open() { State::Drawn(Arc::new(Drawn { plugin: entry.key.plugin.clone(), doc })) } else { State::Failed(Why::Plugin) }
            }
            Err(_) => State::Failed(Why::Plugin),
        };
        entry.watchers.clone()
    }

    /// The little while of the ask `id` is over: a block that still waits has failed. The cards that waited for it are returned.
    pub(crate) fn expired(&mut self, id: u64, now: Instant) -> Vec<Watcher> {
        let Some(entry) = self.entries.iter_mut().find(|entry| matches!(entry.state, State::Waiting { id: waiting, .. } if waiting == id)) else {
            return Vec::new();
        };
        if let State::Waiting { since, wait, .. } = entry.state
            && now.saturating_duration_since(since) >= wait
        {
            entry.state = State::Failed(Why::Late);
            return entry.watchers.clone();
        }
        Vec::new()
    }
}

thread_local! {
    static BOOK: RefCell<Book> = RefCell::new(Book::default());
}

/// The window says which languages running plugins draw and how a block is asked of them. The cards that showed a block of a language that nobody draws now are returned, to be measured again.
pub(crate) fn install(langs: Vec<Provider>, sender: Sender) -> Vec<Watcher> {
    BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let gone = book.set_langs(langs);
        book.sender = Some(sender);
        gone
    })
}

/// Whether a running plugin draws the blocks of this language.
pub(crate) fn declared(lang: &str) -> bool {
    BOOK.with(|book| book.borrow().plugin_of(lang).is_some())
}

/// What a block is, for the card that shows it: what the plugin drew, or why the block stays its source. The ask is sent here, once. `None` where no plugin draws the language.
pub(crate) fn look(lang: &str, code: &str, watcher: Option<Watcher>) -> Option<(String, Look)> {
    let now = Instant::now();
    let (plugin, look, ask, sender) = BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let plugin = book.plugin_of(lang).map(str::to_string)?;
        let (look, ask) = book.look(lang, code, now, watcher)?;
        Some((plugin, look, ask, book.sender.clone()))
    })?;
    if let (Some(ask), Some(send)) = (ask, sender) {
        send(ask);
    }
    Some((plugin, look))
}

/// What came back from the plugin for the ask `id`: a document, or why none.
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

/// The cards that waited for a block measure the row of it again, and are drawn.
pub(crate) fn remeasure(watching: Vec<Watcher>, cx: &mut App) {
    for watcher in watching {
        (watcher.wake)(Wake::Measure, cx);
    }
}

/// The cards are drawn again, and their rows are as high as they were.
pub(crate) fn redraw(watching: Vec<Watcher>, cx: &mut App) {
    for watcher in watching {
        (watcher.wake)(Wake::Redraw, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn provider(lang: &str, plugin: &str) -> Provider {
        Provider { lang: lang.to_string(), plugin: plugin.to_string(), via: Via::Program }
    }

    fn book() -> Book {
        let mut book = Book::default();
        book.set_langs(vec![provider("kanban", "boards")]);
        book
    }

    fn a_drawing() -> Native {
        let ops: Vec<Value> = vec![json!(["add", "t", "s", null, { "id": "t", "k": "text", "p": { "text": "hello" } }])];
        Native::Snapshot { structured: true, surfaces: vec![crate::tsp::Opened { id: "s".into(), mode: "screen".into(), listen: true, applies: Vec::new(), ops }] }
    }

    /// A card in `row` of the owner `owner`.
    fn card(owner: u64, row: usize) -> Watcher {
        Watcher::new(EntityId::from(owner), row, Rc::new(|_, _| {}))
    }

    #[test]
    fn only_a_language_that_a_running_plugin_draws_is_asked_of_it_and_a_built_in_is_never_taken_over() {
        let book = book();
        assert_eq!(book.plugin_of("kanban"), Some("boards"));
        assert_eq!(book.plugin_of(" Kanban "), Some("boards"));
        assert_eq!(book.plugin_of("rust"), None);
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
        assert!(matches!(book.look("kanban", "x", began + Via::Program.wait() / 2, None), Some((Look::Waiting, None))));
        assert!(book.expired(ask.id, began + Via::Program.wait() / 2).is_empty(), "too soon to give up");
        book.expired(ask.id, began + Via::Program.wait());
        assert!(matches!(book.look("kanban", "x", began + Via::Program.wait(), None), Some((Look::Failed(Why::Late), None))));
        assert!(book.answered(ask.id, Ok(a_drawing())).is_empty());
        assert!(matches!(book.look("kanban", "x", began + Via::Program.wait() * 2, None), Some((Look::Failed(Why::Late), None))), "a late answer does not draw it");
    }

    #[test]
    fn a_plugin_of_code_has_the_time_of_its_own_call_and_a_program_the_short_one() {
        let mut book = Book::default();
        book.set_langs(vec![Provider { via: Via::Code, ..provider("metrics", "code") }, provider("kanban", "program")]);
        let began = Instant::now();
        let at = began + Via::Program.wait() * 2;
        for (lang, still_waiting) in [("metrics", true), ("kanban", false)] {
            book.look(lang, "x", began, None);
            let look = book.look(lang, "x", at, None).expect("declared").0;
            assert_eq!(matches!(look, Look::Waiting), still_waiting, "{lang}");
        }
        assert!(matches!(book.look("metrics", "x", began + Via::Code.wait(), None), Some((Look::Failed(Why::Late), None))));
    }

    #[test]
    fn an_error_or_an_empty_answer_or_a_block_that_is_too_long_is_a_failure_and_never_a_card() {
        let mut book = book();
        let now = Instant::now();
        let (_, ask) = book.look("kanban", "a", now, None).expect("declared");
        book.answered(ask.expect("asked").id, Err("boom".to_string()));
        assert!(matches!(book.look("kanban", "a", now, None), Some((Look::Failed(Why::Plugin), None))));
        let (_, ask) = book.look("kanban", "b", now, None).expect("declared");
        book.answered(ask.expect("asked").id, Ok(crate::tsp::panel::closing()));
        assert!(matches!(book.look("kanban", "b", now, None), Some((Look::Failed(Why::Plugin), None))));
        let long = "x".repeat(FENCE_CODE + 1);
        assert!(matches!(book.look("kanban", &long, now, None), Some((Look::Failed(Why::Long), None))), "a source that is too long is asked of nobody");
    }

    #[test]
    fn what_was_kept_of_a_plugin_that_draws_nothing_any_more_is_forgotten() {
        let mut book = book();
        let now = Instant::now();
        let (_, ask) = book.look("kanban", "a", now, None).expect("declared");
        book.answered(ask.expect("asked").id, Ok(a_drawing()));
        book.set_langs(vec![provider("kanban", "boards")]);
        assert!(matches!(book.look("kanban", "a", now, None), Some((Look::Drawn(_), None))), "the same plugin keeps what it drew");
        book.set_langs(Vec::new());
        assert!(book.look("kanban", "a", now, None).is_none());
        book.set_langs(vec![provider("kanban", "boards")]);
        assert!(matches!(book.look("kanban", "a", now, None), Some((Look::Waiting, Some(_)))), "a plugin that comes back is asked again");
    }

    #[test]
    fn the_cards_that_showed_a_block_are_told_when_it_is_known_and_when_the_plugin_that_drew_it_goes() {
        let mut book = book();
        let now = Instant::now();
        let (_, ask) = book.look("kanban", "a", now, Some(card(1, 4))).expect("declared");
        // The same card is held once, and another row of the same owner, or the same row of another owner, is another card.
        book.look("kanban", "a", now, Some(card(1, 4)));
        book.look("kanban", "a", now, Some(card(1, 5)));
        book.look("kanban", "a", now, Some(card(2, 4)));
        let told = book.answered(ask.expect("asked").id, Ok(a_drawing()));
        assert_eq!(told.len(), 3, "the three cards that wait are told");
        // A card that looks at a block that is drawn is kept too: it is the one that has to be measured again when the plugin goes.
        book.look("kanban", "a", now, Some(card(3, 9)));
        let gone = book.set_langs(Vec::new());
        assert_eq!(gone.len(), 4, "every card that showed the drawing is told, whenever it was built");
        assert!(book.set_langs(Vec::new()).is_empty(), "and once");
    }

    #[test]
    fn a_block_that_failed_is_asked_again_when_the_plugins_that_draw_are_not_the_same_and_one_that_is_drawn_is_not() {
        let mut book = book();
        let now = Instant::now();
        let (_, bad) = book.look("kanban", "bad", now, Some(card(1, 1))).expect("declared");
        let (_, good) = book.look("kanban", "good", now, None).expect("declared");
        book.answered(bad.expect("asked").id, Err("it fell".into()));
        book.answered(good.expect("asked").id, Ok(a_drawing()));
        // The same plugins again, whatever else of the list changed: nothing is asked again.
        assert!(book.set_langs(vec![provider("kanban", "boards")]).is_empty());
        assert!(matches!(book.look("kanban", "bad", now, None), Some((Look::Failed(Why::Plugin), None))));
        // Another plugin draws more than before: what could not be drawn is asked again, and the cards that showed it are told.
        let told = book.set_langs(vec![provider("kanban", "boards"), provider("metrics", "numbers")]);
        assert_eq!(told.len(), 1, "the card of the block that failed is to be drawn again");
        assert!(matches!(book.look("kanban", "good", now, None), Some((Look::Drawn(_), None))));
        assert!(matches!(book.look("kanban", "bad", now, None), Some((Look::Waiting, Some(_)))), "the one that failed is asked once more");
    }
}
