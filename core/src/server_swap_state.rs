//! What the server hands to the build that takes its place (`server_swap`): the file, and what is read from it and what is put into it.
//!
//! The file is the one thing that crosses the turn besides the descriptors (the master end of each pane's terminal, the socket the server listens on and the turn that it holds, which stay open over the `exec`) and the
//! programs of the panes themselves, which are children of this process and stay so. It holds, for each pane, what the server knows of it that cannot be found again from the program (its number, who started it, its name, the
//! lines that were counted, the words that an agent said) and the screen as the escape sequences that draw it again (`snapshot`), and for the server what it counted and what it holds apart (the tabs, the keys that make a start
//! happen once, the inputs held until a pane is idle, the reports that a Manager's agent has not been given). What is not in it is made again by the new build or told again by the windows and the programs (the inventory is in the
//! comments of `State`).
//!
//! The layout is a line that says what the file is, the length of the JSON that follows as eight bytes, the JSON, and then the screens one after the other, each as long as its pane says: a screen is megabytes of text and a
//! JSON array of numbers would be four times that. The JSON says `format`, which a build reads first and alone: a file of another format is refused and says so, and the server that wrote it goes on as it was
//! (`server_swap::Refusal`). Only the person's own account may read the file (mode 0600): it holds the keys of the Threads' panes. It is read once and taken away at once.

use super::*;
use serde::{Deserialize, Serialize};

/// The number of the layout of the file. A build reads only its own; it changes when what is in the file changes in a way that an older build would read wrongly.
pub const FORMAT: u32 = 1;

/// The first line of the file, which says what it is.
const MAGIC: &[u8] = b"cursio server handover\n";

/// Where the file is made: in the folder of the server, which is the person's alone (`make_data_dir`).
pub(super) const FILE: &str = "server-handover.state";

/// The most that a file is read as holding: a server with a thousand panes and their screens is a gigabyte, and a file that says more is damaged.
const MOST_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// What a server keeps that is handed over. A field here is either carried, or on one of the lists below of what is not.
///
/// Not carried, and why (a pane's own are in `PaneState`): the connections (the windows join again and are told what is there), the windows' sizes and presences and looks (they say them again), the plugin host and what
/// plugins put on the screen (a new host is started and the plugins say it again), the scripts that listen (`cursio events`: the connection ends, and the script is told so), the commands that wait for a window or for a place
/// (their connection ends and they say so), the feeds of Managers (the last lines of what their helpers did: they are written again as the helpers act), the table of agents that run outside Cursio (each says itself again
/// with its next word), the marks of what each pane was refused (`wait_kind::Refusals`), the stop timer (made again from the panes) and the pace of banners.
#[derive(Serialize, Deserialize)]
pub(super) struct State {
    /// `FORMAT` of the build that wrote it.
    pub format: u32,
    /// The commit and tree of the build that wrote it, for a log line.
    pub from_build: String,
    /// What a window knows this server by: the same, so that the windows hold on to their panes.
    pub server_id: u64,
    pub pid: u32,
    /// The socket that the server listens on and the turn that it holds, as descriptors that stay open over the `exec`.
    pub listener_fd: i32,
    pub turn_fd: Option<i32>,
    pub launched: u32,
    pub next_tab: u32,
    pub statuses: u64,
    pub last_focused: u32,
    pub palette: Vec<[u8; 3]>,
    pub tabs: Vec<TabState>,
    pub panes: Vec<PaneState>,
    pub idem: Vec<IdemState>,
    pub held_inputs: Vec<(u32, Vec<HeldState>)>,
    pub parent_reports: Vec<(u32, ReportsState)>,
    pub unwaited_wakes: Vec<(u32, u32)>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct TabState {
    pub id: u32,
    pub name: Option<String>,
    pub layout: String,
    pub ratio: Option<f32>,
    pub panes: Vec<u32>,
    pub focus: bool,
}

/// One pane. What is not here is made new: the terminal's parser, the windows that look (they attach again), the scanner of what the program says of itself (`reports`, `taps`, `voice`: the program says it again),
/// the stop watch, the lightened history (`light`: the pane is made whole for the turn), the tape of the last hour (`tape`: it begins again), the sizes that windows asked (`asks`: they ask again), the end of a turn
/// that a plugin holds (`turn_check`) and the Thread's last stage (`thread_heard`).
#[derive(Serialize, Deserialize)]
pub(super) struct PaneState {
    pub id: u32,
    pub pid: u32,
    /// The master end of the pane's terminal, as a descriptor that stays open over the `exec`.
    pub master_fd: i32,
    pub parent: Option<u32>,
    pub manager: bool,
    pub wake_mode: u8,
    pub parked: bool,
    pub floating: bool,
    /// How many milliseconds a pane whose tab was closed is still kept (`server_keep`).
    pub kept_ms: Option<u64>,
    /// The panes that this one took the place of (`Pane::replaced`): a layout written before the change still names one of them, and the window finds this pane by it. A file that an older build wrote has none,
    /// which is what that build forgot, so the layout of the format does not change.
    #[serde(default)]
    pub replaced: Vec<u32>,
    pub started_as_agent: bool,
    /// The key of a Thread's pane (`chat::Token`): the program in the pane has it in its environment and the windows have it from the server, so it has to be the same one.
    pub chat: Option<crate::chat::Token>,
    pub cols: u16,
    pub rows: u16,
    pub cell_w: u16,
    pub cell_h: u16,
    pub scrollback: usize,
    pub title: Option<String>,
    pub process: String,
    pub cwd: Option<String>,
    pub plugin_cwd: Option<String>,
    pub exited: Option<i32>,
    pub status: Option<PaneStatus>,
    pub ports: Vec<u16>,
    pub trail: Vec<String>,
    pub name: Option<String>,
    pub ran: Option<String>,
    pub chat_over: bool,
    pub mode: Option<String>,
    pub closed: Vec<wire::Closed>,
    pub own_state: Option<AgentState>,
    pub last_status_source: Option<String>,
    pub password: bool,
    pub tsp: bool,
    pub unstarted: u8,
    pub typed_by_agent: Option<u32>,
    /// How long ago each moment was, in milliseconds: a moment of this build's clock means nothing to another one.
    pub last_status_ago: Option<u64>,
    pub last_human_key_ago: Option<u64>,
    pub turn_ago: u64,
    pub printed_ago: u64,
    pub start_typed_ago: Option<u64>,
    pub shell_in_front_ago: Option<u64>,
    pub shell_idle_ago: Option<u64>,
    /// How many bytes of the screen (the escape sequences that draw it again, history and all) follow the JSON for this pane.
    pub screen_len: u64,
}

/// What makes a start happen once (`--idem`): the key, the pane it made, and when.
#[derive(Serialize, Deserialize)]
pub(super) struct IdemState {
    pub parent: Option<u32>,
    pub key: String,
    pub pane: u32,
    pub input: Option<String>,
    pub ago: u64,
}

#[derive(Serialize, Deserialize)]
pub(super) enum HeldState {
    Say { text: String, enter: bool },
    Keys { keys: Vec<String> },
}

/// What a Manager's agent has not been told yet of its helpers (`ParentReportBox`), and what was told lately.
#[derive(Serialize, Deserialize)]
pub(super) struct ReportsState {
    pub pending: Vec<ReportState>,
    pub dropped: usize,
    pub sent_ago: Vec<u64>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct ReportState {
    pub child_pane: u32,
    pub child_name: String,
    pub state: AgentState,
    pub duration: Duration,
    pub detail: String,
    pub ago: u64,
    pub folder: Option<String>,
    pub said: Option<String>,
    pub wait: Option<u8>,
    pub background: u32,
}

/// Why a file could not be read as one that this build can take over from.
#[derive(Debug)]
pub(super) enum Unreadable {
    /// It is not a file of this kind, or it is cut short.
    Damaged(String),
    /// It is of another layout than this build reads: the number of it.
    Format(u32),
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unreadable::Damaged(why) => write!(out, "the file that the old server left is damaged: {why}"),
            Unreadable::Format(number) => write!(out, "the file that the old server left is of layout {number}, which this build does not read (it reads {FORMAT})"),
        }
    }
}

/// The bytes of the file: the line, the length of the JSON, the JSON and each pane's screen in the order of `State::panes`.
pub(super) fn encode(state: &State, screens: &[Vec<u8>]) -> Vec<u8> {
    let json = serde_json::to_vec(state).unwrap_or_default();
    let mut out = Vec::with_capacity(MAGIC.len() + 8 + json.len() + screens.iter().map(Vec::len).sum::<usize>());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(json.len() as u64).to_le_bytes());
    out.extend_from_slice(&json);
    for screen in screens {
        out.extend_from_slice(screen);
    }
    out
}

/// The state in `bytes` and the screens in it, one for each pane, or why they cannot be read. The format is read first and alone, so that a layout that this build does not know is told as that and not as damage.
pub(super) fn decode(bytes: &[u8]) -> Result<(State, Vec<&[u8]>), Unreadable> {
    let damaged = |why: &str| Unreadable::Damaged(why.to_string());
    let rest = bytes.strip_prefix(MAGIC).ok_or_else(|| damaged("it is not a handover file"))?;
    let (length, rest) = rest.split_first_chunk::<8>().ok_or_else(|| damaged("it ends before its length"))?;
    let length = usize::try_from(u64::from_le_bytes(*length)).map_err(|_| damaged("its length is too large"))?;
    if length > rest.len() {
        return Err(damaged("it ends inside its description"));
    }
    let (json, mut screens) = rest.split_at(length);
    #[derive(Deserialize)]
    struct Head {
        #[serde(default)]
        format: u32,
    }
    let head: Head = serde_json::from_slice(json).map_err(|_| damaged("its description is not readable"))?;
    if head.format != FORMAT {
        return Err(Unreadable::Format(head.format));
    }
    let state: State = serde_json::from_slice(json).map_err(|error| Unreadable::Damaged(format!("its description does not fit: {error}")))?;
    let mut taken = Vec::with_capacity(state.panes.len());
    for pane in &state.panes {
        let size = usize::try_from(pane.screen_len).map_err(|_| damaged("a screen is too large"))?;
        if size > screens.len() {
            return Err(damaged("it ends inside a screen"));
        }
        let (screen, after) = screens.split_at(size);
        taken.push(screen);
        screens = after;
    }
    Ok((state, taken))
}

/// Reads the file at `path` for a server that takes over, and takes it away at once: a file that is read twice would put the panes in two servers, and it holds the keys of the Threads' panes.
pub(super) fn take_file(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MOST_BYTES).read_to_end(&mut bytes)?;
    if let Err(error) = std::fs::remove_file(path) {
        eprintln!("cursio: the handover file could not be taken away: {}", crate::io_words::why(&error));
    }
    Ok(bytes)
}

/// How many milliseconds ago `at` was, as of now.
pub(super) fn ago(at: Instant) -> u64 {
    u64::try_from(at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The moment that was `ago` milliseconds before now.
pub(super) fn back(ago: u64) -> Instant {
    let now = Instant::now();
    now.checked_sub(Duration::from_millis(ago)).unwrap_or(now)
}

/// The words that say where an agent's last word came from (`PaneInner::last_status_source`), as the server spells them: nothing else is ever put there.
const SOURCES: [&str; 5] = ["hook", "osc", "osc7501", "screen", "subagent"];

fn source_of(word: &str) -> Option<&'static str> {
    SOURCES.into_iter().find(|known| *known == word)
}

fn wait_to_byte(kind: crate::waiting::Kind) -> u8 {
    match kind {
        crate::waiting::Kind::Permission => 0,
        crate::waiting::Kind::Question => 1,
        crate::waiting::Kind::Plan => 2,
        crate::waiting::Kind::SignIn => 3,
    }
}

fn wait_of_byte(byte: u8) -> Option<crate::waiting::Kind> {
    Some(match byte {
        0 => crate::waiting::Kind::Permission,
        1 => crate::waiting::Kind::Question,
        2 => crate::waiting::Kind::Plan,
        3 => crate::waiting::Kind::SignIn,
        _ => return None,
    })
}

fn unstarted_to_byte(unstarted: ends::Unstarted) -> u8 {
    match unstarted {
        ends::Unstarted::Not => 0,
        ends::Unstarted::Owed => 1,
        ends::Unstarted::Told => 2,
    }
}

fn unstarted_of_byte(byte: u8) -> ends::Unstarted {
    match byte {
        1 => ends::Unstarted::Owed,
        2 => ends::Unstarted::Told,
        _ => ends::Unstarted::Not,
    }
}

impl Server {
    /// What the server counted and what it holds apart, read with no pane's lock held, for the file. Called with the gate shut, so that no request changes any of it.
    pub(super) fn server_state(&self) -> State {
        let tabs = lock(&self.tabs)
            .iter()
            .map(|tab| TabState { id: tab.id, name: tab.name.clone(), layout: tab.layout.clone(), ratio: tab.ratio, panes: tab.panes.clone(), focus: tab.focus })
            .collect();
        let idem = lock(&self.idem)
            .iter()
            .map(|((parent, key), entry)| IdemState { parent: *parent, key: key.clone(), pane: entry.pane, input: entry.input.clone(), ago: ago(entry.at) })
            .collect();
        let held_inputs = lock(&self.held_inputs)
            .iter()
            .map(|(pane, held)| {
                let held = held
                    .iter()
                    .map(|input| match input {
                        HeldInput::Say { text, enter } => HeldState::Say { text: text.clone(), enter: *enter },
                        HeldInput::Keys { keys } => HeldState::Keys { keys: keys.clone() },
                    })
                    .collect();
                (*pane, held)
            })
            .collect();
        let parent_reports = lock(&self.parent_reports)
            .iter()
            .map(|(parent, held)| {
                let pending = held
                    .pending
                    .iter()
                    .map(|report| ReportState {
                        child_pane: report.child_pane,
                        child_name: report.child_name.clone(),
                        state: report.state,
                        duration: report.duration,
                        detail: report.detail.clone(),
                        ago: ago(report.at),
                        folder: report.folder.clone(),
                        said: report.said.clone(),
                        wait: report.wait.map(wait_to_byte),
                        background: report.background,
                    })
                    .collect();
                (*parent, ReportsState { pending, dropped: held.dropped, sent_ago: held.sent_at.iter().map(|at| ago(*at)).collect() })
            })
            .collect();
        State {
            format: FORMAT,
            from_build: crate::build_stamp::build().to_string(),
            server_id: self.id,
            pid: std::process::id(),
            listener_fd: -1,
            turn_fd: None,
            launched: self.launched.load(Ordering::Acquire),
            next_tab: self.next_tab.load(Ordering::Acquire),
            statuses: self.statuses.load(Ordering::Acquire),
            last_focused: self.last_focused_pane.load(Ordering::Acquire),
            palette: lock(&self.palette).iter().map(|color| [color.r, color.g, color.b]).collect(),
            tabs,
            panes: Vec::new(),
            idem,
            held_inputs,
            parent_reports,
            unwaited_wakes: lock(&self.unwaited_wakes).iter().copied().collect(),
        }
    }

    /// What the server has that it counted, held apart and told, put back from the file (`server_state`), before any pane is.
    pub(super) fn take_server_state(&self, state: &State) {
        self.launched.store(state.launched.max(wire::LAUNCHED_FROM), Ordering::Release);
        self.next_tab.store(state.next_tab.max(1), Ordering::Release);
        self.statuses.store(state.statuses, Ordering::Release);
        self.last_focused_pane.store(state.last_focused, Ordering::Release);
        *lock(&self.palette) = state.palette.iter().map(|[r, g, b]| Rgb { r: *r, g: *g, b: *b }).collect();
        *lock(&self.tabs) = state
            .tabs
            .iter()
            .map(|tab| TabGroup { id: tab.id, name: tab.name.clone(), layout: tab.layout.clone(), ratio: tab.ratio, panes: tab.panes.clone(), focus: tab.focus })
            .collect();
        *lock(&self.idem) = state
            .idem
            .iter()
            .map(|idem| ((idem.parent, idem.key.clone()), IdemEntry { pane: idem.pane, input: idem.input.clone(), at: back(idem.ago) }))
            .collect();
        *lock(&self.held_inputs) = state
            .held_inputs
            .iter()
            .map(|(pane, held)| {
                let held = held
                    .iter()
                    .map(|input| match input {
                        HeldState::Say { text, enter } => HeldInput::Say { text: text.clone(), enter: *enter },
                        HeldState::Keys { keys } => HeldInput::Keys { keys: keys.clone() },
                    })
                    .collect();
                (*pane, held)
            })
            .collect();
        *lock(&self.parent_reports) = state
            .parent_reports
            .iter()
            .map(|(parent, held)| {
                let pending = held
                    .pending
                    .iter()
                    .map(|report| ChildReport {
                        child_pane: report.child_pane,
                        child_name: report.child_name.clone(),
                        state: report.state,
                        duration: report.duration,
                        detail: report.detail.clone(),
                        at: back(report.ago),
                        folder: report.folder.clone(),
                        said: report.said.clone(),
                        wait: report.wait.and_then(wait_of_byte),
                        background: report.background,
                    })
                    .collect();
                (*parent, ParentReportBox { pending, dropped: held.dropped, sent_at: held.sent_ago.iter().map(|ago| back(*ago)).collect() })
            })
            .collect();
        *lock(&self.unwaited_wakes) = state.unwaited_wakes.iter().copied().collect();
    }
}

impl Pane {
    /// What the pane is, read with its lock held (`inner`), for the file, and the screen that draws it again. `kept` and `parent` are read by the caller before any pane is locked: they are locks of their own that are never
    /// taken with the pane's.
    pub(super) fn state_of(&self, inner: &mut PaneInner, parent: Option<u32>, kept: Option<u64>) -> (PaneState, Vec<u8>) {
        // The rows that were let go of while nobody looked come back first (`server_light`): they are part of what is carried.
        inner.wake();
        let title = inner.title.clone();
        let screen = snapshot::snapshot(&mut inner.term, title.as_deref());
        let state = PaneState {
            id: self.id,
            pid: self.pid,
            master_fd: self.master.as_raw_fd(),
            parent,
            manager: self.is_manager(),
            wake_mode: self.wake_mode.load(Ordering::Acquire),
            parked: self.parked.load(Ordering::Acquire),
            floating: self.floating.load(Ordering::Acquire),
            kept_ms: kept,
            replaced: lock(&self.replaced).clone(),
            started_as_agent: self.started_as_agent,
            chat: self.chat.clone(),
            cols: inner.size.cols,
            rows: inner.size.rows,
            cell_w: inner.size.cell_w,
            cell_h: inner.size.cell_h,
            scrollback: inner.scrollback,
            title,
            process: inner.process.clone(),
            cwd: inner.cwd.clone(),
            plugin_cwd: inner.plugin_cwd.clone(),
            exited: inner.exited,
            status: inner.status.clone(),
            ports: inner.ports.clone(),
            trail: inner.trail.clone(),
            name: inner.name.clone(),
            ran: inner.ran.clone(),
            chat_over: inner.chat_over,
            mode: inner.mode.clone(),
            closed: inner.closed.clone(),
            own_state: inner.own_state,
            last_status_source: inner.last_status_source.map(str::to_string),
            password: inner.password,
            tsp: inner.tsp.is_some(),
            unstarted: unstarted_to_byte(inner.unstarted),
            typed_by_agent: inner.typed_by_agent,
            last_status_ago: inner.last_status_at.map(ago),
            last_human_key_ago: inner.last_human_key_at.map(ago),
            turn_ago: ago(inner.turn_started_at),
            printed_ago: ago(inner.printed),
            start_typed_ago: inner.start_typed_at.map(ago),
            shell_in_front_ago: inner.shell_in_front_at.map(ago),
            shell_idle_ago: inner.shell_idle_at.map(ago),
            screen_len: screen.len() as u64,
        };
        (state, screen)
    }
}

impl Server {
    /// A pane that was handed over, made again in this server from what the old one wrote of it and the screen that draws it again: the terminal is made at the size it had and the screen is drawn into it as a window that
    /// attaches is sent it, the descriptor of its terminal is taken as the pane's own, and the three threads that serve a pane are started (the one that reads is not, for a pane whose program has ended). The pane is in the table
    /// when this returns. Where the descriptor is no terminal the pane is not taken, and says why.
    pub(super) fn adopt_pane(self: &Arc<Self>, state: &PaneState, screen: &[u8]) -> Result<(), String> {
        let master = pty::adopt_master(state.master_fd).map_err(|error| format!("pane {}: {}", state.id, crate::io_words::why(&error)))?;
        let size = Size { cols: state.cols, rows: state.rows, cell_w: state.cell_w, cell_h: state.cell_h };
        let events = Events::default();
        let mut term = Term::new(osc::emulator(osc::rows_kept(state.scrollback, size.cols as usize), Osc52::CopyPaste), &GridSize(size.cols as usize, size.rows as usize), events.clone());
        let mut parser = Processor::new();
        parser.advance(&mut term, screen);
        // What drawing the screen again made the terminal say (a title, a bell) is not news: the title is the one that was carried, and nothing rang.
        lock(&events.0).clear();
        let (input_tx, input_rx) = mpsc::channel::<Vec<u8>>();
        let reader_file = master.try_clone().map_err(|error| format!("pane {}: {}", state.id, crate::io_words::why(&error)))?;
        let writer_file = master.try_clone().map_err(|error| format!("pane {}: {}", state.id, crate::io_words::why(&error)))?;
        let ended = state.exited.is_some();
        let pane = Arc::new(Pane {
            id: state.id,
            pid: state.pid,
            parent_pane: Mutex::new(state.parent),
            manager: AtomicBool::new(state.manager),
            wake_mode: AtomicU8::new(state.wake_mode),
            parked: AtomicBool::new(state.parked),
            floating: AtomicBool::new(state.floating),
            kept: Mutex::new(state.kept_ms.map(|left| Instant::now() + Duration::from_millis(left))),
            // The panes that this one took the place of go over with it, so that a layout from before the change still finds the pane by one of them.
            replaced: Mutex::new(state.replaced.clone()),
            started_as_agent: state.started_as_agent,
            inner: Mutex::new(PaneInner {
                term,
                parser,
                events,
                subscribers: Vec::new(),
                size,
                scrollback: state.scrollback,
                title: state.title.clone(),
                process: state.process.clone(),
                cwd: state.cwd.clone(),
                plugin_cwd: state.plugin_cwd.clone(),
                exited: state.exited,
                status: state.status.clone(),
                ports: state.ports.clone(),
                trail: state.trail.clone(),
                tracker: Tracker::default(),
                name: state.name.clone(),
                reports: osc::Scanner::with_limit(osc::REPORT_LIMIT),
                taps: osc::Taps::naming(),
                voice: Default::default(),
                tsp: state.tsp.then(|| Box::new(Tsp::new(size, true))),
                ask: None,
                ran: state.ran.clone(),
                chat_over: state.chat_over,
                mode: state.mode.clone(),
                thread_heard: None,
                printed: back(state.printed_ago),
                // The history on disk is written again once the program is quiet (`save_panes`).
                unsaved: true,
                last_status_at: state.last_status_ago.map(back),
                last_status_source: state.last_status_source.as_deref().and_then(source_of),
                own_state: state.own_state,
                last_human_key_at: state.last_human_key_ago.map(back),
                turn_started_at: back(state.turn_ago),
                stop_watch: crate::stop_watch::StopWatch::new(),
                light: light::Light::new(),
                tape: pane_tape::Tape::default(),
                quiet: quiet::Quiet::default(),
                done_held: None,
                turn_check: Default::default(),
                closed: state.closed.clone(),
                start_typed_at: state.start_typed_ago.map(back),
                shell_in_front_at: state.shell_in_front_ago.map(back),
                password: state.password,
                front: front::Runs::default(),
                shell_idle_at: state.shell_idle_ago.map(back),
                unstarted: unstarted_of_byte(state.unstarted),
                typed_by_agent: state.typed_by_agent,
                typed_line: typed_line::Line::default(),
                #[cfg(any(test, test_support))]
                stop_clock: None,
                asks: sizes::Asks::default(),
            }),
            master,
            input: Mutex::new(input_tx),
            unread: unread::Unread::default(),
            drained: AtomicBool::new(ended),
            chat: state.chat.clone(),
            #[cfg(any(test, test_support))]
            stop_looks: AtomicU64::new(0),
        });
        lock(&self.panes).insert(state.id, pane.clone());
        let held = pane.unread.bytes.clone();
        threads::named(format!("pane {} writes", state.id))
            .spawn(move || write_pane_counted(writer_file, input_rx, held))
            .map_err(|error| format!("pane {}: {}", state.id, crate::io_words::why(&error)))?;
        // A program that ended has nothing to read and nothing to wait for: the pane is as it was left, for a window to show and to close.
        if !ended {
            let (server, reading) = (self.clone(), pane.clone());
            threads::named(format!("pane {} reads", state.id))
                .spawn(move || read_pane(server, reading, reader_file))
                .map_err(|error| format!("pane {}: {}", state.id, crate::io_words::why(&error)))?;
            let (server, waiting) = (self.clone(), pane.clone());
            threads::named(format!("pane {} waits", state.id))
                .spawn(move || super::wait_adopted(server, waiting))
                .map_err(|error| format!("pane {}: {}", state.id, crate::io_words::why(&error)))?;
        }
        Ok(())
    }
}
