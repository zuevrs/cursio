//! The card of ONE agent in Settings, Agents: what its parts are, in the order of what a person asks about an agent (is it working, who is it signed in as, how much is left, how does it open,
//! what of Cursio is in it), and where the pages that used to hold a part now take a person. The card is drawn by `agent_page`; this file holds the two facts that are not a drawing, so that
//! they can be read and tested apart from it.
//!
//! The Accounts page and the Subscriptions page are no pages of the list any more: what they held is a part of the card of each agent (the accounts and the plan) or a setting for all the agents.
//! The three settings of the plans stand at the end of the plan part of a card that has one, and in the fold More of the page that stands before the cards only where no agent has such a part;
//! the others are in that fold. A door that took a person to one of them (a palette row, the `...` menu's line, a script that presses it) goes to the page of the agents, and to the card that holds the row.

use super::Page;
use crate::accounts::standing::Place;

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

/// The place that the row of an account says. Where it is the only account nothing takes turns with it, so it is never next in line; the account in use is in use however many there are.
pub(super) fn place_shown(place: Place, accounts: usize) -> Place {
    if place == Place::Next && accounts < 2 {
        Place::Later
    } else {
        place
    }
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
    fn a_lone_account_is_not_next_in_line_for_anything() {
        assert_eq!(place_shown(Place::Next, 1), Place::Later);
        assert_eq!(place_shown(Place::Next, 0), Place::Later);
        assert_eq!(place_shown(Place::Next, 2), Place::Next, "with two the rotation has a next one");
        assert_eq!(place_shown(Place::InUse, 1), Place::InUse, "the account in use is in use");
        assert_eq!(place_shown(Place::Later, 3), Place::Later);
    }

    #[test]
    fn the_plan_part_holds_the_most_that_is_known() {
        assert_eq!(plan_of(true, true, false), Plan::Windows, "told windows win over everything");
        assert_eq!(plan_of(false, true, true), Plan::Words, "an agent whose plan is read says what stands in the way, not its own screen");
        assert_eq!(plan_of(false, false, true), Plan::OwnScreen);
        assert_eq!(plan_of(false, false, false), Plan::Nothing);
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
