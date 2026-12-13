//! What a person chose is theirs until the agent answers the change. While the answer is awaited the agent may still tell a setting at the value that it had before: an
//! update that carries every option and was made before the agent took the change, or the answer to an earlier change of the same setting. Read at its word, the chip
//! of the model goes back to the old one for a moment and then forward again, and a person who chose a model sees the agent undo it. The setting is kept at what the
//! person chose last; the agent's answer to that change, a refusal, or the time that a change may wait (`CHANGE_WITHIN`) decides it, as it always did, and a value that is
//! none of the ones the person moved off is the agent's own word at once. The rule is the same for every road by which an agent says a value: the options it lists
//! (`keep_waiting_changes`) and the mode it names on its own (`kept_for`, read by `mode_is` and `mode_said`).

use super::*;

impl Engine {
    /// The settings that the agent has just told, with each setting that has a change waiting for its answer kept at the value that the person chose last when the agent says
    /// one that the person moved off (the value the setting had before a waiting change, or the value that an earlier waiting change asked for). A change that was taken back
    /// for want of an answer waits for nothing.
    pub(super) fn keep_waiting_changes(&self, settings: &mut [chat::Setting]) {
        for setting in settings.iter_mut() {
            if let Some(kept) = self.kept_for(&setting.id, &setting.current) {
                setting.current = kept;
            }
        }
    }

    /// The value that the person chose last for the setting `id`, when the agent says `said` of it while that change waits for its answer and `said` is one that the person moved off
    /// (what the setting was before a waiting change, or what an earlier waiting change asked for): the agent is not undoing the choice, it is telling what it knew before. None when
    /// nothing waits for the setting, when `said` is what the person chose last, and when it is any other value, which is the agent's own word.
    pub(super) fn kept_for(&self, id: &str, said: &str) -> Option<String> {
        let waiting = || self.changes.iter().filter(|(_, change)| change.id == id && !change.taken_back);
        // The newest change is the one with the largest call number: two may be asked in the same moment of the engine's clock, and a call number is never the same twice.
        let (_, newest) = waiting().max_by_key(|(call, _)| **call)?;
        if said == newest.value {
            return None;
        }
        waiting().any(|(_, change)| change.before == said || change.value == said).then(|| newest.value.clone())
    }
}
