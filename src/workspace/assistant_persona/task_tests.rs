//! The stand-in Starter records the sealed first message, after the real grant checks.
use super::*;

fn set_rules(world: &World, rules: &str) {
    let store = &world.stores.people;
    let snapshot = store.read();
    let one = snapshot.active().next().unwrap();
    crate::assistants::persona_save::save(store, &one.id, one.revision, one.role.clone(), rules).unwrap();
}

#[gpui_kit::test]
fn task_profile_requires_a_new_preview_and_a_separate_yes(cx: &mut TestAppContext) {
    let world = world(cx, "profile-opt-in");
    set_rules(&world, "TaskProfileToken");
    propose(cx, &world, proposal("Inspect parser", &[])).unwrap();
    settle(cx, world.handle);
    let initial = card(cx, &world).unwrap();
    let choice = initial.personality.as_ref().unwrap();
    assert!(choice.out);
    press(cx, &world, DelegateAct::Choose { key: initial.key.clone(), piece: choice.id.clone(), out: false });
    let revised = card(cx, &world).unwrap();
    assert_ne!(initial.digest, revised.digest);
    assert!(revised.personality.is_none());
    assert!(world.wires.begun().is_empty());
    press(cx, &world, DelegateAct::Approve { key: initial.key, op: initial.op, digest: initial.digest });
    assert!(world.wires.begun().is_empty());
    yes(cx, &world);
    let starts = world.wires.begun();
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].first_message.matches("TaskProfileToken").count(), 1);
    assert_eq!(starts[0].access, Access::Read);
}

#[gpui_kit::test]
fn no_task_inherits_personality_by_default(cx: &mut TestAppContext) {
    let world = world(cx, "profile-excluded");
    set_rules(&world, "LocalProfileToken");
    propose(cx, &world, proposal("Inspect lexer", &[])).unwrap();
    settle(cx, world.handle);
    yes(cx, &world);
    let starts = world.wires.begun();
    assert_eq!(starts.len(), 1);
    assert!(!starts[0].first_message.contains("LocalProfileToken"));
}
