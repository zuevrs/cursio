//! The way to what only an agent's own screen does. A setting that an agent has on its own screen and not over its protocol (its servers, plugins, rules, hooks, what it was allowed, how it
//! signs out) is reached from the Agents page of Settings by one button that starts the agent in a new tab and says the word to type there. The button starts the program that its card names
//! for the screen, which is the program that `Show Terminal` of a Thread of the same agent starts, and every word it says is a word of the screen as the agent spells it, with its slash.

use super::kit::*;
use crate::sessions::Product;
use crate::vendors::{VendorId, own_screen::{SignOut, Way}};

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
            if words.contains(&wanted) && words.contains(&flag.flag.to_string()) {
                carried += 1;
            } else {
                faults.push(format!("{name}: the Thread has the level {:?} and its screen is started with {words:?}, not with {wanted:?} after {}", level.value, flag.flag));
            }
        }
    }
    assert!(carried >= 6, "only {carried} levels were carried to a screen");
    no_faults(faults, "a level of the Thread that its screen does not begin at");
}

/// Words that a card sends to the agent's own screen although the agent lists the same word over its protocol, so that a Thread would send it to the agent as words. The door stays the
/// screen's because nothing recorded says that the agent RUNS the word it lists the way Claude Code and Codex run `/mcp`; each needs one real run, and the day a run says it does the
/// card's door becomes the Thread's and the line goes from here.
// Mended to the new fact: a real run of 2026-12-12 ran the four words that stood here (Devin `/logout` and `/mcp`, Gemini CLI `/extensions` and `/memory`) in a Thread as words, each turn ending
// `end_turn` with no screen, so their cards name them as the Thread's (`Way::Thread`, `SignOut::Thread`) and the table lost all four rows and is empty.
const SCREEN_ALTHOUGH_LISTED: [(VendorId, &str); 0] = [];

#[test]
fn a_word_sent_to_the_screen_is_one_the_agent_does_not_list_and_a_word_left_to_the_thread_is_one_it_lists() {
    let mut faults = Vec::new();
    let (mut on_screen, mut in_thread) = (0, 0);
    for shape in &CANON {
        let card = shape.agent.spec();
        let listed: Vec<String> = Recording::read(shape.file).commands.iter().filter_map(|command| command["name"].as_str().map(str::to_string)).collect();
        // omp says its commands in its own protocol and the recording of dsh lists none: there is nothing to hold their words to.
        if listed.is_empty() {
            continue;
        }
        let lists = |word: &str| listed.contains(&word.trim_start_matches('/').to_string());
        for word in card.own_screen.words() {
            on_screen += 1;
            match (lists(word), SCREEN_ALTHOUGH_LISTED.contains(&(shape.agent, word))) {
                (true, false) => faults.push(format!("{}: the card sends {word} to the screen and the agent lists it, so a Thread would send it as words: mend the door, or say why it stays", card.display_name)),
                (false, true) => faults.push(format!("{}: {word} is held as listed and the agent no longer lists it: take it off the list", card.display_name)),
                _ => {}
            }
        }
        for way in [card.own_screen.servers, card.own_screen.plugins, card.own_screen.rules, card.own_screen.hooks, card.own_screen.allowed, card.own_screen.tasks] {
            if let Way::Thread(word) = way {
                in_thread += 1;
                if !lists(word) {
                    faults.push(format!("{}: the card leaves {word} to the Thread and the agent does not list it", card.display_name));
                }
            }
        }
        // The word that signs out is held to the same list: a card that leaves it to the Thread says that the agent runs it as words.
        if let SignOut::Thread(word) = card.own_screen.sign_out {
            in_thread += 1;
            if !lists(word) {
                faults.push(format!("{}: the card leaves {word} to the Thread and the agent does not list it", card.display_name));
            }
        }
    }
    assert!(on_screen >= 20 && in_thread >= 3, "only {on_screen} words of a screen and {in_thread} words of a Thread were held to the agents' lists");
    no_faults(faults, "a door of a card that its agent's own list of commands does not bear out");
}
