//! The window's side of the conversation with the session server: one socket,
//! a thread that reads it and feeds what arrives into the terminals, and a
//! thread that writes to it.
//!
//! The conversation can break while the server carries on: a window that
//! stopped listening for too long is hung up on, and a socket is only a
//! socket. The window then goes looking for the server again, and when it
//! finds the one it knew, asks for every screen anew and goes on as if
//! nothing had happened.

use crate::osc::{self, Heard, Notice, Scanner};
use crate::theme::TermPalette;
use crate::wire::{self, Elsewhere, Outgoing, PaneInfo, PaneStatus, Reply, Request, Spawn};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Write as _};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct GridSize {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

/// What reaches a terminal from outside the UI thread.
pub enum Incoming {
    /// Something the terminal's own parser noticed: a title, a bell.
    Pty(PtyEvent),
    /// A program asked for a notification of its own.
    Notice(Notice),
    /// What `cursio acp` says of its conversation, for a window that shows it
    /// in its own way: JSON (see `chat`).
    Chat(String),
    /// What is in the foreground of the pane now, and what an agent there
    /// last said about itself.
    Info {
        process: String,
        cwd: Option<String>,
        status: Option<PaneStatus>,
    },
    /// The Ask dialog the program has open over the Tern Surface Protocol, or that it has none now.
    Ask(Option<crate::tsp::Ask>),
    Exited(i32),
    /// The server said something went wrong.
    Problem(String),
    /// The conversation with the server broke; the window is trying to pick
    /// it up again.
    Reconnecting,
    /// It was picked up, and the pane's screen has been asked for anew.
    Reconnected,
    /// The conversation with the server is over.
    Lost,
    /// A synchronized update is holding output back until this time.
    SyncUntil(Instant),
}

/// What the window is told that is about no pane it shows.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// A pane that no window asked for is running: the command line started
    /// it, or it was started while the window could not hear.
    Appeared(Box<PaneInfo>),
    /// A pane was given a name, or lost it.
    Named { pane: u32, name: Option<String> },
    /// A pane was closed from somewhere else.
    Gone(u32),
    /// The agents that run outside Cursio, all of them as they are now.
    Elsewhere(Vec<Elsewhere>),
}

/// Hands the terminal's events over to the UI thread. Redraw requests are
/// collapsed: a program that prints a lot produces thousands of them a
/// second, and one pending is enough.
#[derive(Clone)]
pub struct Proxy {
    tx: UnboundedSender<Incoming>,
    wake_pending: Arc<AtomicBool>,
}

impl Proxy {
    pub fn new(tx: UnboundedSender<Incoming>, wake_pending: Arc<AtomicBool>) -> Proxy {
        Proxy { tx, wake_pending }
    }

    pub fn send(&self, incoming: Incoming) {
        let _ = self.tx.unbounded_send(incoming);
    }

    fn wake(&self) {
        if !self.wake_pending.swap(true, Ordering::AcqRel) {
            self.send(Incoming::Pty(PtyEvent::Wakeup));
        }
    }
}

impl EventListener for Proxy {
    fn send_event(&self, event: PtyEvent) {
        if matches!(event, PtyEvent::Wakeup) {
            self.wake();
        } else {
            self.send(Incoming::Pty(event));
        }
    }
}

/// Where a pane's output goes: the terminal that shows it.
pub struct Sink {
    pub term: Arc<FairMutex<Term<Proxy>>>,
    proxy: Proxy,
    parser: Mutex<Processor<StdSyncHandler>>,
    /// Picks the requests for notifications out of the output.
    scanner: Mutex<Scanner>,
    /// Finds where the prompts end, to mark them (see `osc::advance`).
    taps: Mutex<osc::Taps>,
}

impl Sink {
    pub fn new(term: Arc<FairMutex<Term<Proxy>>>, proxy: Proxy) -> Arc<Sink> {
        Arc::new(Sink {
            term,
            proxy,
            parser: Mutex::new(Processor::new()),
            scanner: Mutex::new(Scanner::with_limit(osc::REPORT_LIMIT)),
            taps: Mutex::new(osc::Taps::default()),
        })
    }

    /// Parses what a program printed into the terminal.
    pub fn feed(&self, bytes: &[u8]) {
        let mut parser = lock(&self.parser);
        {
            let mut term = self.term.lock();
            // What a program asks is answered by the server, which is always there.
            osc::advance(&mut parser, &mut term, &mut lock(&self.taps), None, bytes);
        }
        let held = parser.sync_bytes_count();
        if let Some(until) = parser.sync_timeout().sync_timeout() { self.proxy.send(Incoming::SyncUntil(until)) }
        // Output held back by a synchronized update is not worth a redraw yet.
        if held < bytes.len() {
            self.proxy.wake();
        }
        for heard in lock(&self.scanner).hear(bytes) {
            match heard {
                Heard::Notice(notice) => self.proxy.send(Incoming::Notice(notice)),
                Heard::Chat(json) => self.proxy.send(Incoming::Chat(json)),
                // What an agent reports is the server's to hear.
                Heard::Report(_) => {}
            }
        }
    }

    /// Replaces what the terminal shows with the server's picture of it.
    fn restore(&self, cols: u16, rows: u16, bytes: &[u8]) {
        let mut parser = lock(&self.parser);
        *parser = Processor::new();
        *lock(&self.taps) = osc::Taps::default();
        {
            let mut term = self.term.lock();
            let (cols, rows) = (cols as usize, rows as usize);
            if term.columns() != cols || term.screen_lines() != rows {
                term.resize(GridSize { cols, rows });
            }
            parser.advance(&mut *term, bytes);
        }
        self.proxy.wake();
    }

    /// Ends a synchronized update whose end never came.
    pub fn expire_sync(&self) {
        let mut parser = lock(&self.parser);
        let due = parser
            .sync_timeout()
            .sync_timeout()
            .is_some_and(|until| until <= Instant::now());
        if due {
            let mut term = self.term.lock();
            parser.stop_sync(&mut *term);
            drop(term);
            self.proxy.wake();
        }
    }
}

/// How a window gets a connection to a server.
pub type Connector = Arc<dyn Fn() -> std::io::Result<UnixStream> + Send + Sync>;

/// How long a window keeps looking for its server before it concludes that
/// the server is gone. A server that is up answers at once; this is for one
/// that is busy.
const GIVE_UP: Duration = Duration::from_secs(4);
/// The same for a computer across the network, which may be asleep, or
/// moving from one network to another.
const GIVE_UP_REMOTE: Duration = Duration::from_secs(60);

/// How long a server has to answer a greeting.
const GREETING: Duration = Duration::from_secs(3);
const GREETING_REMOTE: Duration = Duration::from_secs(20);

/// How a window finds its server again after the conversation broke.
#[derive(Clone)]
pub struct Reach {
    /// The server that is running, if there is one.
    pub existing: Connector,
    /// That one, or a new one when there is none: for when a pane is wanted.
    pub start: Connector,
    /// How long to look before concluding that the server is gone.
    pub give_up: Duration,
    /// How long a server found has to answer the greeting.
    pub greeting: Duration,
}

/// What is to happen to a message that is sent while the conversation is down.
enum Fate {
    /// Nobody would want it any more by the time it could be said: typing,
    /// a size, a request for a screen (those are all asked for again).
    Drop,
    /// Said as soon as the conversation is back.
    Keep,
    /// Said as soon as the conversation is back: it starts this pane.
    Start(u32),
}

/// A message that waited for the conversation to come back.
struct Waiting {
    frame: Vec<u8>,
    starts: Option<u32>,
}

/// The most that is kept for a conversation that is down.
const WAITING: usize = 64;

enum Link {
    /// Talking: what is sent goes to the thread that writes.
    Up(mpsc::Sender<Vec<u8>>),
    /// Broken, and being picked up again.
    Mending(Vec<Waiting>),
    /// The server is gone.
    Down,
}

struct Shared {
    link: Mutex<Link>,
    sinks: Mutex<HashMap<u32, Arc<Sink>>>,
    server_id: AtomicU64,
    panes: Vec<PaneInfo>,
    next_pane: AtomicU32,
    persistent: bool,
    /// How to find the server again; a window with a server of its own has
    /// nothing to look for.
    reach: Option<Reach>,
    /// The window's colours, to say again to a server that was found again.
    palette: Mutex<Option<Vec<[u8; 3]>>>,
    /// The socket in use, to be cut by a test.
    stream: Mutex<Option<UnixStream>>,
    /// The window let go of this server: it is not to be looked for.
    closed: AtomicBool,
    /// Where the news that is about no pane in particular is sent, once
    /// something listens.
    news: Mutex<Option<UnboundedSender<News>>>,
    /// The agents outside Cursio, as the server last said they are: said again to what starts listening late.
    elsewhere: Mutex<Vec<Elsewhere>>,
}

/// A connection that has been greeted.
struct Open {
    reader: BufReader<UnixStream>,
    writer: mpsc::Sender<Vec<u8>>,
    stream: UnixStream,
    server_id: u64,
    panes: Vec<PaneInfo>,
}

/// Says hello and waits for the welcome, and starts the thread that writes.
fn greet(stream: UnixStream, wait: Duration) -> std::io::Result<Open> {
    // A server that does not answer is not one to wait for.
    stream.set_read_timeout(Some(wait))?;
    let mut write_half = stream.try_clone()?;
    let kept = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    // A window wants to hear of the agents outside Cursio, whatever its setting says of showing them: it hides them
    // when it is turned off, and shows them at once when it is turned on.
    write_half.write_all(&wire::control(&Request::Hello {
        version: wire::VERSION,
        outside: true,
    }))?;
    let (server_id, panes) = match wire::read_raw(&mut reader)?.into_outgoing()? {
        Outgoing::Reply(Reply::Welcome {
            server_id, panes, ..
        }) => (server_id, panes),
        Outgoing::Reply(Reply::Error { message, .. }) => {
            return Err(std::io::Error::other(message));
        }
        _ => return Err(std::io::Error::other("unexpected greeting")),
    };
    reader.get_ref().set_read_timeout(None)?;

    let (writer, frames) = mpsc::channel::<Vec<u8>>();
    std::thread::Builder::new()
        .name("session writes".into())
        .spawn(move || {
            while let Ok(frame) = frames.recv() {
                if write_half.write_all(&frame).is_err() {
                    break;
                }
            }
        })?;
    Ok(Open {
        reader,
        writer,
        stream: kept,
        server_id,
        panes,
    })
}

#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

impl Session {
    /// Connects to the standalone server (starting it if need be), or to a
    /// private one inside this process.
    pub fn connect(persistent: bool) -> std::io::Result<Session> {
        if persistent {
            let stream = crate::server::connect()?;
            Session::over(
                stream,
                true,
                Some(Reach {
                    existing: Arc::new(crate::server::connect_existing),
                    start: Arc::new(crate::server::connect),
                    give_up: GIVE_UP,
                    greeting: GREETING,
                }),
            )
        } else {
            Session::over(crate::server::embedded(), false, None)
        }
    }

    /// A session on another machine, over ssh. Blocks until the machine has
    /// answered, or has been given up on.
    pub fn remote(machine: &crate::config::MachineConfig) -> std::io::Result<Session> {
        let connector = crate::remote::connector(machine);
        let stream = connector()?;
        Session::over(
            stream,
            true,
            Some(Reach {
                existing: connector.clone(),
                start: connector,
                give_up: GIVE_UP_REMOTE,
                greeting: GREETING_REMOTE,
            }),
        )
    }

    fn over(stream: UnixStream, persistent: bool, reach: Option<Reach>) -> std::io::Result<Session> {
        let open = greet(stream, reach.as_ref().map_or(GREETING, |reach| reach.greeting))?;
        // Panes that nobody here asked for have numbers of their own.
        let first_free = open
            .panes
            .iter()
            .map(|pane| pane.id)
            .filter(|id| *id < wire::LAUNCHED_FROM)
            .max()
            .unwrap_or(0)
            + 1;
        let shared = Arc::new(Shared {
            link: Mutex::new(Link::Up(open.writer.clone())),
            sinks: Mutex::new(HashMap::new()),
            server_id: AtomicU64::new(open.server_id),
            panes: open.panes,
            next_pane: AtomicU32::new(first_free),
            persistent,
            reach,
            palette: Mutex::new(None),
            stream: Mutex::new(Some(open.stream)),
            closed: AtomicBool::new(false),
            news: Mutex::new(None),
            elsewhere: Mutex::new(Vec::new()),
        });
        Session::listen(&shared, open.reader)?;
        Ok(Session { shared })
    }

    /// Starts the thread that reads from the server, and looks for it again
    /// when the conversation breaks.
    fn listen(shared: &Arc<Shared>, reader: BufReader<UnixStream>) -> std::io::Result<()> {
        let shared = shared.clone();
        std::thread::Builder::new()
            .name("session reads".into())
            .spawn(move || run(shared, reader))?;
        Ok(())
    }

    pub fn server_id(&self) -> u64 {
        self.shared.server_id.load(Ordering::Acquire)
    }

    /// Whether panes outlive the window.
    pub fn persistent(&self) -> bool {
        self.shared.persistent
    }

    /// The panes the server was already running when we connected.
    pub fn panes(&self) -> &[PaneInfo] {
        &self.shared.panes
    }

    /// Where the news arrives: panes that appeared, were named, were closed.
    pub fn news(&self) -> UnboundedReceiver<News> {
        let (tx, rx) = unbounded();
        // What the server said of the agents outside before anything listened is not lost.
        let elsewhere = lock(&self.shared.elsewhere).clone();
        if !elsewhere.is_empty() {
            let _ = tx.unbounded_send(News::Elsewhere(elsewhere));
        }
        *lock(&self.shared.news) = Some(tx);
        rx
    }

    pub fn new_pane_id(&self) -> u32 {
        self.shared.next_pane.fetch_add(1, Ordering::Relaxed)
    }

    pub fn register(&self, pane: u32, sink: Arc<Sink>) {
        lock(&self.shared.sinks).insert(pane, sink);
    }

    pub fn unregister(&self, pane: u32) {
        lock(&self.shared.sinks).remove(&pane);
    }

    fn send(&self, frame: Vec<u8>, fate: Fate) {
        match &mut *lock(&self.shared.link) {
            Link::Up(writer) => {
                let _ = writer.send(frame);
            }
            Link::Mending(waiting) => {
                let starts = match fate {
                    Fate::Drop => return,
                    Fate::Keep => None,
                    Fate::Start(pane) => Some(pane),
                };
                if waiting.len() >= WAITING {
                    waiting.remove(0);
                }
                waiting.push(Waiting { frame, starts });
            }
            Link::Down => {}
        }
    }

    pub fn request(&self, request: &Request) {
        let fate = match request {
            Request::Spawn(spawn) => Fate::Start(spawn.pane),
            Request::Close { .. } => Fate::Keep,
            _ => Fate::Drop,
        };
        self.send(wire::control(request), fate);
    }

    /// Asks for a new pane. When the server has ended, this is the moment
    /// to start a new one: nobody wants a window that cannot make a shell.
    pub fn spawn(&self, spawn: Spawn) {
        if matches!(*lock(&self.shared.link), Link::Down) && !self.shared.closed.load(Ordering::Acquire) {
            self.revive();
        }
        self.request(&Request::Spawn(spawn));
    }

    /// Starts talking to a server that was started now. What the old one ran
    /// went with it, and the panes that showed it stay as they are.
    fn revive(&self) {
        let Some(reach) = &self.shared.reach else {
            return;
        };
        let Ok(open) = (reach.start)().and_then(|stream| greet(stream, reach.greeting)) else {
            return;
        };
        self.shared.server_id.store(open.server_id, Ordering::Release);
        *lock(&self.shared.stream) = Some(open.stream);
        if let Some(colors) = lock(&self.shared.palette).clone() {
            let _ = open.writer.send(wire::control(&Request::Palette { colors }));
        }
        *lock(&self.shared.link) = Link::Up(open.writer);
        let _ = Session::listen(&self.shared, open.reader);
    }

    pub fn input(&self, pane: u32, bytes: &[u8]) {
        self.send(wire::input(pane, bytes), Fate::Drop);
    }

    pub fn set_palette(&self, palette: &TermPalette) {
        let colors: Vec<[u8; 3]> = (0..269)
            .map(|index| {
                let color = palette.indexed(index);
                [color.r, color.g, color.b]
            })
            .collect();
        *lock(&self.shared.palette) = Some(colors.clone());
        self.request(&Request::Palette { colors });
    }

    /// Ends the server and everything it runs. When the conversation is down
    /// at the moment, a second connection does the asking.
    pub fn shutdown(&self) {
        let up = matches!(*lock(&self.shared.link), Link::Up(_));
        if up {
            self.request(&Request::Shutdown);
        } else if self.shared.persistent {
            let _ = crate::server::ask(Request::Shutdown);
        }
    }

    /// Lets go of the server: the conversation ends, and is not looked for
    /// again. What the server runs carries on.
    pub fn close(&self) {
        self.shared.closed.store(true, Ordering::Release);
        *lock(&self.shared.link) = Link::Down;
        if let Some(stream) = lock(&self.shared.stream).take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    /// Cuts the connection, the way a network or a window too busy to listen
    /// would have it cut. For tests.
    pub fn sever(&self) {
        if let Some(stream) = lock(&self.shared.stream).as_ref() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// Tells every pane something.
fn announce(shared: &Shared, event: impl Fn() -> Incoming) {
    let sinks: Vec<Arc<Sink>> = lock(&shared.sinks).values().cloned().collect();
    for sink in sinks {
        sink.proxy.send(event());
    }
}

/// The life of one window's conversation: listening, and when it breaks,
/// looking for the server again, until there is none to be found.
fn run(shared: Arc<Shared>, mut reader: BufReader<UnixStream>) {
    let mut mended: Option<Instant> = None;
    loop {
        listen_until_broken(&shared, &mut reader);
        if shared.closed.load(Ordering::Acquire) {
            break;
        }
        // A server that keeps hanging up on us is not helped by being
        // called back at once.
        if mended.is_some_and(|at| at.elapsed() < Duration::from_millis(250)) {
            std::thread::sleep(Duration::from_millis(250));
        }
        match mend(&shared) {
            Some(next) => {
                reader = next;
                mended = Some(Instant::now());
            }
            None => break,
        }
    }
    *lock(&shared.link) = Link::Down;
    announce(&shared, || Incoming::Lost);
}

/// Looks for the server again. A server that is running is found at once; one
/// that is not is looked for a little while, and then given up on.
fn mend(shared: &Arc<Shared>) -> Option<BufReader<UnixStream>> {
    let reach = shared.reach.as_ref()?;
    *lock(&shared.link) = Link::Mending(Vec::new());
    announce(shared, || Incoming::Reconnecting);

    let started = Instant::now();
    let mut pause = Duration::from_millis(40);
    loop {
        if shared.closed.load(Ordering::Acquire) {
            return None;
        }
        if let Ok(open) = (reach.existing)().and_then(|stream| greet(stream, reach.greeting)) {
            return Some(resume(shared, open));
        }
        if started.elapsed() >= reach.give_up {
            return None;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_secs(1));
    }
}

/// Picks the conversation up on a new connection. When it is the server we
/// knew, every pane asks for its screen again; when it is a different one (the
/// old one ended, and something started another), the panes are gone.
fn resume(shared: &Arc<Shared>, open: Open) -> BufReader<UnixStream> {
    let Open {
        reader,
        writer,
        stream,
        server_id,
        ..
    } = open;
    let same = shared.server_id.swap(server_id, Ordering::AcqRel) == server_id;
    let sinks: Vec<(u32, Arc<Sink>)> = lock(&shared.sinks)
        .iter()
        .map(|(id, sink)| (*id, sink.clone()))
        .collect();
    *lock(&shared.stream) = Some(stream);

    // Under the lock that everything sent goes through, so that nothing
    // slips in between what waited and what comes after.
    let mut link = lock(&shared.link);
    let waiting = match std::mem::replace(&mut *link, Link::Up(writer.clone())) {
        Link::Mending(waiting) => waiting,
        _ => Vec::new(),
    };
    if let Some(colors) = lock(&shared.palette).clone() {
        let _ = writer.send(wire::control(&Request::Palette { colors }));
    }
    let started: HashSet<u32> = waiting.iter().filter_map(|message| message.starts).collect();
    for message in waiting {
        let _ = writer.send(message.frame);
    }
    for (id, sink) in sinks {
        if started.contains(&id) {
            // Being started just now: there is nothing to ask for yet.
            sink.proxy.send(Incoming::Reconnected);
        } else if same {
            let _ = writer.send(wire::control(&Request::Attach {
                pane: id,
                cols: 0,
                rows: 0,
                cell_w: 0,
                cell_h: 0,
            }));
            sink.proxy.send(Incoming::Reconnected);
        } else {
            sink.proxy.send(Incoming::Lost);
        }
    }
    // Panes may have been started, from the command line, while nobody was
    // listening: this is how the window comes to hear of them.
    if same {
        let _ = writer.send(wire::control(&Request::List));
    }
    reader
}

fn bring_news(shared: &Shared, news: News) {
    if let Some(tx) = &*lock(&shared.news) {
        let _ = tx.unbounded_send(news);
    }
}

/// Reads from the server until the conversation breaks.
fn listen_until_broken(shared: &Shared, reader: &mut BufReader<UnixStream>) {
    let sink = |pane: u32| lock(&shared.sinks).get(&pane).cloned();
    while let Ok(frame) = wire::read_raw(reader).and_then(|raw| raw.into_outgoing()) {
        match frame {
            Outgoing::Output { pane, data } => {
                if let Some(sink) = sink(pane) {
                    sink.feed(&data);
                }
            }
            Outgoing::Snapshot {
                pane,
                cols,
                rows,
                data,
            } => {
                if let Some(sink) = sink(pane) {
                    sink.restore(cols, rows, &data);
                }
            }
            Outgoing::Reply(Reply::Info { pane, process, cwd, status }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Info { process, cwd, status });
                }
            }
            Outgoing::Reply(Reply::Ask { pane, ask }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Ask(ask));
                }
            }
            Outgoing::Reply(Reply::Exited { pane, code }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Exited(code));
                }
            }
            Outgoing::Reply(Reply::Appeared(info)) => bring_news(shared, News::Appeared(Box::new(info))),
            Outgoing::Reply(Reply::Named { pane, name }) => bring_news(shared, News::Named { pane, name }),
            Outgoing::Reply(Reply::Gone { pane }) => bring_news(shared, News::Gone(pane)),
            Outgoing::Reply(Reply::Elsewhere(list)) => {
                *lock(&shared.elsewhere) = list.clone();
                bring_news(shared, News::Elsewhere(list));
            }
            // What was asked for on picking the conversation up again: the
            // panes that were started while it was down.
            Outgoing::Reply(Reply::Panes(panes)) => {
                for info in panes {
                    if info.id >= wire::LAUNCHED_FROM {
                        bring_news(shared, News::Appeared(Box::new(info)));
                    }
                }
            }
            Outgoing::Reply(Reply::Error {
                pane: Some(pane),
                message,
            }) => {
                if let Some(sink) = sink(pane) {
                    sink.proxy.send(Incoming::Problem(message));
                }
            }
            Outgoing::Reply(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, Theme};
    use crate::wire::Incoming as ToServer;
    use alacritty_terminal::term::Config;
    use futures::channel::mpsc::{UnboundedReceiver, unbounded};
    use std::sync::atomic::AtomicUsize;

    /// What the fake server hears: one at a time, and looked at at once.
    #[derive(Debug, PartialEq)]
    #[allow(clippy::large_enum_variant)]
    enum Heard {
        Hello(usize),
        Request(usize, Request),
        Input(usize, u32, Vec<u8>),
    }

    /// A server that does nothing but listen. Every connection to it is
    /// numbered, greeted with the server's id, and reported to the test.
    struct Fake {
        connect: Connector,
        heard: mpsc::Receiver<Heard>,
        id: Arc<AtomicU64>,
        up: Arc<AtomicBool>,
        /// The server's ends of the connections, to hang up on a window.
        ends: Arc<Mutex<Vec<UnixStream>>>,
        /// The panes it says it runs, in the welcome and in the list.
        panes: Arc<Mutex<Vec<PaneInfo>>>,
    }

    fn fake(id: u64) -> Fake {
        let (heard_tx, heard) = mpsc::channel();
        let id = Arc::new(AtomicU64::new(id));
        let up = Arc::new(AtomicBool::new(true));
        let ends: Arc<Mutex<Vec<UnixStream>>> = Arc::default();
        let panes: Arc<Mutex<Vec<PaneInfo>>> = Arc::default();
        let count = Arc::new(AtomicUsize::new(0));
        let connect: Connector = {
            let (id, up, ends, panes) = (id.clone(), up.clone(), ends.clone(), panes.clone());
            Arc::new(move || {
                if !up.load(Ordering::SeqCst) {
                    return Err(std::io::ErrorKind::ConnectionRefused.into());
                }
                let (window, server) = UnixStream::pair()?;
                let number = count.fetch_add(1, Ordering::SeqCst);
                lock(&ends).push(server.try_clone()?);
                let heard = heard_tx.clone();
                let id = id.load(Ordering::SeqCst);
                let panes = panes.clone();
                std::thread::spawn(move || {
                    let mut write = server.try_clone().unwrap();
                    let mut read = BufReader::new(server);
                    if wire::read_raw(&mut read).is_err() {
                        return;
                    }
                    let _ = heard.send(Heard::Hello(number));
                    let welcome = Reply::Welcome {
                        version: wire::VERSION,
                        server_id: id,
                        pid: 1,
                        panes: lock(&panes).clone(),
                    };
                    let _ = write.write_all(&wire::control(&welcome));
                    while let Ok(raw) = wire::read_raw(&mut read) {
                        match raw.into_incoming() {
                            Ok(ToServer::Request(request)) => {
                                if matches!(request, Request::List) {
                                    let list = Reply::Panes(lock(&panes).clone());
                                    let _ = write.write_all(&wire::control(&list));
                                }
                                let _ = heard.send(Heard::Request(number, request));
                            }
                            Ok(ToServer::Input { pane, data }) => {
                                let _ = heard.send(Heard::Input(number, pane, data));
                            }
                            Err(_) => break,
                        }
                    }
                });
                Ok(window)
            })
        };
        Fake { connect, heard, id, up, ends, panes }
    }

    fn info(id: u32, name: Option<&str>) -> PaneInfo {
        PaneInfo {
            id,
            pid: 1,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: "zsh".into(),
            cwd: None,
            title: None,
            exited: None,
            status: None,
            name: name.map(str::to_string),
        }
    }

    /// The news that has arrived, once it has had a moment to.
    fn news_within(news: &mut UnboundedReceiver<News>, count: usize) -> Vec<News> {
        let mut out = Vec::new();
        let until = Instant::now() + Duration::from_secs(3);
        while out.len() < count && Instant::now() < until {
            match news.try_recv() {
                Ok(item) => out.push(item),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        out
    }

    impl Fake {
        fn session(&self, give_up: Duration) -> Session {
            let reach = Reach {
                existing: self.connect.clone(),
                start: self.connect.clone(),
                give_up,
                greeting: GREETING,
            };
            Session::over((self.connect)().unwrap(), true, Some(reach)).unwrap()
        }

        /// Everything heard so far, once it has had a moment to arrive.
        fn heard_within(&self, wait: Duration) -> Vec<Heard> {
            let mut out = Vec::new();
            let until = Instant::now() + wait;
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                match self.heard.recv_timeout(left) {
                    Ok(heard) => out.push(heard),
                    Err(_) => break,
                }
            }
            out
        }

        /// Something the server tells the window, of its own accord.
        fn say(&self, reply: &Reply) {
            let mut end = lock(&self.ends).last().unwrap().try_clone().unwrap();
            end.write_all(&wire::control(reply)).unwrap();
        }

        /// The server hangs up on every window, as it does on one that
        /// stopped listening.
        fn hang_up(&self) {
            for end in lock(&self.ends).drain(..) {
                let _ = end.shutdown(std::net::Shutdown::Both);
            }
        }
    }

    fn sink(session: &Session, pane: u32) -> UnboundedReceiver<Incoming> {
        let (tx, rx) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Term::new(
            Config::default(),
            &GridSize { cols: 80, rows: 24 },
            proxy.clone(),
        );
        session.register(pane, Sink::new(Arc::new(FairMutex::new(term)), proxy));
        rx
    }

    /// The next thing a pane was told that is about the connection.
    fn next(rx: &mut UnboundedReceiver<Incoming>) -> Option<&'static str> {
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            match rx.try_recv() {
                Ok(Incoming::Reconnecting) => return Some("reconnecting"),
                Ok(Incoming::Reconnected) => return Some("reconnected"),
                Ok(Incoming::Lost) => return Some("lost"),
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        None
    }

    fn attach(pane: u32) -> Request {
        Request::Attach { pane, cols: 0, rows: 0, cell_w: 0, cell_h: 0 }
    }

    fn spawn(pane: u32) -> Spawn {
        Spawn {
            pane,
            cols: 80,
            rows: 24,
            cell_w: 8,
            cell_h: 16,
            cwd: None,
            input: None,
            scrollback: 100,
            history_at_once: true,
            tsp: false,
        }
    }

    #[test]
    fn panes_started_from_outside_are_news_and_have_numbers_of_their_own() {
        let server = fake(7);
        lock(&server.panes).extend([info(2, None), info(wire::LAUNCHED_FROM + 5, Some("ext"))]);
        let session = server.session(Duration::from_secs(2));
        // The window counts on from its own panes, not from the launched ones.
        assert_eq!(session.new_pane_id(), 3);
        assert_eq!(session.panes().len(), 2);

        let mut news = session.news();
        server.say(&Reply::Appeared(info(wire::LAUNCHED_FROM + 6, Some("builder"))));
        server.say(&Reply::Named { pane: 2, name: Some("x".into()) });
        server.say(&Reply::Gone { pane: 2 });
        assert_eq!(
            news_within(&mut news, 3),
            vec![
                News::Appeared(Box::new(info(wire::LAUNCHED_FROM + 6, Some("builder")))),
                News::Named { pane: 2, name: Some("x".into()) },
                News::Gone(2),
            ]
        );
    }

    #[test]
    fn what_was_started_while_the_conversation_was_down_is_found_when_it_is_back() {
        let server = fake(7);
        lock(&server.panes).push(info(2, None));
        let session = server.session(Duration::from_secs(2));
        let mut news = session.news();
        // Listening before the cut, or what is said about it may be missed.
        let mut pane = sink(&session, 2);
        server.up.store(false, Ordering::SeqCst);
        session.sever();
        // Meanwhile: one pane was started from outside, and the window's own
        // is not news.
        lock(&server.panes).push(info(wire::LAUNCHED_FROM, Some("late")));
        server.up.store(true, Ordering::SeqCst);
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert_eq!(
            news_within(&mut news, 1),
            vec![News::Appeared(Box::new(info(wire::LAUNCHED_FROM, Some("late"))))]
        );
        assert!(news_within(&mut news, 1).is_empty());
    }

    #[test]
    fn a_cut_connection_to_the_same_server_is_mended() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 3);
        let theme = Theme::new(Appearance::Dark);
        session.set_palette(&theme.term);
        let first = server.heard_within(Duration::from_millis(200));
        assert_eq!(first[0], Heard::Hello(0));
        assert!(matches!(first[1], Heard::Request(0, Request::Palette { .. })));

        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        assert_eq!(session.server_id(), 7);

        // The new connection says hello, repeats the colours, and asks for the
        // screen it had.
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!(heard[0], Heard::Hello(1), "{heard:?}");
        assert!(matches!(heard[1], Heard::Request(1, Request::Palette { .. })), "{heard:?}");
        assert_eq!(heard[2], Heard::Request(1, attach(3)), "{heard:?}");
        // And what panes there are now, for the ones nobody here started.
        assert_eq!(heard[3], Heard::Request(1, Request::List), "{heard:?}");
        assert_eq!(heard.len(), 4, "{heard:?}");

        // And what is typed now arrives.
        session.input(3, b"ls\r");
        assert_eq!(
            server.heard_within(Duration::from_millis(300)),
            vec![Heard::Input(1, 3, b"ls\r".to_vec())]
        );
    }

    #[test]
    fn what_was_asked_while_it_was_down_is_said_when_it_is_back() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(5));
        let mut old = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut old), Some("reconnecting"));

        // A pane is started, one is closed; typing and sizes are no use to
        // anyone later and are not kept.
        let mut young = sink(&session, 9);
        session.spawn(spawn(9));
        session.input(3, b"rm -rf nothing");
        session.request(&Request::Resize { pane: 3, cols: 90, rows: 30, cell_w: 8, cell_h: 16 });
        session.request(&Request::Close { pane: 4 });
        server.up.store(true, Ordering::SeqCst);

        assert_eq!(next(&mut old), Some("reconnected"));
        assert_eq!(next(&mut young), Some("reconnected"));
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!(
            heard,
            vec![
                Heard::Hello(1),
                Heard::Request(1, Request::Spawn(spawn(9))),
                Heard::Request(1, Request::Close { pane: 4 }),
                // Only the pane that existed before asks for its screen.
                Heard::Request(1, attach(3)),
                Heard::Request(1, Request::List),
            ]
        );
    }

    #[test]
    fn a_different_server_means_the_old_panes_are_gone() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(5));
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        session.spawn(spawn(5));
        server.id.store(8, Ordering::SeqCst);
        server.up.store(true, Ordering::SeqCst);

        assert_eq!(next(&mut pane), Some("lost"));
        assert_eq!(session.server_id(), 8);
        let heard = server.heard_within(Duration::from_millis(300));
        // The pane that was being started is started; nothing asks for a
        // screen of a server that has none.
        assert_eq!(
            heard,
            vec![Heard::Hello(1), Heard::Request(1, Request::Spawn(spawn(5)))]
        );
    }

    #[test]
    fn a_server_that_is_gone_is_given_up_on_and_a_new_pane_starts_another() {
        let server = fake(7);
        let session = server.session(Duration::from_millis(300));
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        server.up.store(false, Ordering::SeqCst);
        session.sever();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("lost"));

        // Typing into a pane of the lost server goes nowhere, quietly.
        session.input(3, b"hello");
        // The user asks for a new pane: a server is started for it.
        server.id.store(9, Ordering::SeqCst);
        server.up.store(true, Ordering::SeqCst);
        session.spawn(spawn(4));
        assert_eq!(session.server_id(), 9);
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!(
            heard,
            vec![Heard::Hello(1), Heard::Request(1, Request::Spawn(spawn(4)))]
        );
        // The conversation is a live one again.
        session.input(4, b"x");
        assert_eq!(
            server.heard_within(Duration::from_millis(300)),
            vec![Heard::Input(1, 4, b"x".to_vec())]
        );
    }

    #[test]
    fn a_server_that_hangs_up_is_called_back() {
        let server = fake(7);
        let session = server.session(Duration::from_secs(2));
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));

        server.hang_up();
        assert_eq!(next(&mut pane), Some("reconnecting"));
        assert_eq!(next(&mut pane), Some("reconnected"));
        let heard = server.heard_within(Duration::from_millis(300));
        assert_eq!(heard[0], Heard::Hello(1), "{heard:?}");
        assert_eq!(heard[1], Heard::Request(1, attach(3)), "{heard:?}");
    }

    #[test]
    fn a_window_with_a_server_of_its_own_has_nothing_to_look_for() {
        let server = fake(7);
        let session = Session::over((server.connect)().unwrap(), false, None).unwrap();
        let mut pane = sink(&session, 3);
        server.heard_within(Duration::from_millis(100));
        session.sever();
        assert_eq!(next(&mut pane), Some("lost"));
        // And nobody was called.
        assert!(server.heard_within(Duration::from_millis(200)).is_empty());
    }

    #[test]
    fn a_server_that_never_answers_does_not_hold_up_the_window() {
        // Connects, and then says nothing at all.
        let (window, silent) = UnixStream::pair().unwrap();
        let started = Instant::now();
        let outcome = std::thread::spawn(move || {
            let _keep = silent;
            greet(window, GREETING).map(|_| ())
        })
        .join()
        .unwrap();
        assert!(outcome.is_err());
        assert!(started.elapsed() < Duration::from_secs(6));
    }

    #[test]
    fn a_synchronized_update_that_never_ends_is_drawn_when_its_time_is_up() {
        use alacritty_terminal::index::{Column, Line};
        let (tx, mut rx) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Term::new(Config::default(), &GridSize { cols: 20, rows: 4 }, proxy.clone());
        let term = Arc::new(FairMutex::new(term));
        let sink = Sink::new(term.clone(), proxy);
        let first_row = || {
            let term = term.lock();
            (0..20).map(|column| term.grid()[Line(0)][Column(column)].c).collect::<String>().trim().to_string()
        };

        // A program begins an update and the end never comes (it died, or it was cut off): nothing shows.
        sink.feed(b"\x1b[?2026hheld");
        assert_eq!(first_row(), "");
        // The window is told when to look again, and looking before then changes nothing.
        let until = std::iter::from_fn(|| rx.try_recv().ok())
            .find_map(|told| if let Incoming::SyncUntil(until) = told { Some(until) } else { None })
            .expect("the window is told when the update is to be cut short");
        sink.expire_sync();
        assert_eq!(first_row(), "");
        // At its time it is drawn, and what follows is drawn as it comes.
        std::thread::sleep(until.saturating_duration_since(Instant::now()) + Duration::from_millis(30));
        sink.expire_sync();
        assert_eq!(first_row(), "held");
        sink.feed(b" on");
        assert_eq!(first_row(), "held on");
    }
}
