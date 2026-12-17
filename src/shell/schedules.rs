//! The runs of the schedules on the rail: the entry that stands for the runs that are news on each computer, its card,
//! and what the buttons of its rows do (open the run as a tab, mark it read).

use super::*;
use crate::runs::{self, Run};
use crate::runs_inbox::{self, ENTRY, Row};
use crate::schedule_words::unix_now;

impl Shell {
    /// The runs that are news on each computer that is open, as the computers last said: the name of the computer
    /// (`None` for this Mac) and its runs. A computer with none is not in it.
    fn schedule_news(&self, cx: &App) -> Vec<(Option<String>, Vec<Run>)> {
        let mut news = Vec::new();
        for (ix, machine) in self.list.iter().enumerate() {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                let runs = workspace.read(cx).run_news();
                if !runs.is_empty() {
                    news.push(((ix > 0).then(|| machine.name.clone()), runs.to_vec()));
                }
            }
        }
        news
    }

    /// An entry for each computer that has runs that are news, to go on the rail after the agents.
    pub(super) fn schedule_entries(&self, cx: &App) -> Vec<rail::Agent> {
        let now = unix_now();
        self.schedule_news(cx)
            .into_iter()
            .filter_map(|(machine, news)| {
                let newest = runs::inbox(&news).first().map_or(now, |item| item.at);
                runs_inbox::entry(machine.as_deref(), &runs_inbox::rows(machine.as_deref(), &news, now), now, newest)
            })
            .collect()
    }

    /// What the card of an entry says: the runs it stands for.
    pub(super) fn schedule_card(&self, agent: rail::Agent, cx: &App) -> rail::Card {
        let now = unix_now();
        let news = self.schedule_news(cx);
        let rows = news
            .iter()
            .find(|(machine, _)| machine == &agent.key.0)
            .map(|(machine, news)| runs_inbox::rows(machine.as_deref(), news, now))
            .unwrap_or_default();
        rail::Card { agent, menu: None, tail: Vec::new(), pending: None, runs: rows, stack: rail::Stack::default() }
    }

    /// The runs of a computer that are news, as the card lists them.
    fn schedule_rows(&self, machine: &Option<String>, cx: &App) -> Vec<Row> {
        let now = unix_now();
        self.schedule_news(cx)
            .into_iter()
            .find(|(one, _)| one == machine)
            .map(|(machine, news)| runs_inbox::rows(machine.as_deref(), &news, now))
            .unwrap_or_default()
    }

    /// The card of the runs is brought, as the inbox key brings the card of an agent: for the first computer that has
    /// runs that are news. With none it says so.
    pub fn show_schedule_runs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.schedule_entries(cx).into_iter().next() else {
            self.voice.notice(tr!("No automation has anything for you").to_string(), Instant::now());
            self.voice_moved(None, window, cx);
            return;
        };
        self.open_card(entry.key, window, cx);
    }

    /// What the entry's card asks, when it is one of its events: whether it was.
    pub(super) fn on_run_event(&mut self, event: &RailEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The card of what happened while away has the same rows and buttons, for Threads (`while_away.rs`).
        if self.on_away_event(event, window, cx) {
            return true;
        }
        match event {
            RailEvent::OpenRun(key, run) => self.open_run(&key.0, *run, window, cx),
            RailEvent::ReadRun(key, run) => self.read_schedule_runs(&key.0, &[*run], cx),
            RailEvent::ReadAllRuns(key) | RailEvent::Clear(key) if key.1 == ENTRY => {
                let ids: Vec<u64> = self.schedule_rows(&key.0, cx).iter().filter(|row| row.can_be_read()).map(|row| row.run).collect();
                self.read_schedule_runs(&key.0, &ids, cx);
            }
            // The key that opens what a card is about opens the newest run.
            RailEvent::Reveal(key) if key.1 == ENTRY => {
                if let Some(run) = self.schedule_rows(&key.0, cx).first().map(|row| row.run) {
                    self.open_run(&key.0, run, window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    /// The runs are read on the computer whose history they are in: they go off the card at once.
    fn read_schedule_runs(&mut self, machine: &Option<String>, ids: &[u64], cx: &mut Context<Self>) {
        if let Some(workspace) = self.workspace_of(machine) {
            workspace.update(cx, |workspace, cx| workspace.read_runs(ids, cx));
        }
    }

    /// Shows the panes of a run as a tab, and reads the run: the window comes forward on the first of its panes that is
    /// still there. A run whose panes are gone says so, and opens nothing.
    pub(super) fn open_run(&mut self, machine: &Option<String>, run: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.schedule_rows(machine, cx).into_iter().find(|row| row.run == run) else {
            return;
        };
        let mut shown = false;
        for seat in &row.seats {
            // A seat is on this computer unless it names another; for the history of another computer, "this" is that one.
            let target = match (machine, &seat.machine) {
                (None, None) => None,
                (None, Some(there)) => Some(there.clone()),
                (Some(owner), None) => Some(owner.clone()),
                // A computer that sent a run to a third is not followed from here.
                (Some(_), Some(_)) => continue,
            };
            let gone = self.workspace_of(&target).is_some_and(|workspace| !workspace.read(cx).has_pane(seat.pane));
            if !gone {
                self.rail_card = None;
                self.reveal_pane(&target, seat.pane, window, cx);
                shown = true;
                break;
            }
        }
        if !shown {
            self.voice.notice(runs_inbox::gone_words(&row.title), Instant::now());
            self.voice_moved(None, window, cx);
        }
        // Reading it is what the person did, whether or not there was more than the words to see. A question is read by
        // answering it.
        if row.can_be_read() {
            self.read_schedule_runs(machine, &[run], cx);
        }
    }

    /// What a click in the card would have done, for scripts: `runopen N`, `runread N`, `runsread`.
    pub(super) fn run_event_of(&self, what: &str, text: &str, cx: &App) -> Option<RailEvent> {
        let key = self.rail_card.clone().filter(|key| key.1 == ENTRY || key.1 == crate::while_away::AWAY)?;
        let rows = if key.1 == ENTRY { self.schedule_rows(&key.0, cx) } else { self.away_list(cx).rows() };
        let row = || text.trim().parse::<usize>().ok().and_then(|n| rows.get(n.checked_sub(1)?));
        match what {
            "runopen" => row().map(|row| RailEvent::OpenRun(key.clone(), row.run)),
            "runread" => row().map(|row| RailEvent::ReadRun(key.clone(), row.run)),
            "runsread" => Some(RailEvent::ReadAllRuns(key)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runs::Status;

    #[test]
    fn a_run_that_waits_on_an_answer_is_not_one_that_is_read_away() {
        // `Mark all read` takes what can be read; the rest are answered in their panes.
        let asks = Row {
            machine: None,
            run: 1,
            title: "ask".into(),
            status: Status::NeedsYou,
            reason: "ok?".into(),
            when: "asked 1m ago".into(),
            seats: Vec::new(),
        };
        let done = Row { run: 2, status: Status::Done, ..asks.clone() };
        let readable: Vec<u64> = [asks, done].iter().filter(|row| row.can_be_read()).map(|row| row.run).collect();
        assert_eq!(readable, [2]);
    }
}
