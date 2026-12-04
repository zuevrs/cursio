//! The agents that the form of an Automation offers as chips above the word it takes (build140, t2). An Automation types its agent word into a
//! pane's shell as it stands (`scheduler::job_for`), so the word can be anything, and a person who does not know what to type is shown the
//! agents that are here: the same list as the `+` menu has (`catalogue::picking_order`, the same words for how each stands), and for each the
//! program that a card says starts it. What is typed stays the way in for everything else.

use crate::catalogue::{self, Entry, State};

/// One agent that is here, as a chip of the form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AgentChip {
    /// What a press writes into the field of the agent: the program that starts the agent in its own screen, as its card says.
    pub(super) word: &'static str,
    /// What the catalogue calls it, as the `+` menu does.
    pub(super) name: String,
    /// Where it stands, in the word of the `+` menu (`State::short_word`).
    pub(super) state: &'static str,
}

/// The chips, in the order of the `+` menu: the agent that a new Thread starts with first where it is here, then the ones that are ready, those that
/// wait for a sign-in and those that are only found. An agent that is not here is no chip, and neither is one that no card names (a program of
/// your own that speaks ACP has no word that is an agent's: it is a command, and the form says so under the field). Two entries of one card are
/// one chip, because a press writes the card's program and not the entry's: the catalogue's own entry stands for them where there is one (an
/// agent of your own that is called `Codex (work)` does not give its name to the word `codex`), and the first of them where there is none.
pub(super) fn chips(entries: &[Entry], named: Option<&str>, state_of: &dyn Fn(&Entry) -> State) -> Vec<AgentChip> {
    // Each chip with whether the entry it was made of is the person's own.
    let mut list: Vec<(AgentChip, bool)> = Vec::new();
    for (entry, state, _) in catalogue::picking_order(entries, named, state_of) {
        // Cursor Agent and Grok are one program where Grok Build's updater has run (`catalogue::is_folded`): one chip for it.
        if catalogue::is_folded(entry) {
            continue;
        }
        let Some(card) = crate::vendors::by_name(&entry.name) else { continue };
        let word = card.spec().tui_binary;
        let chip = AgentChip { word, name: entry.name.clone(), state: state.short_word() };
        match list.iter_mut().find(|(held, _)| held.word == word) {
            Some(held) if held.1 && !entry.own => *held = (chip, false),
            Some(_) => {}
            None => list.push((chip, entry.own)),
        }
    }
    list.into_iter().map(|(chip, _)| chip).collect()
}

/// Whether what is typed in the start line names the agent whose program is `word`: the same card, however it is spelled.
pub(super) fn names(typed: &str, word: &str) -> bool {
    crate::vendors::by_name(typed).is_some_and(|card| card.spec().tui_binary == word)
}

/// Whether what is typed names the agent of the chip: the same card, however it is spelled.
pub(super) fn is_chosen(typed: &str, chip: &AgentChip) -> bool {
    names(typed, chip.word)
}

/// Whether `word` is exactly the program that a card says starts its agent (`claude`, `codex`): what a chip chooses, as against a start line with flags or
/// a name of a card that is spelled another way.
pub(super) fn is_a_binary(word: &str) -> bool {
    !word.is_empty() && names(word, word)
}
