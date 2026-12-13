//! What the window says of closing: what runs in the tab or the pane that is closed, and the words made from it (the second line of the cross's tip, the note on the line of a menu, the line
//! at the foot after a close that asked nothing). The table that decides what closing does is `close_rule.rs`; this file reads the window for its facts and puts its answer into words, so
//! that the tip, the card and the line at the foot are made from one table and cannot say two things.
//!
//! A tab is a place on the screen, a session is the conversation of an agent (it stays in Past sessions), a program is something that runs. Closing ends the tab and nothing else; what
//! runs in it is stopped, or kept for a while by the session server, and the words say which for THAT tab before the press.

use super::close_ask::Stand;
use super::close_rule::{self, Plan, Quiet, Way, Work};
use super::tab_ops::Busy;
use super::*;

/// `cargo`, `cargo and npm`, `cargo and 2 more`: what runs, by name, as a sentence says it.
pub(super) fn named(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first, second] => tr_f!("{first} and {second}", first = *first, second = *second),
        [first, rest @ ..] => tr_f!("{first} and {n} more", first = *first, n = rest.len()),
    }
}

/// How long the server keeps what runs, as a sentence says it: `for 10m`, a length written the way the whole window writes one (`elapsed`).
pub(super) fn span_words(secs: u32) -> String {
    tr_f!("for {span}", span = crate::elapsed::span(secs))
}

/// What runs, by name, and how many names there are (the number that a verb agrees with).
fn who(work: &Work) -> (String, usize) {
    let names = work.names();
    (named(&names), names.len())
}

/// The first of what runs in the order the card reads it (what waits for the person, then what works, then a program, then what an agent left), how it stands, and how many other names
/// there are.
fn lead(work: &Work) -> Option<(&str, Stand, usize)> {
    let waiting = work.waiting.iter().map(|name| (name.as_str(), Stand::Waiting));
    let working = work.agents.iter().filter(|name| !work.waiting.contains(name)).map(|name| (name.as_str(), Stand::Working));
    let programs = work.programs.iter().map(|name| (name.as_str(), Stand::Program));
    let left = work.left.iter().map(|name| (name.as_str(), Stand::Left));
    let mut seen: Vec<&str> = Vec::new();
    let mut first = None;
    for (name, stand) in waiting.chain(working).chain(programs).chain(left) {
        if !seen.contains(&name) {
            seen.push(name);
            first = first.or(Some((name, stand)));
        }
    }
    first.map(|(name, stand)| (name, stand, seen.len() - 1))
}

/// `Asks first: Claude Code is still working`: closing asks, and says of what in the words of the card's row for it (`Stand::words`), so that the tip and the card cannot say two things.
fn asks_line(work: &Work) -> Option<String> {
    let (name, stand, more) = lead(work)?;
    let what = format!("{name} {}", stand.words());
    let what = if more == 0 { what } else { format!("{what} {}", tr_n!(more, "and {n} more", "and {n} more")) };
    Some(tr_f!("Asks first: {what}", what = what))
}

/// `cargo keeps running for 10 minutes`: the tab closes and the session server lets its programs go on for a while.
fn keeps_line(work: &Work, secs: u32) -> String {
    let (names, count) = who(work);
    tr_n!(count, "{names} keeps running {span}", "{names} keep running {span}", names = names, span = span_words(secs))
}

/// `Stops cargo`: what runs ends with the tab.
fn stops_line(work: &Work) -> String {
    tr_f!("Stops {names}", names = who(work).0)
}

/// The second line of the tip of the cross of a tab: what pressing it does to what runs in the tab, and, where nothing runs, that the session of its agent stays in Past sessions (`agents`
/// is how many of the tab's panes run an agent).
pub(super) fn tip(work: &Work, plan: Plan, agents: usize) -> Option<String> {
    match plan {
        Plan::Plain => super::tab_select::cross_hint(agents).map(str::to_string),
        Plan::Ask { .. } => asks_line(work),
        Plan::Quiet(Quiet::Keeps(secs)) => Some(keeps_line(work, secs)),
        Plan::Quiet(Quiet::Stops) => Some(stops_line(work)),
    }
}

/// The word or two at the end of a line of a menu that closes (`Close pane`, `Close tab`), where something runs: what the press does. None where nothing runs, and the line has what it had.
pub(super) fn note(plan: Plan) -> Option<&'static str> {
    match plan {
        Plan::Plain => None,
        Plan::Ask { .. } => Some(tr!("asks first")),
        Plan::Quiet(Quiet::Keeps(_)) => Some(tr!("keeps it running")),
        Plan::Quiet(Quiet::Stops) => Some(tr!("stops it")),
    }
}

/// What a close that asked nothing says after it was made, at the foot: what ended and what goes on. `kept` is what the server keeps for `secs`, `stopped` what ended with its tab or pane.
pub(super) fn after(kept: &Work, stopped: &Work, secs: u32) -> Option<String> {
    let kept = kept.any().then(|| keeps_line(kept, secs));
    let stopped = stopped.any().then(|| tr_f!("Stopped {names}", names = who(stopped).0));
    match (stopped, kept) {
        (Some(stopped), Some(kept)) => Some(format!("{stopped}. {kept}")),
        (Some(line), None) | (None, Some(line)) => Some(line),
        (None, None) => None,
    }
}

/// What the card says under its title: where something runs, what the answers do (`keep` is for how long the server can keep it, none where it cannot); where only what was not looked at
/// is named, that is said instead. `workers` is whether it names agents that the closed pane started. `tabs` is how many tabs the question is about where it is about several (`Close other tabs`),
/// else none: the words then say `tabs` and `them`, for the card is about the lot.
pub(super) fn card_note(runs: bool, workers: bool, keep: Option<u32>, tabs: usize) -> String {
    let several = tabs > 1;
    match (runs, keep) {
        (false, _) => tr!("There is something in it that you have not looked at.").to_string(),
        (true, Some(secs)) if several => tr_f!("It can keep running {span} with the tabs closed, or stop now.", span = span_words(secs)),
        (true, Some(secs)) => tr_f!("It can keep running {span} with the tab closed, or stop now.", span = span_words(secs)),
        (true, None) if several && workers => tr!("Closing them ends what is running in them and the agents they started.").to_string(),
        (true, None) if several => tr!("Closing them ends what is running in them.").to_string(),
        (true, None) if workers => tr!("Closing it ends what is running in it and the agents it started.").to_string(),
        (true, None) => tr!("Closing it ends what is running in it.").to_string(),
    }
}

impl Workspace {
    /// What runs in `panes`, by name: the agents that work or wait for an answer, in them and in the panes that they started (closing ends a pane together with every pane it began), the
    /// programs that run in front of a shell, and the commands that the agent of a Thread left running.
    pub(super) fn work_of(&self, roster: &[rail::Agent], panes: &[PaneId], cx: &gpui_kit::App) -> Work {
        let mut work = Work::default();
        let mut started: Vec<PaneId> = panes.iter().flat_map(|&id| self.started_by(id)).filter(|id| !panes.contains(id)).collect();
        started.sort_unstable();
        started.dedup();
        for (busy, who) in self.busy_among(roster, panes, cx).into_iter().chain(self.busy_among(roster, &started, cx)) {
            if busy == Busy::Waiting {
                work.waiting.push(who.clone());
            }
            work.agents.push(who);
        }
        for id in panes {
            work.programs.extend(self.program_in(roster, *id, cx));
            work.left.extend(self.commands_left_in(*id, cx));
        }
        work
    }

    /// The commands that the agent of the Thread in `id` left running, by name.
    pub(super) fn commands_left_in(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<String> {
        let programs = self.thread_programs(id, cx).unwrap_or_default();
        programs.iter().map(|left| crate::running::label(left).unwrap_or_else(|| tr!("a command").to_string())).collect()
    }

    /// What runs in the tab at `ix`, and what closing the whole tab does with it (`roster`: the agents, as `Workspace::agents` has them).
    pub(super) fn tab_plan(&self, roster: &[rail::Agent], ix: usize, cx: &gpui_kit::App) -> (Work, Plan) {
        let Some(tab) = self.tabs.get(ix) else { return (Work::default(), Plan::Plain) };
        let work = self.work_of(roster, &self.float.panes(tab), cx);
        let way = Way { whole_tab: true, keep_secs: self.keep_secs_of(ix, cx), asks: self.config.ask_before_close_running };
        let plan = close_rule::plan(&work, way);
        (work, plan)
    }

    /// What runs in the pane `id`, and what closing that pane does with it: the tab goes with a pane that is all its tab has, and is then closed as a tab is.
    pub(super) fn pane_plan(&self, roster: &[rail::Agent], id: PaneId, cx: &gpui_kit::App) -> (Work, Plan) {
        let Some(ix) = self.tab_of_pane(id) else { return (Work::default(), Plan::Plain) };
        if self.tabs.get(ix).is_some_and(|tab| self.float.panes(tab).len() == 1) {
            return self.tab_plan(roster, ix, cx);
        }
        let work = self.work_of(roster, &[id], cx);
        let plan = close_rule::plan(&work, Way { whole_tab: false, keep_secs: None, asks: self.config.ask_before_close_running });
        (work, plan)
    }

    /// The second line of the tip of the cross of the tab at `ix` (`tip`): `agents` is how many agents the tab holds, `roster` the agents of the window as the frame read them.
    pub(super) fn cross_tip(&self, roster: &[rail::Agent], ix: usize, agents: usize, cx: &gpui_kit::App) -> Option<String> {
        let (work, plan) = self.tab_plan(roster, ix, cx);
        tip(&work, plan, agents)
    }

    /// The note on the line `Close tab` of the menu of the tab at `ix`.
    pub(super) fn close_note_of_tab(&self, ix: usize, cx: &gpui_kit::App) -> Option<&'static str> {
        note(self.tab_plan(&self.agents(cx), ix, cx).1)
    }

    /// The note on the line `Close pane` of the menu of the pane `id`.
    pub(super) fn close_note_of_pane(&self, id: PaneId, cx: &gpui_kit::App) -> Option<&'static str> {
        note(self.pane_plan(&self.agents(cx), id, cx).1)
    }

    /// The agents of `panes` that work or wait, as closing asks about them: none where the person said not to ask (`Ask before closing`).
    pub(super) fn busy_to_ask(&self, panes: &[PaneId], cx: &gpui_kit::App) -> Vec<(Busy, String)> {
        if self.config.ask_before_close_running { self.busy_in(panes, cx) } else { Vec::new() }
    }

    /// What the agents that `panes` started that work or wait say to a close that asks: none where the person said not to ask.
    pub(super) fn busy_children_to_ask(&self, panes: &[PaneId], cx: &gpui_kit::App) -> Vec<Busy> {
        if self.config.ask_before_close_running { self.busy_children_of(panes, cx) } else { Vec::new() }
    }

    /// What a close of the tabs at `ixs` says at the foot once it was made: what the server keeps and for how long, and what ended. Said before the close, while the panes are there to be read,
    /// and shown after it. Nothing where the question before it named what runs (`asked`: the card, or the line of a close that counts what runs) or where nothing ran.
    pub(super) fn told_before_closing(&self, ixs: &[usize], asked: bool, cx: &gpui_kit::App) -> Option<String> {
        if asked {
            return None;
        }
        let (mut kept, mut stopped, mut secs) = (Work::default(), Work::default(), 0);
        let roster = self.agents(cx);
        for ix in ixs {
            let (work, plan) = self.tab_plan(&roster, *ix, cx);
            match plan {
                Plan::Quiet(Quiet::Keeps(long)) | Plan::Ask { keep: Some(long) } => {
                    kept.absorb(work);
                    secs = secs.max(long);
                }
                Plan::Quiet(Quiet::Stops) | Plan::Ask { keep: None } => stopped.absorb(work),
                Plan::Plain => {}
            }
        }
        after(&kept, &stopped, secs)
    }

    /// `told_before_closing` for the panes `panes` of a tab that stays: they end with their close, and nothing is kept.
    pub(super) fn told_before_closing_panes(&self, panes: &[PaneId], cx: &gpui_kit::App) -> Option<String> {
        if self.config.ask_before_close_running {
            return None;
        }
        after(&Work::default(), &self.work_of(&self.agents(cx), panes, cx), 0)
    }

    /// Closes the tab at `ix` as `close_tab_at` does, and says what came of what ran in it where the close asked nothing about it.
    pub(super) fn close_tab_telling(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let told = self.told_before_closing(&[ix], self.config.ask_before_close_running, cx);
        self.close_tab_at(ix, window, cx);
        if let Some(words) = told {
            self.say_here(words, false, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(agents: &[&str], programs: &[&str], left: &[&str]) -> Work {
        let own = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        Work { agents: own(agents), programs: own(programs), left: own(left), ..Work::default() }
    }

    #[test]
    fn what_runs_is_named_whole_for_one_or_two_and_counted_for_more() {
        assert_eq!(named(&[]), "");
        assert_eq!(named(&["cargo"]), "cargo");
        let two = named(&["cargo", "npm"]);
        assert!(two.contains("cargo") && two.contains("npm"), "{two}");
        let many = named(&["cargo", "npm", "vim", "make"]);
        assert!(many.contains("cargo") && many.contains('3'), "the first name and how many more: {many}");
        assert!(!many.contains("npm"), "the rest are counted, not named: {many}");
    }

    #[test]
    fn a_time_says_its_count() {
        for (secs, count) in [(30, "30"), (600, "10"), (7200, "2")] {
            let said = span_words(secs);
            assert!(said.contains(count), "{secs} s: {said}");
        }
    }

    #[test]
    fn the_tip_says_what_the_press_does_to_what_runs_and_each_way_says_it_differently() {
        let cargo = work(&[], &["cargo"], &[]);
        let lines: Vec<String> = [Plan::Ask { keep: Some(600) }, Plan::Quiet(Quiet::Keeps(600)), Plan::Quiet(Quiet::Stops)]
            .into_iter()
            .map(|plan| tip(&cargo, plan, 0).expect("work that runs has a line"))
            .collect();
        for line in &lines {
            assert!(line.contains("cargo"), "it names what runs: {line}");
        }
        assert!(lines[1].contains("10"), "what is kept says for how long: {}", lines[1]);
        assert!(lines[0] != lines[1] && lines[1] != lines[2] && lines[0] != lines[2], "asking, keeping and stopping are told apart: {lines:?}");
    }

    #[test]
    fn the_tip_says_how_a_thing_stands_in_the_words_of_the_cards_row_for_it() {
        let with = |agents: &[&str], waiting: &[&str], programs: &[&str], left: &[&str]| {
            let own = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
            Work { waiting: own(waiting), ..work(agents, programs, left) }
        };
        let ask = Plan::Ask { keep: None };
        for (shape, stand) in [
            (with(&["Claude"], &["Claude"], &[], &[]), Stand::Waiting),
            (with(&["Claude"], &[], &[], &[]), Stand::Working),
            (with(&[], &[], &["cargo"], &[]), Stand::Program),
            (with(&[], &[], &[], &["npm run dev"]), Stand::Left),
        ] {
            let line = tip(&shape, ask, 0).expect("work that runs has a line");
            assert!(line.ends_with(stand.words()), "the card says {:?} of it: {line}", stand.words());
        }
        let several = tip(&with(&["Claude", "Codex"], &["Codex"], &["cargo"], &[]), ask, 0).expect("a line");
        assert!(several.contains("Codex") && several.contains(Stand::Waiting.words()), "what waits for the person is said first: {several}");
        assert!(!several.contains("Claude") && !several.contains("cargo") && several.contains('2'), "the others are counted: {several}");
    }

    #[test]
    fn a_tab_where_nothing_runs_keeps_the_old_line_for_an_agent_and_none_for_a_shell() {
        let nothing = Work::default();
        assert!(tip(&nothing, Plan::Plain, 1).is_some(), "the session of the agent stays in Past sessions");
        assert!(tip(&nothing, Plan::Plain, 0).is_none(), "a shell leaves nothing to find again");
    }

    #[test]
    fn a_menu_line_has_a_note_only_where_something_runs_and_one_for_each_way() {
        assert!(note(Plan::Plain).is_none());
        let notes = [note(Plan::Ask { keep: None }), note(Plan::Quiet(Quiet::Keeps(60))), note(Plan::Quiet(Quiet::Stops))];
        assert!(notes.iter().all(Option::is_some));
        assert!(notes[0] != notes[1] && notes[1] != notes[2] && notes[0] != notes[2]);
    }

    #[test]
    fn the_line_after_a_close_says_what_ended_and_what_goes_on_and_nothing_where_nothing_ran() {
        let (kept, stopped) = (work(&[], &["cargo"], &[]), work(&["Claude"], &[], &[]));
        assert!(after(&Work::default(), &Work::default(), 600).is_none());
        let both = after(&kept, &stopped, 600).expect("both are said");
        assert!(both.contains("cargo") && both.contains("Claude") && both.contains("10"), "{both}");
        let only_kept = after(&kept, &Work::default(), 600).expect("kept");
        assert!(only_kept.contains("cargo") && !only_kept.contains("Claude"), "{only_kept}");
        let only_stopped = after(&Work::default(), &stopped, 0).expect("stopped");
        assert!(only_stopped.contains("Claude") && !only_stopped.contains("cargo"), "{only_stopped}");
    }

    #[test]
    fn the_card_says_what_runs_and_what_the_answers_do_apart_from_what_was_not_looked_at() {
        let looked_at = card_note(false, false, Some(600), 0);
        let kept = card_note(true, false, Some(600), 0);
        let ended = card_note(true, false, None, 0);
        let ended_with_helpers = card_note(true, true, None, 0);
        assert!(kept.contains("10"), "where it can be kept the card says for how long: {kept}");
        assert!(looked_at != kept && kept != ended && ended != ended_with_helpers && looked_at != ended, "each case has its own sentence");
        assert_eq!(card_note(false, true, None, 0), looked_at, "what was not looked at is said the same whatever else is true");
    }

    #[test]
    fn a_card_about_several_tabs_says_so_where_it_says_what_the_answers_do() {
        for (workers, keep) in [(false, Some(600)), (false, None), (true, None)] {
            let one = card_note(true, workers, keep, 1);
            let several = card_note(true, workers, keep, 4);
            assert_eq!(one, card_note(true, workers, keep, 0), "a card about one tab or one pane is the same whether it counts its tab or not");
            assert!(one != several, "a card about several tabs has the sentence of its own, for each of the answers: {one}");
        }
    }
}
