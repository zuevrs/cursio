//! The way to what only an agent's own screen does. A setting that an agent has on its own screen and not over its protocol (its servers, plugins, rules, hooks, what it was allowed, how it
//! signs out) is reached from the Agents page of Settings by one button that starts the agent in a new tab and says the word to type there. The button starts the program that its card names
//! for the screen, which is the program that `Show Terminal` of a Thread of the same agent starts, and every word it says is a word of the screen as the agent spells it, with its slash.

use super::kit::*;
use crate::sessions::Product;

#[test]
fn the_button_to_an_agents_own_screen_starts_the_program_that_show_terminal_starts() {
    let mut faults = Vec::new();
    let mut doors = 0;
    for &product in Product::all() {
        let spec = product.spec();
        let name = spec.display_name;
        let line = product.terminal(None).unwrap_or_default();
        let program = line.split_whitespace().next().unwrap_or_default().to_string();
        // The button types the card's program, so that program is one the card names for the agent, and it is the agent's own and no other's.
        if !spec.binaries.contains(&spec.tui_binary) {
            faults.push(format!("{name}: the button starts {:?}, which is none of the programs of its card {:?}", spec.tui_binary, spec.binaries));
        }
        if Product::named(spec.tui_binary) != Some(product) {
            faults.push(format!("{name}: the program {:?} that the button starts is the program of another agent, or of none", spec.tui_binary));
        }
        let words = spec.own_screen.words();
        doors += words.len();
        // An agent that has a door starts in a new tab by the program of its card; an agent whose screen is a profile has none (dsh runs nothing bare, and its card names no word).
        if !words.is_empty() && program != spec.tui_binary {
            faults.push(format!("{name}: the button types {:?} and Show Terminal starts {program:?} ({line})", spec.tui_binary));
        }
        for word in &words {
            if !word.starts_with('/') {
                faults.push(format!("{name}: the button says {word:?}, which is no word of a screen with its slash"));
            }
        }
    }
    assert_eq!(Product::all().len(), crate::vendors::all().len(), "every agent has a screen to start");
    assert!(doors >= 20, "only {doors} words of the agents' own screens were read");
    no_faults(faults, "a button that starts another program than the screen of its agent");
}

#[test]
fn a_level_chosen_in_the_thread_is_the_level_its_screen_starts_with_where_the_programs_help_has_a_flag() {
    let mut faults = Vec::new();
    let mut carried = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let card = shape.agent.spec();
        let (Some(flag), Some(model)) = (card.terminal_picks.effort, thread.footer().model) else { continue };
        for level in &model.levels {
            let mut picks = thread.settings.clone();
            if let Some(pick) = picks.iter_mut().find(|pick| pick.category == "thought_level") {
                pick.current = level.value.clone();
            }
            let words = card.terminal_picks.words(card.terminal_model_flag, &picks);
            let wanted = match flag.key {
                Some(key) => format!("{key}={}", level.value.to_ascii_lowercase()),
                None => level.value.to_ascii_lowercase(),
            };
            if words.iter().any(|word| *word == wanted) && words.iter().any(|word| word == flag.flag) {
                carried += 1;
            } else {
                faults.push(format!("{name}: the Thread has the level {:?} and its screen is started with {words:?}, not with {wanted:?} after {}", level.value, flag.flag));
            }
        }
    }
    assert!(carried >= 6, "only {carried} levels were carried to a screen");
    no_faults(faults, "a level of the Thread that its screen does not begin at");
}
