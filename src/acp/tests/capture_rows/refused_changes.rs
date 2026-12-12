//! A change of a setting that its agent refuses is told by the names of the menu, in the menu of every agent that Cursio has a recording of (`../captures/`). The agents number their choices as they like:
//! a model of one is a list of words in brackets, of another a path of a provider, of a third two words in a list; the red note that the engine writes holds those ids, and what the window draws
//! of it (`setting_notes::refusal_drawn`) has to find the menu's own words for each of them.

use super::*;

/// A recording of each agent that lists settings of its own, up to its first message.
const MENUS: [&str; 11] = [
    "antigravity-2026-12-10-history",
    "claude-2026-12-10-history",
    "codex-2026-12-10-history",
    "cursor-2026-11-25-long-command",
    "devin-2026-12-11-history",
    "droid-2026-12-10-history",
    "dsh-0.0.1-history",
    "gemini-2026-12-11-history",
    "grok-2026-12-11-history",
    "hermes-1.0.0-history",
    "opencode-2026-12-11-history",
];

/// The red notes of a Thread.
fn red_notes(log: &chat::ChatLog) -> Vec<&str> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Note { text, bad: true } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_refused_change_is_drawn_by_the_names_of_the_menu_for_every_agent_that_has_one() {
    let mut tried = 0;
    let mut renamed = 0;
    for name in MENUS {
        let case = CASES.iter().find(|case| case.name == name).unwrap_or_else(|| panic!("{name} is no case of the table"));
        let steps = steps_of(&read(name));
        let up = steps.iter().position(|step| matches!(step, Step::Say(_))).unwrap_or(steps.len());
        let mut base = Rig::new(case.vendor, None);
        base.run(&steps[..up]);
        for setting in base.log.settings.clone() {
            let Some(choice) = setting.choices.iter().find(|choice| choice.value != setting.current).cloned() else { continue };
            let mut rig = Rig::new(case.vendor, None);
            rig.run(&steps[..up]);
            let before = rig.talk.sent.len();
            rig.input(chat::Input::Set { id: setting.id.clone(), value: choice.value.clone() });
            let Some(asked) = rig.talk.sent[before..].iter().find(|frame| frame["id"].is_u64()).and_then(|frame| frame["id"].as_u64()) else { continue };
            rig.agent(json!({"jsonrpc": "2.0", "id": asked, "error": {"code": -32602, "message": "Invalid params"}}));
            rig.wait(Duration::from_secs(3));
            tried += 1;
            let notes = red_notes(&rig.log);
            let drawn = notes.iter().find_map(|text| chat::setting_notes::refusal_drawn(text, &rig.log.settings));
            let Some(drawn) = drawn else { panic!("{name}: {} -> {}: the red notes {notes:?} are not read by the menu's words", setting.id, choice.value) };
            let setting_name = if setting.name.trim().is_empty() { setting.id.as_str() } else { setting.name.as_str() };
            let choice_name = if choice.name.trim().is_empty() { choice.value.as_str() } else { choice.name.as_str() };
            assert!(drawn.contains(setting_name) && drawn.contains(choice_name), "{name}: {drawn:?} does not say {setting_name:?} and {choice_name:?}");
            assert!(drawn.ends_with("Invalid params"), "{name}: the reason is kept whole: {drawn:?}");
            if setting_name != setting.id || choice_name != choice.value {
                renamed += 1;
            }
        }
    }
    assert!(tried >= MENUS.len(), "every menu has a setting to change: {tried} tried");
    assert!(renamed > 0, "the menus of the agents name some of their settings and choices otherwise than by their ids");
}
