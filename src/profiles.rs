//! Agent profiles at work (`[[profile]]`, build150 t2, research31d R10). The table is `config::ProfileConfig`; this is what a profile COMES TO: the
//! line that starts its agent with its model, effort and mode, what a Manager is told of it (`cursio agent list`, the MCP tool `agent_list`), and why one
//! cannot be started from.
//!
//! The model, the effort and the mode go on the line of the Thread as Cursio's own options (`cursio acp --model M --effort E --mode D -- AGENT`), which
//! the agent is asked for once its session is up and before its first prompt, and which a start that fails to get (the agent does not offer it) says with
//! the list that it does offer, but for the effort: an effort never changes what the agent may do, so one that the agent does not offer is left out, the agent
//! begins at its own level and the Thread says so in one line. The mode is also what `vendors::power` reads from the line, so a Manager's start by a profile is held to the Manager's own
//! power by the same rule and the same table as every other start (`server_power`): a profile above its Manager is refused whole, never lowered.
//!
//! The cards are the only list of agents: a profile names one and never adds one. An agent that opens only in a Terminal here (no adapter to speak
//! to it as a Thread) takes a model by its own flag and nothing else, so a profile that says an effort or a mode is refused for it, in words, and no
//! pane is made.

use crate::agents::{self, StartLine};
use crate::catalogue::RosterEntry;
use crate::config::{AgentStart, Config, ProfileConfig};
use crate::vendors::{self, VendorId};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::PathBuf;

/// What a profile starts, found in the cards and on this computer: the line of its agent as `agent start` would start it, and the three words that
/// go with it.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub card: VendorId,
    pub start: StartLine,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: Option<String>,
}

/// The agents Cursio knows, by the key that a profile writes, for the words of a refusal.
fn keys() -> String {
    vendors::all().iter().map(|vendor| vendor.spec().key).collect::<Vec<_>>().join(", ")
}

/// The words that say what is wrong with a name, when no profile is called it.
fn no_profile(config: &Config, name: &str) -> String {
    let names: Vec<&str> = config.profiles.iter().map(|profile| profile.name.as_str()).collect();
    if names.is_empty() {
        format!("no profile is called {name}: none is set (Settings, Agents, Profiles)")
    } else {
        format!("no profile is called {name} (profiles: {})", names.join(", "))
    }
}

/// Whether the program of an agent's card is on this computer, in `dirs`.
pub fn is_installed(card: VendorId, dirs: &[PathBuf]) -> bool {
    agents::find(card.spec().tui_binary, dirs).is_some()
}

/// The programs that are found among the ones that agents are started with, as `agent start` looks for them.
pub fn found_in(config: &Config, dirs: &[PathBuf]) -> HashSet<String> {
    let candidates = agents::candidates(config);
    let mut programs: Vec<&str> = candidates.iter().flat_map(agents::Agent::programs).collect();
    programs.sort_unstable();
    programs.dedup();
    agents::installed(&programs, dirs)
}

/// The profile that is called `name`, brought to the line that starts it: its agent must be a card and be on this computer. The words that say why not
/// are the ones a Manager reads.
pub fn resolve(config: &Config, name: &str, dirs: &[PathBuf]) -> Result<Resolved, String> {
    let profile = ProfileConfig::find(&config.profiles, name).ok_or_else(|| no_profile(config, name.trim()))?;
    let card = profile.card().ok_or_else(|| format!("profile {} names {}, which is no agent that Cursio knows ({})", profile.name, profile.agent, keys()))?;
    let spec = card.spec();
    if !is_installed(card, dirs) {
        return Err(format!("profile {} starts {}, which is not installed here (`{}` is not on the path)", profile.name, spec.display_name, spec.tui_binary));
    }
    let found = found_in(config, dirs);
    let start = agents::start_line(&[spec.tui_binary.to_string()], config, &found);
    let thread = match &start {
        StartLine::Thread(_) => true,
        StartLine::AsGiven(command) => agents::acp_command_of(command).is_some(),
    };
    if !thread && (profile.effort.is_some() || profile.mode.is_some()) {
        return Err(format!(
            "profile {} sets an effort or a mode, which only a Thread can take, and {} opens in a Terminal here: leave them out of the profile, or install what runs it as a Thread",
            profile.name, spec.display_name
        ));
    }
    Ok(Resolved { card, start, model: profile.model.clone(), effort: profile.effort.clone(), mode: profile.mode.clone() })
}

/// The whole line that starts a resolved profile: its agent's line with the model (`model`, when it is given, is the one that says another than the
/// profile's own: a Manager's `--model`), the effort and the mode. The second answer says whether it is a Thread's.
pub fn line_for(resolved: &Resolved, model: Option<&str>) -> Result<(String, bool), String> {
    let model = model.or(resolved.model.as_deref());
    line_with(resolved.start.clone(), resolved.card, model, resolved.effort.as_deref(), resolved.mode.as_deref())
}

/// The line of `start`, the start line of the agent of `card`, with a model, an effort and a mode on it: the model by `agent start --model`'s own
/// rule, the other two as Cursio's own words (`with_effort_and_mode`), and the mode as the card writes the id. The window's `+` menu starts a profile
/// from the line of the agent as the window knows it (`catalogue::Entry::start_line`), and `agent start --profile` from the line of `agents::start_line`:
/// this is what the two have in common.
pub fn line_with(start: StartLine, card: VendorId, model: Option<&str>, effort: Option<&str>, mode: Option<&str>) -> Result<(String, bool), String> {
    let (command, is_thread) = crate::control::with_agent_model(start, model)?;
    let mode = mode.map(|mode| card_mode(card, mode));
    let command = with_effort_and_mode(command, effort, mode.as_deref())?;
    Ok((command, is_thread))
}

/// The line of a start that no profile asked for (`Start Thread`, the `+` menu, the default agent): `start` as it is, and where it is a Thread's and the person said what
/// the agent starts with (`[agent_start.KEY]`, `config::AgentStart`), the model, the effort and the mode of that table on it, by the road a profile's start takes
/// (`line_with`): the agent is asked for them once its session is up, a model or a mode that it does not offer ends the start with the list of what it does (an effort that it does
/// not offer is left out and it begins at its own level), and the mode is
/// read from the line by `vendors::power` as any mode is, so a helper never starts with more power than its Manager whatever the table says. A line that is no
/// Thread's, and a table with no word for a start, give `start` as it was.
pub fn line_with_starts(start: StartLine, card: VendorId, starts: Option<&AgentStart>) -> String {
    let own = match &start {
        StartLine::Thread(line) | StartLine::AsGiven(line) => line.clone(),
    };
    let Some(starts) = starts.filter(|starts| starts.has_words()) else {
        return own;
    };
    match line_with(start, card, starts.model.as_deref(), starts.effort.as_deref(), starts.mode.as_deref()) {
        Ok((line, true)) => line,
        _ => own,
    }
}

/// The id of a mode as the card of the agent writes it, for a word that a person typed as the id or as the name in another case (`Plan`, `Accept Edits`).
/// The line carries the card's own id, because the power of the start is read from it there, and the agent is asked for it word for word. A word that
/// no row of the card names is handed on as it is: the agent offers it or refuses it, and nothing is read of it that is not known.
fn card_mode(card: VendorId, word: &str) -> String {
    let word = word.trim();
    let rows = card.spec().power.mode_power;
    if rows.iter().any(|row| row.id == word) {
        return word.to_string();
    }
    match rows.iter().find(|row| row.id.eq_ignore_ascii_case(word) || row.name.eq_ignore_ascii_case(word)) {
        Some(row) => row.id.to_string(),
        None => word.to_string(),
    }
}

/// The line of a Thread with Cursio's own `--effort` and `--mode` put in front of the agent's own words (` -- `), as `--model` is. A line that is no
/// Thread's has nowhere to put them, and says so where one was asked for.
pub fn with_effort_and_mode(command: String, effort: Option<&str>, mode: Option<&str>) -> Result<String, String> {
    let mut words: Vec<String> = Vec::new();
    for (flag, value) in [("--effort", effort), ("--mode", mode)] {
        if let Some(value) = value {
            if value.trim().is_empty() || value.chars().any(char::is_control) {
                return Err(format!("{flag} wants a word"));
            }
            words.push(flag.to_string());
            words.push(value.trim().to_string());
        }
    }
    if words.is_empty() {
        return Ok(command);
    }
    let flags = agents::command_line(&words);
    match command.find(" -- ") {
        Some(at) if agents::acp_command_of(&command).is_some() => Ok(format!("{} {} -- {}", &command[..at], flags, &command[at + 4..])),
        _ => Err("an effort and a mode can only be set for a Thread".to_string()),
    }
}

/// How a profile is said in a list, as the end of `{name}: `: the agent's key, whether it is here, and what it starts with.
pub fn listed(config: &Config, roster: &[RosterEntry]) -> Vec<(ProfileConfig, VendorId, bool)> {
    config
        .profiles
        .iter()
        .filter_map(|profile| {
            let card = profile.card()?;
            let here = roster.iter().find(|entry| entry.id == card.spec().key).is_some_and(|entry| entry.installed);
            Some((profile.clone(), card, here))
        })
        .collect()
}

/// The entries that `agent list --json` adds after the agents, one for each profile whose agent is a card (one that is none cannot be started from
/// and is not offered to a Manager). They have `"profile": true`, which no agent's entry has; a model, an effort or a mode that the profile leaves out
/// is `null`, which says that the agent's own is used.
pub fn json_entries(config: &Config, roster: &[RosterEntry]) -> Vec<Value> {
    listed(config, roster)
        .into_iter()
        .map(|(profile, card, installed)| {
            json!({
                "profile": true,
                "name": profile.name,
                "agent": card.spec().key,
                "installed": installed,
                "model": profile.model,
                "effort": profile.effort,
                "mode": profile.mode,
                "when_to_use": profile.when_to_use,
            })
        })
        .collect()
}

/// The lines that `agent list` says after the agents, one for each profile (none when there is none, so a list without profiles is as it was).
pub fn word_lines(config: &Config, roster: &[RosterEntry]) -> Vec<String> {
    let own = |word: &Option<String>| word.clone().unwrap_or_else(|| "the agent's own".to_string());
    listed(config, roster)
        .into_iter()
        .map(|(profile, card, installed)| {
            let when = profile.when_to_use.as_deref().map(|when| format!(" | when to use: {when}")).unwrap_or_default();
            format!(
                "profile {}: {} ({}) | model: {} | effort: {} | mode: {}{when}",
                profile.name,
                card.spec().key,
                if installed { "installed" } else { "not installed" },
                own(&profile.model),
                own(&profile.effort),
                own(&profile.mode)
            )
        })
        .collect()
}

#[cfg(test)]
#[path = "profiles_tests.rs"]
mod tests;
