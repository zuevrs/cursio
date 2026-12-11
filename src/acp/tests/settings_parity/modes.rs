//! Modes. What each mode of an agent is called, which one it is in, and what the chip and the rows of its Thread say, held against what the agent listed: the rows are the agent's own
//! modes in the agent's own words and order, the chip names the one it is in, a mode chosen in the Thread asks for the agent's own id, and a mode that the agent says it is in later
//! (the person changed it on the agent's own screen, or the agent changed it itself) is the one the chip shows after the next message. An agent that lists no mode has no mode control.

use super::kit::*;
use super::*;
use crate::vendors::VendorId;

/// The modes an agent listed: the id of the option (or `mode` for the older `modes` object), each value with its own name, and the one it said it is in.
pub(super) struct ModeList {
    pub id: String,
    pub values: Vec<(String, String)>,
    pub current: String,
    /// Whether the agent said them as an option (`session/set_config_option`) and not as the older `modes` object (`session/set_mode`).
    pub as_option: bool,
}

/// The agents whose older `modes` object is their thinking levels and not a mode of the kind that asks before it acts: pi lists `off` there, and the level control draws it.
const LEVELS_NOT_MODES: [VendorId; 1] = [VendorId::Pi];

/// The modes that `rec` lists for `agent`, or none for an agent that has no mode to choose.
pub(super) fn modes_of_agent(agent: VendorId, rec: &Recording) -> Option<ModeList> {
    modes_of(rec).filter(|_| !LEVELS_NOT_MODES.contains(&agent))
}

/// The modes that `rec` lists, whatever the agent calls them.
fn modes_of(rec: &Recording) -> Option<ModeList> {
    if let Some(offered) = rec.options().into_iter().find(|offered| offered.category == "mode" && !offered.values.is_empty()) {
        return Some(ModeList { id: offered.id, values: offered.values, current: offered.current, as_option: true });
    }
    let list = rec.opened["modes"]["availableModes"].as_array()?;
    let values: Vec<(String, String)> = list.iter().filter_map(|mode| Some((mode["id"].as_str()?.to_string(), mode["name"].as_str().unwrap_or_default().to_string()))).collect();
    (!values.is_empty()).then(|| ModeList { id: "mode".into(), values, current: rec.opened["modes"]["currentModeId"].as_str().unwrap_or_default().to_string(), as_option: false })
}

/// The value of the mode that the chip says it is in, by the row that is lit.
fn mode_now(thread: &Thread) -> Option<String> {
    thread.footer().mode.and_then(|mode| mode.rows.iter().find(|row| row.current).map(|row| row.value.clone()))
}

/// An agent whose Thread words one of its modes differently from the agent, with the reason. A row here is the Thread's own word for what the agent calls something else; every
/// other row is the agent's word, letter for letter.
const REWORDED: [(VendorId, &str, &str); 0] = [];

/// An agent that lists modes and has no mode control in its Thread, with the reason (the control that stands for them, in the agent's words).
const NO_MODE_CONTROL: [(VendorId, &str); 0] = [];

#[test]
fn the_mode_rows_are_the_agents_own_modes_in_its_own_words_and_the_chip_names_the_one_it_is_in() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let footer = thread.footer();
        match (modes_of_agent(shape.agent, &rec), footer.mode) {
            (None, None) => {}
            (None, Some(mode)) => faults.push(format!("{name}: the agent lists no mode, and the Thread draws a mode control of {} rows ({})", mode.rows.len(), mode.id)),
            (Some(list), None) => {
                if !NO_MODE_CONTROL.iter().any(|(who, _)| *who == shape.agent) {
                    faults.push(format!("{name}: the agent lists {} modes ({}), and the Thread draws no mode control", list.values.len(), list.id));
                }
            }
            (Some(list), Some(mode)) => {
                if mode.id != list.id {
                    faults.push(format!("{name}: the mode control asks for {:?}, and the agent's mode is {:?}", mode.id, list.id));
                }
                let rows: Vec<(String, String)> = mode.rows.iter().map(|row| (row.value.clone(), row.title.clone())).collect();
                let reworded = |value: &str| REWORDED.iter().any(|(who, own, _)| *who == shape.agent && *own == value);
                let got: Vec<&str> = rows.iter().map(|(value, _)| value.as_str()).collect();
                let wanted: Vec<&str> = list.values.iter().map(|(value, _)| value.as_str()).collect();
                if got != wanted {
                    faults.push(format!("{name}: the agent's modes are {wanted:?} and the rows are {got:?}"));
                }
                for (value, title) in &rows {
                    let own = list.values.iter().find(|(listed, _)| listed == value).map(|(_, own)| own.as_str());
                    if own.is_some_and(|own| own != title && !reworded(value)) {
                        faults.push(format!("{name}: the mode {value} is {own:?} to the agent and {title:?} on its row"));
                    }
                }
                let now: Vec<&str> = mode.rows.iter().filter(|row| row.current).map(|row| row.value.as_str()).collect();
                if now != [list.current.as_str()] {
                    faults.push(format!("{name}: the agent is in {:?} and the lit rows are {now:?}", list.current));
                }
                let chip_wanted = list.values.iter().find(|(value, _)| *value == list.current).map(|(_, own)| own.as_str());
                if chip_wanted.is_some_and(|own| own != mode.chip && !reworded(&list.current)) {
                    faults.push(format!("{name}: the agent is in {:?} and the chip says {:?}", chip_wanted.unwrap_or_default(), mode.chip));
                }
            }
        }
    }
    no_faults(faults, "a mode control that does not say what the agent said");
}

#[test]
fn a_mode_chosen_in_the_thread_asks_for_the_agents_own_id_in_the_agents_own_method() {
    let mut faults = Vec::new();
    let mut asked = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let Some(list) = modes_of_agent(shape.agent, &rec) else { continue };
        let mut thread = begin(shape.agent, &rec);
        let name = thread.name();
        for (value, _) in list.values.iter().filter(|(value, _)| *value != list.current) {
            let before = thread.talk.sent.len();
            let request = thread.set(&list.id, value);
            if thread.talk.sent.len() == before {
                faults.push(format!("{name}: choosing the mode {value} asks the agent for nothing"));
                continue;
            }
            asked += 1;
            let (method, params) = (request["method"].as_str().unwrap_or_default(), &request["params"]);
            let right = if list.as_option { method == "session/set_config_option" && params["configId"] == list.id.as_str() && params["value"] == value.as_str() } else { method == "session/set_mode" && params["modeId"] == value.as_str() };
            if !right {
                faults.push(format!("{name}: the mode {value} of {:?} is asked as {method} {params}", list.id));
            }
            thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": {}}));
            thread.hear();
            if mode_now(&thread).as_deref() != Some(value.as_str()) {
                faults.push(format!("{name}: after the mode {value} was chosen the chip says {:?}", mode_now(&thread)));
            }
        }
    }
    assert!(asked >= 20, "only {asked} mode changes were asked for");
    no_faults(faults, "a mode that the Thread does not ask for as the agent worded it");
}

#[test]
fn a_mode_the_agent_says_it_is_in_later_is_the_one_the_chip_shows_by_either_of_the_two_messages() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let Some(list) = modes_of_agent(shape.agent, &rec) else { continue };
        let name = shape.agent.spec().display_name;
        let others: Vec<&String> = list.values.iter().map(|(value, _)| value).filter(|value| **value != list.current).collect();
        for target in [others.first(), others.last()].into_iter().flatten() {
            // `current_mode_update`: the one message that every agent with modes may send.
            let mut thread = begin(shape.agent, &rec);
            thread.talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": target}));
            thread.hear();
            if mode_now(&thread).as_deref() != Some(target.as_str()) {
                faults.push(format!("{name}: after current_mode_update to {target} the chip lights {:?}", mode_now(&thread)));
            }
            // `config_option_update`: the whole list with the mode at the new value, for an agent that lists its modes as an option.
            if list.as_option {
                let mut thread = begin(shape.agent, &rec);
                let mut options = rec.opened["configOptions"].clone();
                for option in options.as_array_mut().into_iter().flatten().filter(|option| option["id"] == list.id.as_str()) {
                    option["currentValue"] = json!(target);
                }
                thread.talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": options}));
                thread.hear();
                if mode_now(&thread).as_deref() != Some(target.as_str()) {
                    faults.push(format!("{name}: after config_option_update to {target} the chip lights {:?}", mode_now(&thread)));
                }
            }
        }
    }
    no_faults(faults, "a mode that the agent changed, and the chip does not say");
}

#[test]
fn the_modes_the_agents_said_in_the_recordings_after_the_session_began_are_what_the_chip_shows() {
    let mut faults = Vec::new();
    let mut heard = 0;
    for shape in &CHANGED {
        let rec = Recording::read(shape.file);
        let Some(list) = modes_of_agent(shape.agent, &rec) else { continue };
        let mut thread = begin(shape.agent, &rec);
        let name = thread.name();
        let file = shape.file.rsplit('/').next().unwrap_or(shape.file);
        for notice in &rec.notices {
            let said = match notice["sessionUpdate"].as_str() {
                Some("current_mode_update") => notice["currentModeId"].as_str().map(str::to_string),
                Some("config_option_update") => notice["configOptions"].as_array().into_iter().flatten().find(|option| option["id"] == list.id.as_str()).and_then(|option| option["currentValue"].as_str().map(str::to_string)),
                _ => None,
            };
            thread.talk.update(notice.clone());
            thread.hear();
            let Some(said) = said.filter(|said| list.values.iter().any(|(value, _)| value == said)) else { continue };
            heard += 1;
            if mode_now(&thread).as_deref() != Some(said.as_str()) {
                faults.push(format!("{name} ({file}): the agent said it is in {said}, the chip lights {:?}", mode_now(&thread)));
            }
        }
    }
    assert!(heard >= 10, "only {heard} recorded notices of a mode were replayed");
    no_faults(faults, "a recorded notice of a mode that the chip does not follow");
}

/// A mode that an agent lists and whose card names no picture for it, with the reason.
const NO_KIND: [(VendorId, &str, &str); 1] = [(VendorId::Droid, "auto-medium", "its line, \"Auto-approves medium-risk actions\", is none of the kinds: no kind says it")];

/// A mode that an agent lists and whose card has no row for what it lets the agent do, with the reason. Hermes Agent's three lines speak of edits only (`Ask before edits.`) and not of a command,
/// so its card reads each as unknown rather than guess (`vendors/hermes.rs`).
const NO_POWER_ROW: [(VendorId, &str, &str); 3] = [
    (VendorId::Hermes, "ask", "its line, \"Ask before edits.\", says nothing of a command"),
    (VendorId::Hermes, "workspace_session", "its line says what is allowed for edits and nothing of a command"),
    (VendorId::Hermes, "session", "its line says what is allowed for edits and nothing of a command"),
];

#[test]
fn every_mode_an_agent_lists_has_a_picture_and_a_power_row_in_its_card_or_the_card_says_why_not() {
    let mut faults = Vec::new();
    let mut seen = 0;
    for shape in starts() {
        let rec = Recording::read(shape.file);
        let Some(list) = modes_of_agent(shape.agent, &rec) else { continue };
        let card = shape.agent.spec();
        let name = card.display_name;
        for (value, _) in &list.values {
            seen += 1;
            // The picture of a row is looked up as the window looks it up (`chat_ui::mode_rows::kind_of`): by the value, then by the setting's own id.
            let kind = card.mode_look.mode_kind(value).or_else(|| card.mode_look.other_kind(&list.id, value));
            if kind.is_none() && !NO_KIND.iter().any(|(who, id, _)| *who == shape.agent && id == value) {
                faults.push(format!("{name}: it lists the mode {value}, and its card names no kind for it"));
            }
            if crate::vendors::power::mode_row(card, value).is_none() && !NO_POWER_ROW.iter().any(|(who, id, _)| *who == shape.agent && id == value) {
                faults.push(format!("{name}: it lists the mode {value}, and its card says nothing of what that lets the agent do"));
            }
        }
    }
    assert!(seen >= 40, "only {seen} listed modes were looked up");
    no_faults(faults, "a mode that the agent lists and its card does not name");
}

/// The agent's own line for each mode it listed, as `(value, line)`: the line on the option's own value and, where that has none, the line of the older list's mode of the same name (Hermes Agent words the
/// same three modes by other ids) or of the same id (Droid says both alike), which is the rule of `engine::mode_notes` written again from the recording.
fn own_lines(rec: &Recording, list: &ModeList) -> Vec<(String, String)> {
    let line_of = |item: &Value| item["description"].as_str().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string);
    let option = rec.opened["configOptions"].as_array().and_then(|options| options.iter().find(|option| option["id"] == list.id.as_str()));
    let older: Vec<(String, String, Option<String>)> = rec.opened["modes"]["availableModes"]
        .as_array()
        .map(|modes| modes.iter().map(|mode| (mode["id"].as_str().unwrap_or_default().to_string(), mode["name"].as_str().unwrap_or_default().to_string(), line_of(mode))).collect())
        .unwrap_or_default();
    list.values
        .iter()
        .filter_map(|(value, name)| {
            let own = option.and_then(|option| option["options"].as_array()).and_then(|items| items.iter().find(|item| item["value"] == value.as_str())).and_then(line_of);
            let borrowed = || {
                let same_name: Vec<_> = older.iter().filter(|(_, other, _)| other.trim().eq_ignore_ascii_case(name.trim())).collect();
                match same_name.as_slice() {
                    [only] => only.2.clone(),
                    [] => older.iter().find(|(id, _, _)| id == value).and_then(|(_, _, line)| line.clone()),
                    _ => None,
                }
            };
            own.or_else(borrowed).map(|line| (value.clone(), line))
        })
        .collect()
}

#[test]
fn a_mode_row_says_the_agents_own_line_for_the_mode_under_its_name_wherever_the_agent_said_one() {
    let mut faults = Vec::new();
    let mut said = 0;
    for shape in starts() {
        let rec = Recording::read(shape.file);
        let Some(list) = modes_of_agent(shape.agent, &rec) else { continue };
        let Some(mode) = begin(shape.agent, &rec).footer().mode else { continue };
        let name = shape.agent.spec().display_name;
        let lines = own_lines(&rec, &list);
        for (value, line) in &lines {
            let Some(row) = mode.rows.iter().find(|row| row.value == *value) else { continue };
            // A line that is the row's own name, or that two rows share, is what the option is and not what the row is (`chat_options::notes_of`); omp's `default` is worded by the window.
            let shared = lines.iter().filter(|(_, other)| other == line).count() > 1;
            let repeats = line == row.title.trim() || line == value;
            let rewritten = crate::vendors::default_mode_note(line).is_some();
            if shared || repeats || rewritten {
                continue;
            }
            said += 1;
            if row.note != *line {
                faults.push(format!("{name}: the mode {value} is {line:?} to the agent and its row says {:?}", row.note));
            }
        }
    }
    assert!(said >= 25, "only {said} lines of modes were compared");
    no_faults(faults, "a mode whose own line the agent said and the row does not");
}
