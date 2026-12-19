//! The web views of the HTML visuals of a window (see `html`): which of them are alive, what each has told, and how a card puts its view in the window.
//!
//! A card (`body`) draws a place as tall as its page said it is, and the web view is no part of that drawing: it is a native view that the window lays over the place (`Host::place`,
//! asked from the prepaint of the card's canvas), under what the window lays over its panes (menus, sheets). A card that was not drawn in a frame (scrolled out, another tab in front,
//! its source chosen) puts nothing, and the window's sentinel (`sentinel`) hides every view that nobody put in the frame. What a view tells comes back as events in a queue that the
//! window reads when it is woken (`pump`), so that no window code runs inside a call of the system. The book keeps what each visual is, and the row of a card is measured again when
//! its height or its words changed.
//!
//! Nothing that changes the window's state is done while a frame is being prepared: a view is made after the frame (`Window::defer`), and a card that is told it failed is measured
//! again after it too, for the list is in the middle of its own measuring while a card prepares.
//!
//! The book is a thread-local, as the previews of the other visuals are. It has one host for each window, made when the first card of the window puts its view (`host_for`), or the
//! reason there is none: a build or a window that cannot hold a native view shows the source of every visual.

use super::html::{self, Change, Event, Live};
use super::*;
use crate::theme::Appearance;
use futures::StreamExt as _;
use gpui_kit::{Bounds, Pixels, canvas};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// What names a visual: the Thread that shows it, the part of the Thread that it is, and the page (the source and the colours: `Page::key`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    pub(crate) view: u64,
    pub(crate) card: usize,
    pub(crate) page: u64,
}

impl Key {
    pub(crate) fn of(view: &WeakEntity<ChatView>, card: usize, page: &html::Page) -> Key {
        Key { view: view.entity_id().as_u64(), card, page: page.key }
    }
}

/// What a card of a page that is shown live holds: which visual it is and the page that its view is given.
#[derive(Clone)]
pub(crate) struct Card {
    pub(crate) key: Key,
    pub(crate) page: Arc<html::Page>,
}

/// The preview of a block whose language is `visual`: the page, or why there is none (it is empty, it is too large, this window has no web view, it was stopped).
pub(super) fn preview(code: &str, theme: Theme, id: usize, view: &WeakEntity<ChatView>) -> Preview {
    let page = match html::Page::of(code, &colors_of(theme), matches!(theme.appearance, Appearance::Dark)) {
        Ok(page) => page,
        Err(unfit) => return Preview::Off(unfit.words()),
    };
    if !available() {
        return Preview::Off(tr!("This window cannot show a web view").to_string());
    }
    let key = Key::of(view, id, &page);
    if let Some(stop) = stopped(key) {
        return Preview::Off(stop.words());
    }
    Preview::Html(Arc::new(Card { key, page: Arc::new(page) }))
}

/// How many events wait to be read at most: a page that is loud cannot make the queue grow without end. The oldest goes, and what matters is told again by the next beat.
const QUEUE_MOST: usize = 512;

/// What the views of a window have told and nobody has read yet, and the wake that tells the window to read it. A call of the system only puts an event here.
pub(crate) struct Queue {
    items: Mutex<VecDeque<(Key, Event)>>,
    wake: futures::channel::mpsc::UnboundedSender<()>,
}

impl Queue {
    pub(crate) fn new(wake: futures::channel::mpsc::UnboundedSender<()>) -> Arc<Queue> {
        Arc::new(Queue { items: Mutex::new(VecDeque::new()), wake })
    }

    pub(crate) fn push(&self, key: Key, event: Event) {
        if let Ok(mut items) = self.items.lock() {
            if items.len() >= QUEUE_MOST {
                items.pop_front();
            }
            items.push_back((key, event));
        }
        let _ = self.wake.unbounded_send(());
    }

    pub(crate) fn take(&self) -> Vec<(Key, Event)> {
        self.items.lock().map(|mut items| items.drain(..).collect()).unwrap_or_default()
    }
}

/// What a system's web view is asked to do, for the visuals of one window. One view for each visual, each in a place of the window that its card drew.
pub(crate) trait Host {
    /// Makes the view of `key` with its own place in the window and begins to load `page`, or says why it cannot.
    fn open(&self, window: &Window, key: Key, page: &html::Page) -> Result<(), String>;
    /// Puts the view of `key` in the window: `body` is where the card's place is, `visible` the part of it that is not cut off by the edge of the list. Asked once for each frame that
    /// draws the card, from its prepaint, which is where the window's composition learns what is under a menu and what is over it.
    fn place(&self, window: &Window, key: Key, body: Bounds<Pixels>, visible: Bounds<Pixels>);
    /// Hides every view that `place` was not asked for since the last time, and lets go of those that were closed.
    fn settle(&self, window: &Window);
    /// The view of `key` is let go of (at the next `settle` at the latest), and the process that drew it is ended with it: letting go of a view does not end a page that spins, and a view
    /// that is let go of is one that nobody is looking at.
    fn close(&self, key: Key);
    /// What the views told since the last time.
    fn take(&self) -> Vec<(Key, Event)>;
    /// Runs `source` in the view of `key`, in the world of its own that the page's scripts cannot see or answer (the watch's); nothing where there is no such view.
    fn script(&self, key: Key, source: &str);
    /// Asks the view of `key` for a picture of `rect` (the corner, then the size, in points of the view from its top left corner). It comes back as `Event::Shot`: a PNG, or nothing where the view
    /// could not make one.
    fn snapshot(&self, key: Key, rect: [f64; 4]);
}

/// What the book knows of one visual.
struct Entry {
    live: Live,
    watchers: Vec<fence::Watcher>,
    window: u64,
    /// The view was made and is not let go of.
    opened: bool,
    /// A view is being made (after the frame that asked for it).
    opening: bool,
    /// The card put its view in the window in the last frame that drew the window.
    visible: bool,
    /// When the card last put its view, for choosing which hidden view is let go of first.
    seen: Instant,
    /// A comment on an element of this page is being made (`comment`).
    pick: Option<Picking>,
}

/// What a visual is doing for a comment on one of its elements: its page is pointed at, and the picture of what was pointed at is waited for.
pub(crate) struct Picking {
    /// The word that the pick script puts in each of its messages (`native::pick`): a message without it is none of this pick's.
    pub(crate) nonce: String,
    /// The Thread whose draft takes what is picked.
    pub(crate) view: WeakEntity<ChatView>,
    /// The script is on in the page. It ends by itself at the click of a person who does not hold Shift.
    pub(crate) pointing: bool,
    /// What was picked is being made into a picture, and has not been: the page's fields that could hold a secret are hidden from the click until the picture came or the pick ended, and
    /// whatever ends the pick in between gives them back.
    pub(crate) shooting: bool,
    /// The part of the page to take the picture of, kept while the page has not yet said that it hid what must not be in it: the picture is asked for when it has said so (`comment`), and a
    /// page that could not say so gets none.
    pub(crate) masking: Option<[f64; 4]>,
    /// Where the page said the element stood when it was clicked: the part that the picture is of is the box that it had there, and it is the element's only where the page is laid out as it was.
    /// The page says where the element is again when it answers about its fields, and the two are told apart there (`comment`).
    pub(crate) clicked: Option<crate::browser::native::pick::Seen>,
    /// How tall the page had said that it is when the element was clicked, and again when the picture was asked for: what a page that says nothing of the element is told by, and what the picture
    /// is told by when it comes. A page that is another height by then has moved under the part that was taken.
    pub(crate) height: Option<f32>,
}

#[derive(Default)]
struct Book {
    entries: HashMap<Key, Entry>,
    /// The host of each window, by the window's number, or why it has none.
    hosts: HashMap<u64, Result<Rc<dyn Host>, String>>,
    /// The visuals whose view was put in the window in the frame that is being made.
    placed_now: HashSet<Key>,
}

thread_local! {
    static BOOK: RefCell<Book> = RefCell::new(Book::default());
}

/// How many entries the book keeps: the ones that are not alive and not on the screen go first.
const ENTRIES_MOST: usize = 200;

/// The book is emptied (a test's end).
#[cfg(test)]
fn forget_everything() {
    BOOK.with(|book| *book.borrow_mut() = Book::default());
}

/// Every visual the book knows (for a test that does not hold the key of one that was never made).
#[cfg(test)]
pub(crate) fn keys() -> Vec<Key> {
    BOOK.with(|book| book.borrow().entries.keys().copied().collect())
}

/// Whether a visual can be drawn live in this build: a host of a test, or the system's, which only a build that can lay a native view over the window has.
pub(super) fn available() -> bool {
    #[cfg(test)]
    {
        if seam::host().is_some() {
            return true;
        }
    }
    system_available()
}

fn system_available() -> bool {
    crate::browser::native::caps().composition
}

/// What a visual is now: what the book has of it, or a visual that has just been made.
pub(crate) fn peek(key: Key) -> Live {
    BOOK.with(|book| book.borrow().entries.get(&key).map(|entry| entry.live.clone())).unwrap_or_else(|| Live::begin(Instant::now()))
}

/// Why a visual is stopped, when it is.
pub(crate) fn stopped(key: Key) -> Option<html::Stop> {
    peek(key).stopped().cloned()
}

/// A chat that shows a card is told when the card's height or words change.
fn watch(key: Key, watcher: fence::Watcher, window: Option<u64>) {
    BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let entry = book.entries.entry(key).or_insert_with(|| Entry {
            live: Live::begin(Instant::now()),
            watchers: Vec::new(),
            window: window.unwrap_or(0),
            opened: false,
            opening: false,
            visible: false,
            seen: Instant::now(),
            pick: None,
        });
        if !entry.watchers.iter().any(|held| held.same(&watcher)) {
            entry.watchers.push(watcher);
        }
    });
}

/// The height of the line that says what was refused, in points.
const LINE: f32 = 24.0;

/// The card's body for a page that is shown live: a place as tall as the page said it is, and under it the line that says what was refused, when anything was. `chat-visual-page-N`
/// is the place and `chat-visual-refused-N` the line.
pub(super) fn body(card: &Card, id: usize, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let (key, page) = (card.key, card.page.clone());
    watch(key, slot::chat_watcher(view, row_of_part(id)), None);
    let live = peek(key);
    let line = html::refused_line(live.refused());
    let tip = live.last.map(|why| format!("{}: {}", tr!("Last"), why.words()));
    let dim = dim(theme);
    let place = canvas(move |bounds, window, cx| put(key, &page, bounds, window, cx), |_, _, _, _| {}).absolute().size_full();
    if line.is_none() {
        forget_named(&format!("chat-visual-refused-{id}"));
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(named(div().w_full().h(px(live.height)).relative().child(place), move || format!("chat-visual-page-{id}")))
        .children(line.map(|text| {
            named(
                div()
                    .id(("visual-refused", id))
                    .w_full()
                    .h(px(LINE))
                    .flex_none()
                    .px(px(S3))
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(theme.outline_of(block_ground(theme)))
                    .text_size(px(THREAD_META))
                    .text_color(dim)
                    .when_some(tip, |this, tip| this.tooltip(widgets::tip_rows_of(vec![(SharedString::from(tip), None)], None, theme)))
                    .child(SharedString::from(text)),
                move || format!("chat-visual-refused-{id}"),
            )
        }))
        .into_any_element()
}

/// The prepaint of a card's place: the view is put in the window over it, or made after this frame when it was not made yet.
fn put(key: Key, page: &Arc<html::Page>, body: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    // While a pane or a tab is carried the view stands aside: the drop places are drawn in the window and the pointer is the window's.
    if cx.has_active_drag() {
        return;
    }
    let visible = body.intersect(&window.content_mask().bounds);
    if visible.size.width <= px(2.0) || visible.size.height <= px(2.0) {
        return;
    }
    let id = window.window_handle().window_id().as_u64();
    let host = host_for(window, cx);
    let now = Instant::now();
    let make = BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let entry = book.entries.get_mut(&key)?;
        entry.window = id;
        if !entry.visible {
            entry.live.shown_again(now);
        }
        entry.visible = true;
        entry.seen = now;
        let (opened, stopped) = (entry.opened, entry.live.stopped().is_some());
        let ask = !opened && !entry.opening && !stopped;
        if ask {
            entry.opening = true;
        }
        book.placed_now.insert(key);
        Some((opened, ask))
    });
    let Some((opened, ask)) = make else { return };
    match host {
        Ok(host) => {
            if opened {
                host.place(window, key, body, visible);
            }
            if ask {
                let page = page.clone();
                window.defer(cx, move |window, cx| open(host, key, &page, window, cx));
            }
        }
        Err(why) => {
            if ask {
                window.defer(cx, move |window, cx| failed(key, why, window, cx));
            }
        }
    }
}

/// What a window that is asked for another view has to give it.
enum Room {
    /// It has fewer than the most it keeps.
    Free,
    /// It has the most, and the view of this visual is the one that is put away longest ago (hidden): it goes.
    Evict(Key),
    /// It has the most and every one of them is on the screen: the card waits (its place stays empty) and asks again with the next frame.
    None,
}

/// The view of a card is made, after the frame that asked for it, and a frame follows that puts it.
fn open(host: Rc<dyn Host>, key: Key, page: &html::Page, window: &mut Window, cx: &mut App) {
    let room = BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let id = book.entries.get(&key).map_or(0, |entry| entry.window);
        let alive = book.entries.values().filter(|entry| entry.window == id && entry.opened).count();
        if alive < html::MOST_LIVE {
            return Room::Free;
        }
        let oldest = book.entries.iter().filter(|(_, entry)| entry.window == id && entry.opened && !entry.visible).min_by_key(|(_, entry)| entry.seen).map(|(held, _)| *held);
        match oldest {
            Some(oldest) => {
                if let Some(entry) = book.entries.get_mut(&oldest) {
                    entry.opened = false;
                    entry.pick = None;
                }
                Room::Evict(oldest)
            }
            None => {
                if let Some(entry) = book.entries.get_mut(&key) {
                    entry.opening = false;
                }
                Room::None
            }
        }
    });
    match room {
        Room::Free => {}
        Room::Evict(oldest) => host.close(oldest),
        Room::None => return,
    }
    match host.open(window, key, page) {
        Ok(()) => {
            BOOK.with(|book| {
                if let Some(entry) = book.borrow_mut().entries.get_mut(&key) {
                    entry.opening = false;
                    entry.opened = true;
                    entry.live.reopen(Instant::now());
                }
            });
            window.refresh();
        }
        Err(why) => failed(key, why, window, cx),
    }
}

/// A visual could not be shown: it is stopped with the reason, and its card measures its row again and says it.
fn failed(key: Key, why: String, window: &mut Window, cx: &mut App) {
    let measure = BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let entry = book.entries.get_mut(&key)?;
        entry.opening = false;
        entry.live.hear(Event::Failed(why), Instant::now());
        Some(entry.watchers.clone())
    });
    fence::remeasure(measure.unwrap_or_default(), cx);
    window.refresh();
}

/// The host of a window: the one that was made for it, or made now, or why there is none.
fn host_for(window: &Window, cx: &mut App) -> Result<Rc<dyn Host>, String> {
    let id = window.window_handle().window_id().as_u64();
    if let Some(found) = BOOK.with(|book| book.borrow().hosts.get(&id).cloned()) {
        return found;
    }
    let made = make_host(window, id, cx);
    BOOK.with(|book| book.borrow_mut().hosts.insert(id, made.clone()));
    made
}

fn make_host(window: &Window, id: u64, cx: &mut App) -> Result<Rc<dyn Host>, String> {
    #[cfg(test)]
    {
        if let Some(host) = seam::host() {
            let _ = (window, id, &cx);
            return Ok(host);
        }
    }
    make_system_host(window, id, cx)
}

fn make_system_host(window: &Window, id: u64, cx: &mut App) -> Result<Rc<dyn Host>, String> {
    let (wake, mut woken) = futures::channel::mpsc::unbounded::<()>();
    let queue = Queue::new(wake);
    let host: Rc<dyn Host> = Rc::new(super::web_view::Views::new(window, queue)?);
    // The reader: what the views told is read when they wake the window.
    cx.spawn(async move |cx| {
        while woken.next().await.is_some() {
            cx.update(|cx| pump(id, cx));
        }
    })
    .detach();
    // The watch: a page that is on the screen and has said nothing for as long as it may is stopped.
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(html::BEAT * 2).await;
            if !cx.update(|cx| tick(id, Instant::now(), cx)) {
                break;
            }
        }
    })
    .detach();
    Ok(host)
}

/// The host of a window that has one, when it has.
fn live_host(window: u64) -> Option<Rc<dyn Host>> {
    BOOK.with(|book| match book.borrow().hosts.get(&window) {
        Some(Ok(host)) => Some(host.clone()),
        _ => None,
    })
}

/// What the views of a window told is read: each visual hears it, a card whose height changed is measured again, one whose words changed is drawn again, and a visual that
/// stopped has its view let go of.
pub(crate) fn pump(window: u64, cx: &mut App) {
    let Some(host) = live_host(window) else { return };
    let heard = host.take();
    if !heard.is_empty() {
        hear(window, &host, heard, Instant::now(), cx);
    }
}

fn hear(window: u64, host: &Rc<dyn Host>, heard: Vec<(Key, Event)>, now: Instant, cx: &mut App) {
    let (mut measure, mut redraw, mut close, mut picks) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    BOOK.with(|book| {
        let mut book = book.borrow_mut();
        for (key, event) in heard {
            let Some(entry) = book.entries.get_mut(&key) else { continue };
            // What a pick said, and the picture of what it picked, are read after the book is let go of: they reach into a Thread's draft.
            if matches!(event, Event::Picked(_) | Event::Shot(_)) {
                picks.push((key, event));
                continue;
            }
            match entry.live.hear(event, now) {
                Change::Nothing => {}
                Change::Drawn => redraw.extend(entry.watchers.iter().cloned()),
                Change::Height => measure.extend(entry.watchers.iter().cloned()),
            }
            if entry.opened && entry.live.stopped().is_some() {
                entry.opened = false;
                entry.pick = None;
                close.push(key);
            }
        }
    });
    for key in close {
        host.close(key);
    }
    fence::remeasure(measure, cx);
    fence::redraw(redraw, cx);
    for (key, event) in picks {
        super::comment::heard(window, key, event, cx);
    }
}

// ---- a comment on an element -------------------------------------------------------------------------------------------------

/// Starts a pick in the visual `key` for the Thread `view`: `script` is run in the world of the page's view that its own scripts cannot see, and from then on what the script says is read (`heard`).
/// False where the visual has no view in this window now, or one that is stopped, or already has a pick.
pub(crate) fn begin_pick(window: u64, key: Key, view: WeakEntity<ChatView>, nonce: String, script: &str) -> bool {
    let Some(host) = live_host(window) else { return false };
    let begun = BOOK.with(|book| match book.borrow_mut().entries.get_mut(&key) {
        Some(entry) if entry.opened && entry.window == window && entry.live.stopped().is_none() && entry.pick.is_none() => {
            entry.pick = Some(Picking { nonce, view, pointing: true, shooting: false, masking: None, clicked: None, height: None });
            true
        }
        _ => false,
    });
    if begun {
        host.script(key, script);
    }
    begun
}

/// Whether a pick is on in the visual (its card's pill is lit): the page is pointed at, or the picture of what was picked is waited for.
pub(crate) fn picking(key: Key) -> bool {
    BOOK.with(|book| book.borrow().entries.get(&key).is_some_and(|entry| entry.pick.is_some()))
}

/// How tall the page of a visual last said that it is, in points as the card holds it (`html::height_of`); none where the book does not know the visual. It is read apart from `with_pick`, which
/// has the book borrowed.
pub(crate) fn page_height(key: Key) -> Option<f32> {
    BOOK.with(|book| book.borrow().entries.get(&key).map(|entry| entry.live.height))
}

/// Reads or changes what the pick of a visual holds; none where it has no pick.
pub(crate) fn with_pick<R>(key: Key, then: impl FnOnce(&mut Picking) -> R) -> Option<R> {
    BOOK.with(|book| book.borrow_mut().entries.get_mut(&key).and_then(|entry| entry.pick.as_mut()).map(then))
}

/// Ends the pick of a visual: its page is told to stop pointing, and a picture that comes after is not kept. A page whose fields were hidden for a picture that did not come gets them back.
/// Whether there was a pick.
pub(crate) fn end_pick(window: u64, key: Key) -> bool {
    let ended = BOOK.with(|book| book.borrow_mut().entries.get_mut(&key).and_then(|entry| entry.pick.take()));
    let Some(pick) = ended else { return false };
    if let Some(host) = live_host(window) {
        if pick.shooting {
            host.script(key, crate::browser::native::pick::SHOT_UNMASK);
        }
        host.script(key, crate::browser::native::pick::STOP);
    }
    true
}

/// Runs a script in a visual's view (`comment` asks). False where the window has no host, which ran nothing.
pub(crate) fn script_in(window: u64, key: Key, source: &str) -> bool {
    let Some(host) = live_host(window) else { return false };
    host.script(key, source);
    true
}

/// Asks a visual's view for a picture of `rect` (`comment` asks); false where the window has no host.
pub(crate) fn shoot(window: u64, key: Key, rect: [f64; 4]) -> bool {
    let Some(host) = live_host(window) else { return false };
    host.snapshot(key, rect);
    true
}

/// The silence of the pages that are on the screen is looked at: a page that has said nothing for as long as it may is stopped, its view is let go of and its card says so. A
/// page that is put away is not asked, and has its time again when it is shown. False when the window has no host any more, which ends the watch.
pub(crate) fn tick(window: u64, now: Instant, cx: &mut App) -> bool {
    // A window that was closed takes its views with it: the host is let go of, and with it every view and the process that drew it.
    if !cx.windows().iter().any(|handle| handle.window_id().as_u64() == window) {
        forget_window(window);
        return false;
    }
    let Some(host) = live_host(window) else { return false };
    let (mut measure, mut close) = (Vec::new(), Vec::new());
    BOOK.with(|book| {
        for (key, entry) in book.borrow_mut().entries.iter_mut().filter(|(_, entry)| entry.window == window && entry.opened) {
            if !entry.visible {
                // A page that is out of sight is not asked, but it is not kept for ever: one that spins burns a core where nobody looks. After `HIDDEN_FOR` its view is let go of, with its
                // process, and the card makes it again when it is shown.
                if now.saturating_duration_since(entry.seen) > html::HIDDEN_FOR {
                    entry.opened = false;
                    entry.pick = None;
                    close.push(*key);
                } else {
                    entry.live.shown_again(now);
                }
            } else if entry.live.check(now) {
                entry.opened = false;
                entry.pick = None;
                close.push(*key);
                measure.extend(entry.watchers.iter().cloned());
            }
        }
    });
    for key in close {
        host.close(key);
    }
    fence::remeasure(measure, cx);
    true
}

/// What the book knew of a window that is gone, and its host.
fn forget_window(window: u64) {
    let host = BOOK.with(|book| {
        let mut book = book.borrow_mut();
        book.entries.retain(|_, entry| entry.window != window);
        book.hosts.remove(&window)
    });
    // The host is dropped after the book is let go of: dropping it lets go of its views, and none of that asks the book.
    drop(host);
}

/// The last child of the window: in a frame it hides the view of every visual whose card was not drawn (it is scrolled out, another tab is in front, the pane is closed, the card shows
/// its source), and lets go of the views that were closed.
pub(crate) fn sentinel() -> AnyElement {
    canvas(|_, window, _| settle(window), |_, _, _, _| {}).absolute().w(px(0.0)).h(px(0.0)).into_any_element()
}

pub(crate) fn settle(window: &mut Window) {
    let id = window.window_handle().window_id().as_u64();
    let Some(host) = live_host(id) else { return };
    let mut stale = Vec::new();
    BOOK.with(|book| {
        let mut book = book.borrow_mut();
        let Book { entries, placed_now, .. } = &mut *book;
        for (key, entry) in entries.iter_mut().filter(|(_, entry)| entry.window == id) {
            entry.visible = placed_now.contains(key);
            // A pick is of the page that is on the screen: a card that was scrolled away, or replaced by another page, ends it.
            if !entry.visible && let Some(pick) = entry.pick.take() {
                stale.push((*key, pick.shooting));
            }
        }
        placed_now.retain(|key| entries.get(key).is_none_or(|entry| entry.window != id));
        if entries.len() > ENTRIES_MOST {
            let mut idle: Vec<(Key, Instant)> = entries.iter().filter(|(_, entry)| !entry.opened && !entry.opening && !entry.visible).map(|(key, entry)| (*key, entry.seen)).collect();
            idle.sort_by_key(|(_, seen)| *seen);
            for (key, _) in idle.into_iter().take(entries.len() - ENTRIES_MOST) {
                entries.remove(&key);
            }
        }
    });
    for (key, hidden) in stale {
        // The page stays in its view, hidden, and shows again when its card does: what was hidden in it for a picture is given back with the end of the pick.
        if hidden {
            host.script(key, crate::browser::native::pick::SHOT_UNMASK);
        }
        host.script(key, crate::browser::native::pick::STOP);
    }
    host.settle(window);
}

/// What a window test puts in the place of the system's web view: a host of its own, which the cards put their views in.
#[cfg(test)]
pub(crate) mod seam {
    use super::{Bounds, Event, Host, Key, Pixels, Window, html};
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::rc::Rc;

    thread_local! {
        // A window is one thread, so one host for each test (a `static` of handles would be read by the test that runs next).
        static HOST: RefCell<Option<Rc<dyn Host>>> = const { RefCell::new(None) };
    }

    pub(crate) fn host() -> Option<Rc<dyn Host>> {
        HOST.with(|host| host.borrow().clone())
    }

    /// Lets go of the host, and of what the book knew of the windows, when the test is over.
    pub(crate) struct Standing;

    impl Drop for Standing {
        fn drop(&mut self) {
            HOST.with(|host| *host.borrow_mut() = None);
            super::forget_everything();
        }
    }

    pub(crate) fn install(host: Rc<dyn Host>) -> Standing {
        HOST.with(|slot| *slot.borrow_mut() = Some(host));
        Standing
    }

    /// Where a visual was put: the card's place and the part of it that is not cut off.
    pub(crate) type Put = (Bounds<Pixels>, Bounds<Pixels>);

    /// A host that stands in for the system's web view in a test: it keeps what it was asked, and says what the test makes it say.
    #[derive(Default)]
    pub(crate) struct Stub {
        pub(crate) opened: RefCell<Vec<Key>>,
        pub(crate) closed: RefCell<Vec<Key>>,
        /// Where each visual was last put.
        pub(crate) placed: RefCell<HashMap<Key, Put>>,
        pub(crate) settled: Cell<usize>,
        /// How many times a visual was put in the window, in all.
        pub(crate) places: Cell<usize>,
        /// What the views said and nobody has read.
        pub(crate) said: RefCell<Vec<(Key, Event)>>,
        /// Why the next `open` fails, when a test wants it to.
        pub(crate) refuse_open: RefCell<Option<String>>,
        /// What was run in a view's own world, and what was asked of a view for a picture.
        pub(crate) scripts: RefCell<Vec<(Key, String)>>,
        pub(crate) shots: RefCell<Vec<(Key, [f64; 4])>>,
    }

    impl Host for Stub {
        fn open(&self, _window: &Window, key: Key, _page: &html::Page) -> Result<(), String> {
            if let Some(why) = self.refuse_open.borrow_mut().take() {
                return Err(why);
            }
            self.opened.borrow_mut().push(key);
            Ok(())
        }

        fn place(&self, _window: &Window, key: Key, body: Bounds<Pixels>, visible: Bounds<Pixels>) {
            self.places.set(self.places.get() + 1);
            self.placed.borrow_mut().insert(key, (body, visible));
        }

        fn settle(&self, _window: &Window) {
            self.settled.set(self.settled.get() + 1);
        }

        fn close(&self, key: Key) {
            self.closed.borrow_mut().push(key);
            self.placed.borrow_mut().remove(&key);
        }

        fn take(&self) -> Vec<(Key, Event)> {
            self.said.borrow_mut().drain(..).collect()
        }

        fn script(&self, key: Key, source: &str) {
            self.scripts.borrow_mut().push((key, source.to_string()));
        }

        fn snapshot(&self, key: Key, rect: [f64; 4]) {
            self.shots.borrow_mut().push((key, rect));
        }
    }
}
