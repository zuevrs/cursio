//! A trigger for an assistant, made for a scripted run (the step `wake NAME [BRIEF]`, `harness.rs`). Nothing in the product makes a trigger yet, so the card of an assistant's background work has
//! nothing to try and turn on unless a run is given one. An offscreen build only. What it makes is the trigger that any other is: every hour, reading only, SWITCHED OFF, made in the Thread of
//! the assistant that is open, in the files of the run's own (`CURSIO_HOME`). It begins nothing, says yes to nothing and wakes nothing.

use crate::assistant_tasks::record::Access;
use crate::assistant_triggers::make::Make;
use crate::assistant_triggers::record::Quota;
use crate::assistant_triggers::store::Triggers;
use crate::workspace::Workspace;

/// What the step does when it names no brief.
pub(super) const BRIEF: &str = "Look at what changed and say whether it needs a person.";

/// The trigger of the assistant called `who`, and its id; or the words of why none was made.
pub(super) fn make(workspace: &Workspace, who: &str, brief: &str, cx: &gpui_kit::App) -> Result<String, String> {
    let seed = workspace.seed_for_script(who, cx).map_err(|lacks| format!("{who} has no {lacks:?} to make it in"))?;
    let ask = Make {
        assistant: seed.owner,
        folder: seed.folder,
        name: "Watch the build".to_string(),
        when: "every 1h".to_string(),
        tz: None,
        brief: brief.to_string(),
        access: Access::Read,
        source: seed.source,
        quota: Quota::default(),
    };
    let moment = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    let id = Triggers::here().make(&seed.people, &seed.tasks, ask, moment).map_err(|fault| fault.to_string())?;
    Ok(id.as_str().to_string())
}
