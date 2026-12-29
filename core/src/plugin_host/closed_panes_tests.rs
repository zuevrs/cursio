//! The panes that a plugin started are kept in a list, so that `panes.close` may close them and what they started (`owned_panes`). A pane that is closed
//! is taken out of it (`Engine::forget_pane`, told by the server when it closes the pane: `b1614`); without that every pane that a plugin ever started
//! stayed in the list for as long as the server ran. A plugin that closes a pane that is gone already (the person closed it first, or a close that was
//! tried again after a time-out) is still answered as it always was, that nothing was closed, for the newest panes that went, and the memory of those
//! is bounded. Nothing here starts a program, and each engine has a folder of its own.

use super::*;

/// An engine with the plugins `demo` and `other`, discovered and nothing more.
fn engine_with_two_plugins(name: &str) -> Engine {
    let dir = crate::testkit::scratch::fresh(name);
    let mut engine = Engine::new(Budgets::default(), dir.clone(), None, false);
    let discovered = ["demo", "other"]
        .into_iter()
        .map(|id| DiscoveredPlugin {
            id: id.into(),
            dir: dir.clone(),
            manifest_sha256: Some("sha1".into()),
            run_sha256: None,
            manifest: parse_manifest(&format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nrun = [\"sh\"]\n"), id),
        })
        .collect();
    engine.sync(discovered, &HashSet::new(), &ApprovalStore::default(), &BTreeMap::new(), Instant::now());
    engine
}

/// The panes of `plugin` that are open, as the list holds them.
fn open(engine: &Engine, plugin: &str) -> Vec<u32> {
    let mut panes: Vec<u32> = engine.slots.get(plugin).expect("the plugin is there").owned_panes.iter().copied().collect();
    panes.sort_unstable();
    panes
}

/// How many closed panes of `plugin` are remembered.
fn remembered(engine: &Engine, plugin: &str) -> usize {
    engine.slots.get(plugin).expect("the plugin is there").closed_panes.len()
}

#[test]
fn a_plugin_that_starts_and_closes_five_thousand_panes_holds_the_open_ones_and_the_newest_that_went() {
    let mut engine = engine_with_two_plugins("plugin-closed-growth");
    let (mut most_open, mut most_remembered) = (0, 0);
    for pane in 1..=5_000u32 {
        engine.note_owned_pane("demo", pane);
        engine.note_owned_pane("other", pane);
        most_open = most_open.max(open(&engine, "demo").len());
        engine.forget_pane(pane, &[]);
        most_remembered = most_remembered.max(remembered(&engine, "demo"));
    }
    assert_eq!(most_open, 1, "no more than the one pane that is open is held at a time");
    assert!(open(&engine, "demo").is_empty() && open(&engine, "other").is_empty(), "every plugin lets a closed pane go");
    assert_eq!(most_remembered, MOST_CLOSED_PANES, "and the panes that went are remembered up to a bound");
    assert_eq!(remembered(&engine, "other"), MOST_CLOSED_PANES);
    // The newest that went are still answered as they were: a second close of one of them is allowed, and closes nothing.
    assert!(engine.owns_pane("demo", 5_000, &[]) && engine.owns_pane("demo", 5_000 - MOST_CLOSED_PANES as u32 + 1, &[]));
    // One that went long ago is not remembered, and a pane that was never the plugin's never was.
    assert!(!engine.owns_pane("demo", 5_000 - MOST_CLOSED_PANES as u32, &[]) && !engine.owns_pane("demo", 1, &[]));
    assert!(!engine.owns_pane("demo", 6_000, &[]));
}

#[test]
fn the_children_of_a_closed_pane_stay_the_plugins_to_close_and_a_pane_that_was_not_its_own_gives_it_nothing() {
    let mut engine = engine_with_two_plugins("plugin-closed-heirs");
    engine.note_owned_pane("demo", 10);
    // Pane 11 was started by pane 10 (an agent that the plugin started): the plugin owns it through the chain of parents.
    assert!(engine.owns_pane("demo", 11, &[10]));
    // Pane 10 is closed while 11 and 12 live on. The chain of 11 still names 10, which is not held any more: 11 and 12 are what the plugin holds now.
    engine.forget_pane(10, &[11, 12]);
    assert_eq!(open(&engine, "demo"), [11, 12]);
    assert!(engine.owns_pane("demo", 11, &[10]) && engine.owns_pane("demo", 12, &[10]), "what the plugin could close before it still can");
    assert!(engine.owns_pane("demo", 13, &[11]), "and so is a child of 11 that was started after");
    assert!(!engine.owns_pane("other", 11, &[10]) && !engine.owns_pane("other", 10, &[]), "a plugin that never owned pane 10 owns none of them");
    // They go as they are closed, and nothing is open.
    engine.forget_pane(11, &[]);
    engine.forget_pane(12, &[]);
    assert!(open(&engine, "demo").is_empty());
    // A pane that no plugin owned is closed with children that live on: those do not become anyone's, and nothing is remembered of it.
    engine.forget_pane(50, &[51]);
    assert!(!engine.owns_pane("demo", 51, &[50]) && !engine.owns_pane("other", 51, &[50]) && !engine.owns_pane("demo", 50, &[]));
    assert_eq!((remembered(&engine, "other"), open(&engine, "other").len()), (0, 0));
}
