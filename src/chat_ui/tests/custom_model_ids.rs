//! The model ids that a custom provider can have, through each place that holds one (the table: ids down, places across). The places are the row and the chip of the Thread's model control,
//! the line of the Board that says what a helper runs on, the search of the list and the rows that `/model` lists in the field, the pick that is read back from a screen, the chip of a small job,
//! the line that begins the agent's own screen, the lines that start a helper with a model, and the list that `opencode models` prints. A place that cuts an id at its first `/` or `:`, makes it
//! small, cuts it at its end or says another than the one it passes is a cell that fails here, and every cell that fails is told at once. No agent is run and no window is drawn.

use crate::chat::{Choose, Setting};
use crate::chat_offer::{self, Builtin, Talk};
use crate::chat_options;
use crate::chat_ui::model_search::{self, Line};
use crate::sessions::Product;
use crate::testkit::vendors::opencode::forced;
use crate::vendors::model_list::Parse;
use crate::vendors::opencode::Line as Program;

/// The model that is listed next to each id, so that a search and a pick have something to tell it from.
const OTHER: &str = "anthropic/claude-sonnet-4-5";

/// A session of OpenCode that the screen goes on with.
const SESSION: &str = "ses_2a0f";

/// The ids of the table: the one that a switch to the Terminal failed on, the shapes that the ids of a provider come in (a `/` inside the model, `::` and `:`, `@`, `.`, `+`, a space,
/// capitals, letters that are not ASCII) and the longest id that a list takes.
fn ids() -> Vec<String> {
    let mut ids: Vec<String> = [
        "llm-platform/tensorzero::function_name::frontier",
        "llm-platform/team/fast",
        "llm-platform/fast::cheap",
        "llm-platform/gpt:4o",
        "llm-platform/claude@2025-05-14",
        "llm-platform/gpt-4.1.2",
        "llm-platform/gpt+vision",
        "llm-platform/My Model",
        "Llm-Platform/CamelCase-Model",
        "llm-platform/\u{43c}\u{43e}\u{434}\u{435}\u{43b}\u{44c}-\u{e9}",
    ]
    .iter()
    .map(|id| id.to_string())
    .collect();
    ids.push(format!("llm/{}", "x".repeat(196)));
    ids
}

fn choose(value: &str, name: &str) -> Choose {
    Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() }
}

/// A Thread of OpenCode on `id`, which the agent lists under no name but the id, next to another model.
fn settings_of(id: &str) -> Vec<Setting> {
    vec![Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: id.into(),
        choices: vec![choose(id, id), choose(OTHER, "Claude Sonnet 4.5")],
        note: String::new(),
    }]
}

/// Whether `shown`, a chip or a name that was cut, says only letters of `id` in the case they have: each piece between the ellipses is in the id, and the last of them is where the id ends.
fn says_the_id_itself(shown: &str, id: &str) -> bool {
    let pieces: Vec<&str> = shown.split('\u{2026}').collect();
    pieces.iter().all(|piece| !piece.is_empty() && id.contains(*piece)) && pieces.last().is_some_and(|last| id.ends_with(*last))
}

/// Whether `words` has the model flag and then `id` as one word.
fn has_the_model(words: &[String], id: &str) -> bool {
    words.windows(2).any(|pair| pair[0] == "--model" && pair[1] == id)
}

/// One cell of the table: what is told if it fails.
fn cell(faults: &mut Vec<String>, place: &str, id: &str, holds: bool, said: impl FnOnce() -> String) {
    if !holds {
        faults.push(format!("{place} of {id:?}: {}", said()));
    }
}

#[test]
fn a_custom_providers_model_ids_go_through_every_place_as_they_are() {
    let mut faults: Vec<String> = Vec::new();
    for id in ids() {
        let id = id.as_str();
        // An id with a blank in it is no word that a flag can be given: the screen's line and the list that `opencode models` prints leave it out, and every other place has it.
        let one_word = !id.chars().any(char::is_whitespace);
        let settings = settings_of(id);
        let footer = chat_options::footer("OpenCode", &settings);
        let Some(control) = footer.model.as_ref() else {
            faults.push(format!("the control of the model of {id:?}: there is none"));
            continue;
        };

        // The rows of the menu pass the value that the agent listed, and the chip says the model's own letters.
        let values: Vec<String> = control.rows.iter().map(|row| row.value.clone()).collect();
        cell(&mut faults, "the rows", id, values == [id, OTHER], || format!("{values:?}"));
        let lit: Vec<String> = control.rows.iter().filter(|row| row.current).map(|row| row.value.clone()).collect();
        cell(&mut faults, "the row in use", id, lit == [id], || format!("{lit:?}"));
        cell(&mut faults, "the chip", id, says_the_id_itself(&control.chip, id), || format!("{:?}", control.chip));
        let facts = crate::family::how_words(&footer);
        cell(&mut faults, "the line of the Board", id, facts.as_deref() == Some(control.chip.trim()), || format!("{facts:?}"));

        // The search finds the row by the whole id, by it in capitals and by what stands after the provider, and finds no other.
        let model_part = id.split_once('/').map_or(id, |(_, rest)| rest);
        for query in [id.to_string(), id.to_uppercase(), model_part.to_string()] {
            let found: Vec<String> = model_search::plan(control, &query)
                .iter()
                .filter_map(|line| match line {
                    Line::Model(row) => Some(row.value.clone()),
                    _ => None,
                })
                .collect();
            cell(&mut faults, "the search", id, found == [id], || format!("{query:?} finds {found:?}"));
        }

        // The rows that `/model` lists for what is typed after it are the same, and the id alone, as it was typed, chooses its row.
        let talk = Talk { who: "OpenCode".into(), ready: true, settings: settings.clone(), commands: Vec::new(), last_user: None, working: false, screen: true, git: false, side: false };
        for query in [id.to_string(), id.to_uppercase(), model_part.to_string()] {
            let listed: Vec<String> = chat_offer::picks(&talk, Builtin::Model, &query).into_iter().map(|pick| pick.value).collect();
            cell(&mut faults, "the rows of `/model`", id, listed == [id], || format!("{query:?} lists {listed:?}"));
        }
        let listed = chat_offer::picks(&talk, Builtin::Model, id);
        cell(&mut faults, "the row that `/model` takes the id for", id, chat_offer::pick_one(&listed, id).map(|pick| pick.value.as_str()) == Some(id), || format!("{listed:?}"));

        // A pick that is read back from the screen names the listed value, in whatever case the screen said it.
        let named = |word: &str| crate::vendors::session_picks::choice_for(word, &settings[0].choices, true).map(|choice| choice.value.clone());
        cell(&mut faults, "the pick read back", id, named(id).as_deref() == Some(id), || format!("{:?}", named(id)));
        let capitals = id.to_ascii_uppercase();
        cell(&mut faults, "the pick read back in capitals", id, named(&capitals).as_deref() == Some(id), || format!("{:?}", named(&capitals)));

        // The chip of a small job is cut in its middle, between whole letters, so that the models of one provider are told apart by their end.
        let small = crate::small_jobs::chip_words("custom-model-ids", id);
        cell(&mut faults, "the chip of a small job", id, says_the_id_itself(&small, id) && small.chars().count() <= crate::small_jobs::CHIP_CHARS, || format!("{small:?}"));

        // The line that begins the agent's own screen, where its program is read as the line that takes the flag.
        let screen = {
            let _one = forced(Program::One);
            Product::OpenCode.terminal_with_in(Some(SESSION), &settings, Some("/work/app")).expect("OpenCode has a screen")
        };
        let words = crate::catalogue::split_command_line(&screen).unwrap_or_default();
        cell(&mut faults, "the line of the screen", id, has_the_model(&words, id) == one_word, || screen.clone());
        // A word that every shell reads as it is (the ids that no shell has anything to do with) is not put in quotes, for `cmd` reads a quote as a letter.
        if id.chars().all(|ch| ch.is_ascii_alphanumeric() || "_./:=@-".contains(ch)) {
            cell(&mut faults, "the line of the screen, as typed", id, screen.contains(&format!(" --model {id} ")), || screen.clone());
        }

        // Where the program is of the 2 line the screen begins with the session and nothing else, whatever the id is: that screen has no `--model` (it is a flag of `opencode run`).
        let two = {
            let _two = forced(Program::Two);
            Product::OpenCode.terminal_with_in(Some(SESSION), &settings, Some("/work/app")).expect("OpenCode has a screen")
        };
        cell(&mut faults, "the line of the screen on the 2 line", id, two == format!("opencode --session {SESSION}"), || two.clone());

        // The lines that start a helper with a model: a Thread's, and a screen's where the program is read as the line that takes the flag.
        let thread = crate::control::with_agent_model(crate::agents::StartLine::Thread("\"$CURSIO_BIN\" acp --name \"OpenCode\" -- opencode acp".to_string()), Some(id));
        let words = thread.as_ref().ok().and_then(|(line, _)| crate::catalogue::split_command_line(line).ok()).unwrap_or_default();
        cell(&mut faults, "the start of a Thread", id, has_the_model(&words, id), || format!("{thread:?}"));
        let helper = {
            let _one = forced(Program::One);
            crate::control::with_agent_model(crate::agents::StartLine::AsGiven("opencode".to_string()), Some(id))
        };
        let words = helper.as_ref().ok().and_then(|(line, _)| crate::catalogue::split_command_line(line).ok()).unwrap_or_default();
        cell(&mut faults, "the start of a helper's screen", id, has_the_model(&words, id), || format!("{helper:?}"));

        // The same two lines for the agents whose own settings can name a custom model (Claude Code's `ANTHROPIC_MODEL`, Codex's `model_providers`, Gemini CLI's `GEMINI_MODEL`).
        for (name, product) in [("Claude Code", Product::Claude), ("Codex", Product::Codex)] {
            let line = product.terminal_with_in(None, &settings, None).expect("the agent has a screen");
            let words = crate::catalogue::split_command_line(&line).unwrap_or_default();
            cell(&mut faults, &format!("the line of the screen of {name}"), id, has_the_model(&words, id) == one_word, || line.clone());
        }
        for program in ["claude", "codex", "gemini"] {
            let started = crate::control::with_agent_model(crate::agents::StartLine::AsGiven(program.to_string()), Some(id));
            let words = started.as_ref().ok().and_then(|(line, _)| crate::catalogue::split_command_line(line).ok()).unwrap_or_default();
            cell(&mut faults, &format!("the start of a helper of {program}"), id, has_the_model(&words, id), || format!("{started:?}"));
        }

        // The list that `opencode models` prints: one word on a line, kept as it is.
        let listed = crate::models_probe::parse(Parse::Slugs, &format!("{id}\n{OTHER}\n"));
        let kept: Vec<&str> = listed.iter().map(|(value, _)| value.as_str()).collect();
        let wanted: Vec<&str> = if one_word { vec![id, OTHER] } else { vec![OTHER] };
        cell(&mut faults, "the list of `opencode models`", id, kept == wanted, || format!("{kept:?}"));
    }
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}
