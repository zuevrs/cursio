//! The level of effort that a person picked last for each agent (`small_jobs::picked`), which is where the next Thread of that agent starts.
//!
//! The slider, a key or a typed `/effort` changes how much the agent thinks in ONE session, and the agent begins the next session at its own level, so a person who had set Medium
//! met the agent's default again in every new Thread. What a person picks by hand is kept here, by the key of the agent's card, in a file of its own beside the lists of the models
//! (`PICKED_FILE`, written whole through `atomic_file`), and a new Thread of that agent asks for it once its agent is up (`Workspace::start_thread_in`, which asks the way a switch of agent
//! asks for the options it carries over: only for a level that the Thread's own model offers). A level that the new Thread cannot take is left out there and stays kept for the next one:
//! only another pick of the person changes it.
//!
//! It is the person's last pick and no word of the table `[agent_start]`, which stays what Settings says: a start that names its effort asks nothing of what is kept here.

use crate::chat::Setting;
use std::collections::BTreeMap;
use std::path::Path;

/// The file in Cursio's folder that keeps, for each agent, the level that was picked last. It holds a pick of the person's and is rewritten by the next one.
const PICKED_FILE: &str = "agent_levels_picked.json";

/// The longest word of a level that is kept: the levels of an agent are a few letters long.
const MOST_LEVEL: usize = 64;

/// What the file holds: the value of the level that was picked last, by the key of each agent's card. Nothing where there is no file or it says nothing that can be read.
fn read(path: &Path) -> BTreeMap<String, String> {
    std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// The person picked the level `level` (the value of the agent's own choice) for the agent with this card key. The same word again writes nothing.
pub(crate) fn level_picked(agent: &str, level: &str) {
    let level = level.trim();
    if agent.is_empty() || level.is_empty() || level.chars().count() > MOST_LEVEL || level.chars().any(char::is_control) {
        return;
    }
    let Some(path) = super::kept_beside(PICKED_FILE) else { return };
    let mut kept = read(&path);
    if kept.get(agent).is_some_and(|was| was == level) {
        return;
    }
    kept.insert(agent.to_string(), level.to_string());
    let Ok(bytes) = serde_json::to_vec(&kept) else { return };
    // The window's own thread asks, so the write does not wait for the disk: what a power cut loses is one pick, which the person makes again.
    crate::atomic_file::write_quick(&path, &bytes, crate::atomic_file::PRIVATE).ok();
}

/// The level that was picked last for the agent with this card key, as the value of the agent's own choice; none where no pick was kept for it.
fn level_picked_for(agent: &str) -> Option<String> {
    let path = super::kept_beside(PICKED_FILE)?;
    read(&path).remove(agent).filter(|level| !level.trim().is_empty())
}

/// What a new Thread of the agent with this card key is asked for once its agent is up: the option of its levels with the level that was picked last, in the form that a Thread is matched
/// to the options that it carries over (no id, the category `thought_level`: the Thread's own option of that kind is asked, and only if it offers the level). None where nothing was picked
/// for the agent, and where `line` is a start that names its own effort (`--effort`, which a profile or the table `[agent_start]` puts there): that word is the person's too, and it holds.
pub(crate) fn asked_of_a_new_thread(agent: &str, line: &str) -> Option<Setting> {
    if line.split_whitespace().any(|word| word == "--effort") {
        return None;
    }
    let level = level_picked_for(agent)?;
    Some(Setting { id: String::new(), name: String::new(), category: "thought_level".to_string(), current: level, choices: Vec::new(), note: String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::small_jobs::keep_in;

    const LINE: &str = "\"$CURSIO_BIN\" acp --name 'Claude Code' -- npx -y @agentclientprotocol/claude-agent-acp";

    /// The fault: a person who set Medium in a Thread found the agent's own level again in the next Thread of the same agent.
    #[test]
    fn the_level_a_person_picked_is_what_the_next_thread_of_that_agent_asks_for() {
        let _disk = keep_in(&crate::testkit::scratch::dir("small-jobs-picked-next"));
        assert_eq!(asked_of_a_new_thread("claude", LINE), None, "nothing was picked: the Thread starts at the agent's own level and asks for nothing");
        level_picked("claude", "medium");
        let asked = asked_of_a_new_thread("claude", LINE).expect("a level was picked for it");
        assert_eq!((asked.id.as_str(), asked.category.as_str(), asked.current.as_str()), ("", "thought_level", "medium"));
        assert_eq!(asked_of_a_new_thread("codex", LINE), None, "a level picked for one agent is no word for another");
        // The last pick stands, and a word that cannot be a level is not kept over it.
        level_picked("claude", "high");
        level_picked("claude", "  ");
        level_picked("claude", "bad\nlevel");
        assert_eq!(level_picked_for("claude"), Some("high".to_string()));
    }

    /// dsh and Devin both have levels that depend on the model, and say them in different words (`off` and `none`): what a person picked for one is no word for the next Thread of the other,
    /// whichever of the names that a Thread of each goes by is looked up.
    #[test]
    fn a_level_picked_for_dsh_is_not_asked_of_devin_and_the_other_way_round() {
        let _disk = keep_in(&crate::testkit::scratch::dir("small-jobs-picked-dsh-devin"));
        let key = |name: &str| crate::vendors::by_name(name).map(|card| card.spec().key).unwrap_or_else(|| panic!("{name} is the name of a card"));
        assert_eq!((key("dsh"), key("Devin"), key("devin-cli")), ("dsh", "devin", "devin"));
        level_picked(key("dsh"), "max");
        assert_eq!(asked_of_a_new_thread(key("Devin"), LINE), None, "what was picked for dsh is no word for Devin");
        level_picked(key("Devin"), "none");
        assert_eq!(asked_of_a_new_thread(key("dsh"), LINE).map(|asked| asked.current), Some("max".to_string()), "and Devin's pick does not take dsh's place");
        assert_eq!(asked_of_a_new_thread(key("devin-cli"), LINE).map(|asked| asked.current), Some("none".to_string()));
    }

    /// The pick is on disk, so a window that is opened later (and a server that was begun again) asks for it too.
    #[test]
    fn the_pick_is_kept_in_a_file_for_the_next_run() {
        let dir = crate::testkit::scratch::dir("small-jobs-picked-disk");
        {
            let _disk = keep_in(&dir);
            level_picked("codex", "xhigh");
        }
        let _again = keep_in(&dir);
        assert_eq!(level_picked_for("codex"), Some("xhigh".to_string()));
        assert_eq!(level_picked_for("claude"), None);
    }

    /// A start that names its own effort (a profile's, or the one Settings holds in `[agent_start]`) is the person's word as well, and it is not asked over.
    #[test]
    fn a_start_that_names_its_effort_asks_nothing_of_the_pick() {
        let _disk = keep_in(&crate::testkit::scratch::dir("small-jobs-picked-line"));
        level_picked("claude", "low");
        for line in ["\"$CURSIO_BIN\" acp --name 'Claude Code' --effort high -- npx agent", "\"$CURSIO_BIN\" acp --effort 'extra high' --mode plan -- npx agent"] {
            assert_eq!(asked_of_a_new_thread("claude", line), None, "{line}");
        }
        assert!(asked_of_a_new_thread("claude", "\"$CURSIO_BIN\" acp --model opus -- npx agent").is_some(), "a model alone leaves the level to the pick");
    }
}
