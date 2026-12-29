//! What an agent last said of how much it thinks, kept beside its models (the owner's A1196: the first menu's tab of another agent has the foot of settings that a Thread of that agent has,
//! not only its models).
//!
//! The foot of another agent's tab is made by the function that makes the foot of the Thread's own (`chat_options::footer_in`) from the setting of the levels, as the agent said it. It says
//! it in two places, as it says its models: a Thread of it (`ChatView::model_list_seen`, at every draw of its chip, so only a change is written) and the answer to `session/new` of a read
//! with no Thread (`models_probe`, which tells it with the models). The latest word of the two is kept in memory for the run and on disk in the file of the lists (`KEPT_FILE`, whole
//! through `atomic_file`, with the time it was said).
//!
//! Nothing is made up. An agent that was HEARD and has no levels is another thing than one that was never heard: the first has no foot and the tab says nothing of it, the second has
//! none YET and the tab says that they appear when a Thread opens (`levels_of`: `Some(None)` and `None`).

use super::{OnDisk, held, kept_file, now_secs, on_disk, on_disk_with, write_all};
use crate::chat::Setting;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// What the agents said of their levels in this run, by the key of the card: `None` is an agent that was heard and has none.
pub(super) static HEARD: Mutex<BTreeMap<&'static str, Option<Setting>>> = Mutex::new(BTreeMap::new());

/// What the file keeps of an agent's levels: when they were said (seconds since 1970) and the setting as the agent said it, none where it has no levels.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(super) struct Foot {
    pub(super) at: u64,
    pub(super) levels: Option<Setting>,
}

/// The setting of the levels among what an agent says of its session: the one whose category (or id) is `thought_level`, as `chat_options::footer` finds it.
pub fn levels_in(settings: &[Setting]) -> Option<Setting> {
    settings.iter().find(|setting| setting.category == "thought_level" || setting.id == "thought_level").cloned()
}

/// The agent with this key said what it has of levels: `levels` is its setting of them, or none where it has none. A Thread says it at every draw, so the same word again is not written
/// again; a changed one is, with the time (the level that a Thread of the agent is at is part of it).
pub fn heard(agent: &'static str, levels: Option<Setting>) {
    {
        let mut said = held(&HEARD);
        if said.get(agent) == Some(&levels) {
            return;
        }
        said.insert(agent, levels.clone());
    }
    let Some(path) = kept_file() else { return };
    let mut lists = on_disk(&path);
    let at = now_secs();
    let kept = lists.entry(agent.to_string()).or_insert_with(|| OnDisk { at, models: Vec::new(), foot: None });
    if kept.foot.as_ref().is_some_and(|foot| foot.levels == levels) {
        return;
    }
    kept.foot = Some(Foot { at, levels });
    write_all(&path, lists);
}

/// What the agent with this key last said of its levels: none where it was never heard, `Some(None)` where it was heard and has none. A word of this run comes first and the file's
/// is the one of an earlier run.
pub fn levels_of(agent: &str) -> Option<Option<Setting>> {
    if let Some(levels) = held(&HEARD).get(agent) {
        return Some(levels.clone());
    }
    // Asked at every draw of a Thread whose first menu has tabs: one look at the entry, and no copy of the file's whole list.
    kept_file().and_then(|path| on_disk_with(&path, |lists| lists.get(agent).and_then(|kept| kept.foot.as_ref()).map(|foot| foot.levels.clone())))
}

/// What was heard of the agent with this key is let go, so that a test starts from an agent that was never heard.
#[cfg(any(test, test_support))]
pub fn forget(agent: &str) {
    held(&HEARD).remove(agent);
}

/// What the file keeps of the agent's levels, for a test: when they were said and the setting.
#[cfg(any(test, test_support))]
pub fn kept_on_disk(agent: &str) -> Option<(u64, Option<Setting>)> {
    let kept = on_disk(&kept_file()?).remove(agent)?;
    kept.foot.map(|foot| (foot.at, foot.levels))
}

/// What an earlier run left, written for a test: the levels of the agent and the seconds since 1970 when they were said.
#[cfg(any(test, test_support))]
pub fn kept_for_test(agent: &str, levels: Option<Setting>, at: u64) {
    let Some(path) = kept_file() else { return };
    let mut lists = on_disk(&path);
    lists.entry(agent.to_string()).or_insert_with(|| OnDisk { at, models: Vec::new(), foot: None }).foot = Some(Foot { at, levels });
    write_all(&path, lists);
}
