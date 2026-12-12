//! What a person chose is theirs until the agent answers the change. While the answer is awaited the agent may still tell a setting at the value that it had before: an
//! update that carries every option and was made before the agent took the change, or the answer to an earlier change of the same setting. Read at its word, the chip
//! of the model goes back to the old one for a moment and then forward again, and a person who chose a model sees the agent undo it. The setting is kept at what the
//! person chose last; the agent's answer to that change, a refusal, or the time that a change may wait (`CHANGE_WITHIN`) decides it, as it always did, and a value that is
//! none of the ones the person moved off is the agent's own word at once.

use super::*;

impl Engine {
    /// The settings that the agent has just told, with each setting that has a change waiting for its answer kept at the value that the person chose last when the agent says
    /// one that the person moved off (the value the setting had before a waiting change, or the value that an earlier waiting change asked for). A change that was taken back
    /// for want of an answer waits for nothing.
    pub(super) fn keep_waiting_changes(&self, settings: &mut [chat::Setting]) {
        for setting in settings.iter_mut() {
            let waiting = || self.changes.iter().filter(|(_, change)| change.id == setting.id && !change.taken_back);
            // The newest change is the one with the largest call number: two may be asked in the same moment of the engine's clock, and a call number is never the same twice.
            let Some((_, newest)) = waiting().max_by_key(|(call, _)| **call) else {
                continue;
            };
            if setting.current == newest.value {
                continue;
            }
            if waiting().any(|(_, change)| change.before == setting.current || change.value == setting.current) {
                setting.current = newest.value.clone();
            }
        }
    }
}
