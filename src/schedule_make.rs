//! `cursio automation add|edit|remove` (the same words as `cursio schedule add|edit|remove`): an Automation made, changed or taken out from the command line.
//!
//! A person's command writes the config itself (`config_edit`, which keeps the comments of the file and refuses what the reader would not keep). An agent's command only ASKS: the session server
//! judges it and puts it to the person as a card (`server_automation.rs`), and the file is written when the person says yes. Which of the two a command is the server decides, from the pane it runs
//! in (`Request::Automation::from`) and whether the MCP server says it runs for an agent: the command line only says where it runs.

use crate::config::{self, Config, ScheduleConfig};
use crate::config_edit::{self, Change, ScheduleFields};
use crate::control::{Args, CALLER_IS_AGENT, CALLER_VARIABLE, EXIT_REFUSED};
use crate::server::Line;
use crate::wire::{Automation, AutomationFields, READS_AUTOMATION, REFUSED, Reply, Request};

pub mod sketch;

/// What an agent that asks for the same on another computer is told: the card is drawn by a window of THIS computer, and the other computer's session server knows no pane of it.
const NOT_ELSEWHERE: &str = "refused: an automation is made, changed or removed from a pane of Cursio on this computer only; to change another computer's, run `cursio automation` on that computer";

/// What a command of an older session server is told: it hangs up on a request that it cannot read.
const OLDER_SERVER: &str = "the session server is of an older build and cannot ask the person: it is replaced when Cursio is restarted";

/// The words that an automation's keys are written with on the command line.
const VALUED: &[&str] = &["--when", "--agent", "--command", "--prompt", "--project", "--rename"];

/// Reads what `cursio automation VERB` says into what is asked. A word that is not said stays `None`, so that an edit leaves it as it is.
pub(crate) fn read(verb: &str, rest: &[String]) -> Result<Automation, String> {
    let args = Args::read(rest, &["--queue", "--skip"], VALUED)?;
    let [name] = args.words.as_slice() else {
        return Err(format!("which automation? `cursio automation {verb} NAME`"));
    };
    let name = name.clone();
    let said = |flag: &str| args.option(&[flag]).map(str::to_string);
    let queue = match (args.flag(&["--queue"]), args.flag(&["--skip"])) {
        (true, true) => return Err("`--queue` and `--skip` say opposite things: give one".to_string()),
        (true, false) => Some(true),
        (false, true) => Some(false),
        (false, false) => None,
    };
    let fields = AutomationFields { when: said("--when"), project: said("--project"), agent: said("--agent"), prompt: said("--prompt"), command: said("--command"), queue };
    match verb {
        "add" => {
            if args.option(&["--rename"]).is_some() {
                return Err("`--rename` is for `cursio automation edit`: a new automation is called NAME".to_string());
            }
            if fields.when.as_deref().is_none_or(|when| when.trim().is_empty()) {
                return Err("when should it run? `--when \"daily 09:00\"` (`cursio schedule check \"TIME\"` reads a time)".to_string());
            }
            Ok(Automation::Add { name, fields })
        }
        "edit" => {
            let rename = said("--rename");
            if rename.is_none() && fields == AutomationFields::default() {
                return Err(format!("what should change? `cursio automation edit {name} --when \"daily 09:00\"` (see `cursio schedule --help` for the others)"));
            }
            Ok(Automation::Edit { name, rename, fields })
        }
        "remove" => {
            if args.options(VALUED).len() + usize::from(args.flag(&["--queue", "--skip"])) > 0 {
                return Err("`cursio automation remove NAME` takes a name and nothing else".to_string());
            }
            Ok(Automation::Remove { name })
        }
        other => Err(format!("`{other}` is not something to do with automations")),
    }
}

/// The automation that the config has under `name`, by the way the reader names them (their spaces and their case).
pub(crate) fn find<'a>(config: &'a Config, name: &str) -> Option<&'a ScheduleConfig> {
    let wanted = config::rig_held(name);
    config.schedules.list.iter().find(|schedule| config::rig_held(&schedule.name) == wanted)
}

/// What the form of an automation says once `fields` are laid over the entry that there is now (`old`): a key that is not said stays, and one that is said empty goes. The keys that the form
/// does not know (the time zone, the computer, the limit, whether it is on) are not touched: they are not here, and `UpdateSchedule` leaves them as they are. The check line and the line of what it is for are not said by these verbs, so an edit carries the entry's own over and does not blank them.
pub(crate) fn merged(old: Option<&ScheduleConfig>, name: &str, rename: Option<&str>, fields: &AutomationFields) -> ScheduleFields {
    let kept = |said: &Option<String>, was: Option<&Option<String>>| said.clone().or_else(|| was.and_then(Clone::clone));
    ScheduleFields {
        name: rename.unwrap_or(name).to_string(),
        when: fields.when.clone().or_else(|| old.map(|old| old.when.clone())).unwrap_or_default(),
        project: kept(&fields.project, old.map(|old| &old.project)),
        agent: kept(&fields.agent, old.map(|old| &old.agent)),
        prompt: kept(&fields.prompt, old.map(|old| &old.prompt)),
        command: kept(&fields.command, old.map(|old| &old.command)),
        only_if: old.and_then(|old| old.only_if.clone()),
        about: old.and_then(|old| old.about.clone()),
        queue: fields.queue.unwrap_or_else(|| old.is_some_and(|old| matches!(old.on_overlap, config::Overlap::Queue))),
        // An agent's ask names neither a zone nor a Computer: a new entry has this computer's clock and this computer, and an old one keeps its own.
        tz: None,
        machine: None,
    }
}

/// The change to the config that `what` is, against the config as it is now: or why it cannot be (an add of a name that is taken, an edit or a remove of one that is not there).
/// What the reader would not keep (a `when` that is no time, nothing to start) is said by `config_edit::apply` when the change is made.
pub(crate) fn change_of(what: &Automation, config: &Config) -> Result<Change, String> {
    match what {
        Automation::Add { name, fields } => {
            if find(config, name).is_some() {
                return Err(format!("an automation called {} is there already: `cursio automation edit {}` changes it", config::rig_word(name), config::rig_word(name)));
            }
            Ok(Change::AddSchedule(merged(None, name, None, fields)))
        }
        Automation::Edit { name, rename, fields } => {
            let old = find(config, name).ok_or_else(|| no_such(name, config))?;
            Ok(Change::UpdateSchedule { name: name.clone(), fields: merged(Some(old), name, rename.as_deref(), fields) })
        }
        Automation::Remove { name } => {
            find(config, name).ok_or_else(|| no_such(name, config))?;
            Ok(Change::RemoveSchedule(name.clone()))
        }
    }
}

/// What an edit or a remove of a name that is not there is told: the names that are (the first twenty of them), so that an agent with no way to list them can ask again.
fn no_such(name: &str, config: &Config) -> String {
    const MOST_NAMES: usize = 20;
    let names: Vec<String> = config.schedules.list.iter().map(|schedule| config::rig_word(&schedule.name)).collect();
    let there = match names.len() {
        0 => "there are none".to_string(),
        count if count <= MOST_NAMES => format!("there are: {}", names.join(", ")),
        count => format!("there are {count}, the first of them: {}", names[..MOST_NAMES].join(", ")),
    };
    format!("no automation is called {}: {there}", config::rig_word(name))
}

/// What a person is told when the change has been written.
pub(crate) fn done_words(what: &Automation) -> String {
    let (name, done) = match what {
        Automation::Add { name, .. } => (name.as_str(), "made"),
        Automation::Edit { name, rename, .. } => (rename.as_deref().unwrap_or(name), "changed"),
        Automation::Remove { name } => (name.as_str(), "removed"),
    };
    format!("{}: {done} (the session server reads the config again by itself, within a second)", config::rig_word(name))
}

/// Writes the change that `what` is, as a person's command does.
pub(crate) fn write(what: &Automation) -> Result<String, String> {
    let (config, _problem) = Config::load();
    config_edit::save(&[change_of(what, &config)?])?;
    Ok(done_words(what))
}

/// The refusal for a command that names another computer when it is run in a pane of Cursio or for an agent, and none for any other: `--machine` hands the command to Cursio on that computer,
/// where it would run as a person's, with no pane that the server could look at and so no card.
pub(crate) fn far_refusal(words: &[String], in_a_pane: bool, for_an_agent: bool) -> Option<String> {
    let makes = words.first().is_some_and(|verb| matches!(verb.as_str(), "add" | "edit" | "remove"));
    (makes && (in_a_pane || for_an_agent)).then(|| NOT_ELSEWHERE.to_string())
}

/// `far_refusal` for this process: whether it runs in a pane of Cursio (`CURSIO_PANE`) or for an agent (`CURSIO_CALLER`).
pub(crate) fn far_refusal_here(words: &[String]) -> Option<String> {
    let in_a_pane = std::env::var_os("CURSIO_PANE").is_some_and(|value| !value.is_empty());
    let for_an_agent = std::env::var(CALLER_VARIABLE).is_ok_and(|value| value == CALLER_IS_AGENT);
    far_refusal(words, in_a_pane, for_an_agent)
}

/// `cursio automation add|edit|remove`: what it printed is on standard output, and what it ended with is the exit.
pub(crate) fn command(verb: &str, rest: &[String]) -> Result<i32, String> {
    let what = read(verb, rest)?;
    let from = crate::control::current_pane();
    let agent = std::env::var(CALLER_VARIABLE).is_ok_and(|value| value == CALLER_IS_AGENT);
    // No pane and no word of an agent's is a terminal of the person's own: nothing is asked, and the session server need not be there.
    if from.is_some() || agent {
        let mut line = Line::open(false).map_err(|error| format!("no session server to ask the person ({})", crate::io_words::why(&error)))?;
        if !line.serves(READS_AUTOMATION) {
            return Err(OLDER_SERVER.to_string());
        }
        match line.call(&Request::Automation { what: what.clone(), from, agent }).map_err(|error| format!("the session server did not answer: {}", crate::io_words::why(&error)))? {
            Reply::Automation { by_person: false, said } => {
                println!("{said}");
                return Ok(0);
            }
            // A person's own shell in a pane of Cursio: the server looked, and nothing is asked.
            Reply::Automation { by_person: true, .. } => {}
            Reply::Error { message, .. } => {
                eprintln!("cursio: {message}");
                return Ok(if message.starts_with(REFUSED) { EXIT_REFUSED } else { 1 });
            }
            _ => return Err("the session server answered something else".to_string()),
        }
    }
    println!("{}", write(&what)?);
    Ok(0)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod sketch_tests;
