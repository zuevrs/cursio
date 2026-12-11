//! Offered and shown, both ways. What an agent says it has when its session begins is held against what its Thread learns of it (the settings), and the settings against what the footer lets
//! a person send (the model's menu, its levels, the mode, the other options). A value that the agent offered and no row sends is a setting that is only on the agent's own screen; a row
//! that sends a value the agent never listed is a pick that the agent would refuse. Each test lists every fault of every recording at once, so a new agent version that adds a level, a
//! mode or an option reads as one red test with its words.

use super::kit::*;
use crate::chat_options;
use crate::vendors::VendorId;

/// An option that the agent offered and its Thread does not learn whole, with the agent's own reason it is left out. Each line is one fact about one agent's start; a new line needs a reason
/// that can be read in the agent's card (`learn_vendor_settings`) or in what the agent said.
const NOT_LEARNED: [(VendorId, &str, &str); 1] = [(VendorId::Pi, "mode", "pi's modes are its thinking levels (it has no mode of the kind a person asks permission by), and the level control draws them")];

/// A learned setting, or one of its values, that no row of the footer sends, with the reason. The setting is then reachable only on the agent's own screen (`screen_only.md` of the
/// pack lists the same facts for a person).
const NOT_SHOWN: [(VendorId, &str, &str); 0] = [];

/// A row that sends something the agent did not list as a value of that setting, with the reason (the Thread's own pick: it is told to the agent in the agent's words).
const NOT_OFFERED: [(VendorId, &str, &str); 0] = [];

fn excused(table: &[(VendorId, &str, &str)], agent: VendorId, key: &str) -> bool {
    table.iter().any(|(who, id, _)| *who == agent && *id == key)
}

/// What the Thread learned, held against what the recording says that the agent offered, as lines of faults.
pub(super) fn learned_vs_offered(thread: &Thread, rec: &Recording) -> Vec<String> {
    let mut said = Vec::new();
    for offered in rec.options() {
        if excused(&NOT_LEARNED, thread.agent, &offered.id) {
            continue;
        }
        let Some(setting) = thread.setting(&offered.id) else {
            said.push(format!("option {} ({} values) is not learned", offered.id, offered.values.len()));
            continue;
        };
        // An agent that says the model it is on and lists no other (Devin) has that one model.
        let wanted: Vec<String> = if offered.boolean {
            vec!["true".into(), "false".into()]
        } else if offered.values.is_empty() && offered.category == "model" && !offered.current.is_empty() {
            vec![offered.current.clone()]
        } else {
            offered.values.iter().map(|(value, _)| value.clone()).collect()
        };
        let got: Vec<String> = setting.choices.iter().map(|choice| choice.value.clone()).collect();
        if got != wanted {
            said.push(format!("option {}: offered {} values {:?}, learned {} values {:?}", offered.id, wanted.len(), wanted.iter().take(8).collect::<Vec<_>>(), got.len(), got.iter().take(8).collect::<Vec<_>>()));
        }
        if setting.current != offered.current {
            said.push(format!("option {}: offered it at {:?}, learned it at {:?}", offered.id, offered.current, setting.current));
        }
    }
    let has = |category: &str| rec.options().iter().any(|offered| offered.category == category || offered.id == category);
    let (modes, mode_now) = rec.legacy_modes();
    if !modes.is_empty() && !has("mode") && !excused(&NOT_LEARNED, thread.agent, "mode") {
        match thread.settings.iter().find(|setting| setting.category == "mode" || setting.id == "mode") {
            None => said.push(format!("{} legacy modes are not learned", modes.len())),
            Some(setting) => {
                let got: Vec<String> = setting.choices.iter().map(|choice| choice.value.clone()).collect();
                if got != modes {
                    said.push(format!("legacy modes {modes:?}, learned {got:?}"));
                }
                if Some(&setting.current) != mode_now.as_ref() {
                    said.push(format!("legacy mode now {mode_now:?}, learned {:?}", setting.current));
                }
            }
        }
    }
    let (models, model_now) = rec.legacy_models();
    if !models.is_empty() && !has("model") && !excused(&NOT_LEARNED, thread.agent, "model") {
        match thread.settings.iter().find(|setting| setting.category == "model" || setting.id == "model") {
            None => said.push(format!("{} legacy models are not learned", models.len())),
            Some(setting) => {
                let got: Vec<String> = setting.choices.iter().map(|choice| choice.value.clone()).collect();
                if got != models {
                    said.push(format!("legacy models {} ids, learned {} ids", models.len(), got.len()));
                }
                if Some(&setting.current) != model_now.as_ref() {
                    said.push(format!("legacy model now {model_now:?}, learned {:?}", setting.current));
                }
            }
        }
    }
    said
}

/// What the footer sends, held against what the Thread learned, as lines of faults: a setting with no control, a value with no row, a row for a value that is not one.
pub(super) fn controls_vs_settings(thread: &Thread) -> Vec<String> {
    let footer = thread.footer();
    let sends = sendable(&footer);
    let forced = footer.model.as_ref().and_then(|model| model.forced.as_ref()).map(|forced| forced.id.clone());
    let mut said = Vec::new();
    for setting in &thread.settings {
        if forced.as_deref() == Some(setting.id.as_str()) {
            continue;
        }
        if !sends.iter().any(|(id, _, _)| *id == setting.id) {
            if !excused(&NOT_SHOWN, thread.agent, &setting.id) {
                said.push(format!("{} ({} values) has no control", setting.id, setting.choices.len()));
            }
            continue;
        }
        let missing: Vec<&str> = setting
            .choices
            .iter()
            .filter(|choice| !sends.iter().any(|(id, value, _)| *id == setting.id && *value == choice.value))
            .map(|choice| choice.value.as_str())
            .collect();
        if !missing.is_empty() && !excused(&NOT_SHOWN, thread.agent, &setting.id) {
            said.push(format!("{}: {} of {} values have no row: {:?}", setting.id, missing.len(), setting.choices.len(), missing.iter().take(6).collect::<Vec<_>>()));
        }
    }
    for (id, value, place) in &sends {
        match thread.setting(id) {
            None => said.push(format!("{place} sends {id}={value}, but the agent never listed {id}")),
            Some(setting) if !setting.choices.iter().any(|choice| choice.value == *value) && !excused(&NOT_OFFERED, thread.agent, id) => {
                said.push(format!("{place} sends {id}={value}, which is not among the {} values the agent listed", setting.choices.len()));
            }
            Some(_) => {}
        }
    }
    said
}

/// Where the footer lights a row, as `(setting id, value)`.
pub(super) fn lit(footer: &chat_options::Footer) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(model) = &footer.model {
        out.extend(model.rows.iter().filter(|row| row.current).map(|row| (model.id.clone(), row.value.clone())));
        if let Some(id) = &model.levels_id {
            out.extend(model.levels.iter().filter(|level| level.current).map(|level| (id.clone(), level.value.clone())));
        }
        if let Some(context) = &model.context {
            out.extend(context.rows.iter().filter(|row| row.current).map(|row| (context.id.clone(), row.value.clone())));
        }
    }
    if let Some(mode) = &footer.mode {
        out.extend(mode.rows.iter().filter(|row| row.current).map(|row| (mode.id.clone(), row.value.clone())));
    }
    for control in footer.others.iter().filter(|control| !footer.in_model_menu(control)).chain(footer.model.iter().filter_map(|model| model.fast.as_ref())) {
        match &control.kind {
            chat_options::OtherKind::Switch { on, on_value, off_value } => out.push((control.id.clone(), if *on { on_value.clone() } else { off_value.clone() })),
            chat_options::OtherKind::Values => out.extend(control.rows.iter().filter(|row| row.current).map(|row| (control.id.clone(), row.value.clone()))),
        }
    }
    out
}

/// Whether the rows that are lit say what the agent said is on, as lines of faults: for each setting whose current value has a row, that row is lit and no other row of the setting is.
pub(super) fn lit_vs_current(thread: &Thread) -> Vec<String> {
    let footer = thread.footer();
    let sends = sendable(&footer);
    let lit = lit(&footer);
    let mut said = Vec::new();
    for setting in &thread.settings {
        if !sends.iter().any(|(id, value, _)| *id == setting.id && *value == setting.current) {
            let others: Vec<&String> = lit.iter().filter(|(id, _)| *id == setting.id).map(|(_, value)| value).collect();
            if !others.is_empty() {
                said.push(format!("{} is at {:?}, which no row sends, but {:?} is lit", setting.id, setting.current, others));
            }
            continue;
        }
        let on: Vec<&String> = lit.iter().filter(|(id, _)| *id == setting.id).map(|(_, value)| value).collect();
        if on.as_slice() != [&setting.current] {
            said.push(format!("{} is at {:?}, but the lit rows are {:?}", setting.id, setting.current, on));
        }
    }
    said
}

fn check(rows: impl Iterator<Item = &'static Shape>, fault: impl Fn(&Thread, &Recording) -> Vec<String>, what: &str) {
    let mut said = Vec::new();
    for shape in rows {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        said.extend(fault(&thread, &rec).into_iter().map(|line| format!("{} ({}): {line}", thread.name(), shape.file.rsplit('/').next().unwrap_or(shape.file))));
    }
    assert!(said.is_empty(), "{what}:\n{}", said.join("\n"));
}

#[test]
fn every_option_an_agent_offers_is_learned_by_its_thread_with_the_values_it_listed_and_the_one_it_is_at() {
    check(starts(), learned_vs_offered, "what an agent offered at the start and its Thread did not learn");
}

#[test]
fn every_setting_a_thread_learned_has_a_control_with_a_row_for_each_value_and_no_row_for_another() {
    check(starts(), |thread, _| controls_vs_settings(thread), "what the footer cannot send, or sends that the agent never listed");
}

#[test]
fn the_rows_that_are_lit_are_the_values_the_agent_said_are_on() {
    check(starts().chain(REOPENED.iter()), |thread, _| lit_vs_current(thread), "a chip or row that says another value than the agent's");
}
