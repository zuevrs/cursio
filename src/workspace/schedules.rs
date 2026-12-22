//! What the window does with the runs of the schedules of the computer it is on: it asks the server for those that are
//! news for the person, keeps them for the rail's card, marks them read, and finds the panes of one to open it.

use super::*;
use crate::runs::{self, Run};

/// How often the server is asked for the news of the runs. A run is news when it ends, and nobody needs it within the
/// second; over ssh the answer is a few lines.
const ASK_EVERY: Duration = Duration::from_secs(3);

/// What the window knows of the runs of this computer's schedules.
#[derive(Default)]
pub(super) struct Runs {
    /// The runs that are news, as the server last said, less those the person has read since.
    news: Vec<Run>,
    /// What the person read and the server may not have caught up with: an answer that was already on its way when the
    /// run was read still has it as news, and it is not to come back on the card for that.
    read: Vec<u64>,
    asking: Option<Task<()>>,
    /// The history as it was last read for the lines that say what started a Thread (`started_by`), and when.
    seated: std::cell::RefCell<Seated>,
    /// The panes that were seen to be a run's, for as long as they are here (`note_made`).
    made: std::cell::RefCell<HashSet<PaneId>>,
}

/// The history of the runs, with the time it was read: a pane is asked about at every frame, the file at most every few seconds (`ASK_EVERY`), and only read again when it changed (`runs::asked`).
#[derive(Default)]
struct Seated {
    read_at: Option<Instant>,
    history: Vec<Run>,
}

impl Runs {
    /// The server said which runs are news. Whether that is not what the card shows.
    fn told(&mut self, mut told: Vec<Run>) -> bool {
        let told_ids: Vec<u64> = told.iter().map(|run| run.id).collect();
        told.retain(|run| !self.read.contains(&run.id));
        // Once the server no longer has a run as news, it has caught up with the person's reading of it.
        self.read.retain(|id| told_ids.contains(id));
        let changed = self.news != told;
        self.news = told;
        changed
    }

    /// The person read these runs: they are not news any more here, whatever the next answer says first.
    fn have_been_read(&mut self, ids: &[u64]) {
        self.news = runs::news(&runs::with_read(&self.news, ids));
        self.read.extend_from_slice(ids);
    }

    /// The run that began the pane `pane` of this computer called `name`, from the history file, which is read again at most every `ASK_EVERY` seconds. None where no run began it.
    fn began_by(&self, pane: PaneId, name: &str) -> Option<Run> {
        let mut seated = self.seated.borrow_mut();
        if seated.read_at.is_none_or(|at| at.elapsed() >= ASK_EVERY) {
            seated.read_at = Some(Instant::now());
            seated.history = runs::asked(&runs::path(), false);
        }
        runs::began_by(&seated.history, pane, name, None).cloned()
    }

    /// What started that run (`runs::Run::why`).
    fn started_by(&self, pane: PaneId, name: &str) -> Option<String> {
        self.began_by(pane, name).map(|run| run.why)
    }

    /// That the pane `pane` was seen to be a run's: a program can name its pane again (`cursio name`), and what a run made does not become a person's by that.
    pub(super) fn note_made(&self, pane: PaneId) {
        self.made.borrow_mut().insert(pane);
    }

    /// Whether the pane `pane` was seen to be a run's, whatever it is called now.
    pub(super) fn was_made(&self, pane: PaneId) -> bool {
        self.made.borrow().contains(&pane)
    }

    /// Forgets the panes that `here` does not say are here any more: the server numbers its panes from the same place each time it starts, so a number can come back for a pane that no run made.
    pub(super) fn keep_made_among(&self, here: impl Fn(PaneId) -> bool) {
        self.made.borrow_mut().retain(|pane| here(*pane));
    }

    /// The history as a test says it is, taken as read just now: it is not read from the disk again for the seconds a test takes.
    #[cfg(test)]
    pub(super) fn history_is(&self, history: Vec<Run>) {
        *self.seated.borrow_mut() = Seated { read_at: Some(Instant::now()), history };
    }
}

impl Workspace {
    /// Asks for the news of the runs now, and again every few seconds for as long as the window lives.
    pub(super) fn start_asking_for_runs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session.request(&Request::Runs { news: true });
        self.runs.asking = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(ASK_EVERY).await;
                if this.update_in(cx, |this, _, _| this.session.request(&Request::Runs { news: true })).is_err() {
                    break;
                }
            }
        }));
    }

    /// The server said which runs are news.
    pub(super) fn on_runs(&mut self, told: Vec<Run>, cx: &mut Context<Self>) {
        if self.runs.told(told) {
            cx.notify();
        }
    }

    /// The runs of this computer that are news for the person, oldest first.
    pub fn run_news(&self) -> &[Run] {
        &self.runs.news
    }

    /// How many of them wait on the person: a seat of the run has a question that only the person can answer (`runs::Status::NeedsYou`). A run that ended, well or not, is news and no wait.
    pub(super) fn runs_asking(&self) -> usize {
        self.runs.news.iter().filter(|run| run.status == runs::Status::NeedsYou).count()
    }

    /// The person has read these runs: they are off the card at once, and the server is told (it keeps the saying for
    /// a connection that is down, and says it when it is back).
    pub fn read_runs(&mut self, ids: &[u64], cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        self.runs.have_been_read(ids);
        self.session.request(&Request::ReadRuns { ids: ids.to_vec() });
        cx.notify();
    }

    /// What started the run that began the pane `id`, when an Automation of this computer made it (`runs::Run::why`: `schedule`, `file_changed`, `agent_done`, `agent_failed`, a pull request): the
    /// Thread of the pane says it in one muted line under its field (`chat_ui::started_by`). The pane is the run's by its number and the name it was started with together
    /// (`runs::began_by`). None for a pane that a person began and for a pane of another computer.
    pub(super) fn started_by_of(&self, id: PaneId) -> Option<String> {
        if self.machine.is_some() {
            return None;
        }
        let name = self.panes.get(&id)?.own_name.as_deref()?;
        self.runs.started_by(id, name)
    }

    /// The Automation that made the pane `id`: the schedule of the run that began it, found as `started_by_of` finds the run. None for a pane that a person began and for a pane of
    /// another computer.
    pub(super) fn automation_of_pane(&self, id: PaneId) -> Option<String> {
        if self.machine.is_some() {
            return None;
        }
        let name = self.panes.get(&id)?.own_name.as_deref()?;
        self.runs.began_by(id, name).map(|run| run.schedule)
    }

    /// The Automation that made the tab at `ix`: the first of its panes that one made.
    pub(super) fn automation_of_tab(&self, ix: usize) -> Option<String> {
        let tab = self.tabs.get(ix)?;
        self.float.panes(tab).into_iter().find_map(|id| self.automation_of_pane(id))
    }

    /// The pane of this window that the newest run of the Automation `name` began, among the panes still there: the Thread that a person goes back to when they talk to that Automation's
    /// agent (`talk_to_standing_agent`). The runs are told apart by their numbers, a later run having the greater; the name is held as the file holds it, so `Nightly review` and
    /// `nightly-review` are one. None where no run of it has a pane here, and for a window of another computer, whose panes are not those of this Mac's runs.
    pub(super) fn newest_pane_of_automation(&self, name: &str) -> Option<PaneId> {
        if self.machine.is_some() {
            return None;
        }
        let held = crate::config::rig_held(name);
        self.panes
            .iter()
            .filter_map(|(id, pane)| {
                let own = pane.own_name.as_deref()?;
                let run = self.runs.began_by(*id, own).filter(|run| crate::config::rig_held(&run.schedule) == held)?;
                Some((run.id, *id))
            })
            .max()
            .map(|(_, id)| id)
    }

    /// Whether this window has a pane of this number: a run's panes that are still there are in tabs.
    pub fn has_pane(&self, pane: PaneId) -> bool {
        self.panes.contains_key(&pane)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64) -> Run {
        Run {
            id,
            schedule: "nightly".into(),
            started: 100,
            finished: Some(160),
            status: runs::Status::Done,
            why: "schedule".into(),
            seats: Vec::new(),
            note: None,
            read: false,
            finding: None,
            spent: None,
        }
    }

    fn ids(runs: &Runs) -> Vec<u64> {
        runs.news.iter().map(|run| run.id).collect()
    }

    #[test]
    fn a_run_that_was_read_does_not_come_back_with_an_answer_that_was_on_its_way() {
        let mut runs = Runs::default();
        assert!(runs.told(vec![run(1), run(2)]), "the first answer is a change");
        assert!(!runs.told(vec![run(1), run(2)]), "the same answer is none");
        runs.have_been_read(&[1]);
        assert_eq!(ids(&runs), [2]);
        // An answer made before the server was told of the reading still has both.
        assert!(!runs.told(vec![run(1), run(2)]));
        assert_eq!(ids(&runs), [2], "run 1 stays off the card");
        assert_eq!(runs.read, [1], "and is remembered while the server still has it as news");
        // The next answer is made after: run 1 is not news there, and the memory of it goes.
        assert!(!runs.told(vec![run(2)]));
        assert!(runs.read.is_empty());
        assert!(runs.told(vec![run(2), run(3)]), "a new run is news");
        assert_eq!(ids(&runs), [2, 3]);
    }
}
