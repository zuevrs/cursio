//! What closing a tab or a pane does to what runs in it, as one table.
//!
//! A TAB is a place on the screen, a SESSION is the conversation of an agent (it stays in Past sessions), a PROGRAM is something that runs. Closing is of the tab only. Where nothing
//! runs in it, it closes at once and says nothing. Where something runs (an agent that works or waits for an answer, a program in front of a shell, a command that an agent left going)
//! it asks once, with `Stop and close`, `Close and keep running` (only where the session server can keep it) and `Cancel`; the person may say not to ask again, and the close then goes the way
//! the safe answer goes and says what became of what ran.
//!
//! This file knows no window and no words: the facts come in (`Work`, `Way`) and the plan comes out (`Plan`). `close_words.rs` says it, so that the tip of the cross, the card, the line
//! at the foot and the line of the pane's menu are made from one table and cannot say two things. It uses nothing of the crate, so that the table is tried on its own.

/// What runs in what is closed, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Work {
    /// Agents that work or wait for an answer, and the agents that the closed panes started that do.
    pub agents: Vec<String>,
    /// Programs that run in front of a shell in a Terminal (a build, a server, an editor, an agent's own screen).
    pub programs: Vec<String>,
    /// Commands that the agent of a Thread left running.
    pub left: Vec<String>,
}

impl Work {
    /// Whether anything runs.
    pub fn any(&self) -> bool {
        self.count() > 0
    }

    /// How many things run.
    pub fn count(&self) -> usize {
        self.agents.len() + self.programs.len() + self.left.len()
    }

    /// What runs, by name, in the order that it is said: the agents, then the programs, then what an agent left. A name that stands twice (two builds of `cargo`) is said once.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for name in self.agents.iter().chain(&self.programs).chain(&self.left).map(String::as_str) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// What runs in `other` as well: the work of several tabs that are closed together.
    pub fn absorb(&mut self, other: Work) {
        self.agents.extend(other.agents);
        self.programs.extend(other.programs);
        self.left.extend(other.left);
    }
}

/// How the close is made and what the window can do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Way {
    /// A whole tab is closed: it can be kept. Else one pane of a split is, which never is.
    pub whole_tab: bool,
    /// For how long the session server keeps the programs of a tab that is closed: none where it cannot (a server that does not read the request, the person's `0`, a pane that ended, a
    /// Browser) or where the tab is not what is closed.
    pub keep_secs: Option<u32>,
    /// Whether closing asks where something runs (`Ask before closing`).
    pub asks: bool,
}

/// What a press of a close does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plan {
    /// Nothing runs: it closes at once and says nothing.
    Plain,
    /// Something runs and the person is asked. `keep` is for how long `Close and keep running` keeps it, where it is offered.
    Ask { keep: Option<u32> },
    /// Something runs and the person said not to ask: it goes the way the safe answer goes, and the line at the foot says which.
    Quiet(Quiet),
}

/// What becomes of what runs when it is not asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quiet {
    /// It goes on in the session server for this many seconds, with no window.
    Keeps(u32),
    /// It ends with the pane.
    Stops,
}

/// The plan for a close that touches `work`, made as `way` says.
pub(super) fn plan(work: &Work, way: Way) -> Plan {
    if !work.any() {
        return Plan::Plain;
    }
    let keep = way.keep_secs.filter(|_| way.whole_tab);
    if way.asks {
        Plan::Ask { keep }
    } else {
        Plan::Quiet(keep.map_or(Quiet::Stops, Quiet::Keeps))
    }
}

/// The answers of the card, in the order of its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reply {
    Cancel,
    /// Ends what runs now and closes.
    Stop,
    /// Closes and lets it go on for this many seconds.
    Keep(u32),
}

/// The answers a card for a plan offers: `Cancel` and `Stop and close` always, and `Close and keep running` only where the plan has a time for it.
pub(super) fn replies(keep: Option<u32>) -> Vec<Reply> {
    let mut all = vec![Reply::Cancel, Reply::Stop];
    all.extend(keep.map(Reply::Keep));
    all
}

/// The answer that Return gives: the one that loses nothing. Keeping where it is offered, else `Cancel`.
pub(super) fn safe(keep: Option<u32>) -> Reply {
    keep.map_or(Reply::Cancel, Reply::Keep)
}

/// The answer that the same press of the cross gives once the card could be read: it is the yes, and it closes the way that loses the least, which is keeping where it is offered and
/// else the stop (as the second press of the close has always ended what ran in a tab that could not be kept).
pub(super) fn confirmed(keep: Option<u32>) -> Reply {
    keep.map_or(Reply::Stop, Reply::Keep)
}

/// A length of time as it is said: whole seconds under two minutes, whole minutes under two hours, else hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Span {
    Seconds(u32),
    Minutes(u32),
    Hours(u32),
}

/// The words' unit and count for `secs`.
pub(super) fn span(secs: u32) -> Span {
    match secs {
        0..=119 => Span::Seconds(secs.max(1)),
        120..=7199 => Span::Minutes((secs + 30) / 60),
        _ => Span::Hours((secs + 1800) / 3600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(agents: &[&str], programs: &[&str], left: &[&str]) -> Work {
        let own = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        Work { agents: own(agents), programs: own(programs), left: own(left) }
    }

    /// The shapes of what a tab can hold, as a person meets them: each is a stand-in for a real tab (an idle Thread, a Thread that works, a build in a Terminal and so on).
    fn shapes() -> Vec<(&'static str, Work, bool)> {
        vec![
            ("an idle Thread", work(&[], &[], &[]), false),
            ("a Terminal at its prompt", work(&[], &[], &[]), false),
            ("an agent at work or waiting for an answer", work(&["Claude"], &[], &[]), true),
            ("two agents", work(&["Claude", "Codex"], &[], &[]), true),
            ("a build in a Terminal", work(&[], &["cargo"], &[]), true),
            ("an idle Thread that left a dev server", work(&[], &[], &["npm run dev"]), true),
            ("an agent at work that left two commands", work(&["Claude"], &[], &["a", "b"]), true),
        ]
    }

    #[test]
    fn what_runs_is_counted_and_named_in_the_order_it_is_read() {
        let all = work(&["Claude"], &["cargo"], &["npm run dev"]);
        assert_eq!((all.any(), all.count()), (true, 3));
        assert_eq!(all.names(), ["Claude", "cargo", "npm run dev"], "agents, then programs, then what an agent left");
        let twice = work(&[], &["cargo", "cargo", "vim"], &[]);
        assert_eq!((twice.count(), twice.names()), (3, vec!["cargo", "vim"]), "a name that stands twice is said once, and both still run");
        assert!(!Work::default().any(), "nothing runs in an empty tab");
        assert_eq!(Work::default().names(), Vec::<&str>::new());
    }

    #[test]
    fn the_work_of_tabs_that_close_together_is_one_work() {
        let mut all = work(&["Claude"], &[], &[]);
        all.absorb(work(&[], &["cargo"], &["npm run dev"]));
        all.absorb(Work::default());
        assert_eq!((all.count(), all.names()), (3, vec!["Claude", "cargo", "npm run dev"]));
    }

    #[test]
    fn nothing_that_runs_closes_at_once_whatever_else_is_true() {
        for (shape, work, runs) in shapes() {
            for whole_tab in [true, false] {
                for keep_secs in [None, Some(600)] {
                    for asks in [true, false] {
                        let got = plan(&work, Way { whole_tab, keep_secs, asks });
                        assert_eq!(got == Plan::Plain, !runs, "{shape}: whole {whole_tab}, keep {keep_secs:?}, asks {asks}: {got:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn work_that_runs_asks_and_offers_keeping_only_for_a_whole_tab_that_the_server_can_keep() {
        for (shape, work, runs) in shapes() {
            if !runs {
                continue;
            }
            let ask = |whole_tab, keep_secs| plan(&work, Way { whole_tab, keep_secs, asks: true });
            assert_eq!(ask(true, Some(600)), Plan::Ask { keep: Some(600) }, "{shape}: a tab that can be kept offers it");
            assert_eq!(ask(true, None), Plan::Ask { keep: None }, "{shape}: a tab that cannot be kept (the server, the setting, a pane that ended) offers stopping only");
            assert_eq!(ask(false, Some(600)), Plan::Ask { keep: None }, "{shape}: a pane of a split is never kept");
            assert_eq!(ask(false, None), Plan::Ask { keep: None }, "{shape}: and neither is it where nothing can be");
        }
    }

    #[test]
    fn work_that_runs_with_no_ask_goes_the_way_the_safe_answer_goes() {
        for (shape, work, runs) in shapes() {
            if !runs {
                continue;
            }
            let quiet = |whole_tab, keep_secs| plan(&work, Way { whole_tab, keep_secs, asks: false });
            assert_eq!(quiet(true, Some(600)), Plan::Quiet(Quiet::Keeps(600)), "{shape}: kept");
            assert_eq!(quiet(true, Some(90)), Plan::Quiet(Quiet::Keeps(90)), "{shape}: for as long as the setting says");
            assert_eq!(quiet(true, None), Plan::Quiet(Quiet::Stops), "{shape}: ended where it cannot be kept");
            assert_eq!(quiet(false, Some(600)), Plan::Quiet(Quiet::Stops), "{shape}: a pane of a split ends");
        }
    }

    #[test]
    fn the_card_offers_cancel_and_stop_always_and_keeping_where_there_is_a_time_for_it() {
        assert_eq!(replies(None), [Reply::Cancel, Reply::Stop]);
        assert_eq!(replies(Some(600)), [Reply::Cancel, Reply::Stop, Reply::Keep(600)], "the main answer is last, as the foot of a card has it");
    }

    #[test]
    fn return_is_the_answer_that_loses_nothing() {
        assert_eq!(safe(Some(600)), Reply::Keep(600), "keeping where it is offered");
        assert_eq!(safe(None), Reply::Cancel, "else the card goes and nothing is closed: Return never ends what runs");
        for keep in [None, Some(30), Some(600)] {
            assert_ne!(safe(keep), Reply::Stop);
            assert!(replies(keep).contains(&safe(keep)), "the safe answer is one of the buttons");
        }
    }

    #[test]
    fn the_same_press_again_is_the_yes_that_loses_the_least() {
        assert_eq!(confirmed(Some(600)), Reply::Keep(600));
        assert_eq!(confirmed(None), Reply::Stop, "where nothing can be kept, the yes is the stop");
        for keep in [None, Some(30), Some(600)] {
            assert_ne!(confirmed(keep), Reply::Cancel, "a yes is never the answer that closes nothing");
            assert!(replies(keep).contains(&confirmed(keep)), "the yes is one of the buttons");
        }
    }

    #[test]
    fn a_time_is_said_in_the_unit_a_person_counts_it_in() {
        let said = [(1, Span::Seconds(1)), (30, Span::Seconds(30)), (119, Span::Seconds(119)), (120, Span::Minutes(2)), (600, Span::Minutes(10)), (3600, Span::Minutes(60)), (7199, Span::Minutes(120)), (7200, Span::Hours(2)), (86_400, Span::Hours(24))];
        for (secs, want) in said {
            assert_eq!(span(secs), want, "{secs} s");
        }
        assert_eq!(span(0), Span::Seconds(1), "a time of nothing is not said as nothing");
    }
}
