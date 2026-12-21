//! What the Board shows of its cards: the person's view, a choice of projects, Computers, agents and lanes that every lane is held to at once. Within one kind of choice any of the
//! values will do, across kinds a card has to fit them all. A family (a Manager's card with the cards of the tabs it began) is kept whole or taken whole, so that the Manager and its
//! helpers are never parted and a helper's question is not read without the Manager that asked for it: a family stays when any of its cards fits the choices of project, Computer
//! and agent, and when the lane it lies in is one of the lanes chosen.
//!
//! What is decided here is data in and data out, so that a test makes the cards up: which tabs stay (`keeps`), what the Board has to choose from (`Known`), the choice that is still
//! one once a project has closed or an agent has gone (`View::effective`), and what the view takes off the Board (`Hidden`), counted by tab so that a family or a Manager's helper is
//! never counted twice. Which project, agent and Computer a card is of is `Workspace::card_facts`. The Automation filter of the first lane (`from_automation`) is another thing and is
//! kept as it was; the number on the bar's button is of the whole Board, whatever the view is (`Workspace::board_alerts`).

use super::*;

/// A lane of the Board, as the person says it: the third holds what is to look over and what is done (`trays::lanes_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Lane {
    Needs,
    Working,
    Done,
}

impl Lane {
    pub(in crate::workspace) const ALL: [Lane; 3] = [Lane::Needs, Lane::Working, Lane::Done];

    /// The lane that the tray at `slot` of `Laid::by_col` is drawn in.
    pub(in crate::workspace) fn of_slot(slot: usize) -> Lane {
        match slot {
            0 => Lane::Needs,
            1 => Lane::Working,
            _ => Lane::Done,
        }
    }

    pub(in crate::workspace) fn index(self) -> usize {
        Lane::ALL.iter().position(|&lane| lane == self).unwrap_or(0)
    }

    /// What the head of the lane says.
    pub(in crate::workspace) fn label(self) -> &'static str {
        match self {
            Lane::Needs => Column::NeedsInput.label(),
            Lane::Working => Column::Working.label(),
            Lane::Done => Column::IdleDone.label(),
        }
    }

    /// The word that the kept sets and a script know the lane by; it never changes.
    pub(in crate::workspace) fn key(self) -> &'static str {
        match self {
            Lane::Needs => "needs",
            Lane::Working => "working",
            Lane::Done => "done",
        }
    }

    pub(in crate::workspace) fn from_key(key: &str) -> Option<Lane> {
        Lane::ALL.into_iter().find(|lane| lane.key() == key)
    }
}

/// One kind of choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Facet {
    Project,
    Computer,
    Agent,
    Lane,
}

/// What tells a card from another: the project it belongs to (the folder it is grouped under), the Computer it runs on, and the agent that names it. A value is the text that the kept sets
/// hold, so a project is its folder and an agent is its name; what is said of it on the Board is `Known`'s `name`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Facts {
    pub(in crate::workspace) project: Option<String>,
    pub(in crate::workspace) computer: Option<String>,
    pub(in crate::workspace) agent: Option<String>,
}

/// What the person asked the Board to show: nothing chosen in a kind of choice asks nothing of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct View {
    pub(in crate::workspace) projects: Vec<String>,
    pub(in crate::workspace) computers: Vec<String>,
    pub(in crate::workspace) agents: Vec<String>,
    pub(in crate::workspace) lanes: Vec<Lane>,
}

impl View {
    /// Nothing is chosen: every card is shown.
    pub(in crate::workspace) fn is_empty(&self) -> bool {
        self.projects.is_empty() && self.computers.is_empty() && self.agents.is_empty() && self.lanes.is_empty()
    }

    /// How many values are chosen, in all the kinds: the number on the button that opens the choice.
    pub(in crate::workspace) fn count(&self) -> usize {
        self.projects.len() + self.computers.len() + self.agents.len() + self.lanes.len()
    }

    /// Whether a card of these facts fits the choices of project, Computer and agent. The lane is the family's and is asked of the family (`keeps`).
    fn fits(&self, facts: &Facts) -> bool {
        let has = |chosen: &[String], value: &Option<String>| chosen.is_empty() || value.as_ref().is_some_and(|value| chosen.contains(value));
        has(&self.projects, &facts.project) && has(&self.computers, &facts.computer) && has(&self.agents, &facts.agent)
    }

    /// Whether `value` of the kind `facet` is chosen.
    pub(in crate::workspace) fn has(&self, facet: Facet, value: &str) -> bool {
        match facet {
            Facet::Project => self.projects.iter().any(|chosen| chosen == value),
            Facet::Computer => self.computers.iter().any(|chosen| chosen == value),
            Facet::Agent => self.agents.iter().any(|chosen| chosen == value),
            Facet::Lane => Lane::from_key(value).is_some_and(|lane| self.lanes.contains(&lane)),
        }
    }

    /// The view with `value` of `facet` chosen if it was not, and let go of if it was.
    pub(in crate::workspace) fn toggled(&self, facet: Facet, value: &str) -> View {
        let mut next = self.clone();
        let flip = |list: &mut Vec<String>| match list.iter().position(|chosen| chosen == value) {
            Some(at) => {
                list.remove(at);
            }
            None => list.push(value.to_string()),
        };
        match facet {
            Facet::Project => flip(&mut next.projects),
            Facet::Computer => flip(&mut next.computers),
            Facet::Agent => flip(&mut next.agents),
            Facet::Lane => {
                if let Some(lane) = Lane::from_key(value) {
                    match next.lanes.iter().position(|chosen| *chosen == lane) {
                        Some(at) => {
                            next.lanes.remove(at);
                        }
                        None => next.lanes.push(lane),
                    }
                }
            }
        }
        next
    }

    /// The view as it stands against what the Board has: a value that no card has any more (the project was closed, the agent went away, the Computer is not this one) is let go of,
    /// so that it never hides a card for what is no longer there, and a kind whose every value is gone asks nothing. The values that are gone are said by `gone`.
    pub(in crate::workspace) fn effective(&self, known: &Known) -> View {
        let keep = |chosen: &[String], on_offer: &[Value]| -> Vec<String> {
            chosen.iter().filter(|value| on_offer.iter().any(|offered| &offered.key == *value)).cloned().collect()
        };
        View {
            projects: keep(&self.projects, &known.projects),
            computers: keep(&self.computers, &known.computers),
            agents: keep(&self.agents, &known.agents),
            lanes: self.lanes.clone(),
        }
    }

    /// The values of this view that `known` has not: what a recall of a kept set did not bring back, in the order of the kinds.
    pub(in crate::workspace) fn gone(&self, known: &Known) -> Vec<(Facet, String)> {
        let now = self.effective(known);
        let lost = |facet: Facet, chosen: &[String], kept: &[String]| {
            chosen.iter().filter(|value| !kept.contains(value)).map(|value| (facet, value.clone())).collect::<Vec<_>>()
        };
        let mut gone = lost(Facet::Project, &self.projects, &now.projects);
        gone.extend(lost(Facet::Computer, &self.computers, &now.computers));
        gone.extend(lost(Facet::Agent, &self.agents, &now.agents));
        gone
    }

    /// The view in one line for a script: `project=app agent=Claude lane=needs`, or `none`.
    pub(in crate::workspace) fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        parts.extend(self.projects.iter().map(|value| format!("project={value}")));
        parts.extend(self.computers.iter().map(|value| format!("computer={value}")));
        parts.extend(self.agents.iter().map(|value| format!("agent={value}")));
        parts.extend(self.lanes.iter().map(|lane| format!("lane={}", lane.key())));
        if parts.is_empty() { "none".to_string() } else { parts.join(" ") }
    }
}

/// One value that the Board has to choose from: what a kept set holds (`key`), what the Board says (`name`) and how many cards have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Value {
    pub(in crate::workspace) key: String,
    pub(in crate::workspace) name: String,
    pub(in crate::workspace) cards: usize,
}

/// What the cards of the Board have to choose from, each value once and in the order of the tabs, and how many cards are in each lane. It is made of every card the Board has,
/// the ones a view takes away as well, so that a value that is chosen stays on offer and can be let go of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Known {
    pub(in crate::workspace) projects: Vec<Value>,
    pub(in crate::workspace) computers: Vec<Value>,
    pub(in crate::workspace) agents: Vec<Value>,
    pub(in crate::workspace) lanes: [usize; 3],
}

/// The name that a project is said by: the last part of its folder, and where two projects have the same, the last two so that they are told apart.
pub(super) fn project_names(keys: &[String]) -> Vec<String> {
    let last = |key: &str, parts: usize| -> String {
        let all: Vec<&str> = key.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
        let from = all.len().saturating_sub(parts);
        let name = all[from..].join("/");
        if name.is_empty() { key.to_string() } else { name }
    };
    keys.iter()
        .map(|key| {
            let alike = keys.iter().filter(|other| last(other, 1) == last(key, 1)).count();
            last(key, if alike > 1 { 2 } else { 1 })
        })
        .collect()
}

impl Known {
    /// What the cards have, from the facts of each tab (`None` for a tab that has no card) and the layout of the whole Board.
    pub(in crate::workspace) fn of(facts: &[Option<Facts>], full: &Laid) -> Known {
        fn count(list: &mut Vec<(String, usize)>, value: &Option<String>) {
            let Some(value) = value else { return };
            match list.iter_mut().find(|(key, _)| key == value) {
                Some((_, cards)) => *cards += 1,
                None => list.push((value.clone(), 1)),
            }
        }
        let (mut projects, mut computers, mut agents): (Vec<(String, usize)>, Vec<(String, usize)>, Vec<(String, usize)>) = Default::default();
        let mut lanes = [0usize; 3];
        for (ix, facts) in facts.iter().enumerate() {
            let Some(facts) = facts.as_ref().filter(|_| full.shows(ix)) else { continue };
            count(&mut projects, &facts.project);
            count(&mut computers, &facts.computer);
            count(&mut agents, &facts.agent);
            if let Some(slot) = (0..4).find(|&slot| full.by_col[slot].contains(&ix)) {
                lanes[Lane::of_slot(slot).index()] += 1;
            }
        }
        let keys: Vec<String> = projects.iter().map(|(key, _)| key.clone()).collect();
        let names = project_names(&keys);
        let value = |(key, cards): (String, usize)| Value { name: key.clone(), key, cards };
        Known {
            projects: projects.into_iter().zip(names).map(|((key, cards), name)| Value { key, name, cards }).collect(),
            computers: computers.into_iter().map(value).collect(),
            agents: agents.into_iter().map(value).collect(),
            lanes,
        }
    }

    /// Whether any kind of choice has more than one value to choose between: a Board with one project, one agent and one Computer has nothing to filter.
    pub(in crate::workspace) fn offers_choice(&self) -> bool {
        self.projects.len() > 1 || self.computers.len() > 1 || self.agents.len() > 1
    }
}

/// How a value is said when the Board has no name for it: a project by the last part of its folder, a lane by its heading, the rest as they are.
pub(in crate::workspace) fn said(facet: Facet, value: &str) -> String {
    match facet {
        Facet::Project => project_names(&[value.to_string()]).remove(0),
        Facet::Lane => Lane::from_key(value).map_or_else(|| value.to_string(), |lane| lane.label().to_string()),
        Facet::Computer | Facet::Agent => value.to_string(),
    }
}

/// The lane that the family of the tab at `ix` lies in.
fn lane_of(full: &Laid, ix: usize) -> Option<Lane> {
    (0..4).find(|&slot| full.by_col[slot].contains(&ix)).map(Lane::of_slot)
}

/// Which tabs stay on the Board under `view`: the cards of a family together, and a tab that has no card stays as it was (it has nothing to take away). `facts[ix]` is what the card
/// of the tab at `ix` is of, `full` is the Board laid out with no view. A family stays when the lane it lies in is one that is chosen (all are, when none is) and one of its cards fits
/// the other choices.
pub(in crate::workspace) fn keeps(view: &View, facts: &[Option<Facts>], full: &Laid) -> Vec<bool> {
    let mut keep = vec![true; facts.len()];
    if view.is_empty() {
        return keep;
    }
    for top in (0..facts.len()).filter(|&ix| full.shows(ix) && full.under.get(ix).copied().flatten().is_none()) {
        let members: Vec<usize> = std::iter::once(top).chain(full.kids.get(top).into_iter().flatten().copied()).collect();
        let in_lane = view.lanes.is_empty() || lane_of(full, top).is_some_and(|lane| view.lanes.contains(&lane));
        let fits = members.iter().any(|&ix| facts.get(ix).and_then(Option::as_ref).is_some_and(|facts| view.fits(facts)));
        if !(in_lane && fits) {
            for ix in members {
                keep[ix] = false;
            }
        }
    }
    keep
}

/// What the view takes off the Board, counted by tab: each card once, whatever family it is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Hidden {
    /// How many cards are taken off.
    pub(in crate::workspace) cards: usize,
    /// Of them, how many call for the person (`Laid::calls`): a question that is not on the Board is still a question.
    pub(in crate::workspace) asking: usize,
    /// Of them, how many ask a question (the agent waits for an answer), which is what the step to the next question goes by: a card that failed or ended unseen calls for the person, but is no question.
    pub(in crate::workspace) questions: usize,
    /// How many are taken off of each lane, as the lanes lie with no view: a lane with none of its cards left and some taken off says that they are hidden, and not that nothing is there.
    pub(in crate::workspace) by_lane: [usize; 3],
}

/// What `keep` takes off the Board `full`; `asks` says, by tab, which cards ask a question.
pub(in crate::workspace) fn hidden_of(keep: &[bool], full: &Laid, asks: &[bool]) -> Hidden {
    let mut hidden = Hidden::default();
    for ix in (0..keep.len()).filter(|&ix| !keep[ix] && full.shows(ix)) {
        hidden.cards += 1;
        hidden.asking += usize::from(full.calls.get(ix).copied().unwrap_or(false));
        hidden.questions += usize::from(asks.get(ix).copied().unwrap_or(false));
        if let Some(lane) = lane_of(full, ix) {
            hidden.by_lane[lane.index()] += 1;
        }
    }
    hidden
}

/// What the header and the lanes say of the view: what there is to choose from, the view as it stands, what it takes off the Board, and how many cards the Board has in all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Seen {
    pub(in crate::workspace) known: Known,
    pub(in crate::workspace) now: View,
    pub(in crate::workspace) hidden: Hidden,
    pub(in crate::workspace) cards: usize,
}

impl Seen {
    /// Whether the Board is under a view that takes cards away or is chosen at all: the header says so, with the way to let it go.
    pub(in crate::workspace) fn on(&self) -> bool {
        !self.now.is_empty()
    }

    /// The view is on and has taken every card off the Board that had some: a Board with nothing in it because of the view, which is not a Board with nothing going on.
    pub(in crate::workspace) fn all_hidden(&self) -> bool {
        self.on() && self.cards > 0 && self.hidden.cards == self.cards
    }
}

/// Lays the Board out under `view`: `placed` is the Board's cards, `facts` what each is of, and `lay_out` lays out a set of them (the Board's own `lay_out_waiting` with the waits of
/// its cards). The cards that the view takes off are marked as having no card (`Placed::shell`), as a tab of plain shells is, so that the lanes, their heads' numbers and the keys that
/// walk them all say the same. Returns the Board laid out and what is to be said of the view.
pub(in crate::workspace) fn lay_out_under(
    view: &View,
    facts: &[Option<Facts>],
    placed: &mut [Placed],
    lay_out: impl Fn(&[Placed]) -> Laid,
) -> (Laid, Seen) {
    let full = lay_out(placed);
    let known = Known::of(facts, &full);
    let now = view.effective(&known);
    let keep = keeps(&now, facts, &full);
    let asks: Vec<bool> = placed.iter().map(|tab| tab.stand == crate::activity::Stand::NeedsYou).collect();
    let hidden = hidden_of(&keep, &full, &asks);
    let cards = full.cards();
    let laid = if hidden.cards == 0 {
        full
    } else {
        for (ix, tab) in placed.iter_mut().enumerate() {
            if !keep.get(ix).copied().unwrap_or(true) {
                tab.shell = true;
            }
        }
        lay_out(placed)
    };
    (laid, Seen { known, now, hidden, cards })
}

impl Workspace {
    /// What the card of the tab at `ix` is of, for the view: its project (the folder it is grouped under, the way `card_project` names it), the Computer this window is of, and the agent
    /// that names the card (`naming_pane`).
    pub(in crate::workspace) fn card_facts(&self, ix: usize, agents: &[rail::Agent], cx: &gpui_kit::App) -> Facts {
        let Some(tab) = self.tabs.get(ix) else {
            return Facts::default();
        };
        let project = self.tab_group(tab).map(|root| root.to_string_lossy().to_string()).or_else(|| self.card_project(ix, cx));
        let agent = self.card_agent(self.naming_pane(tab), agents).map(|agent| agent.name.clone()).filter(|name| !name.trim().is_empty());
        Facts { project, computer: self.card_host(), agent }
    }
}

#[cfg(test)]
#[path = "view_filter_tests.rs"]
mod tests;
