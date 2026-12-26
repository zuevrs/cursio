//! What the agent says of its models in this Thread, kept for the Computer that is asked whether work that names a model fits here (`models_said`, `dispatch::real::fit_here`): the one place on a Computer
//! where a list of models is heard from the agent that will run the work, for the account that it runs on.
//!
//! The Thread says it as it tells its settings (`told_settings`): the values of the setting that is the model, for the agent's card and the account that the process was begun with (`account_folder`, which
//! moves only when the agent is begun again, and then the new session says its own list). Only a Thread with a window keeps one: a side, that reads for another Thread, is not what a person works in.
//! A list is kept once, so that a Thread that says the same again in each turn writes nothing; the agent that is begun again says it once more, and that is kept again, with the time.

use super::*;

/// What was kept last: the key of the card, the account's name and the value of each model.
pub(super) type Kept = (&'static str, Option<String>, Vec<String>);

impl Engine {
    /// Keeps the models that the agent lists now, for its account, where this Thread has the setting that is the model. A list that fills what a setting takes (`MOST_CHOICES`) was cut, and is not the whole of
    /// what the agent offers: it takes the list that was kept away, for it is no longer the last word.
    pub(super) fn keep_models(&mut self) {
        // omp initially reports only get_state. Publishing it would erase a complete
        // catalog and make every other route look unavailable during discovery.
        if self.models_pending || !self.chat.on || self.opts.side.is_some() {
            return;
        }
        let Some(card) = self.vendor() else { return };
        let Some(setting) = self.settings.iter().find(|setting| setting.id == "model" || setting.category == "model") else { return };
        let models: Vec<String> = if setting.choices.len() < MOST_CHOICES { setting.choices.iter().map(|choice| choice.value.clone()).collect() } else { Vec::new() };
        let account = self.account_folder().and_then(|folder| folder.file_name().map(|name| name.to_string_lossy().into_owned()));
        let said: Kept = (card.key, account, models);
        if self.models_kept.as_ref() == Some(&said) {
            return;
        }
        crate::models_said::keep_in(&self.queue_home(), said.0, said.1.as_deref(), &said.2, crate::limits::now());
        self.models_kept = Some(said);
    }
}
