use super::closed_kept::Letting;
use super::*;
use crate::config::{ClosedTab, KeptTab};

/// A tab that was closed a moment ago, drawn on its way out: it is gone from the tabs at once, and this is only its
/// picture, narrowing and fading where it was while the tabs after it come to the gap.
pub(super) struct Leaving {
    /// The id of the tab it was: each closing is an animation of its own.
    pub serial: u64,
    /// When it was closed, on the motion clock (`widgets::now`), which is the clock that the picture narrows by (`widgets::eased`).
    pub since: Instant,
    /// What the tab said of itself as it was closed (its mark, its title, how it was).
    pub row: crate::sidebar::Row,
    /// Whether its chip in the strip wore the plate that glides under the tab in front and not a pill of its own (`strip_moves::wears_the_plate`): its picture then fills none, and the plate
    /// is the pill that goes on.
    pub plated: bool,
    /// How wide its chip was in the strip, and how high its row was in the sidebar.
    pub width: f32,
    pub height: f32,
    /// The tab that came after it in the row (the picture is drawn before that one's chip); none when it was the last.
    pub next: Option<u64>,
    /// In the sidebar: the group it was in (whether the pinned one, and the project), and the tab above it there.
    pub group: (bool, Option<PathBuf>),
    pub above: Option<u64>,
    /// How long the picture is kept: the strip's own (`tabs::CLOSING`), or, where the list of the tabs stood when the tab was closed, the list's (`glide::LEAVING`, b4260): the rows under it glide up
    /// into its room over longer than the strip narrows a chip.
    pub life: Duration,
}

impl Leaving {
    /// Whether the picture is still kept: it is let go of when its own life is over, by the same clock as `age`.
    pub fn going(&self) -> bool {
        self.age() < self.life
    }

    /// How long ago the tab was closed, on the motion clock. The picture narrows by that clock, so what the strip counts as still going
    /// (`tabs::is_closing`) has to be told by it too: told by the wall clock, a run whose motion clock is stepped by hand (a walk, a
    /// script) that stood still for longer than `CLOSING` had a picture that was drawn at its first width and that the strip no
    /// longer counted, and the strip took another room on every frame, for ever (`fix134`, the walk `seed_15`). A window that runs
    /// on the wall clock is told the same by either.
    pub fn age(&self) -> Duration {
        widgets::now().saturating_duration_since(self.since)
    }
}

/// How much taller than wide a pane may be, in points, and still count as square for `best_fit`: the layout's own arithmetic leaves a hair of float,
/// and a person cannot tell a pane that is half a point off from a square one.
const SQUARE_WITHIN: f32 = 0.5;

/// The side that a pane of `width` by `height` points is split on, to leave both halves the most room: to the right (the two side by side) when it is
/// at least as wide as it is tall, so a square one goes to the right, and down when it is taller (`split_best_fit`).
pub(super) fn best_fit(width: f32, height: f32) -> Axis {
    if height > width + SQUARE_WITHIN { Axis::Rows } else { Axis::Columns }
}

/// How an agent in a pane is busy when the pane or its tab is asked to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Busy {
    Working,
    Waiting,
}

/// What makes closing a tab ask once although no agent in it is busy: the tab is pinned, or it is a tab of a project that the person locked
/// (`project_lock.rs`). A pin is said first when both hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Held {
    Free,
    Pinned,
    Locked,
}

impl Held {
    /// What the ask says of it: the same line for both, with the word that tells why.
    fn asks(self) -> Option<&'static str> {
        match self {
            Held::Free => None,
            Held::Pinned => Some(tr!("Close pinned tab? Close it again to confirm")),
            Held::Locked => Some(tr!("Close locked tab? Close it again to confirm")),
        }
    }
}

/// What closing a tab or a pane asks first, when it would close the last pane of a pinned tab or any pane where an
/// agent is working or waiting for an answer.
fn closing_asks(pinned: bool, panes: usize, busy: &[(Busy, &str)]) -> Option<String> {
    closing_asks_with_children(if pinned { Held::Pinned } else { Held::Free }, panes, busy, &[])
}

pub(super) fn closing_asks_with_children(
    held: Held,
    panes: usize,
    busy: &[(Busy, &str)],
    started_busy: &[Busy],
) -> Option<String> {
    match busy {
        [] => match started_busy {
            [] if panes == 1 && held != Held::Free => held.asks().map(str::to_string),
            [] => None,
            // One agent or more, by the number: `Busy` has two kinds, so the one-agent lines are the one-forms of these two.
            many => {
                let count = many.len();
                if many.contains(&Busy::Waiting) {
                    Some(tr_n!(count, "{n} agent it started is waiting for your answer. Close it again to confirm", "{n} agents it started are waiting for your answer. Close it again to confirm"))
                } else {
                    Some(tr_n!(count, "{n} agent it started is still working. Close it again to confirm", "{n} agents it started are still working. Close it again to confirm"))
                }
            }
        },
        [(Busy::Waiting, who)] => Some(tr_f!("{who} is waiting for your answer. Close it again to confirm", who = who)),
        [(Busy::Working, who)] => Some(tr_f!("{who} is still working. Close it again to confirm", who = who)),
        many => {
            let count = many.len();
            if many.iter().any(|(state, _)| *state == Busy::Waiting) {
                Some(tr_n!(count, "{n} agent is waiting for your answer. Close it again to confirm", "{n} agents are waiting for your answer. Close it again to confirm"))
            } else {
                Some(tr_n!(count, "{n} agent is still working. Close it again to confirm", "{n} agents are still working. Close it again to confirm"))
            }
        }
    }
}

fn pane_confirm_key(id: PaneId) -> u64 {
    u64::from(id) | (1_u64 << 62)
}

fn bulk_confirm_key(keep: u64, after_only: bool) -> u64 {
    keep | (1_u64 << 61) | ((after_only as u64) << 60)
}

/// The key under which the ask of `Close other panes` waits for its second press: the pane that is kept, with a bit of its own (59), so that it is not the ask of closing that
/// pane, of the tab that it is in or of the tabs that `close_tabs_but` closes.
fn others_confirm_key(keep: PaneId) -> u64 {
    u64::from(keep) | (1_u64 << 59)
}

const QUIT_CONFIRM_KEY: u64 = 1_u64 << 63;

/// What `Opt-Cmd-Q` (`QuitAndEndSessions`) asks first when `alive` panes hold something that ending the sessions would stop (`Workspace::alive_in`).
pub(crate) fn quit_and_end_asks(alive: usize) -> Option<String> {
    match alive {
        0 => None,
        n => Some(tr_n!(n, "End {n} session and quit? Do it again to confirm", "End {n} sessions and quit? Do it again to confirm")),
    }
}

/// `quit_and_end_asks` where a program of the Quick Terminal's shell ends with the app too: ONE question names both, with the sentence that the Settings row says of it, and the press that answers
/// it answers for both (`Workspace::quit_and_end_asks_with_the_panel`).
pub(crate) fn quit_and_end_and_panel_asks(alive: usize) -> Option<String> {
    match alive {
        0 => None,
        n => Some(tr_n!(
            n,
            "End {n} session and quit? A program in the quick terminal ends too. Do it again to confirm",
            "End {n} sessions and quit? A program in the quick terminal ends too. Do it again to confirm"
        )),
    }
}

/// What a window says, once, when it could not reach the session server that keeps the programs of its panes through a quit and a restart (`app.rs`): the panes are run by the
/// window itself, end with it, and are not brought back. The same fact that the line on the command line has always said, in the window where a person looks.
pub(crate) const NO_SERVER_WORDS: &str = tr_const!("The session server is not available: panes end with this window and are not brought back");

/// The words of `NO_SERVER_WORDS` with the cause in them when the cause is a few plain words (`the disk is full`): a person whose disk is full or
/// whose folder is shut is told which, and what to mend. A cause that is a sentence of its own, with a path or a count in it, stays on the command line.
pub(crate) fn no_server_words(why: &str) -> String {
    let why = why.trim();
    if why.is_empty() || why.chars().count() > 40 || why.contains(['/', '\\', '\n']) {
        return tr!(NO_SERVER_WORDS).to_string();
    }
    tr_f!("The session server is not available ({why}): panes end with this window and are not brought back", why = why)
}

impl Workspace {
    /// Says that nothing persists in this window (`NO_SERVER_WORDS`), with the cause that the command line has been giving all along where it is a few plain words
    /// (`no_server_words`): one quiet line at the foot, for as long as a sentence takes to read, that a click on its words puts away.
    pub fn tell_no_server(&mut self, why: &str, cx: &mut Context<Self>) {
        self.tell_to_read(no_server_words(why), cx);
    }

    /// Says what is wrong with `config.toml` as it was read at the start (`app::config_start_words`). It stays until it is put away: the settings in use are not the person's.
    pub fn tell_config_problem(&mut self, problem: &str, cx: &mut Context<Self>) {
        self.say_here_error(crate::app::config_start_words(problem), cx);
    }

    /// Whether `Opt-Cmd-Q` may end the sessions now. When any pane holds something that ending them would stop (an agent that works or waits, a Thread that is up, a program
    /// that runs in front of the shell), the first press asks for confirmation, with the count, and says no; the second press after the reading pause says yes. A window with
    /// only shells at their prompts, or panes that ended, quits at once.
    pub fn confirm_quit_and_end(&mut self, cx: &mut Context<Self>) -> bool {
        let alive = self.alive_in(&self.panes_to_end(), cx) + self.alive_in_agent_windows(cx);
        // The shell of the Quick Terminal ends with the app too: where it runs a program this question names it, and is the only one (`quit_and_end_asks_with_the_panel`).
        let asks = if self.update_ends_a_program(cx) { quit_and_end_and_panel_asks(alive) } else { quit_and_end_asks(alive) };
        if let Some(words) = asks {
            if !self.closing_pinned.press(QUIT_CONFIRM_KEY, Instant::now(), false) {
                self.put_question(words, cx);
                return false;
            }
            self.question_over(cx);
        }
        true
    }

    /// Whether the question of `Quit and End All Panes` is ONE question for the sessions of this window and for a program of the Quick Terminal's shell: both would end, and the words name both
    /// (`confirm_quit_and_end`). The press that answers it is the only press, so the Shell asks nothing more of the panel (`Shell::asks_before_ending`); with no session to end the panel's program
    /// is asked about by the Shell on its own, as `Quit` asks it.
    pub fn quit_and_end_asks_with_the_panel(&self, cx: &gpui_kit::App) -> bool {
        self.update_ends_a_program(cx) && self.alive_in(&self.panes_to_end(), cx) + self.alive_in_agent_windows(cx) > 0
    }

    /// What holds the panes of this window (`Session::holder`): where it is the window itself, they end with it.
    pub fn session_holder(&self) -> crate::session::Holder {
        self.session.holder()
    }

    /// Every pane that `Quit and End All Panes` ends in this window: the panes of the tabs (the floating ones too) and the ones in the pile.
    fn panes_to_end(&self) -> Vec<PaneId> {
        self.tabs.iter().flat_map(|tab| self.float.panes(tab)).chain(self.parked_panes.iter().copied()).collect()
    }

    /// What `Quit and End All Panes` would end now, counted as its own question counts it (`alive_in`), with how many of those sessions have an agent working and whether a program runs in the shell of the
    /// Quick Terminal, which the end of the app hangs up on (`update_ends_a_program`). The row `Session server` of the settings reads it as its question opens, so that the yes of the row is told what it ends.
    pub fn at_stake_in_ending(&self, cx: &gpui_kit::App) -> crate::settings_ui::AtStake {
        let (mut sessions, mut working) = self.sessions_and_turns_here(cx);
        for window in self.agent_window_workspaces() {
            let (there, turns) = window.read(cx).sessions_and_turns_here(cx);
            sessions += there;
            working += turns;
        }
        crate::settings_ui::AtStake { sessions, working, panel_program: self.update_ends_a_program(cx) }
    }

    /// What ending would stop in the panes of this window alone: the sessions that `alive_in` counts, and how many of those have an agent working.
    fn sessions_and_turns_here(&self, cx: &gpui_kit::App) -> (usize, usize) {
        let panes = self.panes_to_end();
        let sessions = self.alive_in(&panes, cx);
        let working = self.busy_among(&self.agents(cx), &panes, cx).iter().filter(|(state, _)| *state == Busy::Working).count();
        (sessions, working.min(sessions))
    }

    /// `alive_in` for what `Quit and End All Panes` ends in the windows that hold an agent taken out of this one (`agent_window_workspaces`): a Thread that is up there is a session that the end stops as
    /// much as one in a tab, and a question that left it out ended an agent that worked in a window of its own with nothing asked.
    fn alive_in_agent_windows(&self, cx: &gpui_kit::App) -> usize {
        self.agent_window_workspaces()
            .iter()
            .map(|window| {
                let window = window.read(cx);
                window.alive_in(&window.panes_to_end(), cx)
            })
            .sum()
    }

    /// Time goes by for the questions that the same press answers, and for the yes that was said to words that nothing else keeps (`words_yes`) and to the review comments that a restart asked about
    /// (`Inside::comments_yes`), which lapse with them.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn age_quit_confirm_for_test(&mut self, by: Duration) {
        self.closing_pinned.age_for_test(by);
        for (_, at) in &mut self.words_yes {
            *at = at.checked_sub(by).unwrap_or(*at);
        }
        if let Some((_, at)) = self.update.inside.as_mut().and_then(|inside| inside.comments_yes.as_mut()) {
            *at = at.checked_sub(by).unwrap_or(*at);
        }
    }

    /// The press on the close of the pane `pane` (`repeated`: the second of a double click), for a test of the shell: it asks what a person's press asks, where `close_pane_of_test` closes at once.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn request_close_pane_for_test(&mut self, pane: PaneId, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.request_close_pane(pane, repeated, window, cx);
    }

    /// How many of `panes` hold something that ending the sessions would stop: an agent that works or waits for an answer, a Thread that is up (idle as well: its agent and its
    /// session end with the server), and a program that runs in front of the shell (a command, an agent's own screen). A shell at its prompt holds nothing, and neither does a pane
    /// whose program ended, was lost or is a Thread that is over (`build288_restart_tells_the_truth`: only an agent that works was counted, and a window with a long command
    /// and two idle Threads quit at once and ended them all).
    fn alive_in(&self, panes: &[PaneId], cx: &gpui_kit::App) -> usize {
        panes
            .iter()
            .filter(|id| {
                let Some(pane) = self.panes.get(*id) else {
                    return false;
                };
                let terminal = pane.terminal.read(cx);
                if terminal.exited.is_some() || terminal.lost || terminal.chat().is_some_and(|log| log.over) {
                    return false;
                }
                terminal.chat().is_some() || terminal.running_for().is_some() || !self.busy_in(&[**id], cx).is_empty()
            })
            .count()
    }

    /// How many panes of this window run a program that `Quit` leaves running in the session server (b2275): the panes of the tabs, the floating ones too, and the ones in the pile,
    /// whose program did not end and was not lost, a shell at its prompt among them (it keeps its folder and its screen). A Browser pane is not one: the shell under it is nobody's
    /// business. The About page says it in the line under the row `Server` (`Quit leaves N panes running`); `alive_in` is the stricter count that `Opt-Cmd-Q` asks about.
    pub fn panes_running(&self, cx: &gpui_kit::App) -> usize {
        self.tabs
            .iter()
            .flat_map(|tab| self.float.panes(tab))
            .chain(self.parked_panes.iter().copied())
            .filter(|id| {
                let Some(pane) = self.panes.get(id) else {
                    return false;
                };
                let terminal = pane.terminal.read(cx);
                terminal.exited.is_none() && !terminal.lost && pane.browser.is_none()
            })
            .count()
    }

    /// The panes among `panes` where an agent is working or waiting for an answer, with what each agent is called (the card that closing asks, `close_ask`, names them).
    pub(super) fn busy_in(&self, panes: &[PaneId], cx: &gpui_kit::App) -> Vec<(Busy, String)> {
        self.busy_among(&self.agents(cx), panes, cx)
    }

    /// `busy_in` for a caller that holds the agents already: the strip draws the cross of every tab, and says in its tip what closing does, so it reads them once for the frame.
    pub(super) fn busy_among(&self, agents: &[rail::Agent], panes: &[PaneId], cx: &gpui_kit::App) -> Vec<(Busy, String)> {
        let mut out = Vec::new();
        for id in panes {
            let Some(pane) = self.panes.get(id) else {
                continue;
            };
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost || terminal.chat().is_some_and(|log| log.over) {
                continue;
            }
            let chat_busy = terminal.chat().and_then(|log| {
                if log.asked().is_some() {
                    Some(Busy::Waiting)
                } else if log.working.is_some() {
                    Some(Busy::Working)
                } else {
                    None
                }
            });
            let agent = agents.iter().find(|agent| agent.key.1 == *id);
            let look_busy = agent.and_then(|agent| match agent.look {
                rail::Look::Waiting => Some(Busy::Waiting),
                rail::Look::Working => Some(Busy::Working),
                _ => None,
            });
            let state = match (chat_busy, look_busy) {
                (Some(Busy::Waiting), _) | (_, Some(Busy::Waiting)) => Some(Busy::Waiting),
                (Some(Busy::Working), _) | (_, Some(Busy::Working)) => Some(Busy::Working),
                (None, None) => None,
            };
            let Some(state) = state else {
                continue;
            };
            let name = agent.map(|agent| agent.name.clone()).unwrap_or_else(|| {
                let status_agent = terminal.status.as_ref().and_then(|status| tabs::non_empty(status.agent.as_deref()));
                let told_by = terminal.chat().and_then(|chat| tabs::non_empty(Some(chat.who.as_str())));
                let prog = terminal
                    .process
                    .as_deref()
                    .and_then(|process| tabs::non_empty(Some(process)))
                    .filter(|process| !is_shell(process))
                    .map(|process| self.program_name(process));
                tabs::first_non_empty(
                    [status_agent, told_by, prog.as_deref(), terminal.is_tsp_active().then_some("omp")],
                    tr!("Agent"),
                )
            });
            out.push((state, name));
        }
        out
    }

    /// Busy states of the agents that any pane in `closing` started, and those that these started in turn, since closing a pane ends every one of them (excluding panes in `closing` itself).
    pub(super) fn busy_children_of(&self, closing: &[PaneId], cx: &gpui_kit::App) -> Vec<Busy> {
        let mut children: Vec<PaneId> = closing
            .iter()
            .flat_map(|&id| self.started_by(id))
            .filter(|child| !closing.contains(child))
            .collect();
        children.sort_unstable();
        children.dedup();
        self.busy_in(&children, cx).into_iter().map(|(state, _)| state).collect()
    }

    /// Split right, down and best fit: the new pane is the new tab's page (`start_tab::split_as_page`), with the kind of the pane that was split lit (a Thread's agent, or the
    /// Terminal); a plain shell only where there is no page to show.
    pub(super) fn split(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        if self.split_as_page(axis, window, cx) {
            return;
        }
        self.split_with(axis, None, window, cx);
    }

    /// `Split best fit` (`build132`, b648; Rex's `Split Pane Best Fit`): splits the pane that has the keyboard on the side that has more room, to
    /// the right when the pane is at least as wide as it is tall and down when it is taller (`best_fit`). It is `split` with the side that the shape
    /// chooses, so every rule of Split right and Split down stays theirs: the folder of the new pane, the keyboard going to it, a zoomed tab
    /// showing all its panes again, and a float's split being the split of the pane it floats over.
    pub(super) fn split_best_fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let area = self.panes_area(window);
        // The pane is judged where the split will find it, in its place among the others: a zoomed pane fills the window, but a split ends the zoom.
        let axis = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.root.layout(area, pane_gap()).rect_of(self.float.lead(tab)))
            .map_or(Axis::Columns, |rect| best_fit(rect.w, rect.h));
        self.split(axis, window, cx);
    }

    /// `Split left` (`axis` is columns) and `Split up` (rows), Rex's `pane.split.left` and `pane.split.up`: Split right or Split down, and the new pane is then taken to the
    /// other side of the pane that was split, so that every rule of those two stays theirs (the folder of the new pane, the keyboard going to it, a zoomed tab showing all its
    /// panes again, a float's split being the split of the pane it floats over, the page of a new Thread). The two trade places and no share moves: each half is what it was.
    pub(super) fn split_before(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let (target, panes) = (self.float.lead(tab), tab.root.leaves().len());
        self.split(axis, window, cx);
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        let new = tab.focused;
        // A split that was refused leaves the tab as it was: only a pane that the split made is put on the other side.
        if new != target && tab.root.leaves().len() == panes + 1 {
            tab.root = tab.root.swapped(target, new);
            self.touch(cx);
            cx.notify();
        }
    }

    /// Splits the focused pane; the new shell is handed `input` as soon as
    /// it is up, as if it had been typed. The new pane, or none where the pane has no room for two (`split_into_program`).
    pub(super) fn split_with(
        &mut self,
        axis: Axis,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let cwd = self.current_directory(cx);
        self.split_into(axis, cwd, input, window, cx)
    }

    /// The same, with the new shell started in `cwd` (the folder of the pane it is split from is what `split_with` gives).
    pub(super) fn split_into(
        &mut self,
        axis: Axis,
        cwd: Option<PathBuf>,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        self.split_into_program(axis, cwd, input, None, window, cx)
    }

    /// `split_into`, with the program that the new pane runs in place of the login shell: a key that runs a program in a pane (`key_run.rs`). A pane that has no room for two (each half keeps `MIN_PANE`,
    /// `layout::room_to_split`) is not split: one line says so, no pane is started and the answer is none, so that what a caller does to the new pane is not done to the one that was there (b4533).
    pub(super) fn split_into_program(
        &mut self,
        axis: Axis,
        cwd: Option<PathBuf>,
        input: Option<String>,
        program: Option<Vec<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        // A float is in no tree, so a split from it is the split of the pane it floats over.
        let target = self.tabs.get(self.active).map(|tab| self.float.lead(tab))?;
        // The pane is asked where the window lays it out (a zoomed pane fills the window, but a split ends the zoom, as `split_best_fit` judges it); where no place is known for it the split goes on as it did.
        let gap = pane_gap();
        let place = self.tabs.get(self.active).and_then(|tab| tab.root.layout(self.panes_area(window), gap).rect_of(target));
        if place.is_some_and(|rect| !layout::room_to_split(rect, axis, gap)) {
            self.notice(tr!("No room to split this pane"), true, cx);
            return None;
        }
        let new = self.spawn_pane_with_program(cwd, input, program, window, cx);
        let tab = &mut self.tabs[self.active];
        // A zoomed tab shows all its panes again when it is split, the new one among them.
        tab.zoomed = None;
        tab.root.split(target, new, axis);
        tab.focused = new;
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        Some(new)
    }

    /// A pane is asked to be closed, by the button in its header or by the key (not because its program ended: that is
    /// `close_pane_by_id`). The last pane of a pinned tab, or of a tab of a locked project, is the tab, and a pane where an agent works
    /// or waits asks first.
    pub(super) fn request_close_pane(&mut self, id: PaneId, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) else {
            return;
        };
        // The words that nothing else keeps (those of a call that were not sent, those a dictation kept for the person to put in) are asked about first, whatever else closing asks (`closing_waits_for_words`).
        if self.closing_waits_for_words(&[id], repeated, cx) {
            return;
        }
        let panes = self.float.panes(&self.tabs[ix]).len();
        let tab_id = self.tabs[ix].id;
        let held = self.held_of(&self.tabs[ix]);
        // What works asks only where `Ask before closing` is on, as it is as the window comes (`close_words.rs`): where it is off, what became of what ran is said after the close.
        let busy = self.busy_to_ask(&[id], cx);
        let started_busy = self.busy_children_to_ask(&[id], cx);
        let borrowed: Vec<(Busy, &str)> = busy.iter().map(|(state, who)| (*state, who.as_str())).collect();
        // A program that runs in front of the shell asks last (`ask_first.rs`); what was not looked at, in a tab that is not in front, asks after it (`close_reasons.rs`).
        if let Some(words) = closing_asks_with_children(held, panes, &borrowed, &started_busy).or_else(|| self.running_asks(&[id], cx)).or_else(|| self.news_asks(ix, &[id], cx)) {
            let key = if panes == 1 { tab_id } else { pane_confirm_key(id) };
            if !self.closing_pinned.press(key, Instant::now(), repeated) {
                // What runs is asked about with a card that names it (`close_ask`, b3322); a pinned tab asks with its line.
                let target = if panes == 1 { close_ask::Target::Tab(tab_id) } else { close_ask::Target::Pane(id) };
                if !self.ask_to_close(target, &[id], window, cx) {
                    self.put_question(words, cx);
                }
                return;
            }
            self.question_over(cx);
            self.close_ask.dismiss();
            if panes == 1 {
                self.close_tab_telling(ix, window, cx);
                return;
            }
        }
        // The only pane of a tab is the tab: closed by hand it gives way to the tab the person came from, as the tab's x does. Only a pane whose
        // program ended (`pane_exited`) keeps the old rule, the tab that stood after it.
        if panes == 1 {
            self.close_tab_telling(ix, window, cx);
            return;
        }
        let told = self.told_before_closing_panes(&[id], cx);
        self.close_pane_by_id(id, window, cx);
        if let Some(words) = told {
            self.say_here(words, false, cx);
        }
    }

    pub(super) fn close_pane_by_id(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.close_pane_as(id, Letting::End, window, cx);
    }

    /// `close_pane_by_id`, with what becomes of the program: ended, or, where another window closed the tab and the server keeps its panes (`closed_kept`), left to the server. That
    /// pane's tab is recorded by whoever tells of it, so no record is made here.
    pub(super) fn close_pane_as(&mut self, id: PaneId, letting: Letting, window: &mut Window, cx: &mut Context<Self>) {
        // The rows kept above the Thread's session go with a pane that is closed for good, not with one whose tab can be reopened (`kept_rows`): not with one that the server keeps for
        // a tab that another window closed either.
        let kept = if letting == Letting::End { self.kept_session_of(id, cx) } else { None };
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) else {
            // A parked pane has no tab: closing it ends its program and takes its card away. A pane that the server keeps for a closed tab is nobody's here.
            if letting == Letting::End {
                self.close_parked(id, cx);
            }
            return;
        };
        // A float is in no tree: closing it takes it from the tab's floats, and the keyboard goes back to the pane it floated over.
        if let Some(float) = self.float.get(self.tabs[ix].id, id).copied() {
            let tab = &self.tabs[ix];
            // A zoomed tab draws the zoomed pane and the floats over it, and no other tile: the keyboard goes back to a pane that is drawn.
            let owner = layout::keep_zoom(tab.zoomed, &tab.root).unwrap_or_else(|| self.float.owner(tab, &float));
            let tab_id = tab.id;
            self.float.take(tab_id, id);
            self.tabs[ix].focused = if self.tabs[ix].focused == id { owner } else { self.tabs[ix].focused };
            self.drop_pane_as(id, letting, cx);
            if let Some(session) = &kept {
                self.forget_kept(session, cx);
            }
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
            return;
        }
        // The last tiled pane of a tab that has floats cannot leave it empty: the first float docks beside it first, and the tab goes on.
        self.dock_beside_last(ix, id);
        let order = self.tabs[ix].root.leaves();
        let root = std::mem::replace(&mut self.tabs[ix].root, Node::Leaf(id));
        match root.remove(id) {
            Some(rest) => {
                let tab = &mut self.tabs[ix];
                tab.root = rest;
                // The zoomed pane that is closed is not zoomed any more; another one that is closed leaves the zoom as it was.
                tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
                if tab.focused == id {
                    // The pane the keyboard was in before, else the one that was after it, else the one before.
                    let remaining = tab.root.leaves();
                    tab.focused = move_pane::focus_after(&order, id, &remaining, self.nav.trail.order()).unwrap_or(remaining[0]);
                }
            }
            None => {
                // A tab that another window closed with its programs kept was recorded when the first of its panes was told (`closed_kept::kept_away`).
                if letting == Letting::End {
                    self.note_closing(ix, cx);
                }
                let removed = self.tabs.remove(ix);
                // A pane that ends keeps its own rule below (the tab that stood after it); it only leaves the list of the tabs that were in front.
                self.goto.forget_tab(removed.id);
                self.forget_gone_chosen();
                self.float.forget_tab(removed.id);
                if self.tabs.is_empty() {
                    self.drop_pane_as(id, letting, cx);
                    cx.emit(WorkspaceEvent::Emptied);
                    return;
                }
                if self.active > ix || self.active >= self.tabs.len() {
                    self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
                }
                // A strip that shows one project keeps the tab in front among that project's (`strip_scope.rs`).
                self.keep_to_scope(ix);
                self.plate_goes_on_from(removed.id);
            }
        }
        self.drop_pane_as(id, letting, cx);
        if let Some(session) = &kept {
            self.forget_kept(session, cx);
        }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// `Close other panes` (b1618, Rex Beta's `pane.close_others`): every pane of the tab that holds `keep`, the floats among them, is closed but `keep`, as `close_tabs_but` closes
    /// the tabs. The pane that stays is never asked about. Where an agent works or waits for an answer in a pane that would go, or in one that such a pane started, or a program runs
    /// in front of a shell that the person asked to be told about (`ask_first.rs`), the first press says so and closes nothing, and the same press again, once the question could
    /// be read, closes them (`closing_asks_with_children`: the same words and the same wait as closing one pane). The floats go first, so that the pane that docks beside the last
    /// tiled one that leaves, when `keep` is a float, is `keep`.
    pub(super) fn close_other_panes(&mut self, keep: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, keep)) else {
            return;
        };
        let tab_id = self.tabs[ix].id;
        let doomed: Vec<PaneId> = self.float.panes(&self.tabs[ix]).into_iter().filter(|pane| *pane != keep).collect();
        if doomed.is_empty() {
            self.say_here(tr!("No other pane to close").to_string(), true, cx);
            return;
        }
        if self.closing_waits_for_words(&doomed, false, cx) {
            return;
        }
        let busy = self.busy_to_ask(&doomed, cx);
        // What the doomed started and that stays is asked about as it is for one pane, but `keep` is not one of them: it stays, whoever started it.
        let mut children: Vec<PaneId> =
            doomed.iter().flat_map(|&id| self.session.children_of(id)).filter(|child| *child != keep && !doomed.contains(child)).collect();
        children.sort_unstable();
        children.dedup();
        let started_busy: Vec<Busy> = self.busy_to_ask(&children, cx).into_iter().map(|(state, _)| state).collect();
        let borrowed: Vec<(Busy, &str)> = busy.iter().map(|(state, who)| (*state, who.as_str())).collect();
        if let Some(words) = closing_asks_with_children(Held::Free, doomed.len() + 1, &borrowed, &started_busy).or_else(|| self.running_asks(&doomed, cx)) {
            if !self.closing_pinned.press(others_confirm_key(keep), Instant::now(), false) {
                self.put_question(words, cx);
                return;
            }
            self.question_over(cx);
        }
        let told = self.told_before_closing_panes(&doomed, cx);
        let (floats, tiled): (Vec<PaneId>, Vec<PaneId>) = doomed.into_iter().partition(|pane| self.float.get(tab_id, *pane).is_some());
        for id in floats.into_iter().chain(tiled) {
            self.close_pane_by_id(id, window, cx);
        }
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == tab_id) {
            tab.focused = keep;
        }
        self.focus_current(window, cx);
        self.touch(cx);
        if let Some(words) = told {
            self.say_here(words, false, cx);
        }
        cx.notify();
    }

    /// A person closes the tab at `ix`: its programs stay alive for a while where the keeping is on (`closed_tab_keep_secs`, `closed_kept.rs`), and `Reopen Closed Tab` brings back
    /// the same ones.
    pub(super) fn close_tab_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let keeping = self.keeping(ix, cx);
        self.close_tab_with(ix, keeping, window, cx);
    }

    /// The tab at `ix` goes with its programs, and no keeping: for a tab that nobody used or that the window closes by itself (a tab made for nothing, a helper that is done), whose
    /// programs there is nothing to bring back.
    pub(super) fn close_tab_for_good(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_with(ix, None, window, cx);
    }

    fn close_tab_with(&mut self, ix: usize, keeping: Option<closed_kept::Keeping>, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        // Whatever closes it, the tab that holds a comparison ends it: its panes go back to their tabs and none of them is closed (`compare_panes.rs`).
        if self.is_compare_tab(ix) {
            self.end_compare(window, cx);
            return;
        }
        // The tab in front gives way to the tab the person came to it from (`tab_history`); a tab behind it leaves the one in front where it is.
        let back_to = if ix == self.active { self.tab_to_return_to(ix) } else { None };
        let letting = keeping.as_ref().map_or(Letting::End, |keeping| Letting::Keep(keeping.secs));
        self.note_closed_tab(ix, keeping.map(|keeping| keeping.kept), cx);
        let tab = self.tabs.remove(ix);
        // A question about closing this tab (`close_ask`) has nothing left to be about.
        if self.close_ask.is_about_tab(tab.id) {
            self.close_ask.dismiss();
        }
        self.goto.forget_tab(tab.id);
        self.forget_gone_chosen();
        // Every pane of the tab ends with it, or is kept for a while: the floats too, which are in no tree.
        let panes = self.float.panes(&tab);
        self.float.forget_tab(tab.id);
        for pane in panes {
            self.drop_pane_as(pane, letting, cx);
        }
        if self.tabs.is_empty() {
            cx.emit(WorkspaceEvent::Emptied);
            return;
        }
        if let Some(at) = back_to.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)) {
            self.go_back_to(at);
        } else if ix < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        // A strip that shows one project keeps the tab in front among that project's: the last tab of the scope closing is every project again (`strip_scope.rs`).
        self.keep_to_scope(ix);
        self.plate_goes_on_from(tab.id);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    pub(super) fn select_tab_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.tabs.len() && ix != self.active {
            // A tab that is folded away is gone to by unfolding its project.
            if let Some(root) = self.tab_root_at(ix) {
                self.folded.remove(&root);
            }
            self.active = ix;
            self.scroll_to_tab(ix);
            // A tab that is gone to and is not one of the chosen ends the choice (`tab_select.rs`).
            if !self.chosen.is_empty() && self.tabs.get(ix).is_some_and(|tab| !self.chosen.has(tab.id)) {
                self.chosen.clear();
            }
            self.drag = None;
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
        }
    }

    pub(super) fn step_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        // With another computer beside this one "next" is the row below whichever computer it is under (b900).
        if let Some(stops) = self.listed_stops(window, cx) {
            if let Some(stop) = crate::sidebar::step(&stops, crate::sidebar::Stop::Own(self.active), delta) {
                self.go_to_stop(stop, window, cx);
            }
            return;
        }
        // With the tabs in the sidebar "next" is the row below: the list is by project, and has no tab folded away.
        if let Some(order) = self.listed_tabs(window, cx) {
            if let Some(ix) = crate::sidebar::step(&order, self.active, delta) {
                self.select_tab_at(ix, window, cx);
            }
            return;
        }
        // The tabs that are folded away are not stepped through: they are one chip, to click.
        let shown: Vec<bool> = (0..self.tabs.len()).map(|ix| !self.tab_folded(ix)).collect();
        let ix = tabs::step(&shown, self.active, delta);
        self.select_tab_at(ix, window, cx);
    }

    pub(super) fn step_pane(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        // The keyboard stays in the pane that is zoomed: the others are not there to step to, but the floats over it are.
        let mut order = self.float.panes(tab);
        if let Some(zoomed) = tab.zoomed {
            order.retain(|pane| *pane == zoomed || self.float.get(tab.id, *pane).is_some());
        }
        // A float that is put away is a chip and no pane to step to: the keyboard is not given to a pane that is not drawn.
        order.retain(|pane| !self.float.is_minimized(tab.id, *pane));
        if order.len() < 2 && tab.zoomed.is_some() {
            return;
        }
        let current = order.iter().position(|pane| *pane == tab.focused).unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(order.len() as isize) as usize;
        self.focus_pane(order[next], window, cx);
    }

    pub(super) fn move_focus(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        // A float is in no tree and has no neighbours: a key that points away from it goes to the pane it floats over.
        if let Some(float) = self.float.get(tab.id, tab.focused) {
            let owner = self.float.owner(tab, float);
            self.focus_pane(owner, window, cx);
        } else if let Some(next) = layout::neighbour(&self.layout, tab.focused, direction) {
            self.focus_pane(next, window, cx);
        }
    }

    // ---- naming and moving tabs -------------------------------------------

    /// What a tab says: the name it was given, or else what runs in it and
    /// the folder it is in. While the window hides what is private (`hide_private`) every email address in either is a mask: this is what is drawn, and
    /// `tab_label_plain` is what the tab is called, which a rename starts from and a record keeps.
    pub(super) fn tab_label(&self, ix: usize, cx: &gpui_kit::App) -> (String, Option<String>) {
        let (name, folder) = self.tab_label_plain(ix, cx);
        if !self.config.hide_private {
            return (name, folder);
        }
        (crate::privacy::hide_emails(&name).into_owned(), folder.map(|folder| crate::privacy::hide_emails(&folder).into_owned()))
    }

    /// What a tab says, as it is: the name it was given, or else what runs in it and the folder it is in.
    pub(super) fn tab_label_plain(&self, ix: usize, cx: &gpui_kit::App) -> (String, Option<String>) {
        let Some(tab) = self.tabs.get(ix) else {
            return Default::default();
        };
        // The pane that names the tab is the one in front, or the one a float floats over while the float has the keyboard: focusing a float
        // never renames its tab. A page is never that pane while another pane of the tab is none (`naming_pane`).
        let naming = self.naming_pane(tab);
        let running = self
            .panes
            .get(&naming)
            .map(|pane| {
                // A Browser's tab is called by its page, and has no folder: the shell under it is nobody's business (`browser_view::pane`).
                if pane.browser.is_some() {
                    return (self.browser_name(), None);
                }
                let terminal = pane.terminal.read(cx);
                // A pane that is switched keeps the name it had until the other form has drawn (`switch_cover`). A tab whose panes are all pages that nothing was chosen on is a
                // `New tab`: their Threads are warm under them, and an agent's name is the tab's only when a tile is chosen.
                let name = if self.is_new_tab(tab) { tr!(crate::chat_ui::start_page::NEW_TAB).to_string() } else { pane.held().map_or_else(|| self.heading_of(terminal), |held| held.name.clone()) };
                let name = if tab.name.is_none() && pane.held().is_none() && !self.is_new_tab(tab)
                    && terminal.chat().is_some_and(|chat| chat.who.trim() == name)
                {
                    self.assistant_tab_name(naming, cx).unwrap_or(name)
                } else {
                    name
                };
                let folder = self.folder_word_of(terminal).filter(|folder| *folder != name);
                (name, folder)
            })
            .unwrap_or_default();
        tabs::title_of(tab.name.as_deref(), running)
    }

    /// Puts a field where the tab's name is, with the name selected so that
    /// typing replaces it. Enter keeps what was typed, Escape does not, and
    /// so does clicking elsewhere; an empty name gives the tab back its
    /// automatic one.
    pub(super) fn start_rename(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let id = tab.id;
        if self.renaming.as_ref().is_some_and(|renaming| renaming.tab == id) {
            return;
        }
        // One at a time.
        self.finish_rename(true, false, window, cx);
        let current = self.tab_label_plain(ix, cx).0;
        self.select_tab_at(ix, window, cx);

        let theme = self.theme;
        let field = cx.new(|cx| {
            let mut field = Field::new(tabs::tab_name_hint(!current.is_empty()), theme, 12.5, window, cx);
            field.preset(&current, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        let was = field.read(cx).text().to_string();
        window.focus(&focus, cx);
        self.renaming = Some(Renaming { tab: id, section: None, field, was });
        self.scroll_to_tab(ix);
        cx.notify();
    }

    /// Ends the renaming, keeping the name or not. When it was ended with
    /// the keyboard the terminal gets the keyboard back; when it was ended
    /// by a click elsewhere, that click has already decided where it is.
    pub(super) fn finish_rename(&mut self, keep: bool, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        if keep {
            let typed = renaming.field.read(cx).text().to_string();
            if let Some(old) = &renaming.section {
                self.section_renamed(old, &typed, cx);
            } else if typed != renaming.was {
                // A field that still says what it said when it opened was not used: an Enter or a click away from it gives the tab no name of its own, so an automatic one goes on following its agent, and a
                // title that came while the field was open is not written over by the one that stood there before it.
                if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == renaming.tab) {
                    tab.name = tabs::clean_name(&typed);
                }
                self.touch(cx);
            }
        }
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Puts the tabs of one project side by side, the projects in the order
    /// their first tab is in. The tab in front stays in front.
    pub(super) fn group_tabs(&mut self, cx: &mut Context<Self>) {
        let order = {
            let projects: Vec<Option<&Path>> =
                self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::grouped_order_pinned(&pinned, &projects)
        };
        self.reorder_tabs(&order, cx);
    }

    /// The tabs stand in `order` (the old place of each, in the new order), and the tab in front stays in front. Whether anything moved: an order that is the one they have
    /// (or that is not one of all of them) changes nothing.
    pub(super) fn reorder_tabs(&mut self, order: &[usize], cx: &mut Context<Self>) -> bool {
        if order.len() != self.tabs.len() || order.iter().enumerate().all(|(now, was)| now == *was) {
            return false;
        }
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let mut old: Vec<Option<Tab>> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
        self.tabs = order.iter().filter_map(|ix| old[*ix].take()).collect();
        self.active = front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(0);
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
        true
    }

    /// Carries the tab with this id to the place `to`; the one in front stays
    /// in front.
    pub(super) fn move_tab(&mut self, id: u64, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        // A pinned tab stays among the pinned, and one that is not among the rest.
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let to = tabs::clamp_move(&flags, from, to);
        if tabs::move_item(&mut self.tabs, from, to) {
            self.active = tabs::follow(self.active, from, to);
            self.scroll_to_tab(self.active);
            self.touch(cx);
            cx.notify();
        }
    }

    /// The tab in front is moved `step` places along the strip (-1 left, 1 right) by a key: a pinned tab stays among the pinned and one that is
    /// not among the rest (`move_tab`), and at the end of the row nothing moves.
    pub(super) fn move_front_tab(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.id) else {
            return;
        };
        let to = (self.active as isize + step).clamp(0, self.tabs.len() as isize - 1) as usize;
        self.move_tab(id, to, cx);
    }

    /// Pins the tab with this id to the start of the row, as a browser does (or takes it off): a pinned tab stands
    /// before the others, after the tabs pinned earlier; one that is unpinned goes right after the pinned.
    pub(super) fn set_pinned(&mut self, id: u64, pinned: bool, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if self.tabs[from].pinned == pinned {
            return;
        }
        // Taking the pin off asks first where the person turned that on; putting one on never does.
        if !pinned && !self.unpin_goes(id, cx) {
            return;
        }
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let to = if pinned { tabs::place_pinned(&flags, from) } else { tabs::place_unpinned(&flags, from) };
        self.tabs[from].pinned = pinned;
        if tabs::move_item(&mut self.tabs, from, to) {
            self.active = tabs::follow(self.active, from, to);
        }
        self.question_over(cx);
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
    }

    /// Keeps the tab with this id with a project (or lets it go): the project it is grouped under, whatever its
    /// shell does.
    pub(super) fn set_kept_with(&mut self, id: u64, root: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if tab.kept_with != root {
            tab.kept_with = root;
            self.touch(cx);
            cx.notify();
        }
    }

    /// A tab carried onto the tab at `to`: it goes there, and among the tabs of another project it is pinned to
    /// that one (carried back to its own, or to tabs that are in none, it is let go of).
    pub(super) fn drop_tab_on(&mut self, id: u64, to: usize, cx: &mut Context<Self>) {
        let block = self.block_of(id);
        if block.len() > 1 {
            // The chip at `to` is passed on the way: a block carried forward stands after it, one carried back before it (`tabs::others_before`).
            if let Some(from) = self.tabs.iter().position(|tab| tab.id == id) {
                self.drop_block_among(&block, to + usize::from(to > from), to, cx);
            }
            return;
        }
        self.drop_tab_among(id, to, to, cx);
    }

    /// The tabs that are carried with the tab `id`: when it is one of the chosen tabs (`tab_select.rs`), every chosen tab of its kind (the pinned with the pinned, the others with the
    /// others, so that the block stays among its own kind), in the order they stand in; any other tab goes alone. A drag does not let the choice go, so what is carried is the
    /// choice as it was when the tab was taken up.
    pub(super) fn block_of(&self, id: u64) -> Vec<u64> {
        let Some(kind) = self.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.pinned).filter(|_| self.chosen.has(id)) else {
            return vec![id];
        };
        let block: Vec<u64> = self.tabs.iter().filter(|tab| tab.pinned == kind && self.chosen.has(tab.id)).map(|tab| tab.id).collect();
        if block.len() > 1 { block } else { vec![id] }
    }

    /// What the ghost of the tab `id` says while it is carried: its name, and `+2` after it when two more go with it as a block (a number, so there is no word to translate).
    pub(super) fn carried_label(&self, id: u64, name: &str) -> SharedString {
        match self.block_of(id).len() {
            1 => SharedString::from(name.to_string()),
            more => SharedString::from(format!("{name} +{}", more - 1)),
        }
    }

    /// The tabs of `block` (their ids) carried together to the boundary `boundary` (the line before the tab at that place, `tabs::others_before`) among the tabs of the row at
    /// `among`: they stand there together in the order they had, and each joins the group of that row as a tab carried alone does (`kept_after_drop`).
    pub(super) fn drop_block_among(&mut self, block: &[u64], boundary: usize, among: usize, cx: &mut Context<Self>) {
        let places: Vec<usize> = self.tabs.iter().enumerate().filter(|(_, tab)| block.contains(&tab.id)).map(|(at, _)| at).collect();
        if places.is_empty() {
            return;
        }
        let kept: Vec<(u64, Option<PathBuf>)> = places.iter().map(|at| (self.tabs[*at].id, self.kept_after_drop(*at, among))).collect();
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let at = tabs::block_at(&flags, &places, boundary);
        self.reorder_tabs(&tabs::block_order(self.tabs.len(), &places, at), cx);
        for (id, pin) in kept {
            self.set_kept_with(id, pin, cx);
        }
    }

    /// The project that the tab at `from` is kept with once it is carried to a place among the tabs of the row at `among`: that row's group, and none when it is carried back
    /// to its own project or among tabs that are in none.
    fn kept_after_drop(&self, from: usize, among: usize) -> Option<PathBuf> {
        let carried = &self.tabs[from];
        let natural = self.tab_project(carried).map(|found| found.root.as_path());
        let target = self.tabs.get(among).and_then(|tab| self.tab_group(tab));
        // Carried among the other kind of tab (a pinned one among the rest, or the reverse) it only moves: it
        // cannot stand there, so it does not join that project.
        if self.tabs.get(among).is_some_and(|other| other.pinned != carried.pinned) {
            carried.kept_with.clone()
        } else {
            tabs::pin_after_drop(carried.kept_with.as_deref(), natural, target)
        }
    }

    /// A tab carried to the place `to` among the tabs of the row at `among`: the group it joins is that row's, which is the group of the hole that was drawn there (`list_gap.rs`),
    /// and not that of whichever tab the place `to` has been left beside (the first row of a group has the last one of the group above it there).
    pub(super) fn drop_tab_among(&mut self, id: u64, to: usize, among: usize, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let pin = self.kept_after_drop(from, among);
        self.move_tab(id, to, cx);
        self.set_kept_with(id, pin, cx);
    }

    /// What the tab `id`, and the tabs carried with it (`block_of`), would do if they joined the project `root`: the order they stand in afterwards and the links that change (`tabs::join_project`).
    /// None when nothing would change, which is how a heading knows it is no place for them and how a line that moves a tab to a project knows the tab is there already. Every way to a
    /// project (the heading of the list, the chip of its folded tabs, the tab's menu and the palette) asks this, so that they all land the same.
    fn joining(&self, id: u64, root: &Path) -> Option<tabs::Joining> {
        let block = self.block_of(id);
        let standing: Vec<tabs::Standing> = self
            .tabs
            .iter()
            .map(|tab| tabs::Standing {
                pinned: tab.pinned,
                sectioned: self.list.section_of(tab.id).is_some(),
                group: self.tab_group(tab),
                natural: self.tab_project(tab).map(|found| found.root.as_path()),
                kept: tab.kept_with.as_deref(),
            })
            .collect();
        let carried: Vec<usize> = self.tabs.iter().enumerate().filter(|(_, tab)| block.contains(&tab.id)).map(|(at, _)| at).collect();
        tabs::join_project(&standing, &carried, root)
    }

    /// Whether a drop of the tab `id` (with the tabs carried with it) on the project `root` would change anything: the heading of that project is lit for it only then.
    pub(super) fn can_join_project(&self, id: u64, root: &Path) -> bool {
        self.joining(id, root).is_some()
    }

    /// A tab carried onto the heading of a project, or onto the chip of its folded tabs, or the tabs carried with it as a block: they join the project after its last tab, together and in
    /// the order they had, and each is kept with it as a tab dropped among its rows is. A tab that was in a section of the person's own leaves it (the project is shown by the heading and
    /// the section has the tab by name), and the tab in front stays in front.
    pub(super) fn drop_tab_on_project(&mut self, id: u64, root: &Path, cx: &mut Context<Self>) {
        let Some(joining) = self.joining(id, root) else { return };
        let ids = |places: &[usize], tabs: &[Tab]| -> Vec<u64> { places.iter().filter_map(|at| tabs.get(*at)).map(|tab| tab.id).collect() };
        let kept: Vec<(u64, Option<PathBuf>)> = joining.kept.iter().filter_map(|(at, pin)| self.tabs.get(*at).map(|tab| (tab.id, pin.clone()))).collect();
        let joined = ids(&joining.joined, &self.tabs);
        self.reorder_tabs(&joining.order, cx);
        for (tab, pin) in kept {
            self.set_kept_with(tab, pin, cx);
        }
        for tab in joined {
            self.section_put(tab, None, cx);
        }
    }

    /// The tab `id`, or the tabs chosen with it, goes to the project `root` as a drop on its heading does, and a line says so: the way of the tab's menu and of the palette, which have no
    /// drop to show where the tab went.
    pub(super) fn move_tab_to_project(&mut self, id: u64, root: &Path, cx: &mut Context<Self>) {
        let Some(joining) = self.joining(id, root) else {
            self.say_here(tr!("The tab is in that project already").to_string(), true, cx);
            return;
        };
        let name = self.config.project_label(root);
        // The line names what moved: the page that was opened from the menu of a tab that is not in front, or for chosen tabs, never says which tab it is for. It counts the tabs that join the
        // project and not the tabs that were chosen: a chosen tab that is in the project already, or is pinned, stays where it stands and has not moved.
        let moved: Vec<u64> = joining.joined.iter().filter_map(|at| self.tabs.get(*at)).map(|tab| tab.id).collect();
        let said = match moved[..] {
            [only] => tr_f!("Moved {tab} to {name}", tab = self.tab_named(only, cx), name = name),
            _ => tr_n!(moved.len(), "Moved {n} tab to {name}", "Moved {n} tabs to {name}", name = name),
        };
        self.drop_tab_on_project(id, root, cx);
        self.say_here(said, false, cx);
    }

    /// Keeps the tab in front with the project it is grouped under: it stays among that project's tabs when its
    /// shell goes to another folder.
    pub(super) fn keep_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        match self.tab_group(tab).map(Path::to_path_buf) {
            Some(root) => {
                let name = self.config.project_label(&root);
                self.set_kept_with(id, Some(root), cx);
                self.say_here(tr_f!("Kept with {name}: it stays among that project's tabs", name = name), false, cx);
            }
            None => self.say_here(tr!("This tab is not in a project: there is nothing to keep it with").to_string(), true, cx),
        }
    }

    /// Lets the tab in front go of the project it was kept with: it goes with the project its shell is in.
    pub(super) fn let_go_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        if tab.kept_with.is_none() {
            self.say_here(tr!("This tab is not kept with a project").to_string(), true, cx);
            return;
        }
        self.set_kept_with(id, None, cx);
        self.say_here(tr!("Let go: it goes with the project its shell is in").to_string(), false, cx);
    }

    // ---- closing tabs, and bringing one back ------------------------------

    /// A tab is asked to be closed (by a key, the menu or the wheel; not because its program ended). A pinned tab, or a tab of a locked
    /// project, is asked about once: the same ask again, once the question could be read and in a few seconds, closes it.
    pub(super) fn request_close_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.request_close_tab_with(ix, false, window, cx);
    }

    /// The same, for a press that knows whether it is the second of a double click (`repeated`): that one is not the answer.
    pub(super) fn request_close_tab_with(&mut self, ix: usize, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The tab that holds two panes that are compared is not closed, and nothing is asked: the panes go back to the tabs they came from (`compare_panes.rs`).
        if self.is_compare_tab(ix) {
            self.end_compare(window, cx);
            return;
        }
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let id = tab.id;
        let held = self.held_of(tab);
        let leaves = self.float.panes(tab);
        if self.closing_waits_for_words(&leaves, repeated, cx) {
            return;
        }
        let busy = self.busy_to_ask(&leaves, cx);
        let started_busy = self.busy_children_to_ask(&leaves, cx);
        let borrowed: Vec<(Busy, &str)> = busy.iter().map(|(state, who)| (*state, who.as_str())).collect();
        if let Some(words) = closing_asks_with_children(held, 1, &borrowed, &started_busy).or_else(|| self.running_asks(&leaves, cx)).or_else(|| self.news_asks(ix, &leaves, cx))
            && !self.closing_pinned.press(id, Instant::now(), repeated)
        {
            // What runs is asked about with a card that names it (`close_ask`, b3322); a pinned tab asks with its line.
            if !self.ask_to_close(close_ask::Target::Tab(id), &leaves, window, cx) {
                self.put_question(words, cx);
            }
            return;
        }
        self.question_over(cx);
        self.close_ask.dismiss();
        self.close_tab_telling(ix, window, cx);
    }

    /// Closes the tabs but the one with this id (or only those after it), as they stand in the strip or in the
    /// sidebar's list; the pinned ones are left. The one that was kept is the tab in front after.
    pub(super) fn close_tabs_but(&mut self, keep: u64, after_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kept) = self.tabs.iter().position(|tab| tab.id == keep) else {
            return;
        };
        let order = self.listed_tabs(window, cx).unwrap_or_else(|| (0..self.tabs.len()).collect());
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let doomed: Vec<u64> =
            tabs::to_close(&order, &flags, kept, after_only).into_iter().map(|ix| self.tabs[ix].id).collect();
        if doomed.is_empty() {
            self.say_here(tr!("No tab to close").to_string(), true, cx);
            return;
        }
        let panes: Vec<PaneId> = doomed
            .iter()
            .filter_map(|id| self.tabs.iter().find(|tab| tab.id == *id))
            .flat_map(|tab| self.float.panes(tab))
            .collect();
        if self.closing_waits_for_words(&panes, false, cx) {
            return;
        }
        let busy = self.busy_to_ask(&panes, cx);
        let borrowed: Vec<(Busy, &str)> = busy.iter().map(|(state, who)| (*state, who.as_str())).collect();
        // The tabs of a locked project that are among the doomed ask as a pinned tab does; an agent that is busy is said first.
        let locked = doomed.iter().filter(|id| self.tabs.iter().any(|tab| tab.id == **id && self.is_locked(tab))).count();
        if let Some(words) =
            closing_asks(false, 1, &borrowed).or_else(|| project_lock::bulk_asks(locked, doomed.len())).or_else(|| self.running_asks(&panes, cx))
        {
            let key = bulk_confirm_key(keep, after_only);
            if !self.closing_pinned.press(key, Instant::now(), false) {
                // What runs is asked about with the card that names it, as for one tab (`close_ask`); a lock or a pin asks with its line.
                if !self.ask_to_close(close_ask::Target::Others { keep, after_only }, &panes, window, cx) {
                    self.put_question(words, cx);
                }
                return;
            }
            self.question_over(cx);
            self.close_ask.dismiss();
        }
        let told = self.told_before_closing(&self.positions_of(&doomed), self.config.ask_before_close_running, cx);
        self.close_these_tabs(&doomed, keep, false, window, cx);
        if let Some(words) = told {
            self.say_here(words, false, cx);
        }
    }

    /// Closes the tabs with these ids and leaves the tab with `keep` in front. `stop` ends what runs in them (the answer `Stop and close` of the card); else what the session server can keep
    /// is kept, as the close of one tab keeps it (`close_tab_at`).
    pub(super) fn close_these_tabs(&mut self, ids: &[u64], keep: u64, stop: bool, window: &mut Window, cx: &mut Context<Self>) {
        for &id in ids {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                if stop {
                    self.close_tab_for_good(ix, window, cx);
                } else {
                    self.close_tab_at(ix, window, cx);
                }
            }
        }
        if let Some(ix) = self.tabs.iter().position(|tab| tab.id == keep) {
            self.select_tab_at(ix, window, cx);
        }
    }

    /// Where the tabs with these ids stand now.
    pub(super) fn positions_of(&self, ids: &[u64]) -> Vec<usize> {
        ids.iter().filter_map(|id| self.tabs.iter().position(|tab| tab.id == *id)).collect()
    }

    /// Closes the tabs of the project the tab in front is grouped under, the pinned ones left. It says how many and asks
    /// once, as a pinned tab does: the same ask again, once the question could be read and in a few seconds, closes them.
    pub(super) fn close_project_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.tab_root_at(self.active) else {
            self.say_here(tr!("This tab is not in a project: there are no tabs of it to close").to_string(), true, cx);
            return;
        };
        let doomed: Vec<u64> = {
            let groups: Vec<Option<&Path>> = self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::of_project(&groups, &pinned, &root).into_iter().map(|ix| self.tabs[ix].id).collect()
        };
        let name = self.config.project_label(&root);
        if doomed.is_empty() {
            self.say_here(tr_f!("The tabs of {name} are pinned: there is none to close", name = name), true, cx);
            return;
        }
        if doomed.len() >= self.tabs.len() {
            self.say_here(tr_f!("All the tabs are of {name}: closing them would leave none", name = name), true, cx);
            return;
        }
        let panes: Vec<PaneId> = doomed.iter().filter_map(|id| self.tabs.iter().find(|tab| tab.id == *id)).flat_map(|tab| self.float.panes(tab)).collect();
        if self.closing_waits_for_words(&panes, false, cx) {
            return;
        }
        if !self.closing_project.press(root.clone(), Instant::now(), false) {
            let words = project_lock::project_asks(doomed.len(), &name, self.is_project_locked(&root));
            self.put_question(words, cx);
            return;
        }
        self.question_words_away(cx);
        let told = self.told_before_closing(&self.positions_of(&doomed), false, cx);
        for id in doomed {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                self.close_tab_at(ix, window, cx);
            }
        }
        if let Some(words) = told {
            self.say_here(words, false, cx);
        }
    }

    /// Closes the chosen tabs (`build96`, t3), after the asks that one tab has, put ONCE for the lot: an agent that is working or waiting in any of
    /// them first, then the pins and the locks (`tab_select::group_asks`). The same press again, once the question could be read, is the answer.
    /// The tab in front is closed last, so that the window goes back to a tab that is left (`tab_history`). All the tabs are never closed this way:
    /// that would end the window with one key.
    pub(super) fn request_close_chosen(&mut self, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self.chosen.ids().iter().copied().filter(|id| self.tabs.iter().any(|tab| tab.id == *id)).collect();
        if ids.len() < 2 {
            self.chosen.clear();
            return;
        }
        if ids.len() >= self.tabs.len() {
            self.say_here(tr!("All the tabs are chosen: closing them would leave none").to_string(), true, cx);
            return;
        }
        let leaves: Vec<PaneId> = ids.iter().filter_map(|id| self.tabs.iter().find(|tab| tab.id == *id)).flat_map(|tab| self.float.panes(tab)).collect();
        if self.closing_waits_for_words(&leaves, repeated, cx) {
            return;
        }
        let words = {
            let chosen: Vec<&Tab> = ids.iter().filter_map(|id| self.tabs.iter().find(|tab| tab.id == *id)).collect();
            let panes: Vec<PaneId> = chosen.iter().flat_map(|tab| self.float.panes(tab)).collect();
            let held = chosen.iter().filter(|tab| self.held_of(tab) != Held::Free).count();
            let busy = self.busy_to_ask(&panes, cx);
            let started_busy = self.busy_children_to_ask(&panes, cx);
            let borrowed: Vec<(Busy, &str)> = busy.iter().map(|(state, who)| (*state, who.as_str())).collect();
            closing_asks_with_children(Held::Free, 1, &borrowed, &started_busy)
                .or_else(|| tab_select::group_asks(held, ids.len()))
                .or_else(|| self.running_asks(&panes, cx))
        };
        if let Some(words) = words
            && !self.closing_pinned.press(tab_select::group_confirm_key(&ids), Instant::now(), repeated)
        {
            self.put_question(words, cx);
            return;
        }
        self.question_over(cx);
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let mut order: Vec<u64> = ids.iter().copied().filter(|id| Some(*id) != front).collect();
        order.extend(ids.iter().copied().filter(|id| Some(*id) == front));
        let told = self.told_before_closing(&self.positions_of(&order), self.config.ask_before_close_running, cx);
        for id in order {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                self.close_tab_at(ix, window, cx);
            }
        }
        self.chosen.clear();
        if let Some(words) = told {
            self.say_here(words, false, cx);
        }
        cx.notify();
    }

    /// What the tab at `ix` says of itself, kept as it is closed so that one like it can be brought back: where it
    /// was, what it was called and marked with, whether it was pinned, and the session of the agent in it when that can
    /// be gone back to. The program itself is not in it: where the server keeps it alive for a while, `note_closed` adds how to take it back (`ClosedTab::kept`).
    fn closed_record(&self, ix: usize, cx: &gpui_kit::App) -> Option<ClosedTab> {
        let tab = self.tabs.get(ix)?;
        let pane = self.panes.get(&tab.focused)?;
        // The Browser has no program or session to go back to: a record of its tab would bring back a plain shell. Closing it loses nothing (`browser_view::pane`).
        if pane.browser.is_some() {
            return None;
        }
        let terminal = pane.terminal.read(cx);
        // Only an agent that said which session it is in, and with an id that can be typed, is gone back to.
        let resume = self.switch_of(tab.focused, cx).and_then(|switch| {
            let session = switch.session?;
            switch.product.resume(&session)?;
            Some((switch.product, session, switch.from == Form::Chat))
        });
        // The note of a switch of agent goes with the tab that was switched: the session that it goes back to holds only the pointer to the brief.
        let seam = resume.as_ref().and_then(|_| super::carry_on::seam_of_terminal(terminal));
        // A Thread that nobody spoke in holds the id of a session that most agents have not filed (they write it with the first message): it is kept as such, so that the
        // tab that comes back begins a new Thread and does not ask the agent for a session that is not there (`reopen_closed_tab`).
        let silent = resume.as_ref().is_some_and(|(_, _, chat)| *chat) && terminal.chat().is_some_and(|log| !super::carry_on::thread_spoken(log));
        Some(ClosedTab {
            title: self.tab_label_plain(ix, cx).0,
            name: tab.name.clone(),
            mark: pane.mark.text(),
            pinned: tab.pinned,
            kept_with: tab.kept_with.as_ref().map(|root| root.to_string_lossy().into_owned()),
            cwd: terminal.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()),
            agent: resume.as_ref().map(|(product, _, _)| product.key().to_string()),
            session: resume.as_ref().map(|(_, session, _)| session.clone()),
            chat: resume.is_some_and(|(_, _, chat)| chat),
            chat_command: terminal.chat_command().map(str::to_string),
            seam,
            worn: terminal.worn().map(str::to_string),
            silent,
            // The list lets go of a tab that is gone (`forget_gone_list`), so what it kept of this one goes with the record.
            section: self.list.section_of(tab.id).map(str::to_string),
            kept: None,
            // Where it stood in the row, for the tab that comes back to stand there (`stand_where_it_stood`).
            at: Some(ix),
        })
    }

    /// The tab at `ix` is about to go: it is kept to be reopened, and, where motion is wanted, its picture stays for a
    /// moment on its way out (see `Leaving`).
    fn note_closing(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.note_closed_tab(ix, None, cx);
    }

    /// The record of the tab at `ix` goes into the list of the closed tabs, with `kept` when the server keeps its programs alive (`closed_kept`): the latest first, and a tab that falls off the
    /// end of the list is closed for good, its programs with it.
    pub(super) fn note_closed(&mut self, ix: usize, kept: Option<KeptTab>, cx: &mut Context<Self>) {
        if let Some(mut record) = self.closed_record(ix, cx) {
            record.kept = kept;
            let before: Vec<String> = self.closed.iter().filter_map(|closed| closed.session.clone()).collect();
            let alive = self.kept_panes();
            let running = self.kept_programs();
            tabs::remember(&mut self.closed, record);
            // A tab that fell off the list of the closed is closed for good: the rows kept above its Thread's session go with it (`kept_rows`), and so do the programs that were kept for it,
            // which the foot says, since the cross of that tab said that they would go on for a while.
            let stopped = self.end_fallen(&alive, &running);
            for session in before {
                self.forget_kept(&session, cx);
            }
            if !stopped.is_empty() {
                let names: Vec<&str> = stopped.iter().map(String::as_str).collect();
                self.say_here(tr_f!("The list of closed tabs is full: stopped {names}", names = close_words::named(&names)), false, cx);
            }
        }
    }

    /// `note_closing` for a tab that goes with its programs kept alive: its record says how to bring them back.
    fn note_closed_tab(&mut self, ix: usize, kept: Option<KeptTab>, cx: &mut Context<Self>) {
        self.note_closed(ix, kept, cx);
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let id = tab.id;
        let next = self.tabs.get(ix + 1).map(|tab| tab.id);
        let rows = self.sidebar_rows(cx);
        let sections = self.sidebar_sections(&rows, self.list_narrowed_now(), cx);
        let anchor = crate::sidebar::anchor_of(&rows, &sections, ix);
        // Pictures of tabs that were closed a moment ago and stood before this one, or under it, now stand before the
        // one after it, or under the one above: they do not jump to the end.
        for ghost in &mut self.leaving {
            if ghost.next == Some(id) {
                ghost.next = next;
            }
            if ghost.above == Some(id) {
                ghost.above = anchor.as_ref().and_then(|(_, _, above)| *above);
            }
        }
        // Nothing for motion that is not wanted, for the overview (which has its own way of going), for the last tab, or for a tab that stands behind its Manager's chip and has no chip of its own to narrow away.
        if !widgets::moves() || self.overview.is_some() || self.tabs.len() < 2 || self.tab_behind_chip(ix) {
            return;
        }
        let Some(row) = rows.get(ix).cloned() else {
            return;
        };
        // The chips of the pinned tabs are not in the strip that is moved, so a tab is the one it is among the others.
        let pinned_chips = self.tabs.iter().take_while(|tab| tab.pinned).count();
        let width = if tab.pinned {
            // The chip of a pinned tab is as wide as its marks (`tabs::pinned_width`): a stack of cards is wider than one tile.
            self.pinned_chip_width(tab)
        } else {
            tabs::slot_of(&self.strip_items(), ix)
                .and_then(|slot| slot.checked_sub(pinned_chips))
                .and_then(|slot| self.tab_scroll.bounds_for_item(slot))
                .map_or(tabs::MIN_WIDTH, |bounds| f32::from(bounds.size.width))
        };
        let height = self.side_row_height(&row, cx);
        let (group, above) = match anchor {
            Some((pinned, project, above)) => ((pinned, project), above),
            None => ((tab.pinned, None), None),
        };
        let plated = super::strip_moves::wears_the_plate(ix == self.active, tab.pinned, self.is_chosen(id));
        // Where the list of the tabs is on show the picture stays as long as the rows under it take to glide up (`glide::LEAVING`); in the strip it narrows over `CLOSING`.
        let life = if self.list_narrowed_now() { super::glide::LEAVING } else { tabs::CLOSING };
        self.leaving.retain(Leaving::going);
        self.leaving.push(Leaving { serial: id, since: widgets::now(), row, plated, width, height, next, group, above, life });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(life + Duration::from_millis(40)).await;
            let _ = this.update(cx, |this, cx| {
                this.leaving.retain(Leaving::going);
                cx.notify();
            });
        })
        .detach();
    }

    /// The tab `id` is gone and the one in front is settled: the picture of the closed tab gives its pill to the plate (`Leaving::plated`) only where the tab that takes its place wears the plate to go
    /// on with. A pinned chip is in a row that the plate does not cross, and one chosen with others has a pill of its own: the picture keeps the pill it had while it narrows.
    fn plate_goes_on_from(&mut self, id: u64) {
        let carried = self.tabs.get(self.active).is_some_and(|front| super::strip_moves::wears_the_plate(true, front.pinned, self.is_chosen(front.id)));
        if !carried {
            for ghost in self.leaving.iter_mut().filter(|ghost| ghost.serial == id) {
                ghost.plated = false;
            }
        }
    }

    /// A tab that came back stands in the row where it stood when it was closed (`ClosedTab::at`), as a browser puts one back, and not at the end of the row; where the row is shorter now it
    /// stands last, a pinned tab stays among the pinned (`move_tab`), and a record that did not keep the place (an older one) leaves the tab where the new tab was put.
    fn stand_where_it_stood(&mut self, id: u64, at: Option<usize>, cx: &mut Context<Self>) {
        if let Some(at) = at {
            self.move_tab(id, at.min(self.tabs.len().saturating_sub(1)), cx);
        }
    }

    /// Brings back a tab that was closed: the latest, or the one at `at` in the list of them. A new tab opens in the
    /// folder it was in, with its name, its mark, its pin and the project it was kept with, and stands in the row where it stood; one that had an agent
    /// with a session goes back to that session the way the sessions card does (a Thread that nobody spoke in begins a
    /// new one: it has no session to go back to), and any other is a new shell. A tab whose programs the server still keeps alive
    /// (`closed_tab_keep_secs`) comes back with those same programs, in the layout it had (`closed_kept::reopen_kept`).
    pub(super) fn reopen_closed_tab(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if at >= self.closed.len() {
            self.say_plain_here(tr!("No tab was closed lately").to_string(), cx);
            return;
        }
        let closed = self.closed.remove(at);
        // The programs of the tab are alive in the server still (`closed_tab_keep_secs`): the same ones are taken back, in the layout the tab had, where the folder is or not. A tab whose
        // programs have all ended meanwhile, or that the server did not keep, is made again below, as it always was.
        if let Some((id, whole)) = self.reopen_kept(&closed, window, cx) {
            self.set_pinned(id, closed.pinned, cx);
            self.stand_where_it_stood(id, closed.at, cx);
            let section = closed.section.as_deref().and_then(|typed| self.list.named(typed)).map(str::to_string);
            self.section_put(id, section.as_deref(), cx);
            let said = if whole {
                tr_f!("Reopened {title} (still running)", title = closed.title)
            } else {
                tr_f!("Reopened {title} (some of its programs had ended)", title = closed.title)
            };
            self.say_here(said, false, cx);
            self.touch(cx);
            cx.notify();
            return;
        }
        let cwd = closed.cwd.as_ref().map(PathBuf::from);
        // The folder that was made for a Thread that said nothing went with its tab (`scratch_threads`): it is made again, so that the tab comes back where it was.
        if let Some(dir) = cwd.as_deref() {
            self.remake_scratch(dir);
        }
        // A folder that is gone (on this Mac; another computer is not looked at from here) is said, and the tab
        // is not made in a place that is not there.
        if self.machine.is_none()
            && let Some(words) = cwd.as_deref().and_then(super::project_follow::folder_cannot_be_gone_to)
        {
            self.say_here(words, true, cx);
            self.touch(cx);
            cx.notify();
            return;
        }
        // A Thread that nobody spoke in has no session to go back to: the id it held belongs to a session that most agents have not filed (they write it with the first
        // message) and that they answer with `Resource not found`. It comes back as a new Thread of its agent, with no id to be told of and nothing to carry, as a restart
        // brings it back (`carry_on::WhatToDo::Blank`; `ClosedTab::silent`).
        let blank = closed.chat && closed.silent;
        let resume = closed
            .agent
            .as_deref()
            .and_then(crate::sessions::Product::named)
            .zip(closed.session.as_deref())
            .and_then(|(product, session)| {
                // A Thread that went on with another agent and was not spoken to since has no session of the new agent to go back to (it is written at the
                // first message), but it has its rows and its pointer: it begins a session of its own and keeps them (`carry_on::WhatToDo::Fresh`).
                let begins_anew = blank
                    || (closed.chat
                        && !super::carry_on::session_exists_on_disk(product, session)
                        && super::carry_on::pointer_waits_in_kept_rows(session));
                let command = if closed.chat {
                    self.chat_command_for(product, closed.chat_command.as_deref(), (!begins_anew).then_some(session))?
                } else {
                    product.resume(session)?
                };
                Some((command, session.to_string()))
            });
        let input = resume.as_ref().map(|(command, _)| format!("{command}\r"));
        self.open_tab(cwd, input, window, cx);
        let id = self.next_tab - 1;
        let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let focused = self.tabs[ix].focused;
        // The words that were typed there and not sent were kept under the old session when the tab was closed; the Thread that begins anew is in another one, so they go to its pane.
        if blank && let Some(session) = closed.session.as_deref().filter(|id| self.plain_draft_session(id))
            && let Some(agent) = closed.agent.as_deref().and_then(crate::sessions::Product::named)
            && let Some(folder) = closed.cwd.as_deref()
        {
            crate::chat_ui::ChatView::carry_session_draft(self.machine.as_deref().unwrap_or(""), session, focused, agent.spec().key, std::path::Path::new(folder));
        }
        self.tabs[ix].name = closed.name.clone();
        self.tabs[ix].kept_with = closed.kept_with.as_ref().map(PathBuf::from);
        if let Some(pane) = self.panes.get_mut(&focused) {
            pane.mark = closed.mark.as_deref().map(Mark::parse).unwrap_or_default();
        }
        if let Some((_, session)) = &resume {
            // A Thread that begins anew is told no session: it has none to go back to, and the one it would be told is the id that was never filed.
            if !blank {
                self.pane_resumes(focused, session, cx);
                // The Thread that is told its session puts the note of its switch above the pointer again (`Terminal::pending_seam`).
                if let (Some(seam), Some(pane)) = (closed.seam.clone(), self.panes.get(&focused)) {
                    pane.terminal.update(cx, |terminal, _| terminal.pending_seam = Some(seam));
                }
            }
            // The name that the pane wore goes on being worn (`restore_held` does the same for a window that is opened again).
            if let (Some(name), Some(pane)) = (closed.worn.clone(), self.panes.get(&focused)) {
                pane.terminal.update(cx, |terminal, _| terminal.wears(name));
            }
        }
        self.set_pinned(id, closed.pinned, cx);
        self.stand_where_it_stood(id, closed.at, cx);
        // The tab stands in the section it stood in, if that is still one (`ClosedTab::section`).
        let section = closed.section.as_deref().and_then(|typed| self.list.named(typed)).map(str::to_string);
        self.section_put(id, section.as_deref(), cx);
        let said = if resume.is_some() && blank {
            tr_f!("Reopened {title} (as a new Thread: nothing was said in it)", title = closed.title)
        } else if resume.is_some() {
            tr_f!("Reopened {} (back in its session)", closed.title)
        } else {
            tr!("Reopened (the program was not restored)").to_string()
        };
        self.say_here(said, false, cx);
        self.touch(cx);
        cx.notify();
    }

    // ---- dividers --------------------------------------------------------

    pub(super) fn drag_divider(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.drag.is_none() {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            self.touch(cx);
            return;
        }
        // Each divider that is held goes where the pointer is along ITS way: a point that two meet at is pulled both ways at once.
        let mut moved: Vec<(Vec<bool>, f32)> = Vec::new();
        let mut tap = false;
        if let Some(drag) = &mut self.drag {
            for held in &mut drag.holds {
                let along = match held.axis {
                    Axis::Columns => event.position.x,
                    Axis::Rows => event.position.y,
                };
                // Near the middle of its room a divider takes the middle, and keeps it a little farther out (`pane_divider.rs`).
                let (ratio, at_middle) = pane_divider::dragged(held.parent, held.axis, f32::from(along), held.at_middle);
                // The move that takes it there, and moves it there, is one soft tap of the trackpad, where the rail's switch for the taps allows it (b3438, `pane_divider::takes_the_middle`);
                // two dividers that take the middle in one move are one tap.
                let before = self.tabs.get(self.active).and_then(|tab| tab.root.ratio_at(&held.path)).unwrap_or(ratio);
                tap |= pane_divider::takes_the_middle(held.at_middle, at_middle, before, ratio) && self.config.rail.haptics;
                held.at_middle = at_middle;
                moved.push((held.path.clone(), ratio));
            }
            drag.taps += u32::from(tap);
        }
        #[cfg(target_os = "macos")]
        {
            if tap {
                crate::macos::tap();
            }
        }
        if let Some(tab) = self.tabs.get_mut(self.active) {
            for (path, ratio) in &moved {
                tab.root.set_ratio(path, *ratio);
            }
            self.touch(cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "offscreen")]
    use crate::testkit::wire::pane_info_for_test;

    #[test]
    fn closing_asks_table_for_pinned_and_busy_panes() {
        type Case<'a> = (bool, usize, &'a [(Busy, &'a str)], Option<&'a str>);
        // MENDED to the new fact: an agent that works is `still working` in the line, as the row of the card and the tip of the cross say it (`close_ask::Stand::words`).
        let cases: &[Case<'_>] = &[
            (true, 1, &[], Some("Close pinned tab? Close it again to confirm")),
            (true, 2, &[], None),
            (false, 1, &[], None),
            (false, 4, &[], None),
            (false, 1, &[(Busy::Working, "Claude Code")], Some("Claude Code is still working. Close it again to confirm")),
            (false, 2, &[(Busy::Working, "Claude Code")], Some("Claude Code is still working. Close it again to confirm")),
            (true, 1, &[(Busy::Working, "Claude Code")], Some("Claude Code is still working. Close it again to confirm")),
            (
                false,
                1,
                &[(Busy::Waiting, "Cursor Agent")],
                Some("Cursor Agent is waiting for your answer. Close it again to confirm"),
            ),
            (
                true,
                1,
                &[(Busy::Waiting, "Cursor Agent")],
                Some("Cursor Agent is waiting for your answer. Close it again to confirm"),
            ),
            (
                false,
                2,
                &[(Busy::Working, "Claude Code"), (Busy::Working, "Codex")],
                Some("2 agents are still working. Close it again to confirm"),
            ),
            (
                false,
                2,
                &[(Busy::Working, "Claude Code"), (Busy::Waiting, "Codex")],
                Some("2 agents are waiting for your answer. Close it again to confirm"),
            ),
        ];
        for (pinned, panes, busy, expected) in cases {
            assert_eq!(closing_asks(*pinned, *panes, busy).as_deref(), *expected, "case ({pinned}, {panes}, {busy:?})");
        }
        // Mended to a new signature, not to a new fact: the first argument is now what holds the tab (`Held`, the lock of a project is a
        // second thing that does), and `Held::Free` is the `false` these four lines had. The words are the same.
        assert_eq!(
            closing_asks_with_children(Held::Free, 1, &[], &[Busy::Working]).as_deref(),
            Some("1 agent it started is still working. Close it again to confirm")
        );
        assert_eq!(
            closing_asks_with_children(Held::Free, 1, &[], &[Busy::Working, Busy::Working]).as_deref(),
            Some("2 agents it started are still working. Close it again to confirm")
        );
        assert_eq!(
            closing_asks_with_children(Held::Free, 1, &[], &[Busy::Waiting]).as_deref(),
            Some("1 agent it started is waiting for your answer. Close it again to confirm")
        );
        assert_eq!(
            closing_asks_with_children(Held::Free, 1, &[], &[Busy::Working, Busy::Waiting]).as_deref(),
            Some("2 agents it started are waiting for your answer. Close it again to confirm")
        );
    }

    #[cfg(feature = "offscreen")]
    fn test_pane_info(id: PaneId, process: &str) -> PaneInfo {
        PaneInfo { pid: id + 100, process: process.to_string(), cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) }
    }

    #[cfg(feature = "offscreen")]
    fn attach_tab(
        ws: &mut Workspace,
        id: PaneId,
        pinned: bool,
        events: &[crate::chat::Event],
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        attach_tab_running(ws, id, "cursio", pinned, events, window, cx);
    }

    /// A tab whose pane has `process` in front: a program (`cursio`, which counts since build288 as a session that Opt-Cmd-Q would end) or a shell at its prompt (`zsh`, which holds nothing).
    #[cfg(feature = "offscreen")]
    fn attach_tab_running(
        ws: &mut Workspace,
        id: PaneId,
        process: &str,
        pinned: bool,
        events: &[crate::chat::Event],
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let info = test_pane_info(id, process);
        let attached = ws.attach_pane(&info, window, cx);
        ws.session.unregister(attached);
        if !events.is_empty() {
            let terminal = ws.panes[&attached].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        }
        let tab_id = ws.next_tab;
        ws.next_tab += 1;
        ws.tabs.push(Tab {
            id: tab_id,
            root: Node::Leaf(attached),
            focused: attached,
            name: None,
            kept_with: None,
            pinned,
            zoomed: None,
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn working_and_waiting_thread_tabs_and_pinned_tabs_need_two_presses_while_idle_tabs_close_on_one(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::workspace::popover_kit;

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();

            // Tab 0: working Thread
            attach_tab(
                &mut ws,
                1,
                false,
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
                    crate::chat::Event::Started,
                ],
                window,
                cx,
            );
            // Tab 1: waiting Thread
            attach_tab(
                &mut ws,
                2,
                false,
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp".into(), ready: true, session: None },
                    crate::chat::Event::Started,
                    crate::chat::Event::Ask {
                        id: 1,
                        what: crate::chat::AskKind::Permission,
                        title: "Allow?".into(),
                        details: Vec::new(),
                        offers: vec!["Yes".into(), "No".into()],
                        shape: crate::chat::Shape::default(),
                    },
                ],
                window,
                cx,
            );
            // Tab 2: idle Thread
            attach_tab(
                &mut ws,
                3,
                false,
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Codex".into(), cwd: "/tmp".into(), ready: true, session: None },
                ],
                window,
                cx,
            );
            // Tab 3: pinned idle tab: a shell at its prompt, which holds nothing, so the pin is the only reason to ask (mended to the new fact: a program in front, which `cursio` is,
            // asks with the card that names it, and the pin's line is said only where no card opens)
            attach_tab_running(&mut ws, 4, "zsh", true, &[], window, cx);
            // Tab 4: anchor tab so closing all others does not empty the window; its shell is at the prompt (mended to the new fact of build288: a program in front is
            // a session that Opt-Cmd-Q ends, so the anchor that is to be "an idle shell" says zsh and not `cursio`)
            attach_tab_running(&mut ws, 5, "zsh", false, &[], window, cx);
            ws.active = 0;
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                // Working Thread (tab 0, pane 1): first press asks, second press after pause closes. Mended to the new fact of b3322: the question is the card that names the agent
                // (`close_ask`), not a line in the pane, and the card goes with the tab.
                ws.request_close_pane(1, false, window, cx);
                assert_eq!(ws.tabs.len(), 5);
                assert!(ws.close_ask.is_open(), "the card is up");
                assert_eq!(ws.close_ask.named().iter().map(|line| line.who.as_str()).collect::<Vec<_>>(), ["Claude Code"]);
                assert!(ws.panes[&1].note.is_none(), "and no line says it as well");
                ws.closing_pinned.age_for_test(Duration::from_secs(1));
                ws.request_close_pane(1, false, window, cx);
                assert_eq!(ws.tabs.len(), 4);
                assert!(!ws.close_ask.is_open(), "the card goes with the tab");

                // Waiting Thread (now tab 0, pane 2): first press on tab asks, second press after pause closes.
                ws.request_close_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 4);
                assert!(ws.close_ask.is_open(), "the card is up");
                assert_eq!(ws.close_ask.named().iter().map(|line| (line.who.as_str(), line.stand)).collect::<Vec<_>>(), [("Cursor Agent", close_ask::Stand::Waiting)]);
                ws.closing_pinned.age_for_test(Duration::from_secs(1));
                ws.request_close_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 3);
                assert!(!ws.close_ask.is_open());

                // Idle Thread (now tab 0, pane 3): closes on one press.
                ws.request_close_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 2);

                // Pinned idle tab (now tab 0, pane 4): needs two presses.
                ws.request_close_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 2);
                assert_eq!(
                    ws.panes[&4].note.as_ref().map(|note| note.text.as_str()),
                    Some("Close pinned tab? Close it again to confirm")
                );
                ws.closing_pinned.age_for_test(Duration::from_secs(1));
                ws.request_close_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 1);

                // Splitting the remaining tab and closing one pane leaves the other pane focused.
                ws.split(Axis::Columns, window, cx);
                let leaves = ws.tabs[0].root.leaves();
                for &id in &leaves {
                    ws.session.unregister(id);
                }
                assert_eq!(leaves.len(), 2);
                let second = leaves[1];
                assert_eq!(ws.tabs[0].focused, second);
                ws.request_close_pane(second, false, window, cx);
                assert_eq!(ws.tabs.len(), 1);
                assert_eq!(ws.tabs[0].root.leaves(), vec![5]);
                assert_eq!(ws.tabs[0].focused, 5);

                // With only an idle shell left, Opt-Cmd-Q needs no confirmation.
                assert!(ws.confirm_quit_and_end(cx));

                // With a working Thread and a waiting Thread, Opt-Cmd-Q asks first with the count, then confirms after the pause.
                attach_tab(
                    ws,
                    6,
                    false,
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
                        crate::chat::Event::Started,
                    ],
                    window,
                    cx,
                );
                attach_tab(
                    ws,
                    7,
                    false,
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Codex".into(), cwd: "/tmp".into(), ready: true, session: None },
                        crate::chat::Event::Started,
                    ],
                    window,
                    cx,
                );
                ws.active = 1;
                assert!(!ws.confirm_quit_and_end(cx));
                assert_eq!(
                    ws.panes[&6].note.as_ref().map(|note| note.text.as_str()),
                    Some("End 2 sessions and quit? Do it again to confirm")
                );
                ws.age_quit_confirm_for_test(Duration::from_secs(1));
                assert!(ws.confirm_quit_and_end(cx));
            });
        });
    }

    /// What the row `Session server` of the settings names as its question opens (`at_stake_in_ending`) is what `Opt-Cmd-Q` counts (`alive_in`): the sessions that hold something (an idle Thread too), and
    /// how many of them have an agent working; a shell at its prompt is none of them, and an agent that waits for an answer is a session but is not working.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_question_of_the_settings_counts_the_sessions_and_the_working_ones_as_the_command_does(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::popover_kit;

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();
            ws.active = 0;
            ws
        });
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let none = crate::settings_ui::AtStake::default();
                attach_tab_running(ws, 1, "zsh", false, &[], window, cx);
                assert_eq!(ws.at_stake_in_ending(cx), none, "a shell at its prompt holds nothing");
                let hello = |who: &str| crate::chat::Event::Hello { who: who.into(), cwd: "/tmp".into(), ready: true, session: None };
                attach_tab(ws, 2, false, &[crate::chat::Event::Reset, hello("Codex")], window, cx);
                assert_eq!(ws.at_stake_in_ending(cx), crate::settings_ui::AtStake { sessions: 1, working: 0, panel_program: false }, "an idle Thread is a session that the end would stop");
                attach_tab(ws, 3, false, &[crate::chat::Event::Reset, hello("Claude Code"), crate::chat::Event::Started], window, cx);
                assert_eq!(ws.at_stake_in_ending(cx), crate::settings_ui::AtStake { sessions: 2, working: 1, panel_program: false }, "one of the two works");
                let asks = quit_and_end_asks(ws.at_stake_in_ending(cx).sessions);
                assert!(asks.is_some_and(|words| words.contains('2')), "the command counts the same two sessions");
            });
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn closing_idle_parent_with_busy_children_needs_two_presses_while_idle_children_close_on_one(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::workspace::popover_kit;

        let (_guard, handle, workspace) = popover_kit::window(cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();

            // Tab 0 (pane 10): idle Manager parent
            attach_tab(
                &mut ws,
                10,
                false,
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
                ],
                window,
                cx,
            );
            // Tab 1 (pane 11): working child of 10
            attach_tab(
                &mut ws,
                11,
                false,
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Codex".into(), cwd: "/tmp".into(), ready: true, session: None },
                    crate::chat::Event::Started,
                ],
                window,
                cx,
            );
            // Tab 2 (pane 12): waiting child of 10
            attach_tab(
                &mut ws,
                12,
                false,
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp".into(), ready: true, session: None },
                    crate::chat::Event::Started,
                    crate::chat::Event::Ask {
                        id: 1,
                        what: crate::chat::AskKind::Permission,
                        title: "Allow?".into(),
                        details: Vec::new(),
                        offers: vec!["Yes".into(), "No".into()],
                        shape: crate::chat::Shape::default(),
                    },
                ],
                window,
                cx,
            );
            // Tab 3 (pane 20): second idle parent with one working child (pane 11)
            attach_tab(
                &mut ws,
                20,
                false,
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
                ],
                window,
                cx,
            );
            // Tab 4 (pane 30): third idle parent with only an idle child (pane 31): shells at their prompt (mended to the new fact: a program in front asks with the card that names it)
            attach_tab_running(&mut ws, 30, "zsh", false, &[], window, cx);
            attach_tab_running(&mut ws, 31, "zsh", false, &[], window, cx);
            ws.session.set_parent_for_test(11, Some(10));
            ws.session.set_parent_for_test(12, Some(10));
            ws.session.set_parent_for_test(31, Some(30));
            ws.active = 0;
            ws
        });

        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                // Idle parent 10 has 2 busy children (1 working, 1 waiting): first press asks with the card, which now names both (the one that waits first) where it said the same
                // in a line before. Mended to the new fact: the line is the way to ask only where the card cannot open, and its words are held by `closing_asks_with_children`'s own test.
                let named = |ws: &Workspace| ws.close_ask.named().iter().map(|line| (line.pane, line.stand)).collect::<Vec<_>>();
                ws.request_close_tab(0, window, cx);
                assert_eq!(ws.tabs.len(), 6);
                assert_eq!(named(ws), vec![(12, close_ask::Stand::Waiting), (11, close_ask::Stand::Working)]);
                assert_eq!(ws.panes[&10].note.as_ref().map(|note| note.text.as_str()), None, "no line says it as well");

                // When child 12 is no longer under 10, parent 10 has 1 working child (11): the card names that one.
                ws.closing_pinned.forget();
                ws.close_ask.dismiss();
                ws.session.set_parent_for_test(12, None);
                ws.request_close_pane(10, false, window, cx);
                assert_eq!(ws.tabs.len(), 6);
                assert_eq!(named(ws), vec![(11, close_ask::Stand::Working)]);
                ws.closing_pinned.age_for_test(Duration::from_secs(1));
                ws.request_close_pane(10, false, window, cx);
                assert_eq!(ws.tabs.len(), 5);

                // Idle parent 30 with only idle child 31 closes on the first press.
                let ix_30 = ws.tabs.iter().position(|tab| tab.root.contains(30)).unwrap();
                ws.request_close_tab(ix_30, window, cx);
                assert_eq!(ws.tabs.len(), 4);
            });
        });
    }
}
