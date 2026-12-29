//! The slash words of the window's own that stand for a setting (`/plan`, `/ask`, `/mode`, `/model`) are the window's only where the agent lists what they switch. Where it lists
//! nothing for one, the word is the agent's own (where it has a command of that name) or the Thread says once, in plain words and by the agent's name, that there is no such
//! thing to switch: an agent that has no plan mode (pi has neither plan nor ask-first) is never offered one, and never left with a word that does nothing.

use super::kit::*;
use super::modes::modes_of_agent;
use crate::chat_offer::{self, Builtin, Said};
use crate::vendors::VendorId;

/// Whether the agent lists a mode, or a value of one of its options, that `word` names by its value or its own name: among its modes, and where `among_options` is said, among the
/// rows of any option of its own (Codex's collaboration mode holds its plan). An ask mode is the one that the agent calls Ask: a value `ask` that its screen calls something else (Hermes Agent's
/// edit approval, called Default, which asks before an edit) is no mode of the conversation, and the window offers no `/ask` for it (`chat_offer::ask_switch`). This line said that it was one.
fn lists(agent: VendorId, rec: &Recording, word: &str, among_options: bool) -> bool {
    let by_value = word != "ask";
    let is = |value: &str, name: &str| (by_value && value.eq_ignore_ascii_case(word)) || name.eq_ignore_ascii_case(word);
    let in_modes = modes_of_agent(agent, rec).is_some_and(|list| list.values.iter().any(|(value, name)| is(value, name)));
    in_modes || (among_options && rec.options().iter().any(|offered| offered.category != "model" && offered.values.iter().any(|(value, name)| is(value, name))))
}

/// A word of the window's own that an agent lists nothing for and whose agent has the thing on its own screen, so that the Thread says it is there, with the reason.
const ON_ITS_SCREEN: [(VendorId, &str, &str); 1] = [(VendorId::Dsh, "plan", "its Plan mode is on its screen and a Thread has no switch for it")];

#[test]
fn the_slash_words_for_plan_ask_mode_and_model_are_the_windows_where_the_agent_lists_them_and_plain_words_where_it_does_not() {
    let mut faults = Vec::new();
    let mut own_words = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let talk = thread.offer();
        let in_menu = chat_offer::builtins(&talk);
        // An agent that says the model it is on and lists no other has that one (Devin), and the window's `/model` is for it as for one that lists many.
        let has_models = rec.options().iter().any(|offered| offered.category == "model" && (!offered.values.is_empty() || !offered.current.is_empty())) || !rec.legacy_models().0.is_empty();
        let cases = [
            ("plan", Builtin::Plan, lists(shape.agent, &rec, "plan", true), "no plan mode"),
            ("ask", Builtin::Ask, lists(shape.agent, &rec, "ask", false), "no ask mode"),
            ("mode", Builtin::Mode, modes_of_agent(shape.agent, &rec).is_some(), "no mode"),
            ("model", Builtin::Model, has_models, "no model"),
        ];
        for (word, builtin, listed, plain) in cases {
            let line = format!("/{word}");
            if in_menu.contains(&builtin) != listed {
                faults.push(format!("{name}: the window's {line} is {} the menu, and the agent {} it", if listed { "not in" } else { "in" }, if listed { "lists" } else { "lists none for" }));
            }
            let has_command = thread.commands.iter().any(|command| command.name == word);
            match chat_offer::said(&talk, &[], &line) {
                Said::Own(own, _) if own == builtin => {
                    own_words += 1;
                    if !listed {
                        faults.push(format!("{name}: {line} is the window's, and the agent lists nothing for it"));
                    }
                }
                Said::Cannot(words) => {
                    // Where the agent has a mode that plans and calls it by a word of its own that `/plan` cannot switch (Droid's Spec), the Thread says where it plans and not that it has none
                    // (mended to the new fact: this line wanted `no plan mode` of every agent that lists no mode called `plan`).
                    let says_it = words.contains(plain) || (word == "plan" && words.contains(" plans in "));
                    if listed {
                        faults.push(format!("{name}: {line} is refused ({words}), and the agent lists it"));
                    } else if !says_it || !words.starts_with(name) {
                        faults.push(format!("{name}: {line} is refused in words that do not say {plain:?} by the agent's name: {words}"));
                    }
                }
                // Words for the agent: right where the agent has a command of that name, and for `/ask` where the agent has no ask mode (a word, as it always was).
                Said::Agent if has_command || (!listed && word == "ask") => {}
                // A word that the agent does not list and whose thing is on its screen: the Thread says it lives there.
                Said::Away(away) if !listed && away == word && ON_ITS_SCREEN.iter().any(|(agent, own, _)| *agent == shape.agent && *own == word) => {}
                other => faults.push(format!("{name}: {line} is {other:?}")),
            }
        }
    }
    assert!(own_words >= 20, "only {own_words} of the window's own words were said");
    no_faults(faults, "a slash word that offers what the agent lacks, or refuses what it has");
}

#[test]
fn every_command_an_agent_lists_is_a_row_of_the_slash_menu_or_is_the_windows_own_or_is_hidden_on_purpose() {
    use crate::chat_offer::Offer;
    let mut faults = Vec::new();
    let mut checked = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let talk = thread.offer();
        let hidden = shape.agent.spec().acp_quirks.hidden_commands();
        for command in &thread.commands {
            checked += 1;
            let typed = command.name.as_str();
            let rows = chat_offer::offers(&talk, &[], typed, 400);
            let row = rows.iter().any(|row| matches!(row, Offer::Command(listed) if listed.name.eq_ignore_ascii_case(typed)));
            let windows = rows.iter().any(|row| matches!(row, Offer::Builtin(own) if own.which.names().iter().any(|own| own.eq_ignore_ascii_case(typed))));
            let on_purpose = hidden.iter().any(|word| word.eq_ignore_ascii_case(typed));
            if !row && !windows && !on_purpose {
                faults.push(format!("{name}: the agent lists /{typed} and the menu has no row for it when it is typed"));
            }
            // Typed in full, it is the agent's, or the window runs its own of that name, or the window has a sheet for it: never a word that is said to live on a screen the agent lists it for.
            match chat_offer::said(&talk, &[], &format!("/{typed}")) {
                Said::Agent | Said::Own(..) | Said::Sheet(..) => {}
                other => faults.push(format!("{name}: the agent lists /{typed} and typing it is answered with {other:?}")),
            }
        }
    }
    assert!(checked >= 100, "only {checked} commands were looked at");
    no_faults(faults, "a command that the agent lists and the menu does not show");
}
