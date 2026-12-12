//! What a pill with no row in it says (`build172_customize_one_place`, C4 and C5): what the kind is, a real example of what to add, and the ONE
//! thing to do from there; or why the list is empty when that is for a reason of the person's own (no place ticked, words that match nothing,
//! an agent that has no such thing, a kind that Cursio does not read yet). It is the window's one empty place (`controls::state_block`): a
//! sentence, a line under it, a line of an example in the font of the terminal, and at most one button (the kit's rule, `controls.rs`; Cursor's
//! own empty list has two, `Add` and `Documentation`: this is a deliberate difference).

use super::*;

/// What an empty list says for a kind, in Cursio's words: the sentence, under it what the kind is, and a real example. None ends with a full stop:
/// a place that has nothing to show says it as every other does (`controls/states_look_tests.rs`).
pub(super) struct Say {
    pub title: &'static str,
    pub about: &'static str,
    /// What the form of the kind takes (a test asks `form_args`) or what a person types or writes: shown in the font of the terminal.
    pub example: &'static str,
}

pub(super) fn say(sort: Sort) -> Say {
    match sort {
        Sort::Skills => Say {
            title: tr!("Teach your agents a skill"),
            about: line_of(Sort::Skills),
            example: super::super::library_page::example_of(store::Kind::Skill),
        },
        Sort::Servers => Say {
            title: tr!("Give your agents more tools"),
            about: line_of(Sort::Servers),
            example: super::super::library_page::example_of(store::Kind::Server),
        },
        Sort::Rules => Say {
            title: tr!("Rules every session starts with"),
            about: tr!("Agents read AGENTS.md, CLAUDE.md or .cursor/rules first"),
            example: tr!("AGENTS.md in this folder"),
        },
        Sort::Commands => Say {
            title: tr!("Prompts you call with a slash"),
            about: line_of(Sort::Commands),
            example: super::super::library_page::example_of(store::Kind::Prompt),
        },
        Sort::Hooks => Say {
            title: tr!("What happens when an agent acts"),
            about: line_of(Sort::Hooks),
            example: "PreToolUse, afterFileEdit, notify",
        },
        Sort::Subagents => Say {
            title: tr!("Subagents an agent can call"),
            about: line_of(Sort::Subagents),
            example: ".claude/agents/reviewer.md",
        },
        Sort::Plugins => Say {
            title: tr!("Add-ons an agent installs for itself"),
            about: tr!("Packages of skills, commands and servers"),
            example: "claude plugin install NAME",
        },
    }
}

/// What a skill, a command, a server, a hook and a subagent each is, where it lives and who made it, in one plain line with no full stop: said over the empty list of its pill (`say`),
/// under its list (`customize_foot`) and on the tip of its row on the page of an agent. None for the two kinds that are not things to give or make here: rules and add-ons.
pub(in crate::settings_ui) fn kind_line(sort: Sort) -> Option<&'static str> {
    Some(match sort {
        Sort::Skills => tr!("A skill: a SKILL.md folder that teaches one job; in an agent's folder or the library; yours, the agent's or Cursio's"),
        Sort::Commands => tr!("A command: a saved prompt with blanks, called with a slash; in an agent's folder or the library; yours or the agent's"),
        Sort::Servers => tr!("A server: a program that gives an agent more tools; in the agent's settings or the library; yours or Cursio's"),
        Sort::Hooks => tr!("A program an agent runs when something happens in it; in the agent's settings; yours, a plugin's or Cursio's"),
        Sort::Subagents => tr!("A subagent: a helper an agent calls for one job; a file in its folder of helpers; yours or a plugin's"),
        Sort::Rules | Sort::Plugins => return None,
    })
}

/// The line of a kind that has one: the empty list of a pill says it for the five kinds.
fn line_of(sort: Sort) -> &'static str {
    kind_line(sort).unwrap_or_default()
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

/// Where each agent explains the two kinds that it keeps for itself and that Cursio has no door to: Claude Code's own pages, which most of the
/// other agents follow in what they read. (Written from memory with no network: both links are still to be followed once.)
const DOCS_SUBAGENTS: &str = "https://docs.claude.com/en/docs/claude-code/sub-agents";
const DOCS_PLUGINS: &str = "https://docs.claude.com/en/docs/claude-code/plugins";

/// What the one button of an empty list does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    /// The door of the kind (`door_of`).
    Door(Door),
    /// A page of the agents' own documentation, in the browser.
    Docs(&'static str),
}

/// The one button of an empty list: its words and what it does. The door of the kind where there is one; `Documentation` for the two kinds that
/// have none, because a place has at most one action.
pub(super) fn press_of(sort: Sort) -> Option<(&'static str, Press)> {
    match door_of(sort) {
        Some((label, door)) => Some((label, Press::Door(door))),
        None => match sort {
            Sort::Subagents => Some((tr!("Documentation"), Press::Docs(DOCS_SUBAGENTS))),
            Sort::Plugins => Some((tr!("Documentation"), Press::Docs(DOCS_PLUGINS))),
            _ => None,
        },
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

    /// Whether the list says what the kind is, with its example and its one button: it does when nothing but the lack of things is the matter
    /// (for an agent that is chosen, when it reads the kind).
    fn customize_empty_says(&self, list: &Customize, sort: Sort, query: &str) -> bool {
        match self.customize_reason(list, sort, query) {
            Reason::Plain => true,
            Reason::Agent(card) => card.customize.cell(sort).standing() == Standing::Reads,
            Reason::NoPlace | Reason::NoMatch | Reason::Unread(_) => false,
        }
    }

    /// Whether the block of an empty list carries the pill's door, so that the row over the list does not draw it too.
    pub(super) fn customize_block_has_the_door(&self, list: &Customize, sort: Sort, query: &str) -> bool {
        self.customize_empty_says(list, sort, query) && door_of(sort).is_some()
    }

    /// The agent that the list is narrowed to and the word of its own screen that manages this kind, when the list is empty and Cursio has no door of its own to put there (or does not read the kind):
    /// the empty list then ends in one link to that screen, not in an example from another agent or a page of documentation.
    pub(super) fn customize_empty_manage(&self, list: &Customize, sort: Sort, query: &str) -> Option<(&'static VendorSpec, &'static str)> {
        let Reason::Agent(card) = self.customize_reason(list, sort, query) else { return None };
        if matches!(card.customize.cell(sort), Cell::Not(_)) || (self.customize_empty_says(list, sort, query) && door_of(sort).is_some()) {
            return None;
        }
        card.own_screen.manages(sort).on_screen().map(|word| (card, word))
    }

    /// The sentence and the line under it that an empty list says: what the kind is, or why it is empty (for the dump of the page as well).
    pub(super) fn customize_empty_words(&self, list: &Customize, sort: Sort, query: &str) -> (String, String) {
        let words = say(sort);
        match &self.customize_reason(list, sort, query) {
            Reason::NoPlace => (tr!("No place is ticked").to_string(), tr!("Tick a place to see what it has").to_string()),
            Reason::NoMatch => (
                tr_f!("No {} match", things(sort)),
                tr_f!("Nothing of this kind matches: {}", query.trim()),
            ),
            Reason::Agent(card) => {
                let (title, about) = match card.customize.cell(sort) {
                    Cell::Not(why) => (format!("{}: {why}", card.display_name), String::new()),
                    Cell::Unknown => (tr_f!("Cursio does not read the {} of {} yet", things(sort), card.display_name), String::new()),
                    // An agent that reads this kind and has none of it: what the kind is, as for a person who has none at all.
                    Cell::Has(_) => (words.title.to_string(), words.about.to_string()),
                };
                // Where the agent's own screen manages the kind, the line under the sentence says what to type there, in place of what the kind is.
                match self.customize_empty_manage(list, sort, query) {
                    Some((_, word)) => (title, tr_f!("Press Return in the new tab, then type {word}", word = word)),
                    None => (title, about),
                }
            }
            Reason::Unread(line) => (line.clone(), String::new()),
            Reason::Plain => (words.title.to_string(), words.about.to_string()),
        }
    }

    /// What is said of a pill with no row in it: what the kind is and what to do about it, or why it is empty.
    pub(super) fn customize_empty(&self, list: &Customize, sort: Sort, query: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let words = say(sort);
        let says = self.customize_empty_says(list, sort, query);
        let (title, about) = self.customize_empty_words(list, sort, query);
        let spoken = if about.is_empty() { title.clone() } else { format!("{title}. {about}") };
        let mut block = controls::state_block(controls::Phase::Empty, controls::Room::Page, title, &theme).icon(icon_of(sort)).named("customize-empty");
        if !about.is_empty() {
            block = block.hint(about);
        }
        let mono = SharedString::from(self.config.font.family.clone());
        if let Some((card, _)) = self.customize_empty_manage(list, sort, query) {
            // The agent's own screen does this: the line under the sentence says what to type once the agent is up, and the one button starts it in a new tab.
            let line = card.tui_binary.to_string();
            block = block.action(
                "customize-empty-manage",
                tr!("Manage in Terminal"),
                cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::TypeInNewTab(line.clone()))),
            );
        } else if says {
            block = block.example(words.example, mono);
            if let Some((label, press)) = press_of(sort) {
                block = block.action(
                    "customize-empty-door",
                    label,
                    cx.listener(move |this, _: &ClickEvent, window, cx| this.customize_press(press, window, cx)),
                );
            }
        }
        let block = div().w_full().child(block);
        if !self.stops.reading.get() {
            return block;
        }
        // To a reader it is a status: its words are told when they have stood for half a second, and when they change. A search that is typed letter by letter is quiet at every letter but the last.
        div().w_full().child(reader::empty_status(&self.customize.quiet, block.into_any_element(), "customize-empty-status", &spoken, cx))
    }

    /// The one button of an empty list was pressed.
    fn customize_press(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        match press {
            Press::Door(door) => self.customize_door_pressed(door, window, cx),
            Press::Docs(address) => crate::links::open(address, cx),
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
