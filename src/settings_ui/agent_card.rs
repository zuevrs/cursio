//! The card of ONE agent in Settings, Agents: what its parts are, in the order of what a person asks about an agent (is it working, who is it signed in as, how much is left, how does it open,
//! what of Cursio is in it), and where the pages that used to hold a part now take a person. The card is drawn by `agent_page`; this file holds the two facts that are not a drawing, so that
//! they can be read and tested apart from it.
//!
//! The Accounts page and the Subscriptions page are no pages of the list any more: what they held is a part of the card of each agent (the accounts and the plan) or a setting for all the agents.
//! The three settings of the plans stand at the end of the plan part of a card that has one, and in the fold More of the page that stands before the cards only where no agent has such a part;
//! the others are in that fold. A door that took a person to one of them (a palette row, the `...` menu's line, a script that presses it) goes to the page of the agents, and to the card that holds the row.

use super::Page;
use crate::accounts::standing::Place;
use crate::accounts::tried::Skip;
use crate::welcome::stand::Stand;

/// A part of an agent's card, in the order the card draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// The head, and what is said under it about how the agent stands: what fixes a failed check, an update, a version that is known not to work.
    State,
    /// Who the agent is signed in as: the sign-in, the accounts with their bars, how the rotation goes, the door that adds one.
    Accounts,
    /// What the plan has left: the windows the agent told, and the line of what it used where it says that on its own screen.
    Plan,
    /// How it opens, a Thread or the Terminal, and how it starts: the model, the effort and the mode.
    Starts,
    /// Cursio in it: the hooks and the skill, set up or taken out.
    Cursio,
    /// What is rarely changed, behind a fold.
    More,
    /// How to get an agent that is not here.
    Get,
    /// Where its program stands and its homepage, for an agent that is not here.
    Program,
}

/// The parts of a card from the top down: for an agent that is here, in the order of the questions; for one that is not, how to get it and where it lives.
pub(super) fn order(here: bool) -> &'static [Part] {
    if here {
        &[Part::State, Part::Accounts, Part::Plan, Part::Starts, Part::Cursio, Part::More]
    } else {
        &[Part::State, Part::Get, Part::Program]
    }
}

/// Whether each account has the bars of its own windows. With two accounts or more it does, so that they can be told apart and compared; with one or none the plan part has them and an account
/// row would say the same thing again.
pub(super) fn bars_on_accounts(accounts: usize) -> bool {
    accounts >= 2
}

/// The place that the row of an account says. Where it is the only account nothing takes turns with it, so it is never next in line; and where the agent is not set to move to the next account at
/// a limit (`rotates`) nothing moves, so none is next in line either. The account in use is in use however many there are.
pub(super) fn place_shown(place: Place, accounts: usize, rotates: bool) -> Place {
    if place == Place::Next && (accounts < 2 || !rotates) {
        Place::Later
    } else {
        place
    }
}

/// Why the rotation passes an account over, where a row says it: only with two accounts or more and the rotation on, for with one there is nothing to pass and with the rotation off nothing is moved to
/// (`place_shown` says the same of who is next).
pub(super) fn skip_shown(skip: Option<Skip>, accounts: usize, rotates: bool) -> Option<Skip> {
    skip.filter(|_| accounts >= 2 && rotates)
}

/// What the plan part of an agent's card holds, from what is known of the agent's plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plan {
    /// The agent told its windows: a block with a bar for each.
    Windows,
    /// The agent is one whose plan is read, and has told nothing yet: one plain line of what stands in the way, and the sign that asks again where it can be asked.
    Words,
    /// The agent says what it used on its own screen: the word that names it and the door that starts that screen.
    OwnScreen,
    /// Nothing is known of a plan of this agent, and nothing is said.
    Nothing,
}

impl Plan {
    /// The word that the dump of the card says for it.
    pub(super) fn word(self) -> &'static str {
        match self {
            Plan::Windows => "windows",
            Plan::Words => "words",
            Plan::OwnScreen => "own-screen",
            Plan::Nothing => "none",
        }
    }
}

/// What the plan part holds: the windows where the agent told them, else the line of what stands in the way where its plan is read at all, else the door to its own screen where it says what it used
/// there, else nothing.
pub(super) fn plan_of(told: bool, read: bool, own_screen: bool) -> Plan {
    if told {
        Plan::Windows
    } else if read {
        Plan::Words
    } else if own_screen {
        Plan::OwnScreen
    } else {
        Plan::Nothing
    }
}

/// How what an agent told of its plan stands against the clock, for the plan part: `Running` while a window that it told has not reset, `Over` where it told windows and every one has reset since (nothing is
/// shown as used, for a window that begins again is not what was told, and the part says so rather than call it a plan that was never read), `Never` where it told no window at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told {
    Running,
    Over,
    Never,
}

/// `Told` from the two facts that the window knows: a window of what was told is still running (`limits::said_for` has it), and some window was told at all (`limits::shown`).
pub(super) fn told_of(running: bool, ever: bool) -> Told {
    match (running, ever) {
        (true, _) => Told::Running,
        (false, true) => Told::Over,
        (false, false) => Told::Never,
    }
}

/// The four tabs of the Agents page, in the order they are drawn. One agent stays selected across all of them: Connections is the list of the agents and what each needs; Agent is the page of the
/// selected one (its accounts, its limits, how it starts, its door to Customize); Thread is what holds for the Threads of every agent; Workers is what agents may start and do, for all of them and for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Connections,
    Agent,
    Thread,
    Workers,
}

impl Tab {
    pub(super) const ALL: [Tab; 4] = [Tab::Connections, Tab::Agent, Tab::Thread, Tab::Workers];

    /// The word that names the tab to a script (`agents-tab-WORD`) and to the dump of the page.
    pub(super) fn word(self) -> &'static str {
        match self {
            Tab::Connections => "connections",
            Tab::Agent => "agent",
            Tab::Thread => "thread",
            Tab::Workers => "workers",
        }
    }

    /// What the tab says on its label.
    pub(super) fn title(self) -> &'static str {
        match self {
            Tab::Connections => tr!("Connections"),
            Tab::Agent => tr!("Agent settings"),
            Tab::Thread => tr!("Thread"),
            Tab::Workers => tr!("Workers & access"),
        }
    }
}

/// How an agent stands as the tab of Connections counts it: the words of `Stand`, and a press that is at work, folded into the answers a person asks of a list of agents. Can it be used, does it want
/// a sign-in, is it broken, does nobody know yet, is Cursio looking, is it not here at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Connection {
    /// It said that it is signed in, or its files do, or none is needed.
    Connected,
    /// It is here and has to be signed in first.
    NeedsSignIn,
    /// It is here and cannot be used as it is: Cursio is not set up for it, the last check could not talk to it, or its version is known not to work.
    NeedsRepair,
    /// It is here and nothing says whether it is signed in: its card has no command that tells it. That is no fault, and it is not the same as `Connected`.
    Unconfirmed,
    /// Something is on its way: a press is at work on it, or its program was seen and has not run yet.
    Looking,
    /// It is not on this computer.
    Missing,
}

impl Connection {
    pub(super) const ALL: [Connection; 6] =
        [Connection::Connected, Connection::NeedsSignIn, Connection::NeedsRepair, Connection::Unconfirmed, Connection::Looking, Connection::Missing];

    /// The word that names the count to a script (`agents-count-WORD`) and to the dump of the page.
    pub(super) fn word(self) -> &'static str {
        match self {
            Connection::Connected => "ready",
            Connection::NeedsSignIn => "sign-in",
            Connection::NeedsRepair => "repair",
            Connection::Unconfirmed => "unconfirmed",
            Connection::Looking => "looking",
            Connection::Missing => "missing",
        }
    }

    /// What the count says over its number. The words that `Stand` has are used where they say the same thing.
    pub(super) fn title(self) -> &'static str {
        match self {
            Connection::Connected => tr!("Ready"),
            Connection::NeedsSignIn => tr!("Needs sign-in"),
            Connection::NeedsRepair => tr!("Needs repair"),
            Connection::Unconfirmed => tr!("Sign-in unknown"),
            Connection::Looking => tr!("Checking"),
            Connection::Missing => tr!("Not installed"),
        }
    }
}

/// How an agent that stands this way, with or without a press at work on it, is counted. A press that is at work says its own word on the line and the agent is being looked at, whatever it stood as.
pub(super) fn connection_of(stand: Stand, working: bool) -> Connection {
    if working {
        return Connection::Looking;
    }
    match stand {
        Stand::Ready => Connection::Connected,
        Stand::SignIn => Connection::NeedsSignIn,
        Stand::OneStep | Stand::Failed | Stand::Update => Connection::NeedsRepair,
        Stand::Found => Connection::Unconfirmed,
        Stand::Seen => Connection::Looking,
        Stand::NotInstalled => Connection::Missing,
    }
}

/// Keep unknown and busy agents out of Ready. An available update also needs a decision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Filter {
    #[default]
    All,
    Ready,
    Action,
}

impl Filter {
    pub(super) const ALL: [Self; 3] = [Self::All, Self::Ready, Self::Action];

    pub(super) fn includes(self, connection: Connection) -> bool {
        match self {
            Self::All => true,
            Self::Ready => connection == Connection::Connected,
            Self::Action => connection != Connection::Connected && connection != Connection::Looking,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::All => tr!("All"),
            Self::Ready => tr!("Ready"),
            Self::Action => tr!("Action needed"),
        }
    }
}

/// How many agents stand each way, in the order of `Connection::ALL`.
pub(super) fn counted(each: impl IntoIterator<Item = Connection>) -> [usize; 6] {
    let mut counts = [0; 6];
    for one in each {
        if let Some(at) = Connection::ALL.iter().position(|kind| *kind == one) {
            counts[at] += 1;
        }
    }
    counts
}

/// How much of the list can be trusted as it stands: the look at this computer (what is installed, who is signed in, which programs run) is under way, was made a short while ago, was made so
/// long ago that it may be out of date, or was never made. The line under the list says it once, so that a person who sees `Ready` knows how old the word is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Under,
    Fresh(u64),
    Stale(u64),
    Never,
}

/// How long after a look the page says that it may be out of date, in seconds. The page looks again whenever it is shown and the window comes back to the front, so an age this long means the window has been
/// left alone with the page open.
pub(super) const STALE_AFTER: u64 = 10 * 60;

/// What is known of the look: whether one is under way (it wins: the words that are shown are about to change), and how many seconds ago the last one began, where one did.
pub(super) fn look_of(under_way: bool, began_ago: Option<u64>) -> Look {
    match (under_way, began_ago) {
        (true, _) => Look::Under,
        (false, None) => Look::Never,
        (false, Some(secs)) if secs >= STALE_AFTER => Look::Stale(secs),
        (false, Some(secs)) => Look::Fresh(secs),
    }
}

/// The page that a door of an old page opens now: the Accounts page and the Subscriptions page are the page of the agents, and any other page is itself.
pub(super) fn landing(page: Page) -> Page {
    match page {
        Page::Accounts | Page::Subscriptions => Page::Agents,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_keep_checks_in_all_and_separate_ready_from_action() {
        for state in Connection::ALL {
            assert!(Filter::All.includes(state));
            assert_eq!(Filter::Ready.includes(state), state == Connection::Connected);
            assert_eq!(Filter::Action.includes(state), matches!(state,
                Connection::NeedsSignIn | Connection::NeedsRepair | Connection::Missing | Connection::Unconfirmed));
        }
    }

    #[test]
    fn the_questions_come_in_the_order_a_person_asks_them() {
        let parts = order(true);
        let at = |part: Part| parts.iter().position(|one| *one == part).unwrap();
        assert_eq!(parts.first(), Some(&Part::State), "how the agent stands comes first");
        assert!(at(Part::Accounts) < at(Part::Plan), "who it is signed in as, then what the plan has left");
        assert!(at(Part::Plan) < at(Part::Starts), "the plan before how it opens and starts");
        assert!(at(Part::Starts) < at(Part::Cursio), "how it opens before what of Cursio is in it");
        assert_eq!(parts.last(), Some(&Part::More), "what is rarely changed is last");
    }

    #[test]
    fn an_agent_that_is_not_here_has_only_how_to_get_it() {
        let parts = order(false);
        assert_eq!(parts, [Part::State, Part::Get, Part::Program]);
        assert!(!parts.contains(&Part::Accounts) && !parts.contains(&Part::Plan), "nothing to sign in to or to read of a plan");
    }

    #[test]
    fn the_bars_stand_on_the_accounts_only_where_there_are_two_or_more() {
        assert!(!bars_on_accounts(0));
        assert!(!bars_on_accounts(1));
        assert!(bars_on_accounts(2));
        assert!(bars_on_accounts(5));
    }

    #[test]
    fn what_was_told_is_over_when_every_window_has_reset_and_never_when_none_was_told() {
        assert_eq!(told_of(true, true), Told::Running);
        assert_eq!(told_of(false, true), Told::Over, "windows were told and have reset since");
        assert_eq!(told_of(false, false), Told::Never);
        assert_eq!(told_of(true, false), Told::Running, "a window that runs was told");
    }

    // Mended to the new fact (the switch of the rotation decides): with the rotation off no account is next in line, because nothing moves at a limit.
    #[test]
    fn a_lone_account_or_a_rotation_that_is_off_has_nobody_next_in_line() {
        assert_eq!(place_shown(Place::Next, 1, true), Place::Later);
        assert_eq!(place_shown(Place::Next, 0, true), Place::Later);
        assert_eq!(place_shown(Place::Next, 2, true), Place::Next, "with two and the rotation on there is a next one");
        assert_eq!(place_shown(Place::Next, 2, false), Place::Later, "with the rotation off nothing moves, so nobody is next");
        assert_eq!(place_shown(Place::InUse, 1, false), Place::InUse, "the account in use is in use");
        assert_eq!(place_shown(Place::Later, 3, true), Place::Later);
    }

    #[test]
    fn nothing_is_passed_over_by_a_rotation_that_is_off_or_among_fewer_than_two_accounts() {
        let out = Some(Skip::Out { reset_at: Some(10) });
        assert_eq!(skip_shown(out, 2, true), out);
        assert_eq!(skip_shown(Some(Skip::Close), 3, true), Some(Skip::Close));
        assert_eq!(skip_shown(out, 2, false), None, "with the rotation off nothing moves, so nothing is passed over");
        assert_eq!(skip_shown(out, 1, true), None, "a lone account has nothing to be passed over for");
        assert_eq!(skip_shown(None, 4, true), None);
    }

    #[test]
    fn the_plan_part_holds_the_most_that_is_known() {
        assert_eq!(plan_of(true, true, false), Plan::Windows, "told windows win over everything");
        assert_eq!(plan_of(false, true, true), Plan::Words, "an agent whose plan is read says what stands in the way, not its own screen");
        assert_eq!(plan_of(false, false, true), Plan::OwnScreen);
        assert_eq!(plan_of(false, false, false), Plan::Nothing);
    }

    /// The tab that a key of the row of tabs goes to from `from`, as the row's handler asks it of the one rule of the arrows (`keys::choice_key`).
    fn walked(from: Tab, key: &str, held: bool) -> Option<Tab> {
        let at = Tab::ALL.iter().position(|tab| *tab == from)?;
        crate::settings_ui::keys::choice_key(key, at, Tab::ALL.len(), held).and_then(|to| Tab::ALL.get(to).copied())
    }

    #[test]
    fn the_four_tabs_keep_their_order_and_the_arrows_walk_round_them() {
        assert_eq!(Tab::ALL.map(Tab::word), ["connections", "agent", "thread", "workers"]);
        assert_eq!(Tab::default(), Tab::Connections, "the page opens on the list of the agents");
        assert_eq!(walked(Tab::Connections, "right", false), Some(Tab::Agent));
        assert_eq!(walked(Tab::Agent, "left", false), Some(Tab::Connections));
        assert_eq!(walked(Tab::Workers, "right", false), Some(Tab::Connections), "the arrows go round");
        assert_eq!(walked(Tab::Connections, "left", false), Some(Tab::Workers));
        assert_eq!(walked(Tab::Workers, "right", true), Some(Tab::Workers), "a key that is held stops at the end, and does not go round");
        assert_eq!(walked(Tab::Thread, "home", false), Some(Tab::Connections));
        assert_eq!(walked(Tab::Thread, "end", false), Some(Tab::Workers));
        assert_eq!(walked(Tab::Thread, "a", false), None, "a letter is not the row's key");
    }

    #[test]
    fn every_way_an_agent_stands_is_counted_in_one_place_and_a_press_at_work_is_looking() {
        let cases = [
            (Stand::Ready, Connection::Connected),
            (Stand::SignIn, Connection::NeedsSignIn),
            (Stand::OneStep, Connection::NeedsRepair),
            (Stand::Failed, Connection::NeedsRepair),
            (Stand::Update, Connection::NeedsRepair),
            (Stand::Found, Connection::Unconfirmed),
            (Stand::Seen, Connection::Looking),
            (Stand::NotInstalled, Connection::Missing),
        ];
        for (stand, counted_as) in cases {
            assert_eq!(connection_of(stand, false), counted_as, "{stand:?}");
            assert_eq!(connection_of(stand, true), Connection::Looking, "{stand:?} with a press at work on it");
        }
        // An agent that is not confirmed is not ready: nothing says that it is signed in.
        assert_ne!(connection_of(Stand::Found, false), connection_of(Stand::Ready, false));
    }

    #[test]
    fn the_counts_add_up_to_the_agents_and_follow_the_order_of_the_kinds() {
        let counts = counted([Connection::Connected, Connection::Missing, Connection::Connected, Connection::NeedsSignIn, Connection::Looking]);
        assert_eq!(counts, [2, 1, 0, 0, 1, 1]);
        assert_eq!(counts.iter().sum::<usize>(), 5);
        assert_eq!(counted([]), [0; 6]);
        assert_eq!(Connection::ALL.map(Connection::word), ["ready", "sign-in", "repair", "unconfirmed", "looking", "missing"]);
    }

    #[test]
    fn the_look_at_the_computer_is_under_way_fresh_stale_or_never_made() {
        assert_eq!(look_of(true, Some(5)), Look::Under, "a look that is under way is what the words are about to change to");
        assert_eq!(look_of(true, None), Look::Under);
        assert_eq!(look_of(false, None), Look::Never);
        assert_eq!(look_of(false, Some(0)), Look::Fresh(0));
        assert_eq!(look_of(false, Some(STALE_AFTER - 1)), Look::Fresh(STALE_AFTER - 1));
        assert_eq!(look_of(false, Some(STALE_AFTER)), Look::Stale(STALE_AFTER), "ten minutes is where the page stops vouching for it");
    }

    #[test]
    fn the_two_old_pages_land_on_the_page_of_the_agents_and_no_other_page_moves() {
        assert_eq!(landing(Page::Accounts), Page::Agents);
        assert_eq!(landing(Page::Subscriptions), Page::Agents);
        for page in Page::ALL.into_iter().filter(|page| !matches!(page, Page::Accounts | Page::Subscriptions)) {
            assert_eq!(landing(page), page);
        }
    }
}
