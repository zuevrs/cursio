//! Agents that were not started in a pane of Cursio (in iTerm, in the terminal of an IDE, over ssh): the session
//! server hears of them through the hooks in their settings, and tells the windows. They have no pane, so they are kept
//! apart from the panes' agents: shown on the rail under them, with the app they run in, and gone back to in a tab of
//! Cursio, or sent away.

use super::*;
use crate::wire;

/// Where the numbers of these rows on the rail start. A pane's number is a small one, and a pane that the server
/// started is from `wire::LAUNCHED_FROM` on: nothing of a pane is asked for by a number from here on.
pub const FIRST: PaneId = 0x8000_0000;

/// Whether a number on the rail is of an agent that runs outside Cursio.
pub fn is_elsewhere(pane: PaneId) -> bool {
    pane >= FIRST
}

/// What the window knows of the agents that run outside Cursio.
#[derive(Default)]
pub(super) struct Elsewhere {
    /// What the server said last, and when.
    rows: Vec<wire::Elsewhere>,
    heard: Option<Instant>,
    /// The keys, in the order they were first met: a row's number is its place here, and a number is never used for another.
    keys: Vec<String>,
    /// What the user sent away, and what it had changed to by then: it comes back when there is more.
    dismissed: HashMap<String, u64>,
    /// How each was when the user was last told of it, so that only what turns to need the user is told.
    told: HashMap<String, AgentState>,
    /// Those shown as quiet at the last look, to see when one turns.
    quiet: HashSet<String>,
}

/// How long an agent that was at work has been quiet, as the rail says it.
pub fn quiet_words(secs: u64) -> String {
    // To the nearest minute: an agent that is not heard from for a minute and a half has been quiet for two.
    let secs = if secs < 60 { secs } else { (secs + 30) / 60 * 60 };
    tr_f!("quiet for {span}", span = crate::elapsed::span(secs))
}

impl Workspace {
    /// The server said which agents run outside Cursio, all of them as they are now.
    pub(super) fn on_elsewhere(&mut self, rows: Vec<wire::Elsewhere>, window: &Window, cx: &mut Context<Self>) {
        for row in &rows {
            if !self.elsewhere.keys.contains(&row.key) {
                self.elsewhere.keys.push(row.key.clone());
            }
        }
        let keys: HashSet<&String> = rows.iter().map(|row| &row.key).collect();
        self.elsewhere.told.retain(|key, _| keys.contains(key));
        self.elsewhere.dismissed.retain(|key, _| keys.contains(key));
        let mut notes = Vec::new();
        for row in &rows {
            let was = self.elsewhere.told.insert(row.key.clone(), row.state);
            let hidden = self.elsewhere.dismissed.get(&row.key).is_some_and(|serial| *serial >= row.serial);
            if hidden || was == Some(row.state) {
                continue;
            }
            let kind = match row.state {
                AgentState::Waiting => Kind::Waiting,
                AgentState::Error => Kind::Failed,
                _ => continue,
            };
            notes.push((row.clone(), kind));
        }
        self.elsewhere.rows = rows;
        self.elsewhere.heard = Some(Instant::now());
        let settings = &self.config.notifications;
        if self.elsewhere_on() && !notify::window_active(window) {
            // Each by its own cell of the notification grid: the banner under the master of the banners, the tone as it is.
            for (row, kind) in notes {
                let (wanted, toned) = self.told_by_grid(kind, settings);
                let note = self.elsewhere_note(&row, kind);
                if wanted {
                    cx.emit(WorkspaceEvent::Notify(note.clone()));
                }
                if toned {
                    cx.emit(WorkspaceEvent::Tone(note));
                }
            }
        }
        self.report_attention(cx);
        cx.notify();
    }

    /// The words of a notification about an agent outside Cursio: it begins with where the agent is, as every banner of a pane does (the folder it runs in, standing for the project,
    /// and the app that holds its terminal, standing for the tab), and says under that who it is and what it asks. It has no Thread of Cursio's to find again.
    fn elsewhere_note(&self, row: &wire::Elsewhere, kind: Kind) -> Note {
        let what = crate::activity::say(row.state, row.message.as_deref());
        let project = row.cwd.as_deref().map(|cwd| self.config.project_label(Path::new(cwd)));
        Note {
            machine: self.machine.clone(),
            pane: self.elsewhere_id(&row.key),
            kind,
            title: notify::address::lead(notify::address::Lead { project: project.as_deref(), place: self.machine.as_deref(), tab: Some(row.host.as_str()) }),
            body: notify::address::said(Some(row.agent.as_str()), None, &what),
            anchor: None,
        }
    }

    /// The number of a row on the rail.
    fn elsewhere_id(&self, key: &str) -> PaneId {
        FIRST + self.elsewhere.keys.iter().position(|other| other == key).unwrap_or(0) as PaneId
    }

    /// Where an agent runs, as the rail says it: the app, and the folder.
    fn elsewhere_place(&self, row: &wire::Elsewhere) -> String {
        let folder = row.cwd.as_ref().map(|cwd| {
            // Whose home it is is for the machine to say: only this Mac's is known here.
            let home = if self.machine.is_none() { crate::procinfo::home() } else { None };
            projects::shown(Path::new(cwd), home.as_deref())
        });
        match folder {
            Some(folder) => format!("{} \u{b7} {folder}", row.host),
            None => row.host.clone(),
        }
    }

    /// How long a row has been without a word, now.
    fn elsewhere_quiet_for(&self, row: &wire::Elsewhere) -> Duration {
        Duration::from_millis(row.quiet_ms) + self.elsewhere.heard.map_or(Duration::ZERO, |heard| heard.elapsed())
    }

    /// Whether the row is at work and has not said anything for as long as the server counts as quiet.
    fn elsewhere_is_quiet(&self, row: &wire::Elsewhere) -> bool {
        row.state == AgentState::Working
            && row.stale_after_ms > 0
            && self.elsewhere_quiet_for(row) >= Duration::from_millis(row.stale_after_ms)
    }

    /// Whether the agents that run outside Cursio are to be seen at all: `[rail] outside`, which is off until a person turns it on. This is the one place that reads the key for them: the rows that
    /// the tiles, their numbers, the count that the tabs and the Dock carry and the notes are made from (`elsewhere_shown`), and the notes of `on_elsewhere`, ask here. What the server says is kept
    /// whether the key is on or off, so that turning it on shows what the window was last told at once.
    fn elsewhere_on(&self) -> bool {
        self.config.rail.outside
    }

    /// The key was turned (`apply_config`): the count that this computer's chip carries is made again, since it is kept between what the server says, and the rail, which is drawn from the rows, is
    /// asked for again. The rows are not touched: off, they are only not shown, so turned on they are all there as the server last told them.
    pub(super) fn outside_switched(&mut self, cx: &mut Context<Self>) {
        self.report_attention(cx);
        cx.notify();
    }

    /// The rows the user can see: those the setting allows, and that were not sent away.
    fn elsewhere_shown(&self) -> impl Iterator<Item = &wire::Elsewhere> {
        let on = self.elsewhere_on();
        self.elsewhere
            .rows
            .iter()
            .filter(move |row| on && self.elsewhere.dismissed.get(&row.key).is_none_or(|serial| *serial < row.serial))
    }

    /// The agents that run outside Cursio, as the rail has them: after the panes' ones, which the window puts before.
    pub fn elsewhere_agents(&self) -> Vec<rail::Agent> {
        let heard = self.elsewhere.heard.map_or(Duration::ZERO, |heard| heard.elapsed());
        self.elsewhere_shown()
            .map(|row| {
                let quiet = self.elsewhere_is_quiet(row).then(|| self.elsewhere_quiet_for(row).as_secs());
                rail::Agent {
                    key: (self.machine.clone(), self.elsewhere_id(&row.key)),
                    name: row.agent.clone(),
                    seat: None,
                    place: Some(self.elsewhere_place(row)),
                    look: rail::Look::of(row.state),
                    message: match quiet {
                        Some(secs) => Some(quiet_words(secs)),
                        None => row.message.clone(),
                    },
                    task: row.task.clone(),
                    activity: row.activity.clone(),
                    for_secs: row.for_secs + heard.as_secs(),
                    guessed: false,
                    silence: None,
                    subagents: Vec::new(),
                    mark: mark::Mark::default(),
                    outside: Some(rail::Outside {
                        host: row.host.clone(),
                        cwd: row.cwd.clone(),
                        resume: row
                            .session
                            .as_deref()
                            .and_then(|id| crate::sessions::Product::named(&row.agent).and_then(|product| product.resume(id))),
                        quiet_secs: quiet,
                    }),
                    how: None,
                    plan: None,
                    gone: None,
                }
            })
            .collect()
    }

    /// How many of them want the user: asking, or failed.
    pub(super) fn elsewhere_waiting(&self) -> usize {
        self.elsewhere_shown().filter(|row| matches!(row.state, AgentState::Waiting | AgentState::Error)).count()
    }

    /// An agent that was at work and has said nothing for a while turns quiet with nothing to tell of it: this is
    /// how the rail comes to say so.
    pub(super) fn look_for_quiet_elsewhere(&mut self, cx: &mut Context<Self>) {
        // Off, nothing of them is drawn, so nothing is looked at, and nothing is asked to be drawn again every second for a row that is not shown.
        if self.elsewhere.rows.is_empty() || !self.elsewhere_on() {
            return;
        }
        let now: HashSet<String> =
            self.elsewhere.rows.iter().filter(|row| self.elsewhere_is_quiet(row)).map(|row| row.key.clone()).collect();
        if now != self.elsewhere.quiet {
            self.elsewhere.quiet = now;
            cx.notify();
        } else if !self.elsewhere.quiet.is_empty() {
            // How long it has been quiet is counted in minutes on the rail.
            cx.notify();
        }
    }

    /// The user sends a row away: it stays away until the agent says something that changes it.
    pub fn dismiss_elsewhere(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some(row) = self.elsewhere.rows.iter().find(|row| self.elsewhere_id(&row.key) == pane) else {
            return;
        };
        let (key, serial) = (row.key.clone(), row.serial);
        self.elsewhere.dismissed.insert(key, serial);
        self.report_attention(cx);
        cx.notify();
    }

    /// Goes back to the session of an agent that runs outside Cursio, in a tab of this window in the folder it works
    /// in (as the list of earlier sessions does), and sends the row away: the session is here now.
    pub fn continue_elsewhere(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(agent) = self.elsewhere_agents().into_iter().find(|agent| agent.key.1 == pane) else {
            return;
        };
        let Some(outside) = agent.outside else { return };
        let Some(command) = outside.resume else { return };
        let cwd = outside.cwd.map(PathBuf::from);
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_none()
            && let Some(words) = cwd.as_deref().and_then(super::project_follow::folder_cannot_be_gone_to)
        {
            cx.emit(WorkspaceEvent::Tell(words));
            return;
        }
        self.open_tab(cwd, Some(format!("{command}\r")), window, cx);
        self.dismiss_elsewhere(pane, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_has_a_number_of_its_own_that_no_pane_has() {
        assert!(is_elsewhere(FIRST) && is_elsewhere(FIRST + 5));
        assert!(!is_elsewhere(0) && !is_elsewhere(7) && !is_elsewhere(wire::LAUNCHED_FROM + 40));
    }

    #[test]
    fn how_long_an_agent_has_been_quiet_is_said_in_seconds_and_then_minutes() {
        assert_eq!(quiet_words(90), "quiet for 2m");
        assert_eq!(quiet_words(120), "quiet for 2m");
        assert_eq!(quiet_words(150), "quiet for 3m");
        assert_eq!(quiet_words(45), "quiet for 45s");
    }
}
