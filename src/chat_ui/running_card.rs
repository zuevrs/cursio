//! The card of the chip `Running 2` (`build151`, t1, b869): what the agent left running, as the program told it (`chat::Event::Running`, `ChatLog::running`).
//! A dev server, a watcher or a shell that a command of the agent started and that is still there when the command is over is a row here: its name and
//! the folder it runs in, how long it has been there, the last lines of what it prints (where it prints to a file) and a `Stop`.
//!
//! The chip is there only while something is: it follows the processes and not the turn, so it stays after the turn ends and goes when the process does.
//! What the card says of a Stop is the program's word (`running::StopState`), not the window's guess: the first press asks the program to end and the
//! card says that it was asked; if it is still there after the wait the word is `Still running` and the button is `Stop anyway`, which is the press that
//! ends it with no asking; a signal that could not be sent says why. The window never says which signal: it says only which program (`Input::StopRun`).

use super::family_bar::word_button;
use super::*;
use crate::design::card as anatomy;
use crate::running::{Left, StopState};

/// How many of a program's last lines of output the card shows under it (the program keeps a few more: `running::TAIL_LINES`).
const SHOWN_LINES: usize = 3;
/// How tall the list is at most before it scrolls inside itself.
const MOST_HEIGHT: f32 = 260.0;
/// How many letters of a folder's path are shown: the end of it, which is what tells one folder from another.
const FOLDER_MOST: usize = 36;

/// The folder as a person reads it: the home as `~`, and a path that is long cut at its front.
pub(super) fn folder_words(folder: &str, home: Option<&str>) -> String {
    let at_home = home.filter(|home| home.len() > 1 && folder.starts_with(*home) && matches!(folder[home.len()..].chars().next(), None | Some('/')));
    let short = match at_home {
        Some(home) => format!("~{}", &folder[home.len()..]),
        None => folder.to_string(),
    };
    if short.chars().count() <= FOLDER_MOST {
        short
    } else {
        format!("\u{2026}{}", crate::graphemes::tail(&short, FOLDER_MOST - 1))
    }
}

/// How long a program has been there, in the one way the window says a length (`elapsed::span`): `42s`, `5m`, `2h`. A picture to keep has zero.
pub(super) fn how_long(now: u64, since: u64) -> String {
    crate::elapsed::span(now.saturating_sub(since))
}

fn now_secs() -> u64 {
    // `widgets::deterministic_clock` exists only where pictures are taken: the app as it ships (`gui` alone) has no such clock to ask, and r190's tip did not compile there.
    #[cfg(feature = "offscreen")]
    if widgets::deterministic_clock() {
        return 0;
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

impl ChatView {
    /// How many programs the agent left running: what the chip counts.
    pub(super) fn running_count(&self, cx: &App) -> usize {
        self.terminal.read(cx).chat().map_or(0, |log| log.running.len())
    }

    /// A press on Stop of a program of the list: the program is told which one, and decides what it means (`running::Watch::stop`).
    pub(super) fn running_stop(&mut self, pid: i32, cx: &mut Context<Self>) {
        self.tell(&chat::Input::StopRun { pid }, cx);
    }

    /// The card of the chip: one row for each program that was left running, in the order the program told them (the oldest first).
    pub(super) fn running_card(&self, cx: &mut Context<Self>) -> AnyElement {
        // What was named in the last frame and is not in this one is not there to be pressed.
        forget_named("chat-running-");
        let theme = self.theme;
        let left: Vec<Left> = self.terminal.read(cx).chat().map(|log| log.running.clone()).unwrap_or_default();
        let home = crate::procinfo::home().map(|path| path.display().to_string());
        let now = if left.is_empty() { 0 } else { now_secs() };
        let view = cx.entity().downgrade();
        let rows: Vec<AnyElement> = left.iter().map(|each| left_row(each, now, home.as_deref(), &self.mono, theme, &view)).collect();
        let list = div()
            .id("chat-running-list")
            .w_full()
            .min_w_0()
            .max_h(px(MOST_HEIGHT))
            .overflow_y_scroll()
            .p(px(anatomy::GAP))
            .flex()
            .flex_col()
            .gap(px(anatomy::GAP))
            .child(anatomy::sub(dim(theme)).truncate().child("Left running by the agent"))
            .children(rows);
        self.chrome(named(list, || "chat-running-card".to_string()).into_any_element())
    }
}

/// What a row says of a Stop that was pressed: the words, the colour of them, and the button that is left, if one is (its label and ink).
fn stop_words(stop: &StopState, theme: Theme) -> (Option<String>, gpui_kit::Hsla, Option<(&'static str, gpui_kit::Hsla)>) {
    let danger = legible(theme.danger, theme);
    match stop {
        StopState::Running => (None, dim(theme), Some(("Stop", danger))),
        StopState::Asked => (Some("Asked to stop".to_string()), dim(theme), None),
        StopState::Stuck => (Some("Still running".to_string()), legible(theme.warn, theme), Some(("Stop anyway", danger))),
        StopState::Failed { why } => (Some(format!("It did not stop: {why}")), danger, Some(("Try again", danger))),
    }
}

/// One program: its name and its button, under them the folder and how long, then its last lines, then what a Stop has come to where one was pressed.
fn left_row(left: &Left, now: u64, home: Option<&str>, mono: &SharedString, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let pid = left.pid;
    let (said, ink, button) = stop_words(&left.stop, theme);
    let press = view.clone();
    let button = button.map(|(label, ink)| {
        word_button("chat-running-stop", pid as u32, label, ink, theme, move |_, cx| {
            press.update(cx, |this, cx| this.running_stop(pid, cx)).ok();
        })
    });
    let head = div()
        .w_full()
        .min_h(px(anatomy::ROW))
        .flex()
        .items_center()
        .gap(px(anatomy::GAP))
        .child(named(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(anatomy::SUB))
                .line_height(px(anatomy::SUB_LINE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(SharedString::from(left.name.clone())),
            move || format!("chat-running-name-{pid}"),
        ))
        .children(button.map(|button| div().flex_none().child(button)));
    let facts = {
        let how = how_long(now, left.since);
        let words = match left.folder.as_deref().map(|folder| folder_words(folder, home)) {
            Some(folder) => format!("{folder} \u{b7} {how}"),
            None => how,
        };
        named(anatomy::sub(dim(theme)).truncate().child(SharedString::from(words)), move || format!("chat-running-facts-{pid}"))
    };
    let shown = left.tail.len().saturating_sub(SHOWN_LINES);
    let tail = (!left.tail.is_empty()).then(|| {
        let lines = left.tail[shown..].iter().map(|line| {
            div().w_full().min_w_0().truncate().text_size(px(anatomy::SUB)).line_height(px(anatomy::SUB_LINE)).text_color(theme.text_faint).font_family(mono.clone()).child(SharedString::from(line.clone()))
        });
        named(div().w_full().min_w_0().flex().flex_col().children(lines), move || format!("chat-running-tail-{pid}"))
    });
    let state = said.map(|words| named(anatomy::sub(ink).child(SharedString::from(words)), move || format!("chat-running-state-{pid}")));
    named(
        div().w_full().min_w_0().flex().flex_col().child(head).child(facts).children(tail).children(state),
        move || format!("chat-running-row-{pid}"),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_read_from_the_home_and_a_long_path_keeps_its_end() {
        assert_eq!(folder_words("/Users/ann/proj/web", Some("/Users/ann")), "~/proj/web");
        assert_eq!(folder_words("/Users/ann", Some("/Users/ann")), "~");
        assert_eq!(folder_words("/Users/annabel/proj", Some("/Users/ann")), "/Users/annabel/proj", "a folder that only begins with the same letters is another's");
        assert_eq!(folder_words("/srv/app", None), "/srv/app");
        assert_eq!(folder_words("/srv/app", Some("/")), "/srv/app", "a home that is the root changes nothing");
        let long = "/Users/ann/work/clients/acme/services/web/packages/frontend";
        let cut = folder_words(long, Some("/Users/ann"));
        assert!(cut.starts_with('\u{2026}') && cut.ends_with("packages/frontend"), "{cut}");
        assert_eq!(cut.chars().count(), FOLDER_MOST);
    }

    #[test]
    fn how_long_is_the_one_ladder_of_the_window_and_never_below_nothing() {
        assert_eq!(how_long(1_000_042, 1_000_000), "42s");
        assert_eq!(how_long(1_000_600, 1_000_000), "10m");
        assert_eq!(how_long(1_007_200, 1_000_000), "2h");
        assert_eq!(how_long(999, 1_000), "0s", "a program that began after this clock says is just there");
    }

    #[test]
    fn what_a_stop_has_come_to_is_said_in_words_and_leaves_the_button_that_is_the_next_press() {
        let theme = Theme::new(Appearance::Dark);
        let words = |stop: StopState| {
            let (said, _, button) = stop_words(&stop, theme);
            (said, button.map(|(label, _)| label))
        };
        assert_eq!(words(StopState::Running), (None, Some("Stop")));
        assert_eq!(words(StopState::Asked), (Some("Asked to stop".to_string()), None));
        assert_eq!(words(StopState::Stuck), (Some("Still running".to_string()), Some("Stop anyway")));
        assert_eq!(words(StopState::Failed { why: "not allowed".into() }), (Some("It did not stop: not allowed".to_string()), Some("Try again")));
    }
}
