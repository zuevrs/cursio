//! What the list of the `+` says of the tools, in two blocks that are never mixed: `Tools in this Thread` (one row for each server the Thread has, its name said once, what it gives where
//! Cursio knows that) and `Tools in new Threads` (what a Thread that is started now would be given, and the way to the page where that is set). It was a chip of the card's row, `MCP servers`,
//! which named Cursio's own server twice (`cursio mcp`, the name that the Thread was started with, and `cursio`, the name that the agent's calls carry), said nothing of what it gives, and made the
//! card two rows high.
//!
//! The built-in catalog comes from the same server options as the Thread.
//! An external server may have gone away since its last call.

mod catalog;

use super::*;
use crate::chat::{Rows, RowsMark};
use crate::config::ChatTools;

/// A server that the agent has called a tool of in this Thread, as its calls name it, and how many calls there were. What the window SAW: it is no state of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    pub server: String,
    pub calls: usize,
}

/// What one row says of its server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Cursio's own server, given to this Thread: the level it was started with, how many tools that level serves, and whether they only look.
    Given { level: ChatTools, tools: usize, read_only: bool },
    /// Cursio's own server, which the engine said did not reach the agent: its one sentence of why (`chat::Quiet::reason`).
    LeftOut(String),
    /// Cursio's own server, where the Thread was started without tools.
    Off,
    /// Any other server: only what the calls showed.
    Other,
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    /// The server as it is called: `mcp_setup::NAME` for Cursio's own, else the name that the agent's calls carry.
    pub server: String,
    pub kind: Kind,
    /// How many calls of the server the Thread saw (none yet: 0). Cursio's own row says what it gives and leaves the calls to the Thread's own rows.
    pub calls: usize,
}

/// Whether a name that the calls of an agent carry is Cursio's own server (`cursio mcp install` and the Thread's own start both give it as `mcp_setup::NAME`).
pub(super) fn is_cursio(server: &str) -> bool {
    server.trim().eq_ignore_ascii_case(crate::mcp_setup::NAME)
}

/// What the rows of a Thread say of the servers its agent called a tool of: a server is one entry, in the order of its first call, with the count of its calls. The window asks on every
/// frame, so the rows are read once and then only what changed in them: a Thread grows at its end, but a call made while a message waits in the queue is put in BEFORE that message
/// (`ChatLog::add`), and a call that is told again may bring a new title. `Rows::first_changed_since` says from which row to look again; the calls counted from there on are taken back and
/// counted anew, so that what is held is always what reading every row from the first would give, in the same order.
#[derive(Default)]
pub(super) struct Tally {
    seen: Vec<Seen>,
    /// The place in `seen` of each server, by the name its calls carry: a call finds its server without walking the ones before it, which a Thread that called thousands of servers cannot afford for every call.
    places: HashMap<String, usize>,
    /// The rows that were counted as a call of a server, in order, with the server's place in `seen`: what taking back from a row on needs.
    counted: Vec<(usize, usize)>,
    /// How many rows were read, and the rows they were (none before the first look).
    upto: usize,
    mark: Option<RowsMark>,
}

impl ChatView {
    pub(crate) fn assistant_called_servers(&self) -> Vec<String> {
        self.tool_calls.seen().iter().filter(|row| !is_cursio(&row.server)).map(|row| row.server.clone()).collect()
    }

    pub(crate) fn assistant_tools(&self, cx: &App) -> Option<Vec<String>> {
        let log = self.terminal.read(cx).chat()?;
        if log.quiet_of(chat::QuietKey::Tools).is_some() {
            return None;
        }
        options_of(self.tools_level).as_ref().map(crate::mcp::cost::assistant_tool_names)
    }
}

impl Tally {
    /// The servers that were called, in the order of their first call.
    pub(super) fn seen(&self) -> &[Seen] {
        &self.seen
    }

    /// How many rows were read.
    #[cfg(test)]
    pub(super) fn upto(&self) -> usize {
        self.upto
    }

    /// Reuse the call indices on the common path. After a replay the
    /// previous assistant's indices can point to unrelated rows.
    fn history(&self, rows: &Rows) -> Vec<catalog::Entry> {
        let items: &[Item] = rows;
        fn identity(item: &Item) -> Option<(&str, &str)> {
            match item {
                Item::Tool(tool) => chat_tools::server_and_tool(&tool.title),
                _ => None,
            }
        }
        if self.upto == rows.len() && self.mark.is_some_and(|mark| rows.first_changed_since(mark) >= self.upto) {
            catalog::history(self.counted.iter().filter_map(|&(row, _)| identity(&items[row])))
        } else {
            catalog::history(items.iter().filter_map(identity))
        }
    }

    /// Brings what is held up to the rows as they are now. Rows that are as they were are not read again, and a Thread that was not changed is not read at all.
    pub(super) fn read(&mut self, rows: &Rows) {
        let first = self.mark.map_or(0, |mark| rows.first_changed_since(mark));
        let len = rows.len();
        self.mark = Some(rows.mark());
        if first >= self.upto && len == self.upto {
            return;
        }
        let items: &[Item] = rows;
        self.read_from(first, len, |at| match &items[at] {
            Item::Tool(tool) => Some(tool.title.as_str()),
            _ => None,
        });
    }

    /// The rows from `first` on (all that there are, `len`, where that is further) are read again: `title_at` gives the title of the call that a row is, none for a row that is no call.
    fn read_from<'a>(&mut self, first: usize, len: usize, title_at: impl Fn(usize) -> Option<&'a str>) {
        let keep = first.min(self.upto).min(len);
        self.take_back(keep);
        for row in keep..len {
            let Some((server, _)) = title_at(row).and_then(chat_tools::server_and_tool) else { continue };
            let at = match self.places.get(server) {
                Some(&at) => at,
                None => {
                    self.seen.push(Seen { server: server.to_string(), calls: 0 });
                    self.places.insert(server.to_string(), self.seen.len() - 1);
                    self.seen.len() - 1
                }
            };
            self.seen[at].calls += 1;
            self.counted.push((row, at));
        }
        self.upto = len;
    }

    /// What was counted from row `keep` on is not counted. A server whose calls all stood there was not called before them, so it is no entry any more: those are always the last ones, for
    /// the entries are in the order of the first call.
    fn take_back(&mut self, keep: usize) {
        while let Some(&(row, at)) = self.counted.last() {
            if row < keep {
                break;
            }
            self.counted.pop();
            if let Some(one) = self.seen.get_mut(at) {
                one.calls = one.calls.saturating_sub(1);
            }
        }
        while self.seen.last().is_some_and(|one| one.calls == 0) {
            if let Some(gone) = self.seen.pop() {
                self.places.remove(&gone.server);
            }
        }
    }
}

/// The rows of the list for a Thread started with `level` of Cursio's tools, whose agent's calls were `seen`, and about which the engine said `left_out` (why none of Cursio's tools reached the
/// agent) or nothing. Cursio's own server is the first row whatever name the calls carry for it (one row, never two); the others follow in the order of their first call.
pub(super) fn tool_rows(level: ChatTools, seen: &[Seen], left_out: Option<&str>) -> Vec<Row> {
    let own_calls: usize = seen.iter().filter(|one| is_cursio(&one.server)).map(|one| one.calls).sum();
    let kind = match (given_at(level), left_out) {
        (None, _) => Kind::Off,
        (Some(_), Some(why)) => Kind::LeftOut(why.to_string()),
        (Some(given), None) => given,
    };
    let mut rows = vec![Row { server: crate::mcp_setup::NAME.to_string(), kind, calls: own_calls }];
    rows.extend(seen.iter().filter(|one| !is_cursio(&one.server)).map(|one| Row { server: one.server.clone(), kind: Kind::Other, calls: one.calls }));
    rows
}

/// What the Thread was given at `level`, from the same flags that start `cursio mcp` for it (`ChatTools::serve`); none where the level gives no tools.
fn given_at(level: ChatTools) -> Option<Kind> {
    let options = options_of(level)?;
    Some(Kind::Given { level, tools: served(level), read_only: options.read_only })
}

/// What `cursio mcp` is started with at `level`.
fn options_of(level: ChatTools) -> Option<crate::mcp::Options> {
    let flags: Vec<String> = level.serve()?.iter().map(|flag| flag.to_string()).collect();
    crate::mcp::Options::parse(&flags).ok()
}

/// How many tools Cursio's server serves at `level`, counted once for the three levels by the call that starts no server (`mcp::cost::served_by`, which the Tools page counts with too): the list of
/// tools does not change while Cursio runs, and a row is drawn on every frame.
fn served(level: ChatTools) -> usize {
    static COUNTS: std::sync::OnceLock<[usize; 3]> = std::sync::OnceLock::new();
    let at = match level {
        ChatTools::None => return 0,
        ChatTools::Read => 0,
        ChatTools::Panes => 1,
        ChatTools::All => 2,
    };
    COUNTS.get_or_init(|| [ChatTools::Read, ChatTools::Panes, ChatTools::All].map(|level| options_of(level).map_or(0, |options| crate::mcp::cost::served_by(&options).tools)))[at]
}

// ---- the drawing -------------------------------------------------------------------------------------------------------------------

/// Calls can outlive a connection. Never let them replace a refusal or an off state.
fn at_right(row: &Row) -> Option<String> {
    match &row.kind {
        Kind::Given { read_only: true, .. } => Some(tr!("Read only").to_string()),
        Kind::Given { .. } => None,
        Kind::LeftOut(_) => Some(tr!("Unavailable").to_string()),
        Kind::Off => Some(tr!("off for this Thread").to_string()),
        Kind::Other => Some(tr!("Tool calls").to_string()),
    }
}

/// The line under the name: what the level gives, in the words of the Tools page (`what_a_level_gives`), or why none of Cursio's tools reached the agent, in the colour of a word that says a state.
/// Each is said as it was written, with its full stop: the words of one level are two sentences, and cutting the stop of the last would leave the stop of the first standing alone.
fn under(row: &Row, theme: Theme) -> Option<(String, gpui_kit::Hsla)> {
    match &row.kind {
        Kind::Given { level, .. } => crate::settings_ui::what_a_level_gives(*level).map(|words| (words.to_string(), dim(theme))),
        Kind::LeftOut(why) => Some((why.clone(), theme.warn)),
        Kind::Off | Kind::Other => None,
    }
}

/// One server in the list: its name, and at the right what is known of it; a line under them where there is more to say.
fn tool_line(row: &Row, theme: Theme) -> AnyElement {
    let slug = crate::probe::slug(&row.server, || "server".to_string());
    let name = if is_cursio(&row.server) { tr!("Cursio").to_string() } else { row.server.clone() };
    let mut head = div().w_full().flex().items_center().gap(px(S2)).child(
        div().flex_1().min_w_0().text_size(px(MENU_WORDS)).text_color(theme.text).truncate().child(SharedString::from(name)),
    );
    if let Some(words) = at_right(row) {
        head = head.child(div().flex_none().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(words)));
    }
    let mut line = div().w_full().flex().flex_col().gap(px(1.0)).pt(px(S1)).pb(px(S1)).child(head);
    if let Some((words, ink)) = under(row, theme) {
        line = line.pb(px(S2)).child(div().w_full().text_size(px(META)).line_height(px(15.0)).text_color(ink).child(SharedString::from(words)));
    }
    named(line, move || format!("chat-footer-tools-{slug}")).into_any_element()
}

/// How wide the list is. A menu is as wide as its widest line, and the line of a sentence is wider than any menu, so a list that took its width from its rows would run past the edge of the menu
/// with its counts out of sight: a width that is given is what the sentence wraps at and what a count keeps to.
const LIST_W: f32 = 260.0;
/// The most that the list is high before it scrolls, in a window that has the room.
const MOST_HIGH: f32 = 360.0;

/// The rows in a column, set in `theme`; the column's own ink is the plain one.
fn tools_list(rows: &[Row], theme: Theme, width: f32) -> Div {
    let mut list = div().w(px(width)).flex_none().flex().flex_col().text_color(theme.text);
    for row in rows {
        list = list.child(tool_line(row, theme));
    }
    list
}

/// The rows of the list as ONE row of the menu, as the menu draws it on every frame that it is open: it takes its colours from the look as it is at that frame (`live`), not from the look the menu
/// was opened in, for the menu's ground follows the window at once. It says things and does nothing, so it is a row that is not lit by the pointer.
pub(super) fn tools_row(rows: Vec<Row>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |window, _| named(tools_list(&rows, live.get(), list_width(window)), || "chat-footer-tools-list".to_string())
}

/// What the Threads that are started next are given, as ONE row of the menu (as `tools_row` is one): Cursio's own server and, at the right, the groups of tools it serves at the level that the
/// page of the tools has NOW (`words`), or that it is off. It says things and does nothing.
fn next_row(words: Option<String>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |window, _| {
        let width = list_width(window);
        let theme = live.get();
        let words = words.clone().unwrap_or_else(|| tr!("off").to_string());
        let line = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().flex_none().text_size(px(MENU_WORDS)).text_color(theme.text).child(SharedString::from(tr!("Cursio"))))
            .child(div().flex_1().min_w_0().text_right().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(words)));
        named(div().w(px(width)).flex_none().pt(px(S1)).pb(px(S1)).child(line), || "chat-footer-tools-next".to_string())
    }
}

/// The last row: the way to the page of Settings where the level is set for the Threads that are started next.
fn change_row(view: WeakEntity<ChatView>) -> PopupMenuItem {
    crate::controls::menu_item(|_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(tr!("Change for new Threads")), || "chat-footer-tools-settings".to_string()))
        .on_click(move |_, _, cx| {
            view.update(cx, |_, cx| cx.emit(ChatEvent::ToolsSettings)).ok();
        })
}

/// What the `+` list gets of the tools of a Thread: the servers THIS Thread has (`tool_rows`), what a Thread started NOW is given (`next`, in the words of the groups, none where that is off),
/// and the look to draw them in. Both blocks are headed with the word of what they are about, so that what this Thread was given is never taken for what the next ones will be.
#[derive(Clone)]
pub(super) struct PlusTools {
    pub assistant: bool,
    pub rows: Vec<Row>,
    pub next: Option<String>,
    pub live: LiveTheme,
}

fn list_width(window: &Window) -> f32 {
    let width: f32 = window.window_bounds().get_bounds().size.width.into();
    (width - 56.0).clamp(1.0, LIST_W)
}

fn bounded(menu: PopupMenu, window: &Window) -> PopupMenu {
    let room = window.window_bounds().get_bounds().size;
    menu.max_w((room.width - px(16.0)).max(px(1.0))).max_h((room.height * 0.7).min(px(MOST_HIGH))).scrollable(true)
}

pub(super) fn include_handoff(rows: &mut [Row]) {
    if let Some(Kind::Given { level, tools, .. }) = rows.first_mut().map(|row| &mut row.kind)
        && let Some(options) = options_of(*level)
    {
        *tools = crate::mcp::cost::assistant_tool_names(&options).len();
    }
}

fn catalog_for(rows: &[Row], assistant: bool) -> Vec<catalog::Entry> {
    let Some(Kind::Given { level, .. }) = rows.first().map(|row| &row.kind) else { return Vec::new() };
    let Some(options) = options_of(*level) else { return Vec::new() };
    let mut metadata = crate::mcp::all_tools(&options);
    let mut names = crate::mcp::cost::assistant_tool_names(&options);
    if assistant {
        metadata.extend(crate::mcp::assistant::tools(None));
    } else {
        names.retain(|name| !crate::mcp::assistant::NAMES.contains(&name.as_str()));
    }
    catalog::offered(&names, metadata.iter().map(|tool| (tool.name, tool.title)))
}

/// Each item has a real keyboard action. Copying an identifier leaves the
/// insertion point, selection and any unsent text alone.
fn entry_row(entry: catalog::Entry, live: LiveTheme, section: &'static str, index: usize) -> PopupMenuItem {
    let catalog::Entry { name, title } = entry;
    let copy = name.clone();
    crate::controls::menu_item(move |window, _| {
        let theme = live.get();
        let probe = format!("chat-footer-tools-{section}-{index}");
        let line = div()
            .id(SharedString::from(probe.clone()))
            .w(px(list_width(window)))
            .flex()
            .flex_col()
            .gap(px(1.0))
            .tooltip(crate::widgets::tip_with(name.clone(), title.clone(), theme))
            .child(div().w_full().truncate().text_size(px(MENU_WORDS)).text_color(theme.text).child(SharedString::from(name.clone())))
            .child(div().w_full().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(title.clone())));
        named(line, || probe)
    }).on_click(move |_, _, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(copy.clone()));
    })
}

fn browse(mut menu: PopupMenu, window: &Window, tools: &PlusTools, calls: Vec<catalog::Entry>) -> PopupMenu {
    menu = bounded(menu, window);
    for (heading, section, entries) in [
        (tr!("Tools in this Thread"), "tool", catalog_for(&tools.rows, tools.assistant)),
        (tr!("Tool calls"), "call", calls),
    ] {
        if entries.is_empty() {
            continue;
        }
        menu = menu.item(PopupMenuItem::separator()).item(PopupMenuItem::label(heading)).item(PopupMenuItem::label(tr!("Copy name")));
        for (index, entry) in entries.into_iter().enumerate() {
            menu = menu.item(entry_row(entry, tools.live.clone(), section, index));
        }
    }
    menu
}

fn summary(menu: PopupMenu, tools: &PlusTools, view: WeakEntity<ChatView>) -> PopupMenu {
    menu.item(PopupMenuItem::label(tr!("Tools in this Thread")))
        .item(crate::controls::menu_item(tools_row(tools.rows.clone(), tools.live.clone())).disabled(true))
        .item(PopupMenuItem::separator())
        .item(PopupMenuItem::label(tr!("Tools in new Threads")))
        .item(crate::controls::menu_item(next_row(tools.next.clone(), tools.live.clone())).disabled(true))
        .item(change_row(view))
}

/// Rebuild on every open, including after a change of agent. The ordinary
/// level gets one entry in the attachment list. Keep exceptions visible
/// without requiring a second gesture to discover a failure.
pub(super) fn plus_rows(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>, view: WeakEntity<ChatView>) -> PopupMenu {
    let Ok((tools, expanded, calls)) = view.read_with(cx, |this, cx| {
        let inline = this.tools_in_plus(cx);
        let expanded = inline.is_some();
        let tools = inline.unwrap_or_else(|| this.tools_snapshot(cx));
        let terminal = this.terminal.read(cx);
        let calls = terminal.chat().map(|log| this.tool_calls.history(&log.items)).unwrap_or_default();
        let expanded = expanded || matches!(tools.rows.first().map(|row| &row.kind), Some(Kind::LeftOut(_)));
        (tools, expanded, calls)
    }) else { return menu };
    let menu = bounded(menu, window).item(PopupMenuItem::separator());
    if !expanded {
        return menu.submenu(tr!("Tools"), window, cx, move |sub, window, _| {
            let sub = summary(sub, &tools, view.clone());
            browse(sub, window, &tools, calls.clone())
        });
    }
    let menu = summary(menu, &tools, view);
    if calls.is_empty() && !matches!(tools.rows.first().map(|row| &row.kind), Some(Kind::Given { .. })) {
        return menu;
    }
    menu.submenu(tr!("Browse tools"), window, cx, move |sub, window, _| browse(sub, window, &tools, calls.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{ChatLog, Event};

    fn seen(calls: &[(&str, usize)]) -> Vec<Seen> {
        calls.iter().map(|(server, calls)| Seen { server: server.to_string(), calls: *calls }).collect()
    }

    fn servers(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|row| row.server.as_str()).collect()
    }

    /// The list had the same server twice, `cursio mcp` (the Thread's own start) and `cursio` (the name that the calls carry).
    #[test]
    fn cursio_is_one_row_whatever_name_it_was_called_by() {
        for calls in [vec![], vec![("cursio", 2)], vec![("Cursio", 1), ("cursio", 1)]] {
            let rows = tool_rows(ChatTools::Panes, &seen(&calls), None);
            assert_eq!(servers(&rows), vec!["cursio"], "{calls:?}");
        }
        let rows = tool_rows(ChatTools::Panes, &seen(&[("cursio", 2)]), None);
        assert_eq!(rows[0].calls, 2, "the calls of its tools are kept on its row");
    }

    #[test]
    fn the_others_follow_cursio_in_the_order_of_their_first_call() {
        let rows = tool_rows(ChatTools::Panes, &seen(&[("github", 3), ("cursio", 1), ("exa", 2)]), None);
        assert_eq!(servers(&rows), vec!["cursio", "github", "exa"]);
        assert_eq!(rows.iter().map(|row| row.calls).collect::<Vec<_>>(), vec![1, 3, 2]);
        assert!(rows[1..].iter().all(|row| row.kind == Kind::Other), "all that is known of another server is its calls");
    }

    #[test]
    fn a_name_of_the_agents_own_is_not_cursios() {
        let rows = tool_rows(ChatTools::Panes, &seen(&[("cursio-dev", 1), ("cursios", 1), ("my cursio", 1)]), None);
        assert_eq!(servers(&rows), vec!["cursio", "cursio-dev", "cursios", "my cursio"]);
        assert_eq!(rows[0].calls, 0);
    }

    #[test]
    fn what_cursio_gives_follows_the_level() {
        let at = |level| match tool_rows(level, &[], None).remove(0).kind {
            Kind::Given { tools, read_only, .. } => (tools, read_only),
            other => panic!("{level:?} gives tools: {other:?}"),
        };
        let (read, panes, all) = (at(ChatTools::Read), at(ChatTools::Panes), at(ChatTools::All));
        assert!(read.0 > 0 && read.0 < panes.0, "a level that only looks serves fewer tools: {read:?} {panes:?}");
        assert!(panes.0 < all.0, "the screen and the publishing are more: {panes:?} {all:?}");
        assert_eq!((read.1, panes.1, all.1), (true, false, false), "`read only` is said at the level that only looks");
    }

    #[test]
    fn the_count_is_what_the_server_serves() {
        let at = |level| match tool_rows(level, &[], None).remove(0).kind {
            Kind::Given { tools, .. } => tools,
            other => panic!("{other:?}"),
        };
        for (level, flags) in [(ChatTools::Read, vec!["--read-only"]), (ChatTools::Panes, vec![]), (ChatTools::All, vec!["--all"])] {
            let options = crate::mcp::Options::parse(&flags.iter().map(|flag| flag.to_string()).collect::<Vec<_>>()).unwrap();
            assert_eq!(at(level), crate::mcp::cost::served_by(&options).tools, "{level:?}");
        }
    }

    #[test]
    fn a_thread_started_without_tools_says_its_server_is_off() {
        let rows = tool_rows(ChatTools::None, &[], None);
        assert_eq!(rows, vec![Row { server: "cursio".into(), kind: Kind::Off, calls: 0 }]);
        // The agent may have the server from its own settings: then what it called is all that is known.
        let rows = tool_rows(ChatTools::None, &seen(&[("cursio", 4), ("github", 1)]), Some("said, but nothing was to be given"));
        assert_eq!((servers(&rows), rows[0].kind.clone(), rows[0].calls), (vec!["cursio", "github"], Kind::Off, 4));
    }

    #[test]
    fn what_the_engine_said_is_said_of_cursio_only() {
        let rows = tool_rows(ChatTools::Panes, &seen(&[("github", 1)]), Some("It starts only the tools on its own list."));
        assert_eq!(rows[0].kind, Kind::LeftOut("It starts only the tools on its own list.".into()));
        assert_eq!(rows[1].kind, Kind::Other, "a word of the engine about Cursio's tools is no state of another server");
    }

    /// A tally that read `titles` as the rows of a Thread from the first: none stands for a row that is no call.
    fn tally_of(titles: &[Option<&str>]) -> Tally {
        let mut tally = Tally::default();
        tally.read_from(0, titles.len(), |at| titles[at]);
        tally
    }

    // Mended to the new fact: the rows are read by a `Tally` (`note_calls`, which was handed titles one after the other, is gone); what is counted and what it is counted for is as it was.
    #[test]
    fn calls_are_counted_by_server_from_the_titles_of_both_ways_agents_word_them() {
        let mut titles = vec![
            Some("mcp__github__search_issues"),
            Some("Run ls"),
            Some("Tool: github/get_issue"),
            Some("mcp__cursio__panes_list"),
            None,
            Some("mcp__github__search_issues"),
            Some("mcp____x"),
        ];
        let mut tally = tally_of(&titles);
        assert_eq!(tally.seen(), seen(&[("github", 3), ("cursio", 1)]));
        // The rows that came later are added to what was read, and the ones that were read are not asked again.
        let before = titles.len();
        titles.extend([Some("mcp__exa__web_search"), Some("mcp__cursio__pane_read")]);
        let asked = std::cell::RefCell::new(Vec::new());
        tally.read_from(usize::MAX, titles.len(), |at| {
            asked.borrow_mut().push(at);
            titles[at]
        });
        assert_eq!(tally.seen(), seen(&[("github", 3), ("cursio", 2), ("exa", 1)]));
        assert_eq!(*asked.borrow(), (before..titles.len()).collect::<Vec<_>>());
    }

    #[test]
    fn a_row_changed_in_the_middle_is_read_again_with_what_stands_after_it() {
        let mut titles = vec![Some("mcp__a__x"), Some("mcp__b__x"), Some("mcp__c__x"), Some("mcp__b__y")];
        let mut tally = tally_of(&titles);
        assert_eq!(tally.seen(), seen(&[("a", 1), ("b", 2), ("c", 1)]));
        // The first call of `b` is told again as a call of `d`: `b` is now first called by its last row, so it comes after `c`.
        titles[1] = Some("mcp__d__x");
        tally.read_from(1, titles.len(), |at| titles[at]);
        assert_eq!(tally.seen(), seen(&[("a", 1), ("d", 1), ("c", 1), ("b", 1)]));
        // A row that is no call any more takes its count with it, and a server with no call left is no entry.
        titles[0] = None;
        tally.read_from(0, titles.len(), |at| titles[at]);
        assert_eq!(tally.seen(), seen(&[("d", 1), ("c", 1), ("b", 1)]));
        titles.truncate(2);
        tally.read_from(2, titles.len(), |at| titles[at]);
        assert_eq!(tally.seen(), seen(&[("d", 1)]));
        assert_eq!(tally.seen(), tally_of(&titles).seen());
    }

    fn began(id: &str, title: &str) -> Event {
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: None }
    }

    fn said(text: &str, queued: bool) -> Event {
        Event::User { text: text.into(), queued, files: Vec::new() }
    }

    fn log_of(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    /// What reading every row of a Thread from the first says: what a tally that was kept up must always say.
    fn from_the_first(rows: &Rows) -> Vec<Seen> {
        let mut tally = Tally::default();
        tally.read(rows);
        tally.seen().to_vec()
    }

    #[test]
    fn calls_made_while_a_message_waits_in_the_queue_are_counted() {
        let mut log = log_of(vec![said("one", false), said("two", true)]);
        let mut tally = Tally::default();
        tally.read(&log.items);
        assert!(tally.seen().is_empty());
        // The calls of the turn that goes on are put in before the message that waits, so what came since the last look is not at the end of the rows.
        for (id, title) in [("a", "mcp__github__search_issues"), ("b", "mcp__exa__web_search"), ("c", "Tool: github/get_issue"), ("d", "Run ls")] {
            log.apply(began(id, title));
            tally.read(&log.items);
        }
        assert!(matches!(log.items.last(), Some(Item::User { queued: true, .. })), "the message still waits at the end: {:?}", log.items);
        assert_eq!(tally.seen(), seen(&[("github", 2), ("exa", 1)]));
        assert_eq!(tally.upto(), log.items.len());
        assert_eq!(tally.seen(), from_the_first(&log.items));
    }

    #[test]
    fn a_call_that_is_told_again_with_another_name_is_counted_by_the_name_it_has_now() {
        let mut log = log_of(vec![said("one", false), began("a", "Run ls"), began("b", "mcp__exa__web_search")]);
        let mut tally = Tally::default();
        tally.read(&log.items);
        assert_eq!(tally.seen(), seen(&[("exa", 1)]));
        log.apply(began("a", "mcp__github__get_issue"));
        log.apply(began("c", "mcp__exa__web_search"));
        tally.read(&log.items);
        assert_eq!(tally.seen(), seen(&[("github", 1), ("exa", 2)]));
        assert_eq!(tally.seen(), from_the_first(&log.items));
    }

    /// The titles that a call may have: both ways of wording a call of a tool of a server, aliases of Cursio's own, a name that is no server's and a title that says none.
    const TITLES: [&str; 11] = [
        "mcp__github__search_issues",
        "Tool: github/get_issue",
        "mcp__exa__web_search",
        "mcp__cursio__panes_list",
        "Tool: Cursio/screen_read",
        "mcp__  figma  __get_file",
        "Tool:  linear /list_issues",
        "mcp__github",
        "mcp____x",
        "Run ls",
        "",
    ];

    fn call(title: &str) -> Item {
        Item::Tool(crate::chat::Tool {
            id: String::new(),
            title: title.to_string(),
            kind: "other".to_string(),
            state: crate::chat::ToolState::Done,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    #[test]
    fn opening_before_sync_uses_only_the_replacement_transcript() {
        let first = Rows::new(vec![call("mcp__one__list"), call("mcp__one__list")]);
        let second = Rows::new(vec![Item::Said(String::new()), call("Tool: two/read")]);
        let mut tally = Tally::default();
        for rows in [&first, &second, &first] {
            let before = tally.history(rows);
            tally.read(rows);
            assert_eq!(before, tally.history(rows));
            assert_eq!(before.len(), 1);
            assert_eq!(before[0].title, tally.seen()[0].server);
        }
    }

    /// The servers of the rows as the first reading of the window had them: every title asked in turn, a server added where it is first called.
    fn by_asking_each(rows: &Rows) -> Vec<Seen> {
        let mut found: Vec<Seen> = Vec::new();
        for item in rows.iter() {
            let Item::Tool(tool) = item else { continue };
            let Some((server, _)) = chat_tools::server_of(&tool.title) else { continue };
            match found.iter_mut().find(|one| one.server == server) {
                Some(one) => one.calls += 1,
                None => found.push(Seen { server, calls: 1 }),
            }
        }
        found
    }

    /// Rows that are put in, changed, moved and taken out anywhere, with a look now and then (sometimes after a burst of changes that is more than a reader is told of), and what a
    /// tally holds after each look is what asking every title in turn says.
    #[test]
    fn a_tally_kept_up_is_what_reading_all_the_rows_says_whatever_was_done_to_them() {
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut pick = |below: usize| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) as usize) % below
        };
        for round in 0..40 {
            let mut rows = Rows::new(Vec::new());
            let mut tally = Tally::default();
            for step in 0..300 {
                let len = rows.len();
                match pick(10) {
                    0 | 1 | 2 => rows.push(if pick(4) == 0 { Item::Said("words".into()) } else { call(TITLES[pick(TITLES.len())]) }),
                    3 | 4 => rows.insert(pick(len + 1), call(TITLES[pick(TITLES.len())])),
                    5 if len > 0 => {
                        let at = pick(len);
                        if let Some(Item::Tool(tool)) = rows.get_mut(at) {
                            tool.title = TITLES[pick(TITLES.len())].to_string();
                        }
                    }
                    6 if len > 0 => drop(rows.remove(pick(len))),
                    7 if len > 1 => rows.swap(pick(len), pick(len)),
                    8 if len > 0 && pick(6) == 0 => rows.truncate(pick(len)),
                    9 if len > 0 && pick(5) == 0 => {
                        // A change that nobody placed: the reader is told nothing of where it was.
                        for item in rows.iter_mut() {
                            if let Item::Tool(tool) = item && pick(3) == 0 {
                                tool.title = TITLES[pick(TITLES.len())].to_string();
                            }
                        }
                    }
                    _ => {}
                }
                // Most looks come after a few changes, some after a burst, some after none.
                if pick(3) == 0 || (step % 97 == 96) {
                    if step % 97 == 96 {
                        for _ in 0..70 {
                            rows.push(call(TITLES[pick(TITLES.len())]));
                        }
                    }
                    tally.read(&rows);
                    assert_eq!(tally.seen(), by_asking_each(&rows), "round {round}, step {step}");
                    assert_eq!(tally.upto(), rows.len(), "round {round}, step {step}");
                }
            }
        }
    }

    #[test]
    fn a_server_called_again_and_again_stays_one_entry_in_the_place_of_its_first_call() {
        let names: Vec<String> = (0..50).map(|at| format!("server-{at:02}")).collect();
        let titles: Vec<String> = (0..1000).map(|call| if call % 2 == 0 { format!("mcp__{}__go", names[call % 50]) } else { format!("Tool: {}/go", names[call % 50]) }).collect();
        let rows: Vec<Option<&str>> = titles.iter().map(|title| Some(title.as_str())).collect();
        let tally = tally_of(&rows);
        assert_eq!(tally.seen().iter().map(|one| one.server.as_str()).collect::<Vec<_>>(), names.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(tally.seen().iter().all(|one| one.calls == 20), "{:?}", tally.seen());
    }

    #[test]
    fn one_title_many_times_is_that_many_calls_and_the_ways_of_wording_a_server_are_one_entry() {
        let titles = [
            Some("mcp__github__search_issues"),
            Some("mcp__github__search_issues"),
            Some("Tool: github/search_issues"),
            Some("  mcp__github__search_issues  "),
            Some("Tool:  github /search_issues"),
            // What the calls name is what a row says: a name that is spelled otherwise is another server's.
            Some("mcp__GitHub__search_issues"),
        ];
        assert_eq!(tally_of(&titles).seen(), seen(&[("github", 5), ("GitHub", 1)]));
    }

    #[test]
    fn rows_that_were_read_are_not_counted_again_by_a_look_that_finds_nothing_new_or_one_that_reads_them_all() {
        let titles = [Some("mcp__a__x"), None, Some("mcp__b__x"), Some("mcp__a__y")];
        let mut tally = tally_of(&titles);
        let once = tally.seen().to_vec();
        tally.read_from(usize::MAX, titles.len(), |at| titles[at]);
        assert_eq!(tally.seen(), once, "a look at rows that were not changed");
        tally.read_from(0, titles.len(), |at| titles[at]);
        assert_eq!(tally.seen(), once, "a look that begins at the first row replaces what was counted");
        // The same holds for the rows of a Thread, whatever the look is told.
        let rows = Rows::new(titles.iter().map(|title| title.map_or_else(|| Item::Said("words".into()), call)).collect());
        let mut held = Tally::default();
        for _ in 0..3 {
            held.read(&rows);
        }
        assert_eq!(held.seen(), once);
        assert_eq!(held.upto(), titles.len());
    }

    #[test]
    fn every_name_cursio_is_called_by_is_its_one_row_with_all_of_their_calls() {
        let calls = [("Cursio", 1), ("github", 2), ("cursio", 3), (" CURSIO ", 4), ("exa", 5)];
        let total: usize = calls.iter().map(|(_, calls)| calls).sum();
        for level in [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All] {
            for left_out in [None, Some("It starts only the tools on its own list.")] {
                let rows = tool_rows(level, &seen(&calls), left_out);
                assert_eq!(servers(&rows), vec!["cursio", "github", "exa"], "{level:?} {left_out:?}");
                assert_eq!(rows.iter().filter(|row| is_cursio(&row.server)).count(), 1, "{level:?} {left_out:?}");
                assert_eq!(rows[0].calls, 8, "the calls of every name it has: {level:?} {left_out:?}");
                assert_eq!(rows.iter().map(|row| row.calls).sum::<usize>(), total, "no call is lost or counted twice: {level:?} {left_out:?}");
            }
        }
    }

    #[test]
    fn the_level_and_what_the_engine_said_change_the_first_row_and_no_other() {
        let calls = seen(&[("github", 3), ("Cursio", 2), ("exa", 1)]);
        let others = tool_rows(ChatTools::Panes, &calls, None)[1..].to_vec();
        for level in [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All] {
            for left_out in [None, Some("It starts only the tools on its own list.")] {
                let rows = tool_rows(level, &calls, left_out);
                assert_eq!(rows[1..], others[..], "{level:?} {left_out:?}");
                let first = match (given_at(level), left_out) {
                    (None, _) => Kind::Off,
                    (Some(_), Some(why)) => Kind::LeftOut(why.to_string()),
                    (Some(given), None) => given,
                };
                assert_eq!(rows[0], Row { server: "cursio".into(), kind: first, calls: 2 }, "{level:?} {left_out:?}");
            }
        }
        // A server that was never called is no row, and one that was is a row at every level.
        assert_eq!(servers(&tool_rows(ChatTools::All, &calls, None)), vec!["cursio", "github", "exa"]);
        assert_eq!(servers(&tool_rows(ChatTools::None, &[], None)), vec!["cursio"]);
    }

    #[test]
    fn rows_that_replace_the_ones_that_were_read_are_read_from_the_first() {
        let mut rows = Rows::new(vec![call("mcp__a__x"), call("mcp__a__y")]);
        let mut tally = Tally::default();
        tally.read(&rows);
        assert_eq!(tally.seen(), seen(&[("a", 2)]));
        // The rows that were shown while the session was asked for are taken out and the session's own are put in (`ChatLog` does it when the agent's replay comes): more of them, and none the same.
        drop(std::mem::take(&mut rows));
        rows.extend([call("mcp__b__x"), call("mcp__b__y"), call("mcp__b__z")]);
        tally.read(&rows);
        assert_eq!(tally.seen(), seen(&[("b", 3)]));
        // Rows of another Thread that are fewer than the ones that were read.
        rows = Rows::new(vec![call("mcp__c__x")]);
        tally.read(&rows);
        assert_eq!(tally.seen(), seen(&[("c", 1)]));
    }

    #[test]
    fn rows_taken_back_and_grown_to_the_length_they_had_are_read_again() {
        let mut rows = Rows::new(vec![call("mcp__a__x"), call("mcp__b__x"), call("mcp__a__y")]);
        let mut tally = Tally::default();
        tally.read(&rows);
        assert_eq!(tally.seen(), seen(&[("a", 2), ("b", 1)]));
        // A message is edited: the Thread is cut back to its first row and what the agent does next is other calls, as many rows as there were.
        rows.truncate(1);
        rows.push(call("mcp__c__x"));
        rows.push(call("mcp__c__y"));
        tally.read(&rows);
        assert_eq!(tally.seen(), seen(&[("a", 1), ("c", 2)]));
    }
}
