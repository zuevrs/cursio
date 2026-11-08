//! A Thread's pick of the effort, for an agent whose own settings force a level (`build196_claude_pick_beats_forced`, e1 and e2; A635, A656).
//!
//! Claude Code reads `CLAUDE_CODE_EFFORT_LEVEL` from the person's settings file, and that level beats the adapter's `session/set_config_option effort`, the `--effort` flag and the process's own
//! environment: a pick in the Thread did nothing, and the footer said so in a sentence that named the variable. What beats the file is the settings of the flag layer
//! (`--settings '{"env":{...}}'`), and claude-agent-acp 0.99.0 reads them from `_meta.claudeCode.options.settings` of `session/new`, `session/load`, `session/resume` and `session/fork`; it
//! rebuilds its program, with the history kept, when a session that is asked for again has other settings (`.par/ref/claude_effort/`). So every request that opens a session or goes back to
//! one carries the level in that `_meta` (`Engine::with_forced_level`, in `session.rs` beside `with_extra_dirs`): the Thread's own pick, else the level that the file forces.
//!
//! The card says which adapter has the door, from which version, and where its settings stand in `_meta` (`vendors::forced_effort::LevelDoor`). An adapter without it, another agent and a
//! folder that is not on this computer get no `_meta`, and a pick goes as it always went.

use super::*;
use crate::vendors::forced_effort::LevelDoor;

/// What the engine keeps for the door.
#[derive(Default)]
pub(super) struct Level {
    /// The card's door, where the adapter said, when it started, that it has it.
    pub(super) door: Option<LevelDoor>,
    /// The key that the level is told by (`CLAUDE_CODE_EFFORT_LEVEL`).
    pub(super) key: &'static str,
    /// The Thread's own pick, in the words of the key (`low`, `unset`): it outranks the level that the file forces at every start of the program.
    pub(super) pick: Option<String>,
    /// The level that the program that runs was started with through the door, in the words of the key: none where nothing forces a level.
    pub(super) now: Option<String>,
}

impl Engine {
    /// The adapter said who it is: whether it has the door that the card names (`LevelDoor::opens_for`).
    pub(super) fn learn_level_door(&mut self, info: Option<&Value>) {
        let name = info.and_then(|info| text(info, "name")).unwrap_or_default();
        let version = info.and_then(|info| text(info, "version")).unwrap_or_default();
        let forced = self.vendor().and_then(|card| card.forced_effort);
        self.level.door = forced.and_then(|forced| forced.door).filter(|door| door.opens_for(name, version));
        self.level.key = forced.map_or("", |forced| forced.key);
    }
}
