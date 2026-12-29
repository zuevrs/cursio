//! The ladder of effort, agent by agent. How much the model thinks is a list of levels that each agent words for itself: Claude Code's `Xhigh`, Hermes Agent's `Minimal`, dsh's `Off`,
//! omp's `Auto`. The table below is each agent's ladder as its latest recorded start says it, level and word, so that a level that an agent adds (or takes away) is a red test with its name.
//! The Thread's rows are held to the same words, and what each model of an agent says of its own levels before it is picked (a range after its name) is held to the list of models that
//! says it. What the Settings page of an agent offers to start with is the window's to hold against these levels: a test of the engine does not name the page.

use super::kit::*;
use crate::vendors::VendorId;

/// Each agent's ladder in its newest recorded start: `(the level as the agent takes it, the agent's own word for it)`. An agent with no ladder in its start has none here: Codex lists the
/// levels of a model only with the model that is in use (a router's model has none), and Cursor Agent, Devin, Gemini CLI and Grok say none at all.
const LADDERS: [(VendorId, &[(&str, &str)]); 13] = [
    (VendorId::Claude, &[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max")]),
    (VendorId::Codex, &[]),
    (VendorId::Omp, &[("off", "Off"), ("auto", "Auto"), ("low", "low"), ("medium", "medium"), ("high", "high")]),
    (VendorId::Pi, &[("off", "Thinking: off")]),
    (VendorId::Cursor, &[]),
    (VendorId::OpenCode, &[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("default", "Default")]),
    (VendorId::Dsh, &[("off", "Off"), ("low", "Low"), ("high", "High"), ("max", "Max")]),
    (VendorId::Droid, &[("low", "Low"), ("high", "High"), ("max", "Max")]),
    (VendorId::Hermes, &[("default", "default"), ("none", "none"), ("minimal", "minimal"), ("low", "low"), ("medium", "medium"), ("high", "high"), ("xhigh", "xhigh"), ("max", "max"), ("ultra", "ultra")]),
    (VendorId::Antigravity, &[("low", "Low"), ("high", "High")]),
    (VendorId::Devin, &[]),
    (VendorId::Gemini, &[]),
    (VendorId::Grok, &[]),
];

/// The older start of Codex, which lists its levels as an option of their own (the newer one lists them with each model).
const CODEX_2_3: &[(&str, &str)] = &[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max"), ("ultra", "Ultra")];

/// The Thread's word for a level that is not the agent's letter for letter, with the reason. Each other row is the agent's word, the case of its first letter aside.
const REWORDED: [(VendorId, &str, &str, &str); 1] = [(VendorId::Pi, "off", "Off", "pi's adapter lists its thinking levels as modes, worded `Thinking: off`; the level's own row says `Off` under the title Thinking")];

/// The ladder that `rec` lists: its option of the category `thought_level`, or, for pi, whose adapter says its thinking levels as its modes, those.
fn ladder_of(agent: VendorId, rec: &Recording) -> Vec<(String, String)> {
    if let Some(offered) = rec.options().into_iter().find(|offered| offered.category == "thought_level") {
        return offered.values;
    }
    if agent == VendorId::Pi {
        let modes = rec.opened["modes"]["availableModes"].as_array().cloned().unwrap_or_default();
        return modes.iter().filter_map(|mode| Some((mode["id"].as_str()?.to_string(), mode["name"].as_str().unwrap_or_default().to_string()))).collect();
    }
    Vec::new()
}

fn literal(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().map(|(value, name)| (value.to_string(), name.to_string())).collect()
}

#[test]
fn the_ladder_each_agent_lists_is_the_one_in_the_table_level_for_level_and_word_for_word() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let name = shape.agent.spec().display_name;
        let (_, table) = LADDERS.iter().find(|(agent, _)| *agent == shape.agent).expect("every agent has a row");
        let got = ladder_of(shape.agent, &rec);
        if got != literal(table) {
            faults.push(format!("{name}: its recorded start lists the levels {got:?}, and the table has {table:?}"));
        }
    }
    let older = ladder_of(VendorId::Codex, &Recording::read("core/src/acp/tests/wires/codex-2.3.0-handshake.jsonl"));
    if older != literal(CODEX_2_3) {
        faults.push(format!("Codex (2.3.0): lists the levels {older:?}, and the table has {CODEX_2_3:?}"));
    }
    no_faults(faults, "an agent whose ladder is not the one that was written down");
}

#[test]
fn the_levels_a_thread_shows_are_the_levels_the_agent_listed_in_the_agents_own_words() {
    let mut faults = Vec::new();
    for shape in starts() {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let file = shape.file.rsplit('/').next().unwrap_or(shape.file);
        let ladder = ladder_of(shape.agent, &rec);
        let shown: Vec<(String, String)> = thread.footer().model.map(|model| model.levels.iter().map(|level| (level.value.clone(), level.label.clone())).collect()).unwrap_or_default();
        let values = |rows: &[(String, String)]| rows.iter().map(|(value, _)| value.clone()).collect::<Vec<_>>();
        if values(&shown) != values(&ladder) {
            faults.push(format!("{name} ({file}): the agent lists the levels {:?} and the Thread shows {:?}", values(&ladder), values(&shown)));
            continue;
        }
        for ((value, own), (_, label)) in ladder.iter().zip(&shown) {
            let reworded = REWORDED.iter().any(|(agent, level, words, _)| *agent == shape.agent && *level == value.as_str() && *words == label.as_str());
            if !reworded && !label.eq_ignore_ascii_case(own) {
                faults.push(format!("{name} ({file}): the level {value} is {own:?} to the agent and {label:?} in the Thread"));
            }
        }
    }
    no_faults(faults, "a level that the Thread words differently from its agent");
}

/// The levels that the agent lists for the models it names in its legacy list of models, where it words them as a suffix (`gpt-6.2-sol[high]`): each base model with its levels in order.
fn suffixed_levels(rec: &Recording) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for id in rec.legacy_models().0 {
        let Some((base, rest)) = id.split_once('[') else { continue };
        let level = rest.trim_end_matches(']').to_string();
        match out.iter_mut().find(|(known, _)| *known == base) {
            Some((_, levels)) => levels.push(level),
            None => out.push((base.to_string(), vec![level])),
        }
    }
    out
}

#[test]
fn what_a_model_says_of_its_own_levels_before_it_is_picked_is_what_the_agents_list_of_models_says() {
    let mut faults = Vec::new();
    let mut ranges = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let listed: Vec<String> = rec.options().iter().filter(|offered| offered.category == "model").flat_map(|offered| offered.values.iter().map(|(value, _)| value.clone())).collect();
        for range in &thread.efforts {
            ranges += 1;
            if !listed.contains(&range.model) {
                faults.push(format!("{name}: a range of levels for {}, which is none of the models the agent listed", range.model));
            }
            if range.values.is_empty() || (1..range.values.len()).any(|at| range.values[..at].contains(&range.values[at])) {
                faults.push(format!("{name}: the levels of {} are {:?}", range.model, range.values));
            }
            if !range.recommended.is_empty() && !range.values.contains(&range.recommended) {
                faults.push(format!("{name}: {} recommends {:?}, which is none of its levels {:?}", range.model, range.recommended, range.values));
            }
            if let Some((_, own)) = suffixed_levels(&rec).iter().find(|(base, _)| *base == range.model)
                && *own != range.values
            {
                faults.push(format!("{name}: the agent lists the levels {own:?} for {}, and the Thread says {:?}", range.model, range.values));
            }
        }
        for (id, value) in &thread.recommended {
            let from_options = rec.options().iter().any(|offered| offered.id == *id && offered.has(value));
            if !from_options {
                faults.push(format!("{name}: it recommends {value} for {id}, which the agent did not list"));
            }
        }
        // Where the agent words a model's levels as a suffix of the model's id, every base model that has any is given a range.
        for (base, levels) in suffixed_levels(&rec) {
            if listed.contains(&base) && !thread.efforts.iter().any(|range| range.model == base) && levels.len() > 1 {
                faults.push(format!("{name}: the agent lists {} levels for {base} ({levels:?}), and the Thread says none", levels.len()));
            }
        }
    }
    assert!(ranges >= 10, "only {ranges} ranges of levels were told by all the starts");
    no_faults(faults, "a model that says other levels than its agent listed for it");
}