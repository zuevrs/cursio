//! The start page of an empty Browser: where a person who has opened nothing yet can go from. It lists the servers that this Computer has listening, those of this Project first, and under
//! them a few pages that were opened lately in this Project on this Computer. It stands in the place that said `Open a page` (the person's own pages with a blank tab, the pictures of the
//! agent's browser at rest or at a blank page); where there is neither a server nor a page to offer, the two lines that say how to begin stand there still.
//!
//! WHAT IT KNOWS. Servers are what the panes of this window found listening (`Terminal::ports`), and on another Computer also the forwards of the file and the ones that are up. A server is the
//! Project's only where a pane of a tab of that Project found it; one that no pane of the Project found (another Project's, a forward, a pane that is in no Project) is listed apart and is
//! never called the Project's. Pages are what `Recents` holds for this Computer, this Project and this browser (`crate::browser::native::recents`): pages that the person opened by an
//! address action here, kept in memory, without a way of signing in, a code, or anything after the path. The history of the pages is NOT read: it knows no Project.
//!
//! WHAT IT DOES NOT DO. It starts nothing and goes nowhere by itself: no tunnel, no page, no probe of a port, no keyboard taken. A press on a row asks the sources again (a row that is gone says
//! so and the list is made again), and then goes the road that typing the address takes (`browser_open_url`, `browser_open_remote_port`): the same forwards, the same refusals.

use super::native_pane::same_address;
use super::*;
use crate::browser::native::recents::{Recents, Scope, Seen};
use crate::design::{self, Form, Shaped, Tone};
use gpui_kit::{ScrollHandle, relative};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

/// The column of rows is as wide as this at the most, and as much of the pane as `COLUMN_SHARE` where the pane is narrower: the numbers of the picture the page was drawn from.
const COLUMN: f32 = 422.0;
const COLUMN_SHARE: f32 = 0.94;
/// How far under the head the first caption stands, and the room under the last row.
const TOP: f32 = 53.0;
const BOTTOM: f32 = 15.0;
/// The tile before the words of a row, and the room round a row.
const TILE: f32 = 23.0;
const ROW_ACROSS: f32 = 5.0;
const ROW_DOWN: f32 = 10.0;
/// The room under a caption, and between one part and the next.
const CAPTION_BELOW: f32 = 10.0;
const PART_APART: f32 = 24.0;
/// How many servers of other Projects, and how many pages, the page lists at the most; the servers that do not fit are counted.
const OTHERS_MOST: usize = 4;
const PAGES_MOST: usize = 4;

/// What a row stands for, as the window knows it again after the lists were made anew: a server of a Computer by the port that the Computer says it on, or a page that was seen by the
/// address it is opened at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Server { computer: Option<String>, port: u16 },
    Page { computer: Option<String>, url: String },
}

/// A server that a Computer has listening, as the sources say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Server {
    /// The Computer: none for the one the window runs on.
    pub(super) computer: Option<String>,
    /// How a row says the Computer: `This Mac`, or the name that the Computer was given with `SSH`.
    pub(super) place: String,
    /// The port, as the Computer itself says it (the remote's, for a Computer that is reached over SSH).
    pub(super) port: u16,
    /// A pane of a tab of this Project found it listening. Nothing else makes a server the Project's.
    pub(super) mine: bool,
    /// The name that the person gave a forward of it.
    pub(super) label: Option<String>,
    /// Where it is reached on this Mac when it is forwarded to another port.
    pub(super) alias: Option<u16>,
}

/// One row, as it is said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) key: Key,
    pub(super) title: String,
    /// What stands at the right: the Computer of a server, the host of a page.
    pub(super) aside: String,
    /// The line that a rest on the row says: where it goes.
    pub(super) tip: String,
    pub(super) probe: String,
}

/// A caption and its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) caption: String,
    pub(super) rows: Vec<Row>,
}

/// The whole page: its parts in the order they are drawn, and how many servers did not fit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) parts: Vec<Part>,
    pub(super) more: usize,
}

impl Layout {
    /// The rows in the order the keys walk them.
    pub(super) fn keys(&self) -> Vec<Key> {
        self.parts.iter().flat_map(|part| part.rows.iter().map(|row| row.key.clone())).collect()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.parts.iter().all(|part| part.rows.is_empty())
    }

    /// Which child of the element that scrolls the page the row `n` (by the order of `keys`) is: the room above the first caption is the first child, and each part is its caption and its rows.
    pub(super) fn child_of(&self, n: usize) -> Option<usize> {
        let (mut child, mut left) = (1, n);
        for part in &self.parts {
            child += 1;
            if left < part.rows.len() {
                return Some(child + left);
            }
            left -= part.rows.len();
            child += part.rows.len();
        }
        None
    }
}

/// What a server row says of where the Computer reaches it: for a forward that has another port here, both ports; else the plain address.
fn server_tip(server: &Server) -> String {
    match (&server.computer, server.alias) {
        (None, _) => format!("http://localhost:{}", server.port),
        (Some(_), Some(alias)) => format!("{} \u{2190} {}", format!("http://127.0.0.1:{alias}"), format!("127.0.0.1:{}", server.port)),
        (Some(_), None) => tr_f!("Forwards 127.0.0.1:{remote} over SSH and opens it here", remote = server.port),
    }
}

fn server_row(server: &Server) -> Row {
    let aside = match &server.label {
        Some(label) => format!("{label} \u{b7} {}", server.place),
        None => server.place.clone(),
    };
    Row {
        key: Key::Server { computer: server.computer.clone(), port: server.port },
        title: format!("localhost:{}", server.port),
        aside,
        tip: server_tip(server),
        probe: format!("browser-open-port-{}", server.port),
    }
}

/// The page, made from what the sources say. `project` is what the Project in front is called (none where the tab is in no Project), `computer` the Computer the pages were seen on,
/// `servers` what it has listening and `seen` what was opened lately in this Project, newest first.
///
/// With a Project the servers of its panes come first, under the Project's name, and the others after them as `Other servers`: they are the same Computer's, and no pane of the Project
/// found them. Without one nothing can be said to be the Project's, and all of them are `Servers`. A page whose address is the root of a server that is listed is not listed again: the
/// server's row opens it.
pub(super) fn layout(project: Option<&str>, computer: &Option<String>, servers: &[Server], seen: &[Seen]) -> Layout {
    let order = |server: &&Server| (server.computer.is_some(), server.computer.clone(), server.port);
    let mut mine: Vec<&Server> = servers.iter().filter(|server| server.mine).collect();
    let mut others: Vec<&Server> = servers.iter().filter(|server| !server.mine).collect();
    mine.sort_by_key(order);
    others.sort_by_key(order);
    let mut parts = Vec::new();
    let mut more = 0;
    match project {
        Some(name) => {
            if !mine.is_empty() {
                parts.push(Part { caption: tr_f!("Project servers \u{b7} {project}", project = name), rows: mine.into_iter().map(server_row).collect() });
            }
            if !others.is_empty() {
                more = others.len().saturating_sub(OTHERS_MOST);
                others.truncate(OTHERS_MOST);
                parts.push(Part { caption: tr!("Other servers").to_string(), rows: others.into_iter().map(server_row).collect() });
            }
        }
        None => {
            mine.extend(others);
            mine.sort_by_key(order);
            if !mine.is_empty() {
                parts.push(Part { caption: tr!("Servers").to_string(), rows: mine.into_iter().map(server_row).collect() });
            }
        }
    }
    let roots: HashSet<String> = servers.iter().flat_map(|server| [format!("http://localhost:{}/", server.port), format!("http://127.0.0.1:{}/", server.port)]).collect();
    let rows: Vec<Row> = seen
        .iter()
        .filter(|page| !roots.contains(&page.url))
        .take(PAGES_MOST)
        .enumerate()
        .map(|(n, page)| Row {
            key: Key::Page { computer: computer.clone(), url: page.url.clone() },
            title: page.label.clone(),
            aside: page.host.clone(),
            tip: page.url.clone(),
            probe: format!("browser-start-page-{n}"),
        })
        .collect();
    if !rows.is_empty() {
        let caption = if project.is_some() { tr!("Recent in this project") } else { tr!("Recent pages") };
        parts.push(Part { caption: caption.to_string(), rows });
    }
    Layout { parts, more }
}

/// The address as the Computer that a page belongs to says it. A page that is opened on another Computer is reached over a forward, at `http://127.0.0.1:<local port>`; that port is
/// a number of this Mac and means nothing on any other, so what is kept is the port on the Computer (`localhost:<its port>`), which the address bar takes and forwards again. A loopback
/// address that is no forward that is known (one that is gone since) and a secure one (the road forwards plain pages only) are not kept: what they were cannot be said.
/// `aliases` are the forwards of the Computer as `(local, remote)`.
pub(super) fn unalias(url: &str, aliases: &[(u16, u16)]) -> Option<String> {
    let url = url.trim();
    let Some(head) = url.get(..7) else { return Some(url.to_string()) };
    let plain = head.eq_ignore_ascii_case("http://");
    let rest = if plain { &url[7..] } else { url.split_once("://").map_or(url, |(_, rest)| rest) };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let (host, port) = authority.rsplit_once(':').map_or((authority, None), |(host, port)| (host, port.parse::<u16>().ok()));
    if !matches!(host.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "[::1]" | "0.0.0.0") {
        return Some(url.to_string());
    }
    let remote = aliases.iter().find(|(local, _)| Some(*local) == port).map(|(_, remote)| *remote)?;
    plain.then(|| format!("http://localhost:{remote}{tail}"))
}

/// The text that a key puts in the address bar when the keyboard is on the page and not in the bar: one letter, digit or plain mark of the address, with Shift or without. A chord, a
/// space (which presses a row) and what is no address character are not text. A keystroke that names one character and carries none (what a script's `key q` sends) is that character.
pub(super) fn typed_text(keystroke: &gpui_kit::Keystroke) -> Option<String> {
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
        return None;
    }
    let text = match keystroke.key_char.as_deref() {
        Some(text) => text,
        None if !modifiers.shift && keystroke.key.chars().count() == 1 => keystroke.key.as_str(),
        None => return None,
    };
    let mut chars = text.chars();
    let (first, rest) = (chars.next()?, chars.next());
    (rest.is_none() && (first.is_alphanumeric() || ".:/-_@%&=+~".contains(first))).then(|| text.to_string())
}

/// What a scripted run stands in for the sources with: the ports that the Project's panes found, the ones that other panes found, and the Project in front. Nothing here is a real
/// server, and nothing is probed: a press on a row goes the road of the address bar into the stand-in for the person's pages.
#[cfg(feature = "offscreen")]
#[derive(Clone, Debug, Default)]
pub(crate) struct Fixture {
    /// The Project in front, when the script says one (`Some(None)` says there is none); left unsaid, it is the tab's own.
    pub(crate) project: Option<Option<String>>,
    pub(crate) mine: Vec<u16>,
    pub(crate) others: Vec<u16>,
}

/// What the window keeps for the start page.
#[derive(Default)]
pub(super) struct Start {
    /// The pages opened in this window, by Computer, Project and browser. Memory only: nothing of it is written, and `Clear browsing data` takes it away.
    pub(super) recents: Recents,
    /// One handle for each row, kept from one frame to the next so that the keyboard stays on a row while the lists are made again under it.
    stops: RefCell<HashMap<Key, FocusHandle>>,
    /// The rows that the last frame drew, in order: where the keys can go, and what is in the tree for the keyboard to be on.
    pub(super) shown: RefCell<Vec<Key>>,
    /// What scrolls the page, and the row (by its place in `shown`) that the keyboard was on at the last frame, so that a row it comes to is brought into sight once.
    scroll: ScrollHandle,
    lit: Cell<Option<usize>>,
    /// The address that the person asked for in the pictures of the agent's browser and where they asked it: the page that comes to that address is a page they opened.
    asked: Option<(Scope, String)>,
    #[cfg(feature = "offscreen")]
    pub(super) fixture: Option<Fixture>,
}

impl Workspace {
    /// The folder of the Project that the tab in front is in, which is the Project of the Browser while it is drawn there.
    fn browser_project(&self) -> Option<PathBuf> {
        let tab = self.tabs.get(self.active)?;
        self.tab_group(tab).map(Path::to_path_buf)
    }

    /// The Project the start page is for, as `(its key in a scope, what it is called)`.
    fn browser_start_project(&self) -> (Option<String>, Option<String>) {
        #[cfg(feature = "offscreen")]
        {
            if let Some(said) = self.browser.start.fixture.as_ref().and_then(|fixture| fixture.project.clone()) {
                return (said.clone(), said);
            }
        }
        match self.browser_project() {
            Some(root) => (Some(crate::os_fs::plain(&root).to_string_lossy().to_string()), Some(self.config.project_name(&root))),
            None => (None, None),
        }
    }

    /// Which browser the pages are opened in: the person's own pages, with the store of this data folder, or the pictures of the agent's browser. What one saw is not the other's.
    fn browser_profile(&self) -> String {
        if self.native_person() { format!("person:{}", crate::browser::profile::root().display()) } else { "pictures".to_string() }
    }

    /// Where a page that is opened now is seen: this Computer, the Project in front and the browser that shows it.
    pub(super) fn browser_scope(&self) -> Scope {
        Scope { computer: self.machine.clone(), project: self.browser_start_project().0, profile: self.browser_profile() }
    }

    /// How a row says this Computer.
    fn browser_place(&self) -> String {
        match self.machine.as_deref() {
            None => crate::sidebar::this_mac_label(&self.config.this_mac_name),
            Some(name) => tr_f!("{name} \u{b7} SSH", name = name),
        }
    }

    /// The ports that the panes of the tabs of the Project at `root` found listening.
    fn browser_project_ports(&self, root: &Path, cx: &gpui_kit::App) -> Vec<u16> {
        let mut ports = Vec::new();
        for tab in &self.tabs {
            if !self.tab_group(tab).is_some_and(|group| crate::os_fs::same_place(group, root)) {
                continue;
            }
            let mut ids = tab.root.leaves();
            ids.extend(self.float.panes(tab));
            for id in ids {
                if let Some(pane) = self.panes.get(&id) {
                    ports.extend(pane.terminal.read(cx).ports.iter().copied());
                }
            }
        }
        crate::facts::tidy_ports(ports)
    }

    /// What this Computer has listening, from the same facts that the strip of ports reads (`browser_local_ports`, `browser_remote_ports`), each marked as the Project's or not.
    fn browser_start_servers(&self, cx: &gpui_kit::App) -> Vec<Server> {
        let place = self.browser_place();
        #[cfg(feature = "offscreen")]
        {
            if let Some(fixture) = &self.browser.start.fixture {
                let one = |port: &u16, mine: bool| Server { computer: self.machine.clone(), place: place.clone(), port: *port, mine, label: None, alias: None };
                return fixture.mine.iter().map(|port| one(port, true)).chain(fixture.others.iter().map(|port| one(port, false))).collect();
            }
        }
        let mine: HashSet<u16> = self.browser_project().map(|root| self.browser_project_ports(&root, cx)).unwrap_or_default().into_iter().collect();
        match self.machine.as_deref() {
            None => {
                let all = self.panes.values().flat_map(|held| held.terminal.read(cx).ports.iter().copied());
                crate::facts::tidy_ports(all)
                    .into_iter()
                    .map(|port| Server { computer: None, place: place.clone(), port, mine: mine.contains(&port), label: None, alias: None })
                    .collect()
            }
            Some(machine) => self
                .browser_remote_ports(cx)
                .into_iter()
                .map(|entry| Server {
                    computer: Some(machine.to_string()),
                    place: place.clone(),
                    port: entry.remote,
                    mine: mine.contains(&entry.remote),
                    label: entry.label,
                    alias: entry.local.filter(|local| *local != entry.remote),
                })
                .collect(),
        }
    }

    /// The page as the sources say it now.
    pub(super) fn browser_start_layout(&self, cx: &gpui_kit::App) -> Layout {
        let name = self.browser_start_project().1;
        let servers = self.browser_start_servers(cx);
        let scope = self.browser_scope();
        layout(name.as_deref(), &self.machine, &servers, self.browser.start.recents.list(&scope))
    }

    /// Whether the place of a page is the start page's now: the person's own pages have a blank tab in front with nothing over it, or the pictures of the agent's browser are at rest or at a
    /// blank page. A page that is loading, one that did not load, a browser that did not start or cannot (`Conn::NoBrowser`), and a card over the page are not empty and are said as they are.
    pub(super) fn browser_start_wanted(&self) -> bool {
        if self.native_person() {
            return self.native_start_place();
        }
        match &self.browser.conn {
            Conn::Off | Conn::Idle => true,
            Conn::Live(_) => !self.browser.at.loading && (self.browser.at.url.is_empty() || self.browser.at.url == "about:blank"),
            _ => false,
        }
    }

    /// Which of `rows` has the keyboard.
    pub(super) fn browser_start_on(&self, rows: &[Key], window: &Window, cx: &gpui_kit::App) -> Option<usize> {
        rows.iter().position(|key| self.start_stop(key, cx).is_focused(window))
    }

    /// The handle of the row `key`, made on the first ask and the same on every later one.
    fn start_stop(&self, key: &Key, cx: &gpui_kit::App) -> FocusHandle {
        self.browser.start.stops.borrow_mut().entry(key.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// Whether the start page is what stands in the room of the page now.
    pub(super) fn browser_start_shows(&self, cx: &gpui_kit::App) -> bool {
        self.browser_start_wanted() && !self.browser_start_layout(cx).is_empty()
    }

    /// The start page, where the place of a page is its own and there is something to offer; none otherwise (the caller says how to begin, as it always did).
    pub(super) fn browser_start(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let layout = self.browser_start_layout(cx);
        if layout.is_empty() {
            return None;
        }
        Some(self.browser_start_view(layout, cx))
    }

    /// What a scripted run says to the start page (`browserstart` of `harness.rs`): the stand-in sources, and a page seen. Words: `project NAME` (or `none`), `mine PORT...`, `others PORT...`,
    /// `visit URL TITLE...` (kept as any visit is, and refused where any visit would be) and `off` (the real sources again). Ok(Some(kept)) says whether a visit was kept; Err is the word that is none of these.
    #[cfg(feature = "offscreen")]
    pub(crate) fn browser_start_stand_in(&mut self, words: &str, cx: &mut Context<Self>) -> Result<Option<bool>, String> {
        let mut words = words.split_whitespace();
        let verb = words.next().unwrap_or_default();
        let ports = |words: std::str::SplitWhitespace| words.filter_map(|word| word.parse::<u16>().ok()).collect::<Vec<u16>>();
        let kept = match verb {
            "project" => {
                let said = words.next().filter(|name| *name != "none").map(str::to_string);
                self.browser.start.fixture.get_or_insert_with(Fixture::default).project = Some(said);
                None
            }
            "mine" => {
                self.browser.start.fixture.get_or_insert_with(Fixture::default).mine = ports(words);
                None
            }
            "others" => {
                self.browser.start.fixture.get_or_insert_with(Fixture::default).others = ports(words);
                None
            }
            "off" => {
                self.browser.start.fixture = None;
                None
            }
            "visit" => {
                let url = words.next().unwrap_or_default().to_string();
                let title = words.collect::<Vec<_>>().join(" ");
                let scope = self.browser_scope();
                Some(self.browser_note_visit(&scope, &url, &title))
            }
            other => return Err(other.to_string()),
        };
        cx.notify();
        Ok(kept)
    }

    /// The probe name that the strip of ports gave the first of its chips, which a script still presses: `browser-open-local-port` on this Mac and `browser-open-in-panel` on another Computer.
    fn first_server_name(&self) -> &'static str {
        if self.machine.is_some() { "browser-open-in-panel" } else { "browser-open-local-port" }
    }

    fn browser_start_view(&self, layout: Layout, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // What the page holds are children of the one element that scrolls, each as wide as the column: `Layout::child_of` says which child is which row, so that the keyboard that walks
        // down the rows brings each into sight (`browser_start_follow`).
        let in_column = |part: gpui_kit::Div| part.w(relative(COLUMN_SHARE)).max_w(px(COLUMN)).flex_none();
        let mut page = div()
            .id("browser-start")
            .w_full()
            .h_full()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .overflow_y_scroll()
            .track_scroll(&self.browser.start.scroll)
            .child(div().h(px(TOP)).flex_none());
        let mut shown = Vec::new();
        let mut first_server = true;
        for (at, part) in layout.parts.iter().enumerate() {
            let caption = in_column(div())
                .mt(px(if at == 0 { 0.0 } else { PART_APART }))
                .mb(px(CAPTION_BELOW))
                .flex()
                .items_center()
                .gap(px(9.0))
                .text_size(px(13.0))
                .font_weight(crate::theme::medium())
                .text_color(theme.text_dim)
                .child(div().flex_none().max_w(relative(0.8)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(SharedString::from(part.caption.clone())))
                .child(div().flex_1().h(px(1.0)).bg(design::line(&theme, Tone::Raised)));
            page = page.child(caption);
            for row in &part.rows {
                let wrapped = matches!(row.key, Key::Server { .. }) && std::mem::take(&mut first_server);
                let element = in_column(div()).child(self.browser_start_row(row, shown.len(), cx));
                // The first server keeps the name of the chip that opened it before this page stood here.
                page = page.child(if wrapped {
                    probe::named(element, || self.first_server_name().to_string()).into_any_element()
                } else {
                    element.into_any_element()
                });
                shown.push(row.key.clone());
            }
        }
        if layout.more > 0 {
            page = page.child(
                in_column(div())
                    .mt(px(CAPTION_BELOW))
                    .px(px(ROW_ACROSS))
                    .text_size(px(12.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(tr_f!("+{n} more", n = layout.more))),
            );
        }
        *self.browser.start.shown.borrow_mut() = shown;
        probe::named(page.child(div().h(px(BOTTOM)).flex_none()), || "browser-start".to_string()).into_any_element()
    }

    /// One row: the tile, the words, and at the right what the row is of and the chevron that says it goes. A press opens it (`browser_start_open`); a key on it walks the rows
    /// (`browser_start_key`), and Enter and Space press it, as for every stop of the Tab key.
    fn browser_start_row(&self, row: &Row, index: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let handle = self.start_stop(&row.key, cx);
        let fill = design::hover(&theme, Tone::Raised);
        let icon = if matches!(row.key, Key::Server { .. }) { assets::GLOBE } else { assets::FILE_TEXT };
        let tile = div()
            .size(px(TILE))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Mark)
            .bg(fill)
            .edged(design::edge_on(&theme, fill))
            .child(svg().path(icon).size(px(14.0)).flex_none().text_color(theme.text_dim));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(7.0))
            .child(tile)
            .child(
                div()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_size(px(13.0))
                    .font_weight(crate::theme::medium())
                    .text_color(theme.text)
                    .child(SharedString::from(row.title.clone())),
            );
        let aside = div()
            .flex_none()
            .max_w(relative(0.5))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(div().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(row.aside.clone())))
            .child(svg().path(assets::CHEVRON_RIGHT).size(px(12.0)).flex_none().text_color(theme.text_faint));
        let key = row.key.clone();
        let spoken = SharedString::from(format!("{}, {}", row.title, row.aside));
        let line = div()
            .id(("browser-start-row", index))
            .w_full()
            .px(px(ROW_ACROSS))
            .py(px(ROW_DOWN))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(7.0))
            .shaped(Form::Control)
            .cursor_pointer()
            .hover(move |style| style.bg(fill))
            .active(move |style| style.bg(design::pressed(&theme, Tone::Raised)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.browser_start_key(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .tooltip(widgets::tip_with(tr!("Open in Browser").to_string(), row.tip.clone(), theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.browser_start_open(key.clone(), window, cx);
                cx.stop_propagation();
            }))
            .child(words)
            .child(aside);
        // A press on a row is the row's: the page behind it (the pictures of the agent's browser) is not pressed through it.
        let line = controls::key_stop(line, &handle, format!("browser-start-{index}"), &theme).on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        });
        probe::named(line.role(gpui_kit::Role::Button).aria_label(spoken), {
            let name = row.probe.clone();
            move || name.clone()
        })
        .into_any_element()
    }

    /// A row is pressed. What it stands for is asked of the sources again first: a server that stopped, or a page that was cleared away, says so in the line at the foot and the list is made
    /// again, and nothing is opened that the row did not say. What is there goes the road that typing it goes: the forwards and the refusals of the address bar.
    pub(super) fn browser_start_open(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            Key::Server { computer, port } => {
                let still = computer == self.machine && self.browser_start_servers(cx).iter().any(|server| server.port == port && server.computer == computer);
                if !still {
                    self.browser_say(tr_f!("localhost:{port} is not listening any more", port = port), Notice::Trouble, cx);
                    return;
                }
                match self.machine {
                    None => self.browser_open_url(&format!("http://localhost:{port}"), window, cx),
                    Some(_) => self.browser_open_remote_port(port, window, cx),
                }
            }
            Key::Page { computer, url } => {
                let scope = self.browser_scope();
                let still = computer == self.machine && self.browser.start.recents.list(&scope).iter().any(|seen| seen.url == url);
                if !still {
                    self.browser_say(tr!("That page is not in the list any more").to_string(), Notice::Trouble, cx);
                    return;
                }
                self.browser_open_url(&url, window, cx);
            }
        }
    }

    /// The keyboard goes to the row `key`.
    fn browser_start_focus(&mut self, key: &Key, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.start_stop(key, cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// Down from an address bar that has nothing typed in it goes to the first row, while the start page is what is drawn. Whether it did.
    pub(super) fn browser_start_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(first) = self.browser.start.shown.borrow().first().cloned() else { return false };
        let empty = self.browser.field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window) && field.read(cx).text().is_empty());
        if !empty {
            return false;
        }
        self.browser_start_focus(&first, window, cx);
        true
    }

    /// A key that went down on the start page, on a row of it or on the page's own handle. The arrows walk the rows (they come round at the ends, a key that is held stops there; Up from the first row
    /// goes back to the bar), Home and End go to the first and the last, and a letter or a digit begins an address in the bar, so that nothing typed is lost to a row. Enter and Space are
    /// the row's press and are not taken here. Whether the key was the page's.
    pub(super) fn browser_start_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let shown = self.browser.start.shown.borrow().clone();
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let on = self.browser_start_on(&shown, window, cx);
        let key = keystroke.key.as_str();
        if !shown.is_empty() && !(modifiers.control || modifiers.alt || modifiers.platform || modifiers.function || modifiers.shift) {
            match (key, on) {
                ("down", None) => {
                    self.browser_start_focus(&shown[0], window, cx);
                    return true;
                }
                ("up", Some(0)) if !event.is_held => {
                    self.browser_edit_address(window, cx);
                    return true;
                }
                ("down" | "up" | "home" | "end", Some(at)) => {
                    if let Some(to) = controls::walk(key, at, shown.len(), event.is_held).filter(|to| *to != at) {
                        self.browser_start_focus(&shown[to], window, cx);
                    }
                    return true;
                }
                _ => {}
            }
        }
        let Some(text) = typed_text(keystroke) else { return false };
        self.browser_edit_address(window, cx);
        if let Some(field) = self.browser.field.clone() {
            field.update(cx, |field, cx| field.type_text(&text, window, cx));
        }
        true
    }

    /// With every frame, before it is built: the rows that went (a server stopped, a page was cleared, the page that is blank is not any more) are let go of, and the keyboard that was on
    /// one of them goes back to where it was before: the address bar of a blank page of the person's own pages, and the page's own handle otherwise. A handle that no element of the frame
    /// has leaves the path of the keyboard through the window empty, and every key of the window is heard by nothing (`seat_tests`).
    pub(super) fn browser_start_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.browser_start_forget_closed();
        if !self.browser_shown() {
            return;
        }
        self.browser.start.shown.borrow_mut().clear();
        let layout = if self.browser_start_wanted() { self.browser_start_layout(cx) } else { Layout::default() };
        let keys = layout.keys();
        // A row that the keyboard came to since the last frame (an arrow, the Tab key, a press) is brought into sight, once: a page taller than its room does not scroll under the keys.
        let lit = keys.iter().position(|key| self.start_stop(key, cx).is_focused(window));
        if self.browser.start.lit.replace(lit) != lit {
            if let Some(child) = lit.and_then(|at| layout.child_of(at)) {
                self.browser.start.scroll.scroll_to_item(child);
            }
        }
        let wanted: HashSet<Key> = keys.into_iter().collect();
        let lost: Vec<FocusHandle> = {
            let mut stops = self.browser.start.stops.borrow_mut();
            let gone: Vec<Key> = stops.keys().filter(|key| !wanted.contains(*key)).cloned().collect();
            gone.iter().filter_map(|key| stops.remove(key)).collect()
        };
        if !lost.iter().any(|handle| handle.is_focused(window)) {
            return;
        }
        if self.native_person() && self.native_start_place() {
            self.native_blank_address(window, cx);
        } else {
            let focus = self.browser.focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    // ---- the pages that were opened ------------------------------------------------------------------------------------------------

    /// The pages that were kept for a Project that no tab of this window is in any more are let go of: a Project that was closed is not remembered. What was kept for a tab that is in no Project
    /// stays as long as the window does. It costs nothing while no page is kept.
    fn browser_start_forget_closed(&mut self) {
        if self.browser.start.recents.is_empty() {
            return;
        }
        #[cfg(feature = "offscreen")]
        {
            // A scripted run that stands in for the Project has no tab of it to look for.
            if self.browser.start.fixture.as_ref().is_some_and(|fixture| fixture.project.is_some()) {
                return;
            }
        }
        let open: HashSet<String> = self.tabs.iter().filter_map(|tab| self.tab_group(tab)).map(|root| crate::os_fs::plain(root).to_string_lossy().to_string()).collect();
        self.browser.start.recents.retain(|scope| scope.project.as_ref().is_none_or(|project| open.contains(project)));
    }

    /// What a page was opened at, as its Computer says it (`unalias`): the forwards that this Computer has, the ones of the file and the ones that are up.
    fn browser_aliases(&self, machine: &str) -> Vec<(u16, u16)> {
        let mut aliases: Vec<(u16, u16)> = crate::forward::active_for_machine(machine).into_iter().map(|(local, remote, _)| (local, remote)).collect();
        aliases.extend(self.config.forwards.iter().filter(|forward| forward.machine.trim().eq_ignore_ascii_case(machine.trim())).map(|forward| (forward.local, forward.remote)));
        aliases
    }

    /// A page was seen in `scope`: it is kept for the start page if it may be (`Recents::note`). True when the list changed.
    pub(super) fn browser_note_visit(&mut self, scope: &Scope, url: &str, title: &str) -> bool {
        let url = match scope.computer.as_deref() {
            Some(machine) => unalias(url, &self.browser_aliases(machine)),
            None => Some(url.to_string()),
        };
        let Some(url) = url else { return false };
        self.browser.start.recents.note(scope, &url, title)
    }

    /// An address was asked for in the pictures of the agent's browser, by the person: the page that comes to it is theirs and is kept (`browser_start_seen`).
    pub(super) fn browser_start_asked(&mut self, url: &str) {
        let scope = self.browser_scope();
        self.browser.start.asked = Some((scope, url.to_string()));
    }

    /// The pictures said where the page is: if it is the one that the person asked for and it has loaded, it is kept with the title it has. Another page ends the asking: what
    /// the agent does in the same browser afterwards is not the person's.
    pub(super) fn browser_start_seen(&mut self) {
        let Some((scope, url)) = self.browser.start.asked.clone() else { return };
        let at = &self.browser.at;
        if !same_address(&at.url, &url) {
            if !at.loading {
                self.browser.start.asked = None;
            }
            return;
        }
        if at.loading {
            return;
        }
        let (url, title) = (at.url.clone(), at.title.clone());
        self.browser_note_visit(&scope, &url, &title);
    }
}
