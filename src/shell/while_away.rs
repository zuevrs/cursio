//! What happened while away, on the rail: the entry that stands for the list while its card is open, what the card reads from the window, and what the buttons of its rows do.
//! What the list is, and how it is worded, is `while_away`; it keeps nothing, so each of these makes it again from the roster of the rail, the queue of asks and the panes' own
//! markers of what was seen, and a press is acted on only where the Thread still stands as the row was drawn.
//!
//! A row never answers anything. `Reply` brings the agent's own card, which reads the question again before any key is typed (`send_answer`) and keeps what was begun in its field
//! (`rail::draft`); `Open` shows the Thread; `Mark read` is what `Clear` is on the card of an agent that finished or failed. Nothing here types into a Thread or sends a word.

use super::*;
use crate::while_away::{self, AWAY, Ask, Input, Options, Project};
use std::collections::HashMap;

impl Shell {
    /// The Threads as the window reads them now: every agent of the rail's roster (so with its scope: the panes of Cursio, the computers that are open or watched, and not an agent that
    /// runs outside), with what only its pane knows of it and what the queue knows of its question.
    fn away_inputs(&self, cx: &App) -> Vec<Input> {
        let mut reads = HashMap::new();
        for machine in &self.list {
            // The computers that the roster reads, and no other: a workspace that is being reconnected shows what was, which is not to be believed.
            if machine.spec.is_some() && self.is_polled(&machine.name, cx) {
                continue;
            }
            if let Slot::Ready { workspace, .. } = &machine.slot {
                for read in workspace.read(cx).away_reads(cx) {
                    reads.insert(read.key.clone(), read);
                }
            }
        }
        let asking = self.asks.ordered();
        self.rail_agents(cx)
            .into_iter()
            .filter(|agent| agent.outside.is_none() && !agent.is_gone() && !crate::workspace::elsewhere::is_elsewhere(agent.key.1))
            .map(|agent| {
                let read = reads.get(&agent.key);
                let ask = asking.iter().position(|waiting| waiting.key == agent.key).map(|order| {
                    let waiting = asking[order];
                    Ask { id: waiting.id.as_str().to_string(), kind: waiting.kind.word().to_string(), title: waiting.title.clone(), order }
                });
                let project = read.and_then(|read| read.project.clone()).map(|(label, root)| Project { label, root });
                // What the rail calls the pane is what the person called it, else its project: only the first is a name of its own.
                let name = agent.place.clone().filter(|place| project.as_ref().is_none_or(|project| &project.label != place));
                let said = match agent.look {
                    Look::Error => rail::failure_words(Look::Error, agent.message.as_deref().map_or("", str::trim)).into_owned(),
                    _ => Some(rail::reply_words(&agent)).filter(|words| !words.is_empty()).or_else(|| agent.message.clone()).unwrap_or_default(),
                };
                Input {
                    server: read.map(|read| read.server),
                    thread: rail::thread_of(&agent.key),
                    agent: agent.title().to_string(),
                    name,
                    project,
                    look: agent.look,
                    // What a computer that is not open reports is news until it is looked at there: it is hidden from here once it has been (`FarWatch::clear`).
                    unseen: read.is_none_or(|read| read.unseen),
                    in_view: read.is_some_and(|read| read.in_view),
                    ask,
                    said,
                    news: read.map_or(0, |read| read.news),
                    secs: agent.for_secs,
                    muted: agent.is_muted() || read.is_some_and(|read| read.tab_muted),
                    key: agent.key,
                }
            })
            .collect()
    }

    /// The list, made now.
    pub(super) fn away_list(&self, cx: &App) -> while_away::Away {
        let home = crate::procinfo::home();
        while_away::list(&self.away_inputs(cx), &Options { home: home.as_deref(), hide_private: crate::privacy::hidden(cx) })
    }

    /// The entry that stands for the list on the rail, while its card is open: a list that is not asked for is not on the rail. A list with nothing in it has none, and its card
    /// goes (`refresh_rail`) with the last thing that was done about what it said.
    pub(super) fn away_entries(&self, cx: &App) -> Vec<rail::Agent> {
        if !self.rail_card.as_ref().is_some_and(|key| key.1 == AWAY) {
            return Vec::new();
        }
        while_away::entry(&self.away_list(cx)).into_iter().collect()
    }

    /// What the card of the entry says: the rows of the list, as it is now.
    pub(super) fn away_card(&self, agent: rail::Agent, cx: &App) -> rail::Card {
        rail::Card { agent, menu: None, tail: Vec::new(), pending: None, runs: self.away_list(cx).rows(), stack: rail::Stack::default() }
    }

    /// The card of what happened while away is brought, with the keyboard, as the inbox key brings the card of an agent. With nothing to tell it says so and brings nothing.
    pub fn show_while_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.away_list(cx).is_empty() {
            self.voice.notice(while_away::nothing_words(), Instant::now());
            self.voice_moved(None, window, cx);
            return;
        }
        self.open_card((None, AWAY), window, cx);
    }

    /// What a row's button or a key of the card asks, when it is one of the list's: whether it was. The list is made again first, and a row is found by what it was drawn with: one whose
    /// Thread has moved on (it asks something else, it was answered, it finished, it went to another pane or another server) is not the row that was pressed, and nothing is done for it.
    pub(super) fn on_away_event(&mut self, event: &RailEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match event {
            RailEvent::OpenRun(key, id) if key.1 == AWAY => self.open_away_row(*id, window, cx),
            RailEvent::ReadRun(key, id) if key.1 == AWAY => self.read_away_rows(Some(*id), window, cx),
            RailEvent::ReadAllRuns(key) | RailEvent::Clear(key) if key.1 == AWAY => self.read_away_rows(None, window, cx),
            // The key that opens what a card is about opens the first row of the card as it was drawn, as a press on that row does: the list may have been put in order again since (a question
            // that came after the card was drawn now stands first), and a row that the person has not seen is not opened for them. With no card drawn it is the first of the list, the most pressing.
            RailEvent::Reveal(key) if key.1 == AWAY => {
                let drawn = self.rail.state.read(cx).card.as_ref().filter(|card| &card.agent.key == key).and_then(|card| card.runs.first()).map(|row| row.run);
                if let Some(id) = drawn.or_else(|| self.away_list(cx).items.first().map(|item| item.row.run)) {
                    self.open_away_row(id, window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    /// The row says that its Thread changed: it is told so and the list, which is drawn again, shows how it stands.
    fn away_row_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.voice.notice(while_away::changed_words(), Instant::now());
        self.voice_moved(None, window, cx);
    }

    /// `Reply` brings the card of the agent that asks, and `Open` shows the Thread, where its pane is now.
    fn open_away_row(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let away = self.away_list(cx);
        let Some(item) = away.find(id).cloned() else {
            self.away_row_changed(window, cx);
            return;
        };
        if item.asks() {
            // It is answered on the card of the agent, as every question is: that card reads what is asked again before it types a key, and a reply that was begun in it is still there.
            self.open_card(item.key, window, cx);
            return;
        }
        // What a computer that is not open said is looked at here and not there: it is hidden until it changes.
        if self.is_far(&item.key, cx)
            && let Some(watch) = item.key.0.as_deref().and_then(|name| self.far.watches.iter_mut().find(|watch| watch.name == name))
        {
            watch.clear(item.key.1);
        }
        self.rail_card = None;
        self.reveal_pane(&item.key.0, item.key.1, window, cx);
    }

    /// What finished or failed is read: its status is let go of, as `Clear` does on the card of an agent. One row (`Mark read`) or all (`Mark all read`); a row that asks is not one that is read
    /// away, and a row whose Thread stands otherwise than it was drawn is not read at all.
    fn read_away_rows(&mut self, only: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let away = self.away_list(cx);
        let items: Vec<while_away::Item> =
            away.items.iter().filter(|item| item.row.can_be_read() && only.is_none_or(|id| id == item.row.run)).cloned().collect();
        if only.is_some() && items.is_empty() {
            self.away_row_changed(window, cx);
            return;
        }
        for item in items {
            if self.is_far(&item.key, cx) {
                if let Some(watch) = item.key.0.as_deref().and_then(|name| self.far.watches.iter_mut().find(|watch| watch.name == name)) {
                    watch.clear(item.key.1);
                }
            } else if let Some(workspace) = self.workspace_of(&item.key.0) {
                workspace.update(cx, |workspace, cx| workspace.clear_status(item.key.1, cx));
            }
        }
    }
}
