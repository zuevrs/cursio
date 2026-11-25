//! The models that the person left out of an agent's list of models (`[model_hidden]`; Settings, Agents, the page of an agent, under Model). What the config says is held when a Thread
//! is made, and what the window says after that (`set_model_hidden`). The list of the Thread (`calm_rows`, `leave_out`) and the lists of the other agents in the first menu (`tabs_view`)
//! leave them out, and the model that is in use is never left out of its own list. Nothing is written here and no agent is asked: a model that is left out is still the agent's own.

use super::*;
use std::collections::BTreeMap;

/// `control` as the list of models shows it with `hidden` left out: the rows of those values are not there, but the row of the model in use is, whatever the file says. A value that no
/// row has leaves out nothing.
pub(super) fn leave_out(control: &mut chat_options::ModelControl, hidden: &[String]) {
    if !hidden.is_empty() {
        control.rows.retain(|row| row.current || !hidden.contains(&row.value));
    }
}

impl ChatView {
    /// What the config says of the models that the lists leave out, as the window gives it when the file changed.
    pub fn set_model_hidden(&mut self, hidden: &BTreeMap<String, Vec<String>>) {
        self.hidden = hidden.clone();
    }

    /// The models that the list of the agent with this card's key leaves out.
    pub(super) fn hidden_of(&self, key: &str) -> &[String] {
        self.hidden.get(key).map_or(&[], Vec::as_slice)
    }

    /// The models that the list of the agent that goes by this name leaves out: none for an agent that is no card, which has no key to be hidden under.
    pub(super) fn hidden_for(&self, who: &str) -> &[String] {
        crate::vendors::by_name(who).map_or(&[][..], |vendor| self.hidden_of(vendor.spec().key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_options::{ModelControl, ModelRow};

    fn row(value: &str, current: bool) -> ModelRow {
        ModelRow { value: value.to_string(), title: value.to_string(), tip: None, thinks: false, group: String::new(), current }
    }

    fn control(rows: Vec<ModelRow>) -> ModelControl {
        ModelControl {
            id: "model".into(),
            chip: String::new(),
            level: None,
            mark: String::new(),
            searchable: false,
            rows,
            levels_id: None,
            levels_title: String::new(),
            levels: Vec::new(),
            levels_note: None,
            fast: None,
            context: None,
            forced: None,
            ran: None,
            recommended: Vec::new(),
            efforts: Vec::new(),
        }
    }

    fn values(control: &ModelControl) -> Vec<&str> {
        control.rows.iter().map(|row| row.value.as_str()).collect()
    }

    fn hidden(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn nothing_hidden_is_the_list_as_it_was() {
        let mut list = control(vec![row("opus", true), row("sonnet", false), row("haiku", false)]);
        let before = list.clone();
        leave_out(&mut list, &[]);
        assert_eq!(list, before);
        leave_out(&mut list, &hidden(&["not-a-model"]));
        assert_eq!(list, before, "a value that no row has leaves out nothing");
    }

    #[test]
    fn a_hidden_model_has_no_row_and_the_others_keep_their_order() {
        let mut list = control(vec![row("opus", true), row("sonnet", false), row("haiku", false), row("fable", false)]);
        leave_out(&mut list, &hidden(&["haiku", "sonnet"]));
        assert_eq!(values(&list), ["opus", "fable"]);
    }

    #[test]
    fn the_model_in_use_is_never_left_out_of_its_own_list() {
        let mut list = control(vec![row("opus", true), row("sonnet", false)]);
        leave_out(&mut list, &hidden(&["opus", "sonnet"]));
        assert_eq!(values(&list), ["opus"]);
    }
}
