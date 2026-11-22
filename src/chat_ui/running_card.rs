//! The card of the chip `Running 2` (`build151`, t1, b869): what the agent left running, as the program told it (`chat::Event::Running`, `ChatLog::running`).
//! The chip is retired: the tray over the field lists the same programs in the open (`tray::REPLACES_CHIP`), so nothing draws this card now, and the chip and the
//! card stay in the code for the tests that put the chip back (`tray::ChipBack`). What the tray and the window still read from here is shared: `how_long`,
//! `now_secs`, `folder_words`, the words of a Stop (`stop_words`) and `ChatView::running_stop`, which the card of a Thread's pane in the window presses too (b2647).
//!
//! A row of the card, where the chip is back, is a dev server, a watcher or a shell that a command of the agent started and that is still there when the command is
//! over: its name and the folder it runs in, how long it has been there, the last lines of what it prints (where it prints to a file) and a `Stop`. The chip is there
//! only while something is: it follows the processes and not the turn, so it stays after the turn ends and goes when the process does.
//! What the card says of a Stop is the program's word (`running::StopState`), not the window's guess: the first press asks the program to end and the
//! card says that it was asked; if it is still there after the wait the word is `Still running` and the button is `Stop anyway`, which is the press that
//! ends it with no asking; a signal that could not be sent says why. The window never says which signal: it says only which program (`Input::StopRun`).

use super::*;
use crate::design::card as anatomy;
use crate::proc_list;
use crate::running::{Left, StopState};
use crate::words_running::PROCESSES;

/// How many of a program's last lines of output the card shows under it (the program keeps a few more: `running::TAIL_LINES`).
const SHOWN_LINES: usize = 3;
/// How tall the list is at most before it scrolls inside itself.
const MOST_HEIGHT: f32 = 260.0;
/// How many letters of a folder's path are shown: the end of it, which is what tells one folder from another.
const FOLDER_MOST: usize = 36;

/// The folder as a person reads it: the home as `~`, and a path that is long cut at its front.
pub(crate) fn folder_words(folder: &str, home: Option<&str>) -> String {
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
pub(crate) fn how_long(now: u64, since: u64) -> String {
    crate::elapsed::span(now.saturating_sub(since))
}

/// The second it is, since 1970, for counting how long a program has been there; zero where a picture is kept, so that it reads the same in every draw.
pub(crate) fn now_secs() -> u64 {
    // `widgets::deterministic_clock` exists only where pictures are taken: the app as it ships (`gui` alone) has no such clock to ask, and r190's tip did not compile there.
    #[cfg(feature = "offscreen")]
    if widgets::deterministic_clock() {
        return 0;
    }
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    // In an offscreen build or a test the clock that a script or a test moves (`widgets::advance_clock`) moves the seconds of a program that has been there too, as it
    // moves the time of a message (`when::wall`): a test cannot wait a minute to see the seconds go on (b2694).
    #[cfg(any(feature = "offscreen", test))]
    {
        wall + widgets::clock_ms() / 1000
    }
    #[cfg(not(any(feature = "offscreen", test)))]
    {
        wall
    }
}

impl ChatView {
    /// How many programs the chip counts: the ones the agent left running, and none while the tray lists them in the open (`tray::stands`), so that the
    /// same programs are not said twice.
    pub(super) fn running_count(&self, cx: &App) -> usize {
        self.terminal.read(cx).chat().map_or(0, |log| super::tray::chip_count(log.running.len()))
    }

    /// A press on Stop of a program of the list: the program is told which one, and decides what it means (`running::Watch::stop`).
    pub(crate) fn running_stop(&mut self, pid: i32, cx: &mut Context<Self>) {
        self.tell(&chat::Input::StopRun { pid }, cx);
    }

    /// The rows of the programs that were left running, in the order the program told them (the oldest first): the rows of the card of `Running 2` and of the card
    /// of `Mac is busy`, with the same Stop.
    fn left_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let left: Vec<Left> = self.terminal.read(cx).chat().map(|log| log.running.clone()).unwrap_or_default();
        let home = crate::procinfo::home().map(|path| path.display().to_string());
        let now = if left.is_empty() { 0 } else { now_secs() };
        let view = cx.entity().downgrade();
        left.iter().map(|each| left_row(each, now, home.as_deref(), &self.mono, theme, &view)).collect()
    }

    /// The card of the chip: one row for each program that was left running, in the order the program told them (the oldest first).
    pub(super) fn running_card(&self, cx: &mut Context<Self>) -> AnyElement {
        // What was named in the last frame and is not in this one is not there to be pressed.
        forget_named("chat-running-");
        let theme = self.theme;
        let rows = self.left_rows(cx);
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
            .child(anatomy::sub(dim(theme)).truncate().child(tr!("Left running by the agent")))
            .children(rows);
        self.chrome(named(list, || "chat-running-card".to_string()).into_any_element())
    }

    /// The card of the chip `Mac is busy` (b2026, F47 of the study of the Thread's feel): the Mac is why things may feel slower, so the card says that, and where the programs
    /// that the agent left running are not already in the open over the field, under it are those programs, each with its Stop: the rows of the card of `Running 2` and the same press
    /// (`running_stop`). The tray (`tray.rs`) IS that list, with that Stop, wherever it stands (it does, `REPLACES_CHIP`): the same programs are never said twice, and a card over
    /// the tray that had Stops of its own would press through to the tray's (a press on `Stop` told the program twice), so with the tray standing the card is the sentence alone and
    /// the list is the tray's. The programs that a command of the agent is waiting for in its own call are in neither: the engine tells the window of the ones that were left, and
    /// not of those.
    pub(super) fn busy_card(&self, cx: &mut Context<Self>) -> AnyElement {
        // What was named in the last frame and is not in this one is not there to be pressed.
        forget_named("chat-running-");
        let theme = self.theme;
        let rows = if super::tray::stands() { Vec::new() } else { self.left_rows(cx) };
        let list = div()
            .id("chat-busy-list")
            .w_full()
            .min_w_0()
            .max_h(px(MOST_HEIGHT))
            .overflow_y_scroll()
            .p(px(anatomy::GAP))
            .flex()
            .flex_col()
            .gap(px(anatomy::GAP))
            .child(named(anatomy::sub(dim(theme)).child(tr!("Things may feel slower. Stop work you no longer need.")), || "chat-busy-words".to_string()))
            .children(rows);
        self.chrome(named(list, || "chat-busy-card".to_string()).into_any_element())
    }
}

/// What a row says of a Stop that was pressed: the words, the colour of them, and the button that is left, if one is (its label and ink). The words
/// are the table's (`words_running::PROCESSES`), the same for every card of processes.
pub(super) fn stop_words(stop: &StopState, theme: Theme) -> (Option<String>, gpui_kit::Hsla, Option<(&'static str, gpui_kit::Hsla)>) {
    let danger = legible(theme.danger, theme);
    match stop {
        StopState::Running => (None, dim(theme), Some((PROCESSES.stop, danger))),
        StopState::Asked => (Some(PROCESSES.asked.to_string()), dim(theme), None),
        StopState::Stuck => (Some(PROCESSES.still_running.to_string()), legible(theme.warn, theme), Some((PROCESSES.stop_anyway, danger))),
        StopState::Failed { why } => (Some(PROCESSES.did_not_stop(why)), danger, Some((PROCESSES.try_again, danger))),
    }
}

/// One program as the row that the card of a Terminal pane's head draws too (`proc_list::row`): its name and its button, under them the folder and
/// how long, then its last lines, then what a Stop has come to where one was pressed. The parts keep the names they had (`chat-running-name-{pid}`).
fn left_row(left: &Left, now: u64, home: Option<&str>, mono: &SharedString, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let pid = left.pid;
    let (said, ink, button) = stop_words(&left.stop, theme);
    let press = view.clone();
    let end = button.map(|(label, ink)| {
        named(
            proc_list::word_button(("chat-running-stop-btn", pid as usize), label, ink, theme).on_click(move |_: &ClickEvent, _, cx| {
                press.update(cx, |this, cx| this.running_stop(pid, cx)).ok();
            }),
            move || format!("chat-running-stop-{pid}"),
        )
        .into_any_element()
    });
    let shown = left.tail.len().saturating_sub(SHOWN_LINES);
    let item = proc_list::Row {
        pid: pid as u32,
        name: left.name.clone(),
        lead: proc_list::Lead::Program,
        folder: left.folder.as_deref().map(|folder| folder_words(folder, home)),
        since: Some(how_long(now, left.since)),
        tail: left.tail[shown..].to_vec(),
        said: said.map(|words| proc_list::Said { words, ink }),
        helper: false,
    };
    let names = proc_list::Names { prefix: "chat-running", scope: String::new() };
    proc_list::row(&item, dim(theme), theme, ("chat-running-item", pid as usize), Some(&names), Some(mono), end).into_any_element()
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
