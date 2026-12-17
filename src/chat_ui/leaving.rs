//! The card that says what a switch of agent ends (b2080). A Thread that goes on with another agent in its own pane (`Workspace::pick_agent_with`) is a new session in
//! the same place: the old agent's program goes, and so does everything that it started and left running, a dev server, a watcher, a build. Nothing said so; the switch
//! went by at once, and the programs ended with it. Now, where the old agent left something running, the window asks first, with ONE quiet card over the field that
//! names what would end and has two buttons, `Keep Alpha` (the Thread stays as it is) and `Switch anyway` (the switch goes on). Where nothing was left there is no card
//! and nothing is asked.
//!
//! The window decides what a switch is; this file is the card. The window asks the Thread (`ask_before_leaving`) just before it would go on, and the Thread answers whether
//! the card now stands and the switch is to wait. A press on `Switch anyway` is told to the window as the switch it asked for (`ChatEvent::SwitchAnyway`), with the Thread
//! holding that one leave until the switch comes back through the same door, and it goes by once; the window says when it has answered (`leaving_answered`), so a
//! leave that came to nothing (the agent began a turn in between) does not stay for the next switch. The card is no new door and no new ask for the agent: it names the
//! same commands that the list of what was left running does, and it is gone as soon as nothing is left running, a turn runs or the Thread is over.
//! A switch that opens a new tab (the alt key) leaves the old Thread alive and is not asked.

use super::foot_card::{FootCard, Sign, Way, DOT};
use super::running_card::{how_long, now_secs};
use super::thread_card::{self, Row};
use super::tray::Tray;
use super::*;
use crate::words_running::PROCESSES;

/// How many programs the card names; the others are one line, `and 2 more`.
const MOST: usize = 3;

/// How much of a program's folder the line keeps: the end of the path, which is where it is.
const FOLDER_MOST: usize = 36;

/// How wide the card is, at the least, for the line to keep the folder of a program after its name: in a narrower one the folder would take the room of the name, and what the person has to
/// know is which programs end.
const FOLDER_FROM: f32 = 440.0;

/// A switch that waits for the person's word: where it goes and how it was asked, so that it can be asked again as it was.
pub(super) struct Leaving {
    /// The agent's name, as the list of agents says it.
    to: String,
    id: String,
    model: Option<String>,
    from_tabs: bool,
    /// `Switch anyway` was pressed: the switch is on its way back through the door and goes by.
    allowed: bool,
}

/// What the title says: where the Thread goes, and whose programs end.
fn title_words(to: &str, who: &str) -> String {
    tr_f!("Switching to {to} ends what {from} left running", to = to, from = agent_words(who))
}

/// What a button says of the agent that the Thread stays with.
fn keep_words(who: &str) -> String {
    tr_f!("Keep {from}", from = agent_words(who))
}

/// The agent that is left, in words: its name, or what stands for it where the Thread does not know it.
fn agent_words(who: &str) -> String {
    let who = who.trim();
    if who.is_empty() { tr!("this agent").to_string() } else { who.to_string() }
}

/// The end of a program's folder, cut at a whole letter with an ellipsis where the path is long.
fn folder_words(folder: &str) -> String {
    let folder = folder.trim();
    let end = crate::graphemes::tail(folder, FOLDER_MOST);
    if end.len() < folder.len() { format!("\u{2026}{end}") } else { end.to_string() }
}

/// What stands after a program's name on its line: its folder where it is known, and how long it has been there.
fn tail_words(folder: Option<&str>, since: u64, now: u64) -> String {
    let age = how_long(now, since);
    match folder.map(folder_words).filter(|folder| !folder.is_empty()) {
        Some(folder) => format!("{folder} \u{b7} {age}"),
        None => age,
    }
}

/// How many programs the card does not name.
fn unnamed(tray: &Tray) -> usize {
    tray.rows.len().saturating_sub(MOST) + tray.more
}

impl ChatView {
    /// What the Thread's agent left running now, as the tray reads it: none for a Thread that is over, and none where the list holds nothing a program can be.
    fn left_running(&self, cx: &App) -> Tray {
        match self.terminal.read(cx).chat() {
            Some(log) if !log.over => Tray::of(&log.running),
            _ => Tray::default(),
        }
    }

    /// Asked by the window just before this Thread goes on with another agent in its own pane (`to` is the agent's name; `id`, `model` and `from_tabs` say how the switch
    /// was asked for): whether the card now stands and the switch is to wait for the press. False where nothing was left running, and false once, with no card, for the switch that
    /// `Switch anyway` asked for.
    pub(crate) fn ask_before_leaving(&mut self, to: &str, id: &str, model: Option<&str>, from_tabs: bool, cx: &mut Context<Self>) -> bool {
        let same = |leaving: &Leaving| leaving.id == id && leaving.model.as_deref() == model && leaving.from_tabs == from_tabs;
        if self.leaving.as_ref().is_some_and(|leaving| leaving.allowed && same(leaving)) {
            self.leaving = None;
            cx.notify();
            return false;
        }
        if self.left_running(cx).is_empty() {
            if self.leaving.take().is_some() {
                cx.notify();
            }
            return false;
        }
        self.leaving = Some(Leaving { to: to.to_string(), id: id.to_string(), model: model.map(str::to_string), from_tabs, allowed: false });
        cx.notify();
        true
    }

    /// The window has answered a press on `Switch anyway`, whatever came of it (the Thread was replaced by the new agent's, or the switch was refused for what the window
    /// checks again): that leave was for that one press.
    pub(crate) fn leaving_answered(&mut self, cx: &mut Context<Self>) {
        if self.leaving.take().is_some() {
            cx.notify();
        }
    }

    /// The card goes when it has no ground: nothing is left running, a turn runs, or the Thread is over. Asked from `sync`, where what the log is told lands. A leave that was
    /// given stays until the window has answered it.
    pub(super) fn settle_leaving(&mut self, cx: &mut Context<Self>) {
        let Some(leaving) = &self.leaving else { return };
        if leaving.allowed {
            return;
        }
        let at_work = self.terminal.read(cx).chat().is_none_or(|log| log.working.is_some());
        if at_work || self.left_running(cx).is_empty() {
            self.leaving = None;
            cx.notify();
        }
    }

    /// `Keep Alpha`: the Thread stays as it is, and the card goes.
    fn keep_this_agent(&mut self, cx: &mut Context<Self>) {
        // What was approved on the card of what the agent would receive was for this switch, which is not made.
        self.handoff.approved = None;
        self.handoff.choices = Default::default();
        if self.leaving.take().is_some() {
            cx.notify();
        }
    }

    /// `Switch anyway`: the switch that was asked for is told to the window as it was asked, and the leave is held until it comes back.
    fn switch_anyway(&mut self, cx: &mut Context<Self>) {
        let Some(leaving) = self.leaving.as_mut() else { return };
        leaving.allowed = true;
        let event = ChatEvent::SwitchAnyway { id: leaving.id.clone(), model: leaving.model.clone(), from_tabs: leaving.from_tabs };
        cx.emit(event);
        cx.notify();
    }

    /// The card over the field, or none where it does not stand (a question of the agent's has the place, or no switch waits). Its rows are those of the list of what was left running:
    /// the same commands, in the same order, with their folder and how long they have been there.
    pub(super) fn leaving_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-leaving");
        if asking {
            return None;
        }
        let theme = self.theme;
        let (to, who, tray, folders) = {
            let leaving = self.leaving.as_ref().filter(|leaving| !leaving.allowed)?;
            let log = self.terminal.read(cx).chat().filter(|log| !log.over)?;
            let tray = Tray::of(&log.running);
            let folders: Vec<Option<String>> = tray.rows.iter().map(|row| log.running.iter().find(|left| (left.pid, left.since) == row.key).and_then(|left| left.folder.clone())).collect();
            (leaving.to.clone(), log.who.clone(), tray, folders)
        };
        if tray.is_empty() {
            return None;
        }
        let now = now_secs();
        let dim_ink = dim(theme);
        let with_folder = self.foot_width() >= FOLDER_FROM;
        // The rows are those of the list of what was left running: a dot, the program, and at the right where it runs and for how long.
        let mut rows: Vec<Row> = tray
            .rows
            .iter()
            .zip(&folders)
            .take(MOST)
            .enumerate()
            .map(|(n, (row, folder))| {
                let tail = div().flex_none().max_w(px(280.0)).truncate().text_size(px(thread_card::FIGURE)).text_color(dim_ink).child(SharedString::from(tail_words(folder.as_deref().filter(|_| with_folder), row.since, now)));
                Row::new(("leaving-program", n)).sign(widgets::dot(theme.text_faint, DOT)).name(row.label.clone()).figures(tail).mark(format!("chat-leaving-program-{n}"))
            })
            .collect();
        let more = unnamed(&tray);
        if more > 0 {
            rows.push(Row::new(("leaving-more", 0)).quiet().name(PROCESSES.and_more(more)).mark("chat-leaving-more"));
        }
        // The family's one card (`foot_card.rs`): the switch in the head, the programs under it, and the two ways, the main one last.
        let card = FootCard::new(theme, "chat-leaving", Sign::Dot, title_words(&to, &who))
            .rows(rows)
            .ways([
                Way::new("chat-leaving-keep", keep_words(&who), cx.listener(|this, _: &ClickEvent, _, cx| this.keep_this_agent(cx))),
                Way::new("chat-leaving-switch", tr!("Switch anyway"), cx.listener(|this, _: &ClickEvent, _, cx| this.switch_anyway(cx))).main(),
            ])
            .width(self.foot_width());
        // It is what the person has to answer before the switch goes on, so it is drawn over the card of a failed turn, which floats over the field and takes the presses of what lies under it
        // (`foot_chips::tray_shell`): a Thread at its limit has that card up, and a press on `Keep` or `Switch anyway` would be a press on it. `FootCard` floats and takes the presses of its own
        // part of the window, so that what lies under a part of it that holds no control is no way through.
        Some(card.element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::tray::MOST_ROWS;
    use crate::running::{Left, StopState};

    fn left(pid: i32, name: &str, folder: Option<&str>, since: u64) -> Left {
        Left { pid, name: name.into(), folder: folder.map(str::to_string), since, tail: Vec::new(), stop: StopState::Running }
    }

    /// The title says where the Thread goes and whose programs end, and the button says whom it stays with; a Thread that does not know its agent says so in words.
    #[test]
    fn the_words_say_where_it_goes_whose_programs_end_and_whom_it_stays_with() {
        assert_eq!(title_words("Beta", "Alpha"), "Switching to Beta ends what Alpha left running");
        assert_eq!(keep_words("Alpha"), "Keep Alpha");
        assert_eq!(keep_words("  Claude Code "), "Keep Claude Code");
        assert_eq!(title_words("Beta", ""), "Switching to Beta ends what this agent left running");
        assert_eq!(keep_words("   "), "Keep this agent");
    }

    /// A program's line has its folder cut from the left (the end of a path is the part that tells), and its age; a program with no folder has the age alone.
    #[test]
    fn a_program_line_has_its_folder_cut_at_the_start_and_its_age() {
        assert_eq!(tail_words(Some("/work/web"), 100, 820), "/work/web \u{b7} 12m");
        assert_eq!(tail_words(None, 100, 142), "42s");
        assert_eq!(tail_words(Some("   "), 100, 142), "42s", "a folder that is only space is none");
        let long = "/Users/someone/projects/a-very-long-folder-name/with/many/parts/web";
        let said = tail_words(Some(long), 0, 60);
        assert!(said.starts_with('\u{2026}') && said.ends_with("/web \u{b7} 1m"), "{said}");
        assert!(said.chars().count() <= FOLDER_MOST + 1 + 6, "{said}");
        let accents = format!("/{}", "e\u{301}".repeat(80));
        let cut = folder_words(&accents);
        assert!(cut.starts_with('\u{2026}') && cut.ends_with('\u{301}') && !cut.starts_with("\u{2026}\u{301}"), "the cut never parts a letter from its accent: {cut:?}");
    }

    /// The card names the first three programs, oldest first, and says how many more there are, the tray's own count and the ones it holds back both.
    #[test]
    fn the_card_names_three_programs_and_says_how_many_more() {
        let few = Tray::of(&[left(10, "npm run dev", Some("/work/web"), 100), left(11, "tsc --watch", None, 200)]);
        assert_eq!(unnamed(&few), 0);
        let many: Vec<Left> = (0..9).map(|n| left(20 + n, &format!("job {n}"), None, 100 + n as u64)).collect();
        let tray = Tray::of(&many);
        assert_eq!(tray.rows.len(), MOST_ROWS);
        assert_eq!(unnamed(&tray), MOST_ROWS - MOST + (9 - MOST_ROWS), "the two the card holds back and the four the tray does");
        assert_eq!(PROCESSES.and_more(unnamed(&tray)), "and 6 more");
    }
}
