//! The controls of a Thread held against the table of what each agent can do (`vendors::thread_caps`), for every card: what the pickers draw, what the menu of `/` lists, and the words of the
//! window's own when a command is typed that the agent lacks. The start of each agent is the recorded one that the table's own tests read (`thread_caps::tests::STARTS`), so a card whose row says
//! `no` for the effort or the plan has none drawn or offered, a card whose row says it plans is never told that it has no plan, and every sentence that says a command is not to be had names the
//! agent and is said in the one voice (`cannot`). An agent that is new has to be in `STARTS`, and then these checks are made for it as well: it cannot ship a control that its row says it lacks.

use super::*;
use crate::chat_options::fixtures;
use crate::vendors::mode_look::ModeKind;
use crate::vendors::thread_caps::tests::{STARTS, start_of};
use crate::vendors::thread_caps::{Run, Which};
use crate::vendors::VendorId;

/// A Thread of the card's agent as its recorded start makes it: what the table says of it at the start (the card, then `initialize`, then what `session/new` listed), the settings that the engine tells
/// the window of (`Run::drawn`), and a word said, so that the commands that need one are there.
fn started(id: VendorId, file: &str) -> (Run, Talk) {
    let (init, session) = start_of(file);
    let listed = fixtures::learned(&session);
    let mut run = Run::of_card(Some(id));
    run.at_initialize(&init);
    run.at_settings(&listed);
    let mut log = ChatLog { who: id.spec().display_name.into(), ready: true, settings: run.drawn(&listed), ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    (run, Talk::of(&log, true))
}

/// The rows, among the agent's mode and its options, that are the mode that plans and changes nothing: `plan`, and Droid's `spec`.
fn plan_rows(footer: &Footer) -> Vec<String> {
    let in_mode = footer.mode.iter().flat_map(|mode| mode.rows.iter().map(|row| (row.value.as_str(), row.title.as_str())));
    let in_options = footer.others.iter().flat_map(|other| other.rows.iter().map(|row| (row.value.as_str(), row.title.as_str())));
    in_mode.chain(in_options).filter(|(value, _)| value.eq_ignore_ascii_case("plan") || value.eq_ignore_ascii_case("spec")).map(|(_, title)| title.to_string()).collect()
}

/// What the window says of a typed command of its own that the Thread does not run: the sentence, where it is a note of the Thread's own.
fn cannot_say(talk: &Talk, which: Builtin) -> Option<String> {
    match said(talk, &[], &format!("/{}", which.names()[0])) {
        Said::Cannot(words) => Some(words),
        _ => None,
    }
}

#[test]
fn every_card_has_a_recorded_start_so_that_none_is_left_out_of_the_walk_below() {
    for id in VendorId::ALL {
        assert!(STARTS.iter().any(|(own, _)| *own == id), "{}: no recorded start in `thread_caps::tests::STARTS`", id.spec().display_name);
    }
}

#[test]
fn a_thread_draws_and_offers_a_control_only_where_the_table_says_its_agent_has_it_and_says_why_where_it_has_not() {
    for (id, file) in STARTS {
        let who = id.spec().display_name;
        let (run, talk) = started(id, file);
        let (footer, own) = (talk.footer(), builtins(&talk));
        let words = |which: Builtin| cannot_say(&talk, which);

        // The effort: its levels are drawn, and `/thinking` is offered, only where the table says the agent has one; the sentence says that there is none.
        let levels = footer.model.as_ref().is_some_and(|model| model.levels_id.is_some() && !model.levels.is_empty());
        if run.get(Which::Effort).is_no() {
            assert!(!levels && !own.contains(&Builtin::Thinking), "{who}: its row says no effort, and the Thread draws one");
        }
        assert_eq!(own.contains(&Builtin::Thinking), levels, "{who}: `/thinking` is offered with the levels, and not otherwise");
        if !levels {
            assert_eq!(words(Builtin::Thinking), Some(format!("{who} has no thinking level to set.")), "{who}");
        }

        // The model.
        let models = footer.model.as_ref().is_some_and(|model| !model.rows.is_empty() || !model.levels.is_empty());
        assert_eq!(own.contains(&Builtin::Model), models, "{who}: `/model` is offered with the model's picker, and not otherwise");
        if !models {
            assert_eq!(words(Builtin::Model), Some(format!("{who} has no model to switch.")), "{who}");
        }

        // The mode, and the one of its values that plans.
        let modes = footer.mode.as_ref().is_some_and(|mode| !mode.rows.is_empty());
        assert_eq!(own.contains(&Builtin::Mode), modes, "{who}: `/mode` is offered with the mode's picker, and not otherwise");
        if !modes {
            assert_eq!(words(Builtin::Mode), Some(format!("{who} has no mode to change.")), "{who}");
        }
        let plans = plan_rows(&footer);
        if !plans.is_empty() {
            assert!(run.get(Which::PlanEnter).is_yes(), "{who}: its row says it does not plan, and the Thread draws a mode that plans: {plans:?}");
        }
        assert_eq!(own.contains(&Builtin::Plan), plan_switch(&footer).is_some(), "{who}");
        if !own.contains(&Builtin::Plan) {
            match said(&talk, &[], "/plan") {
                // Said where it is: a Thread that has a mode that plans, but not under the word `plan` (Droid's `Spec`), names it and says where to pick it.
                Said::Cannot(sentence) if !plans.is_empty() => {
                    assert!(plans.iter().any(|title| sentence.contains(title.as_str())), "{who}: {sentence}");
                    assert!(!sentence.contains("has no plan mode"), "{who}: it has a mode that plans, and is told that it has none: {sentence}");
                }
                Said::Cannot(sentence) => assert_eq!(sentence, format!("{who} has no plan mode to switch.")),
                // The agent's own screen has it (dsh's profile, omp's over its own protocol), and the Thread says where.
                Said::Away("plan") | Said::Held("plan") => {}
                other => panic!("{who}: `/plan` is neither offered nor said why: {other:?}"),
            }
        }

        // An ask mode is the window's own only where the card says that the mode of that name only reads; for any other agent `/ask` is words, as it always was.
        let reads = talk.terminal().is_some_and(|product| product.spec().mode_look.modes.iter().any(|(value, kind)| value.eq_ignore_ascii_case("ask") && *kind == ModeKind::ReadOnly));
        if own.contains(&Builtin::Ask) {
            assert!(reads, "{who}: `/ask` is offered, and its card does not say that a mode of that name only reads");
        } else {
            assert_eq!(said(&talk, &[], "/ask what is this"), Said::Agent, "{who}: `/ask` is words for its model");
        }
    }
}

#[test]
fn every_sentence_that_says_a_command_is_not_to_be_had_names_the_agent_and_is_one_plain_sentence() {
    for (id, file) in STARTS {
        let who = id.spec().display_name;
        let (_, talk) = started(id, file);
        let own = builtins(&talk);
        for which in [Builtin::Model, Builtin::Thinking, Builtin::Mode, Builtin::Plan, Builtin::Ask, Builtin::Fast] {
            if own.contains(&which) {
                continue;
            }
            let Some(sentence) = cannot_say(&talk, which) else { continue };
            assert!(sentence.contains(who), "{who}: /{}: {sentence}", which.names()[0]);
            assert!(sentence.ends_with('.') && !sentence.contains(['{', '}']) && !sentence.contains('\n'), "{who}: /{}: {sentence}", which.names()[0]);
        }
    }
}

#[test]
fn droid_plans_in_spec_and_is_told_where_to_pick_it_and_hermes_has_no_ask_mode_to_turn_off() {
    let (_, droid) = started(VendorId::Droid, STARTS.iter().find(|(id, _)| *id == VendorId::Droid).map(|(_, file)| *file).expect("Droid's start"));
    assert_eq!(cannot_say(&droid, Builtin::Plan), Some("Droid plans in Spec. Pick it in the mode menu.".to_string()));
    let (_, hermes) = started(VendorId::Hermes, STARTS.iter().find(|(id, _)| *id == VendorId::Hermes).map(|(_, file)| *file).expect("Hermes' start"));
    assert!(!builtins(&hermes).contains(&Builtin::Ask), "its `ask` is the value that its screen calls Default");
    assert_eq!(cannot_say(&hermes, Builtin::Plan), Some("Hermes Agent has no plan mode to switch.".to_string()));
}

#[test]
fn a_whole_typed_command_that_the_thread_cannot_run_takes_no_row_that_only_mentions_its_word() {
    // Droid plans in `Spec`, so `/plan` is a sentence and not a switch. A command of Droid's that has the word only in what it says (`/migrate`) must not be what Return takes in its place, or the
    // sentence is never read; a command with the word in its name completes what was typed, and stays.
    let (_, mut droid) = started(VendorId::Droid, STARTS.iter().find(|(id, _)| *id == VendorId::Droid).map(|(_, file)| *file).expect("Droid's start"));
    droid.commands = vec![
        Command { name: "migrate".into(), about: "Plan the move of your settings".into(), hint: None },
        Command { name: "plan-notes".into(), about: String::new(), hint: None },
    ];
    let named = |rows: &[Offer], name: &str| rows.iter().any(|row| matches!(row, Offer::Command(command) if command.name == name));
    let rows = offers(&droid, &[], "plan", 20);
    assert!(!named(&rows, "migrate"), "Return would take a command that only says the word: {rows:?}");
    assert!(named(&rows, "plan-notes"), "a command with the word in its name completes what was typed: {rows:?}");
    // A word that is no command of the window's is looked for by what the commands say, as it was.
    assert!(named(&offers(&droid, &[], "settings", 20), "migrate"), "`settings` is no command of the window's that Droid cannot run, so `migrate` says it");
}
