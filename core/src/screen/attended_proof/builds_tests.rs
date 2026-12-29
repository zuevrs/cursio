//! Two builds of one app: the defect is in another place and the elements are not what they were, so what was recorded on one names nothing on the other,
//! and the window is a new one that has to be lent and looked at again.

use super::bench::{Bench, by, ref_of, value_of};
use super::fixture::Build;
use crate::screen::attended::Authority;
use serde_json::{Value, json};

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

/// Types a name and saves, the way a person reproduces the defect: what the window shows after, and the field.
fn save_with_a_name(bench: &Bench, thread: &str) -> (String, String) {
    let grant = bench.grant(thread, Authority::Do);
    let build = bench.fixture.build();
    let seen = bench.look(thread, &grant);
    let typed = bench.work(thread, &grant, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada" }));
    assert_eq!(typed["ok"], true, "{typed}");
    let save = by("button", build.save(), &[build.bar()]);
    let saved = bench.work(thread, &grant, &typed["frame"], save, json!("click"));
    assert_eq!(saved["ok"], true, "{saved}");
    let after = bench.look(thread, &grant);
    (value_of(&after["tree"], "Status").unwrap(), value_of(&after["tree"], "Name").unwrap())
}

#[test]
fn the_defect_of_build_a_is_mended_in_build_b_and_the_same_loss_is_somewhere_else() {
    let (status, name) = save_with_a_name(&Bench::new(Build::A), "thread-1");
    assert_eq!((status.as_str(), name.as_str()), ("Saved: ", "Ada"), "build A leaves the name out of the status line and keeps it in the field");
    let (status, name) = save_with_a_name(&Bench::new(Build::B), "thread-1");
    assert_eq!((status.as_str(), name.as_str()), ("Saved: Ada", ""), "build B has the status mended, and the name is gone from its field");
}

#[test]
fn a_step_recorded_on_build_a_names_nothing_on_build_b_and_nothing_is_clicked() {
    let bench = Bench::new(Build::A);
    let first = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &first);
    let step = by("button", "Save", &[("toolbar", "Main")]);
    assert_eq!(bench.work("thread-1", &first, &seen["frame"], step.clone(), json!("click"))["ok"], true);
    assert_eq!(bench.fixture.clicks(), ["Save"]);

    // The fresh build: a new window that is lent anew and looked at anew. The step goes to it as it was written.
    bench.fixture.relaunch(Build::B);
    let second = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &second);
    assert_eq!(seen["ok"], true, "{seen}");
    let replayed = bench.work("thread-1", &second, &seen["frame"], step, json!("click"));
    assert_eq!(code(&replayed), "not_found", "{replayed}");
    assert_eq!(bench.fixture.clicks(), ["Save"], "the old step clicked nothing on the new build");
    // Not even the one name that both builds have is taken for the same thing in another container.
    let delete = by("button", "Delete", &[("toolbar", "Main")]);
    let replayed = bench.work("thread-1", &second, &seen["frame"], delete, json!("click"));
    assert_eq!(code(&replayed), "not_found", "{replayed}");
    assert_eq!(bench.fixture.clicks(), ["Save"]);
    // Looked for again as what it is now, the element is there.
    let save = by("button", "Save changes", &[("group", "Actions")]);
    assert_eq!(bench.look("thread-1", &second)["ok"], true);
    let typed = bench.work("thread-1", &second, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada" }));
    assert_eq!(bench.work("thread-1", &second, &typed["frame"], save, json!("click"))["ok"], true);
    assert_eq!(bench.fixture.clicks(), ["Save", "Save changes"]);
}

#[test]
fn a_fresh_build_is_another_process_and_another_window_and_the_old_lease_is_over() {
    let bench = Bench::new(Build::A);
    let (window, pid) = (bench.fixture.window(), bench.fixture.pid());
    let old = bench.grant("thread-1", Authority::Do);
    assert_eq!(bench.look("thread-1", &old)["ok"], true);
    bench.fixture.relaunch(Build::B);
    assert_ne!(bench.fixture.window(), window);
    assert_ne!(bench.fixture.pid(), pid);
    // What the agent holds is the old window's: it is gone, and the controller ends the lease on being told so.
    let reply = bench.look("thread-1", &old);
    assert_eq!(code(&reply), "window_gone", "{reply}");
    assert_eq!(bench.controller.lease_of("thread-1"), None);
    let again = bench.look("thread-1", &old);
    assert_eq!(code(&again), "window_gone", "an agent that asks again is told why, not that nothing was lent: {again}");
    // The person's yes is for one window: the new one needs its own, and the old lease is no use to it.
    let new = bench.grant("thread-1", Authority::Do);
    assert_ne!(new.lease, old.lease);
    assert_ne!(new.window, old.window);
    assert_ne!(new.generation, old.generation);
    let reply = bench.look("thread-1", &old);
    assert_eq!(code(&reply), "wrong_lease", "{reply}");
}

#[test]
fn a_ref_of_the_old_build_is_stale_in_the_new_one_though_the_number_is_the_same() {
    let bench = Bench::new(Build::A);
    let old = bench.grant("thread-1", Authority::Do);
    let tree_a = bench.look("thread-1", &old)["tree"].clone();
    let old_ref = ref_of(&tree_a, "Save").expect("Save has a ref in build A");
    bench.fixture.relaunch(Build::B);
    let new = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &new);
    // Build B has another element in the same place of the list, and the old ref would have been it.
    let new_ref = ref_of(&seen["tree"], "Save changes").expect("Save changes has a ref in build B");
    assert_ne!(old_ref, new_ref, "a ref belongs to one frame");
    assert_eq!(old_ref.split_once('/').unwrap().1, new_ref.split_once('/').unwrap().1, "the same place in the list");
    let typed = bench.work("thread-1", &new, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada" }));
    let reply = bench.work("thread-1", &new, &typed["frame"], json!({ "ref": old_ref }), json!("click"));
    assert_eq!(code(&reply), "stale", "{reply}");
    assert!(bench.fixture.clicks().is_empty(), "the old ref pressed nothing");
}
