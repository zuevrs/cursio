//! What each model of an agent says of its own levels of effort before it is picked (`chat::ModelEfforts`, AIR `reasoningEfforts` on the model's own entry in its option of models).
//!
//! The agent's option of how much it thinks lists the levels of the model that is in use, so the menu could say nothing of another model's levels until that model was picked. A bridge that says them
//! on the entries of its list lets the menu say them first: after a model's name, in one quiet range of its own words (`Low to Max`), and the level that the agent recommends for the model in the
//! row's tooltip. The words are the agent's own: a level has the name that its option of levels gives it (`Footer::efforts` takes them from `ModelControl::levels`), and a level that option does not
//! list (a model that is not the one in use may have more of them) has the id's own spelling, which is how every bridge that says these levels names them (`xhigh` is `Xhigh`).

use super::*;

/// The most letters of the agent's name for a level that a row says: a name that long is cut (`graphemes::head`), so that the range stays a few words at the end of the line.
const MOST_WORD: usize = 24;

/// One model's levels as its row says them: the lowest and the highest, in the agent's own names for them, and the level that the agent recommends for the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelRange {
    /// The model's value: the `ModelRow::value` that the range belongs to.
    pub model: String,
    /// The agent's name for the model's lowest level.
    pub low: String,
    /// The agent's name for the model's highest level.
    pub high: String,
    /// How many levels the model has.
    pub count: usize,
    /// The agent's name for the level that it recommends for the model.
    pub recommended: String,
}

impl ModelRange {
    /// What the row says after the model's name: `Low to Max`, or the name of the level alone where the model has one.
    pub fn words(&self) -> String {
        if self.count < 2 || self.low == self.high {
            self.low.clone()
        } else {
            tr_f!("{low} to {high}", low = self.low.as_str(), high = self.high.as_str())
        }
    }

    /// The line that the model's tooltip adds for the level that the agent recommends.
    pub fn recommended_line(&self) -> String {
        tr_f!("Recommended effort: {level}", level = self.recommended.as_str())
    }
}

impl ModelControl {
    /// What the agent says of the levels of the model `value`, where it says any.
    pub fn range_of(&self, value: &str) -> Option<&ModelRange> {
        self.efforts.iter().find(|range| range.model == value)
    }
}

impl Footer {
    /// Takes what the agent says of each model's own levels (`ChatLog::efforts`) into the model's control, as the range of each row that is one of the agent's models: a model that the table names
    /// and the list does not have, and a level list that names none, are let go of, and nothing is made up for a model that says nothing. Where the agent's own settings force the level
    /// (`ModelControl::forced`) the levels are no choice, and no model says a range. The footer is what it was where the table is empty.
    pub fn efforts(&mut self, table: &[chat::ModelEfforts]) {
        let Some(model) = self.model.as_mut() else { return };
        if model.forced.is_some() {
            model.efforts.clear();
            return;
        }
        let name = |level: &str| {
            let said = model.levels.iter().find(|row| row.value == level).map_or_else(|| capitalize_first(strip_level_prefix(level)), |row| row.label.clone());
            crate::graphemes::head(&said, MOST_WORD).to_string()
        };
        let mut ranges: Vec<ModelRange> = Vec::new();
        for said in table.iter().filter(|said| model.rows.iter().any(|row| row.value == said.model)) {
            // A model that the table names twice has the range of the first.
            if ranges.iter().any(|known| known.model == said.model) {
                continue;
            }
            let (Some(low), Some(high)) = (said.values.first(), said.values.last()) else { continue };
            ranges.push(ModelRange { model: said.model.clone(), low: name(low), high: name(high), count: said.values.len(), recommended: name(&said.recommended) });
        }
        model.efforts = ranges;
    }
}
