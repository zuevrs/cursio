//! The card `Server log` of the About page: the end of what the session server wrote, in the window, under the row that says what holds the panes (`about_page.rs`, the row `Server`).
//! `cursio server logs` prints the same file in a terminal (`server_cmd.rs`); this is that, without a terminal. The card is closed when the page opens and reads nothing until `Show` is
//! pressed, and then once more for each press of `Read again`: a log that moved under the eyes of a person who reads it would be harder to read, and a card that is closed costs nothing.

use super::*;
use gpui_kit::ClipboardItem;
use std::path::Path;

/// The card's title, and the line under it.
pub(super) const SERVER_LOG_TITLE: &str = tr_const!("Server log");
pub(super) const SERVER_LOG_DETAIL: &str = tr_const!("The last lines that the session server wrote");
/// What finds the card in a search.
pub(super) const SERVER_LOG_WORDS: &str = "server log logs output session panes errors debug diagnostics lines tail console cursio";
/// What the open card says where the server has written nothing, or its log is not there yet.
const NO_OUTPUT: &str = tr_const!("No server output yet");
/// The line at the foot of the lines, where there are some.
const NEWEST_LAST: &str = tr_const!("Newest at the bottom");

/// How many lines the card draws, and how many `Copy` takes: what a person sends with a fault is more than what fits on a card.
const SHOWN: usize = 12;
const COPIED: usize = 200;
/// How much of a line the card draws. A line of a log can be a whole reply of a program: the card keeps the start of it, and `Copy` has all of it.
const LINE: usize = 300;

/// What the card holds: whether it is open and, while it is, what was read.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ServerLog {
    /// Whether the card shows the log. It is closed whenever the page is read, and nothing is read for a card that is closed.
    pub(super) open: bool,
    /// The end of the log as it was read when the card was opened or `Read again` was pressed, the oldest line first: whole lines, with a key or a token taken out and the home folder
    /// written `~`, as the logs of a report are cleaned.
    pub(super) lines: Vec<String>,
    /// Why the log could not be read. A log that is not there yet is no fault: it is the card's empty line.
    pub(super) failed: Option<String>,
    /// Whether `Copy` was pressed since the log was read: the button says `Copied` then.
    pub(super) copied: bool,
}

/// The log at `path` as the open card holds it: at most `COPIED` of its last lines, each whole, with a key or a token taken out (`report::redact`) and the folder `home` written `~`, the way
/// the logs that a report holds are cleaned. A log that is not there is a server that has written nothing: no lines and no fault. Any other failure is told in words.
pub(super) fn read_log(path: &Path, home: &str) -> ServerLog {
    match crate::server_cmd::read_end(path, COPIED) {
        Ok((bytes, _)) => {
            let text = crate::report::hide_home(&crate::report::redact(&String::from_utf8_lossy(&bytes)), home);
            ServerLog { open: true, lines: text.lines().map(str::to_string).collect(), ..ServerLog::default() }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ServerLog { open: true, ..ServerLog::default() },
        Err(error) => ServerLog { open: true, failed: Some(tr_f!("The server log could not be read: {why}", why = crate::io_words::why(&error))), ..ServerLog::default() },
    }
}

/// The log as it is now, from the server's own file and with this person's home folder written `~`.
fn read_now() -> ServerLog {
    let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
    read_log(&crate::config::log_path(), &home)
}

/// A line as the card draws it: its first `LINE` characters, cut at the end of a whole cluster (`graphemes::head`), and a mark where the rest is left out.
pub(super) fn drawn_line(line: &str) -> String {
    let head = crate::graphemes::head(line, LINE);
    if head.len() < line.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

impl SettingsView {
    /// The card, under the rows that say what holds the panes: one row with `Show` or `Hide` and, while it is open, the last lines of the log under it.
    pub(super) fn server_log_item(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let open = self.about.log.open;
        let button = named(
            widgets::button("about-server-log", if open { tr!("Hide") } else { tr!("Show") }, Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_server_log(cx))),
            || "about-server-log".to_string(),
        );
        let told = Some((SharedString::from(tr!(SERVER_LOG_DETAIL)), theme.text_dim));
        let head = match self.row_told(tr!(SERVER_LOG_TITLE), told, SERVER_LOG_WORDS, button) {
            Item::Row(row) => self.row_line(row, false),
            _ => div().into_any_element(),
        };
        let lines = open.then(|| self.server_log_lines(cx));
        Item::Card { label: tr!(SERVER_LOG_TITLE), words: SERVER_LOG_WORDS, body: controls::settings_card(&theme).child(head).children(lines).into_any_element() }
    }

    /// What the open card shows under its row: the last lines, or the words for why there are none, and under them `Read again` and `Copy`.
    fn server_log_lines(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let log = &self.about.log;
        let mono = SharedString::from(self.config.font.family.clone());
        let quiet = |words: SharedString| div().w_full().flex_none().px(px(controls::MD)).py(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(words);
        let mut body = div().w_full().flex().flex_col().pb(px(controls::SM));
        if let Some(why) = &log.failed {
            body = body.child(quiet(SharedString::from(why.clone())));
        } else if log.lines.is_empty() {
            body = body.child(quiet(SharedString::from(tr!(NO_OUTPUT))));
        }
        for line in log.lines.iter().skip(log.lines.len().saturating_sub(SHOWN)) {
            body = body.child(
                div()
                    .w_full()
                    .flex_none()
                    .px(px(controls::MD))
                    .py(px(2.0))
                    .font_family(mono.clone())
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .truncate()
                    .child(SharedString::from(drawn_line(line))),
            );
        }
        let order = if log.lines.is_empty() { "" } else { tr!(NEWEST_LAST) };
        let mut foot = div()
            .w_full()
            .flex_none()
            .px(px(controls::MD))
            .pt(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(theme.text_dim).child(order))
            .child(named(
                widgets::button("about-server-log-again", tr!("Read again"), Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.read_the_server_log_again(cx))),
                || "about-server-log-again".to_string(),
            ));
        if !log.lines.is_empty() {
            foot = foot.child(named(
                widgets::button("about-server-log-copy", if log.copied { tr!("Copied") } else { tr!("Copy") }, Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_server_log(cx))),
                || "about-server-log-copy".to_string(),
            ));
        }
        body.child(foot)
    }

    /// `Show` or `Hide`. Showing reads the end of the log once; hiding lets what was read go, so that a card that is opened again shows the log as it is then.
    fn toggle_server_log(&mut self, cx: &mut Context<Self>) {
        self.about.log = if self.about.log.open { ServerLog::default() } else { read_now() };
        cx.notify();
    }

    /// `Read again`: the end of the log as it is now.
    fn read_the_server_log_again(&mut self, cx: &mut Context<Self>) {
        self.about.log = read_now();
        cx.notify();
    }

    /// `Copy`: every line that was read, a line each and the oldest first, as the card holds them: no key or token in them and the home folder written `~`.
    fn copy_server_log(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.about.log.lines.join("\n")));
        self.about.log.copied = true;
        cx.notify();
    }
}
