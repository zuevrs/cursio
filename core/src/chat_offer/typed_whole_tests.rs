//! A command of the window's own that is typed whole and that the Thread cannot run now (`/fork` before the first message, `/ask` where the agent has no ask mode) is the first row of the `/`
//! menu, greyed, with its reason, and Return on it says why. No row that only has the letters in its name (`/fork` is in `/fireworks`) or the word among its words stands in its place, and
//! none that goes with the word by scattered letters alone is run by a Return that moved the pick nowhere.
//!
//! The table is every word that the window answers to against what a Thread can be in: each of the cards, with nothing told and with what its agent told of its settings, before a message
//! and after one, in a folder with git and in one without. The cases below it are the faults as they were seen.

use super::screen_lists_tests::ADVERTISED;
use super::*;
use crate::chat_options::fixtures;

/// A Thread of `who`, up, with the commands of the stand-in agent, the settings that were told, and one message that the agent has taken where `started`.
fn thread(who: &str, settings: Vec<Setting>, started: bool, git: bool) -> Talk {
    Talk {
        who: who.into(),
        ready: true,
        settings,
        commands: ADVERTISED.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect(),
        last_user: started.then_some(1),
        working: false,
        screen: true,
        git,
        side: false,
    }
}

/// What the agent of a card told of its settings in its session start, where a saved answer of it is held: what its Thread can switch.
fn told(who: &str) -> Option<Vec<Setting>> {
    let wire = match who {
        "Claude Code" => fixtures::claude_code(),
        "Codex" => fixtures::codex(),
        "Cursor Agent" => fixtures::cursor_select(),
        "OpenCode" => fixtures::opencode(),
        "omp" => fixtures::omp_reasoning(),
        "pi" => fixtures::pi(),
        "dsh" => fixtures::dsh(),
        "Gemini CLI" => fixtures::gemini(),
        "Devin" => fixtures::devin(),
        "Droid" => fixtures::droid(),
        _ => return None,
    };
    Some(fixtures::learned(&wire))
}

/// Every Thread of the table, with what it is.
fn threads() -> Vec<(String, Talk)> {
    let mut all = Vec::new();
    for card in crate::vendors::all().iter().map(|id| id.spec()) {
        let who = card.display_name;
        let mut tellings = vec![("nothing told", Vec::new())];
        tellings.extend(told(who).map(|settings| ("settings told", settings)));
        for (what, settings) in tellings {
            for started in [false, true] {
                for git in [false, true] {
                    let state = format!("{who}, {what}, {}, {}", if started { "a message" } else { "no message" }, if git { "git" } else { "no git" });
                    all.push((state, thread(who, settings.clone(), started, git)));
                }
            }
        }
    }
    all
}

/// Every word that the window answers to as a command of its own, in the small letters a person types it.
fn window_words() -> Vec<&'static str> {
    Builtin::ALL.iter().flat_map(|which| which.names().iter().copied()).collect()
}

fn titles(rows: &[Offer]) -> Vec<String> {
    rows.iter().map(Offer::title).collect()
}

/// Whether a row goes with the word by letters that stand apart in its name, and by nothing else.
fn by_letters_only(row: &Offer, word: &str) -> bool {
    match row {
        Offer::Command(command) => rank_of(word, &command.name, &command.about) == Some(APART),
        Offer::Skill(skill) => rank_of(word, &skill.name, &skill.about) == Some(APART),
        other => only_apart(other, word),
    }
}

#[test]
fn a_whole_typed_word_of_the_window_has_never_a_row_of_scattered_letters_first_and_a_command_that_cannot_run_has_its_own_row_with_its_reason() {
    let words = window_words();
    assert!(words.len() >= Builtin::ALL.len(), "every command has a name at the least");
    let (mut refused, mut run) = (0, 0);
    for (state, talk) in threads() {
        for &word in &words {
            let rows = offers(&talk, &[], word, usize::MAX);
            let first = rows.first();
            assert!(first.is_none_or(|row| !by_letters_only(row, word)), "{state}: /{word} is typed whole, and the row that stands first has only its letters: {:?}", titles(&rows));
            match said(&talk, &[], &format!("/{word}")) {
                // Cannot: the first row is the command itself, with the words that sending the same line says.
                Said::Cannot(why) => {
                    let Some(Offer::Cannot(row)) = first else { panic!("{state}: /{word} cannot be run here, and its row does not stand first: {:?}", titles(&rows)) };
                    assert_eq!((row.name, &row.why), (word, &why), "{state}: /{word}");
                    assert_eq!(first.map(Offer::title), Some(format!("/{word}")), "{state}");
                    assert_eq!(first.map(|row| row.note_shown(false)), Some(why), "{state}: the reason is a fact of the row, and stands on it unpicked too");
                    assert!(!is_all_typed(&rows, word), "{state}: the menu stays, so that the row can be read before Return takes it");
                    refused += 1;
                }
                // Can: the command's own row stands first, as it did.
                Said::Own(which, after) if after.is_empty() && which != Builtin::Side => {
                    assert!(matches!(first, Some(Offer::Builtin(own)) if own.which == which), "{state}: /{word} can be run, and its row stands first: {:?}", titles(&rows));
                    run += 1;
                }
                _ => {}
            }
            // A row that says a command cannot run is only where the Thread has no way to run it.
            if let Some(Offer::Cannot(row)) = first {
                let which = Builtin::named(row.name).expect("the name of a command of the window");
                assert!(!builtins(&talk).contains(&which), "{state}: /{word} can be run, and a row says it cannot");
            }
            assert!(rows.iter().skip(1).all(|row| !matches!(row, Offer::Cannot(_))), "{state}: one row at the most says it, and it is the first");
        }
    }
    assert!(refused > 100 && run > 100, "the table has both kinds of Thread in it: {refused} refused and {run} run");
}

#[test]
fn fork_typed_before_the_first_message_says_there_is_none_in_every_agent_and_never_runs_fireworks() {
    for card in crate::vendors::all().iter().map(|id| id.spec()) {
        let who = card.display_name;
        let settings = told(who).unwrap_or_default();
        let early = thread(who, settings.clone(), false, false);
        let rows = offers(&early, &[], "fork", usize::MAX);
        let Some(Offer::Cannot(row)) = rows.first() else { panic!("{who}: {:?}", titles(&rows)) };
        assert_eq!((row.name, &row.why), ("fork", &cannot(Builtin::Fork, &early)), "{who}");
        assert!(rows.iter().skip(1).all(|row| !matches!(row, Offer::Builtin(own) if own.which == Builtin::Fork)), "{who}: no second row of the same command");
        // Mended to the new fact (`unrunnable` in `offers`): a command that cannot run is answered by its sentence, so a row that has only its letters apart is not offered after it, and Return
        // has no `/fireworks` to take for the `/fork` that was typed.
        assert!(rows.iter().skip(1).all(|row| !matches!(row, Offer::Builtin(own) if own.which == Builtin::Fireworks)), "{who}: {:?}", titles(&rows));
        // The word is the command itself once there is a message to branch from, in each agent that can branch.
        let after = thread(who, settings, true, false);
        let rows = offers(&after, &[], "fork", usize::MAX);
        let branches = builtins(&after).contains(&Builtin::Fork);
        assert_eq!(matches!(rows.first(), Some(Offer::Builtin(own)) if own.which == Builtin::Fork), branches, "{who}: {:?}", titles(&rows));
    }
}

#[test]
fn ask_where_the_agent_has_no_ask_mode_has_its_own_row_before_the_commands_that_have_the_word_in_their_words() {
    // The commands that an agent advertises with `ask` in their names or words, as real ones do.
    let asking = vec![
        Command { name: "taskboard".into(), about: "Show the tasks".into(), hint: None },
        Command { name: "review".into(), about: "Ask for a review of the changes".into(), hint: None },
    ];
    for who in ["Claude Code", "Codex", "OpenCode"] {
        let mut talk = thread(who, told(who).expect("a saved session start of the agent"), true, false);
        talk.commands = asking.clone();
        assert!(!has_ask_mode(&talk), "{who}: its session start lists no ask mode");
        let rows = offers(&talk, &[], "ask", usize::MAX);
        let Some(Offer::Cannot(row)) = rows.first() else { panic!("{who}: {:?}", titles(&rows)) };
        assert_eq!((row.name, &row.why), ("ask", &cannot(Builtin::Ask, &talk)), "{who}");
        // What goes with the word by its name and by its words is still offered, after it and in the order that it had.
        let after = titles(&rows[1..]);
        let place = |name: &str| after.iter().position(|title| title == name);
        assert!(place("/taskboard").is_some() && place("/taskboard") < place("/review") && place("/review").is_some(), "{who}: {after:?}");
        // Where the agent advertises an `/ask` of its own, it is that command that stands first.
        talk.commands.push(Command { name: "ask".into(), about: "Ask the agent".into(), hint: None });
        assert!(matches!(offers(&talk, &[], "ask", usize::MAX).first(), Some(Offer::Command(command)) if command.name == "ask"), "{who}");
    }
    // Where the agent has an ask mode, the word is the window's own switch and no row says that it cannot.
    let with = thread("Cursor Agent", told("Cursor Agent").expect("a saved session start of Cursor Agent"), true, false);
    assert!(matches!(offers(&with, &[], "ask", usize::MAX).first(), Some(Offer::Builtin(own)) if own.which == Builtin::Ask));
}

#[test]
fn thinking_typed_where_there_is_no_level_to_set_says_so_before_a_command_of_the_screen_that_begins_with_it() {
    // Cursor Agent's screen has a `/thinking-blocks`, which the Thread cannot show: it stays a row, after the command that was typed.
    let talk = thread("Cursor Agent", Vec::new(), true, false);
    let rows = offers(&talk, &[], "thinking", usize::MAX);
    assert!(matches!(rows.first(), Some(Offer::Cannot(row)) if row.name == "thinking"), "{:?}", titles(&rows));
    assert!(rows.iter().skip(1).any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "thinking-blocks")), "{:?}", titles(&rows));
}

#[test]
fn a_word_that_is_not_the_whole_name_of_a_command_of_the_window_has_no_row_that_says_it_cannot_run() {
    let talk = thread("Claude Code", told("Claude Code").expect("a saved session start of Claude Code"), false, false);
    for typed in ["", "f", "for", "forks", "as", "askk", "undoo", "stag", "xyz"] {
        assert!(offers(&talk, &[], typed, usize::MAX).iter().all(|row| !matches!(row, Offer::Cannot(_))), "{typed:?}");
    }
    // A name that the agent advertises, and a skill of the name, are theirs: `said` leaves the word to them, and no row speaks in their place.
    let mut with_theirs = talk.clone();
    with_theirs.commands.push(Command { name: "fork".into(), about: "The agent's own".into(), hint: None });
    assert!(matches!(offers(&with_theirs, &[], "fork", usize::MAX).first(), Some(Offer::Command(command)) if command.name == "fork"));
    let skill = Skill { name: "undo".into(), about: String::new(), badge: String::new(), path: PathBuf::new(), foreign: false };
    assert!(matches!(offers(&talk, std::slice::from_ref(&skill), "undo", usize::MAX).first(), Some(Offer::Skill(_))));
}

#[test]
fn a_row_that_goes_with_the_letters_apart_is_told_from_one_that_goes_with_the_word() {
    let talk = thread("Claude Code", told("Claude Code").expect("a saved session start of Claude Code"), true, false);
    // `frk` is in `fork` and in `fireworks` with letters between them: both are guesses, and the order of the window's commands stands.
    let guesses = offers(&talk, &[], "frk", usize::MAX);
    assert!(matches!(guesses.first(), Some(Offer::Builtin(own)) if own.which == Builtin::Fork), "{:?}", titles(&guesses));
    assert!(guesses.iter().all(|row| only_apart(row, "frk")), "{:?}", titles(&guesses));
    // The whole word, its beginning and a piece of it are no guess, and what is not a command of the window's own is never one.
    for typed in ["fork", "fo", "ork"] {
        let rows = offers(&talk, &[], typed, usize::MAX);
        let Some(first) = rows.first() else { panic!("{typed}: no row") };
        assert!(matches!(first, Offer::Builtin(own) if own.which == Builtin::Fork), "{typed}: {:?}", titles(&rows));
        assert!(!only_apart(first, typed), "{typed}");
    }
    assert!(!only_apart(&Offer::File("src/frk.rs".into()), "frk"));
    assert!(!only_apart(&Offer::Command(Command { name: "fork".into(), about: String::new(), hint: None }), "frk"));
}

/// The letters that a Russian word is made of: a reason that has one is not left in English.
fn has_russian_letter(words: &str) -> bool {
    words.chars().any(|letter| ('\u{430}'..='\u{44f}').contains(&letter) || ('\u{410}'..='\u{42f}').contains(&letter))
}

#[test]
fn the_reason_of_a_command_that_cannot_run_is_in_russian_for_every_reason_the_table_has() {
    // Each reason as the table says it in English, with the Thread and the word that it is said for.
    let mut cases: Vec<(String, Talk, &'static str, String)> = Vec::new();
    for (state, talk) in threads() {
        for word in window_words() {
            if let Said::Cannot(why) = said(&talk, &[], &format!("/{word}"))
                && !cases.iter().any(|(_, _, _, seen)| seen == &why)
            {
                cases.push((state.clone(), talk.clone(), word, why));
            }
        }
    }
    assert!(cases.len() > 10, "the table has many different reasons: {}", cases.len());
    let _russian = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (state, talk, word, english) in cases {
        let rows = offers(&talk, &[], word, usize::MAX);
        let Some(Offer::Cannot(row)) = rows.first() else { panic!("{state}: /{word}: {:?}", titles(&rows)) };
        assert_ne!(row.why, english, "{state}: /{word} is said in English still");
        assert!(has_russian_letter(&row.why), "{state}: /{word}: {:?}", row.why);
        assert_eq!(said(&talk, &[], &format!("/{word}")), Said::Cannot(row.why.clone()), "{state}: the Thread says the same words as the row");
    }
}

/// What Return does with a line that begins with a slash and is a command of the window's own, in a Thread: the Thread says why it cannot (and the window leaves the words in the field, runs
/// nothing and puts nothing in the field in its place), the command is run, or the line is words for the agent, as it was typed.
#[derive(Debug, PartialEq)]
enum Return {
    Says(String),
    Runs(Builtin),
    Sent,
}

fn on_return(talk: &Talk, typed: &str) -> Return {
    match said(talk, &[], typed) {
        Said::Cannot(why) => Return::Says(why),
        Said::Own(which, _) => Return::Runs(which),
        Said::Agent => Return::Sent,
        other => panic!("{typed}: no command of the window's own is answered so: {other:?}"),
    }
}

/// What a command needs of a Thread to be run, besides that it is ready.
#[derive(Clone, Copy)]
enum Needs {
    /// A message that the agent has taken: there is something to branch from and to go back to.
    Message,
    /// A message, and a program of the agent's own for the pane to start the branch with.
    MessageAndProgram,
    /// A program of the agent's own for the pane to start the next Thread with.
    Program,
}

#[test]
fn return_over_a_typed_command_that_cannot_run_says_why_in_every_agent_and_however_it_was_typed() {
    // The ways to type each command: as it is, in capitals, with words after it, and by the other name that it answers to.
    let lines = [
        ("/fork", Builtin::Fork, Needs::MessageAndProgram),
        ("/FORK", Builtin::Fork, Needs::MessageAndProgram),
        ("/fork now", Builtin::Fork, Needs::MessageAndProgram),
        ("/undo", Builtin::Undo, Needs::Message),
        ("/revert", Builtin::Undo, Needs::Message),
        ("/Undo please", Builtin::Undo, Needs::Message),
        ("/new", Builtin::New, Needs::Program),
        ("/clear", Builtin::New, Needs::Program),
    ];
    // Every agent of the cards, and one that has none (a custom ACP server, which has no program of its own for the pane to start a Thread or a branch with).
    let mut families: Vec<String> = crate::vendors::all().iter().map(|id| id.spec().display_name.to_string()).collect();
    families.push("Helper".into());
    assert!(crate::sessions::Product::named("Helper").is_none() && crate::sessions::Product::named("Claude Code").is_some());
    for who in &families {
        let settings = told(who).unwrap_or_default();
        let program = crate::sessions::Product::named(who).is_some();
        for started in [false, true] {
            let talk = thread(who, settings.clone(), started, false);
            for (typed, which, needs) in lines {
                let can = match needs {
                    Needs::Message => started,
                    Needs::MessageAndProgram => started && program,
                    Needs::Program => program,
                };
                let state = format!("{who}, {}: {typed}", if started { "a message" } else { "no message" });
                if can {
                    assert_eq!(on_return(&talk, typed), Return::Runs(which), "{state}");
                } else {
                    // It says why, in the words that the menu's refusal has (the table above), and the line is no words for the agent.
                    assert_eq!(on_return(&talk, typed), Return::Says(cannot(which, &talk)), "{state}");
                }
            }
        }
    }
    // `/ask` is words for an agent that has no ask mode, and is run where the agent has one: the agents of the table that were seen to have none and one.
    for (who, runs) in [("Claude Code", false), ("Codex", false), ("OpenCode", false), ("Cursor Agent", true)] {
        let talk = thread(who, told(who).expect("a saved session start of the agent"), true, false);
        let found = on_return(&talk, "/ask");
        assert_eq!(found, if runs { Return::Runs(Builtin::Ask) } else { Return::Sent }, "{who}");
        assert_eq!(on_return(&talk, "/ASK why"), found, "{who}: capitals and words after it change nothing");
    }
}
