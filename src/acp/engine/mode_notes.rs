//! The words of a mode that an agent says only in its older list of modes. An agent whose mode is an option of its settings (Hermes Agent's `edit_approval_policy`, Droid's `autonomy_level`) lists the same
//! modes again in the older `modes` list of the answer to `session/new`, and the line under each one there is the agent's own (`Ask before edits.`, `Auto-approves only read operations`) while the option's rows have
//! none. The option is the mode (it is what a pick asks the agent to change), so its rows stay as the agent said them; a row that has no line of its own takes the line of the older list's mode that is the same one.
//! The older list comes once, with the session, and the option comes again with every change and every update of the options, so the lines are kept for the session (`Engine::mode_lines`).

use super::*;

/// One mode of the older list, as the agent said it: its id, its name and the line under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    id: String,
    name: String,
    note: String,
}

/// The modes of the older list that an answer has (`modes.availableModes`), none where it has none: no more than a menu holds, each with the words cut as a choice's are.
pub(super) fn listed(said: &Value) -> Option<Vec<Line>> {
    let modes = said.get("modes")?.get("availableModes")?.as_array()?;
    Some(
        modes
            .iter()
            .take(MOST_CHOICES)
            .filter_map(|mode| {
                Some(Line {
                    id: text(mode, "id")?.to_string(),
                    name: crate::graphemes::head(text(mode, "name").unwrap_or_default(), MOST_CHOICE_NAME).to_string(),
                    note: crate::graphemes::head(text(mode, "description").unwrap_or_default().trim(), MOST_CHOICE_NOTE).to_string(),
                })
            })
            .collect(),
    )
}

/// Gives the rows of the mode option the lines of the older list's modes, where the option's own rows have none. A row is matched to a mode of the older list by its name (the values of the two lists differ
/// for Hermes Agent: `ask` and `default` are both `Default`), and by its value where no name is the same (Droid says both alike). A name that two modes of the older list share is no match, and a row
/// that no mode names, or that has a line already, is left as it was.
pub(super) fn borrow_lines(settings: &mut [chat::Setting], older: &[Line]) {
    if older.is_empty() {
        return;
    }
    let Some(mode) = settings.iter_mut().find(|setting| setting.category == "mode" || setting.id == "mode") else {
        return;
    };
    for choice in mode.choices.iter_mut().filter(|choice| choice.note.is_empty()) {
        let name = choice.name.trim();
        let same_name: Vec<&Line> = older.iter().filter(|line| line.name.trim().eq_ignore_ascii_case(name)).collect();
        let line = match same_name.as_slice() {
            [only] => Some(*only),
            [] => older.iter().find(|line| line.id == choice.value),
            _ => None,
        };
        if let Some(line) = line.filter(|line| !line.note.is_empty()) {
            choice.note = line.note.clone();
        }
    }
}
