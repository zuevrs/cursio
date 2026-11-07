//! What a pill with no row in it says (`build172_customize_one_place`): what the kind is, and why the list is empty. One sentence, and a line
//! under it, as every empty place of the window says it (`controls::state_block`); a list that is empty for a reason of the person's own
//! (no place ticked, words that match nothing, an agent that has no such thing) says that reason and not what the kind is.

use super::*;

/// What an empty list says for a kind, in Cursio's words: the sentence, and under it what the kind is. Neither ends with a full stop: a place
/// that has nothing to show says it as every other does (`controls/states_look_tests.rs`).
pub(super) struct Say {
    pub title: &'static str,
    pub about: &'static str,
}

pub(super) fn say(sort: Sort) -> Say {
    match sort {
        Sort::Skills => Say {
            title: "Teach your agents a skill",
            about: "A skill is a folder with a SKILL.md. An agent reads it when the work fits it, and does not when it does not",
        },
        Sort::Servers => Say {
            title: "Give your agents more tools",
            about: "An MCP server is a program or an address that gives an agent tools: a database, a browser, a tracker. Add it once, give it to the agents that should have it",
        },
        Sort::Rules => Say {
            title: "Rules every session starts with",
            about: "The agent reads its rule file first: CLAUDE.md for Claude Code, AGENTS.md for most of the others, .cursor/rules for Cursor Agent. This page shows which agent reads which",
        },
        Sort::Commands => Say {
            title: "Prompts you call with a slash",
            about: "A command is a prompt you saved, with blanks to fill in. Call it by its name in any agent that reads commands",
        },
        Sort::Hooks => Say {
            title: "What happens when an agent acts",
            about: "Programs an agent runs when something happens in it: a turn ends, a tool is about to be used. Cursio sets up its own, which tell the rail what each agent is doing",
        },
        Sort::Subagents => Say {
            title: "Helpers an agent can call",
            about: "A subagent is a helper with its own instructions, called by the agent for one job. Each is a file in a folder that the agent reads",
        },
        Sort::Plugins => Say {
            title: "Add-ons an agent installs for itself",
            about: "A plugin is a package of skills, commands, servers and more. Each agent installs and updates its own: Cursio only lists them here",
        },
    }
}

/// The small picture over the words of an empty list.
pub(super) fn icon_of(sort: Sort) -> &'static str {
    match sort {
        Sort::Skills => assets::ZAP,
        Sort::Servers => assets::SERVER,
        Sort::Rules => assets::FILE_TEXT,
        Sort::Commands => assets::PROMPT,
        Sort::Hooks => assets::WRENCH,
        Sort::Subagents => assets::BOT,
        Sort::Plugins => assets::PLUG,
    }
}

/// Why a list is empty, as far as the page can tell.
pub(super) enum Reason {
    /// Every place is unticked: nothing can be shown.
    NoPlace,
    /// The words typed match nothing in this pill.
    NoMatch,
    /// The agent that the list is narrowed to has no such thing, or Cursio does not read it.
    Agent(&'static VendorSpec),
    /// No agent here is read for this kind, so the list is empty for want of reading.
    Unread(String),
    /// Nothing is there yet: what the kind is, for a person who has none.
    Plain,
}

impl SettingsView {
    /// Why the list of this pill is empty.
    pub(super) fn customize_reason(&self, list: &Customize, sort: Sort, query: &str) -> Reason {
        let ticks = self.customize.ticks;
        if !ticks.user && !ticks.project && !ticks.library && !ticks.built_in {
            Reason::NoPlace
        } else if !query.trim().is_empty() {
            Reason::NoMatch
        } else if let Some(card) = self.customize.filter.map(|agent| agent.spec()) {
            Reason::Agent(card)
        } else if let Some(unread) = self
            .customize_unread(list, sort)
            .filter(|_| list.here.iter().all(|agent| agent.spec().customize.cell(sort).standing() != Standing::Reads))
        {
            Reason::Unread(unread.trim_end_matches('.').to_string())
        } else {
            Reason::Plain
        }
    }

    /// Whether the block of an empty list carries the pill's door, so that the row over the list does not draw it too. Not in this version: the
    /// door stays in the row.
    pub(super) fn customize_block_has_the_door(&self, _list: &Customize, _sort: Sort, _query: &str) -> bool {
        false
    }

    /// The sentence and the line under it that an empty list says: what the kind is, or why it is empty (for the dump of the page as well).
    pub(super) fn customize_empty_words(&self, list: &Customize, sort: Sort, query: &str) -> (String, String) {
        let words = say(sort);
        match self.customize_reason(list, sort, query) {
            Reason::NoPlace => ("No place is ticked".to_string(), "Tick a place in the list of places to see what it has".to_string()),
            Reason::NoMatch => (
                format!("No {} match", things(sort)),
                format!("Nothing of this kind has these words in its name or its first line: {}", query.trim()),
            ),
            Reason::Agent(card) => match card.customize.cell(sort) {
                Cell::Not(why) => (format!("{}: {why}", card.display_name), String::new()),
                Cell::Unknown => (format!("Cursio does not read the {} of {} yet", things(sort), card.display_name), String::new()),
                Cell::Has(_) => (words.title.to_string(), words.about.to_string()),
            },
            Reason::Unread(line) => (line, String::new()),
            Reason::Plain => (words.title.to_string(), words.about.to_string()),
        }
    }

    /// What is said of a pill with no row in it: what the kind is, or why it is empty.
    pub(super) fn customize_empty(&self, list: &Customize, sort: Sort, query: &str, _cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let (title, about) = self.customize_empty_words(list, sort, query);
        let block = controls::state_block(controls::Phase::Empty, controls::Room::Page, title, &theme).icon(icon_of(sort)).named("customize-empty");
        let block = if about.is_empty() { block } else { block.hint(about) };
        div().w_full().child(block)
    }
}
