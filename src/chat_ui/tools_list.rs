//! The list that the Tools chip opens, `MCP servers`: one row for each server the Thread has, its name said once, what it gives where Cursio knows that, and a last row that is the way
//! to the page where the level is set. It used to name Cursio's own server twice (`cursio mcp`, the name that the Thread was started with, and `cursio`, the name that the agent's calls
//! carry), say nothing of what it gives, and do nothing when a row was pressed.
//!
//! What the rows say is `tool_rows`, a plain function of what the window knows, so that a test holds it; `tools_menu` only draws it. Only what is KNOWN is said: for Cursio's own server the level
//! the Thread was started with and how many tools that serves; for every other server the calls that the Thread has seen of it, and nothing of how it stands, because the window is not told.

use super::*;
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

/// The calls that titles say, added to what was seen: a server is a row once, in the order of its first call, with the count of its calls. The window gives it only the rows of the log
/// that it has not read yet.
pub(super) fn note_calls<'a>(seen: &mut Vec<Seen>, titles: impl IntoIterator<Item = &'a str>) {
    for title in titles {
        let Some((server, _)) = chat_tools::server_of(title) else { continue };
        match seen.iter_mut().find(|one| one.server == server) {
            Some(one) => one.calls += 1,
            None => seen.push(Seen { server, calls: 1 }),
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

/// The words at the right of a row: what Cursio gave (the tools of its server), what the Thread saw of another server (its calls), or that Cursio's own is off for this Thread.
fn at_right(row: &Row) -> Option<String> {
    let calls = || (row.calls > 0).then(|| tr_n!(row.calls, "{n} call", "{n} calls"));
    match &row.kind {
        Kind::Given { tools, read_only, .. } => (*tools > 0).then(|| {
            let count = tr_n!(*tools, "{n} tool", "{n} tools");
            if *read_only { tr_f!("{groups} (read only)", groups = count) } else { count }
        }),
        Kind::LeftOut(_) | Kind::Other => calls(),
        Kind::Off => calls().or_else(|| Some(tr!("off for this Thread").to_string())),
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
const LIST_W: f32 = 300.0;
/// The most that the list is high before it scrolls, in a window that has the room.
const MOST_HIGH: f32 = 360.0;

/// The rows in a column, set in `theme`; the column's own ink is the plain one.
fn tools_list(rows: &[Row], theme: Theme) -> Div {
    let mut list = div().w(px(LIST_W)).flex_none().flex().flex_col().text_color(theme.text);
    for row in rows {
        list = list.child(tool_line(row, theme));
    }
    list
}

/// The rows of the list as ONE row of the menu, as the menu draws it on every frame that it is open: it takes its colours from the look as it is at that frame (`live`), not from the look the menu
/// was opened in, for the menu's ground follows the window at once. It says things and does nothing, so it is a row that is not lit by the pointer.
pub(super) fn tools_row(rows: Vec<Row>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |_, _| named(tools_list(&rows, live.get()), || "chat-footer-tools-list".to_string())
}

/// The last row: the way to the page of Settings where the level is set for the Threads that are started next.
fn change_row(view: WeakEntity<ChatView>) -> PopupMenuItem {
    crate::controls::menu_item(|_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(tr!("Change for new Threads")), || "chat-footer-tools-settings".to_string()))
        .on_click(move |_, _, cx| {
            view.update(cx, |_, cx| cx.emit(ChatEvent::ToolsSettings)).ok();
        })
}

/// The popover of the Tools chip, and the section of the overflow's list where the row has no room for the chip.
pub(super) fn tools_menu(
    rows: Vec<Row>,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |mut menu, window, _| {
        // It opens upward from the chip and scrolls where it is taller than half of the window.
        let room = window.window_bounds().get_bounds().size.height * 0.5;
        menu = menu.min_w(px(240.0)).max_w(px(340.0)).max_h(room.min(px(MOST_HIGH))).scrollable(true);
        menu = menu.item(PopupMenuItem::label(tr!("MCP servers")));
        menu = menu.item(crate::controls::menu_item(tools_row(rows.clone(), live.clone())).disabled(true));
        menu = menu.item(PopupMenuItem::separator());
        menu.item(change_row(view.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn calls_are_counted_by_server_from_the_titles_of_both_ways_agents_word_them() {
        let mut found = Vec::new();
        note_calls(&mut found, ["mcp__github__search_issues", "Run ls", "Tool: github/get_issue", "mcp__cursio__panes_list", "mcp__github__search_issues", "mcp____x"]);
        assert_eq!(found, seen(&[("github", 3), ("cursio", 1)]));
        // What is read later is added to what was read.
        note_calls(&mut found, ["mcp__exa__web_search", "mcp__cursio__pane_read"]);
        assert_eq!(found, seen(&[("github", 3), ("cursio", 2), ("exa", 1)]));
    }
}
