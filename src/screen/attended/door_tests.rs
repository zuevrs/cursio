//! The door that the code carrying an agent's words into the app calls: closed until the host installs the one controller, and never two.

use super::rig::Rig;
use super::{Authority, door, install, shared, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::json;
use std::sync::Mutex;

/// The tests that stand a controller in are one at a time: it is one for the whole process.
static ALONE: Mutex<()> = Mutex::new(());

#[test]
fn the_door_is_closed_until_the_host_installs_the_one_controller() {
    let _alone = ALONE.locked();
    uninstall();
    let ask = json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1" });
    let shut = door(&Rig::agent("thread-1"), &ask);
    assert_eq!((shut["ok"].clone(), shut["code"].clone()), (json!(false), json!("not_connected")), "{shut}");
    assert!(shared().is_none());

    let rig = Rig::new();
    assert!(install(rig.controller.clone()).is_ok());
    let second = Rig::new();
    assert!(install(second.controller.clone()).is_err(), "never two controllers");
    assert!(std::sync::Arc::ptr_eq(&shared().expect("installed"), &rig.controller), "the first stays");

    let grant = rig.grant("thread-1", Authority::Do);
    let open = door(
        &Rig::agent("thread-1"),
        &json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation }),
    );
    assert_eq!(open["ok"], true, "{open}");
    // The Thread is the host's word: the one an agent writes into its request does not move it.
    let claimed = door(
        &Rig::agent("thread-2"),
        &json!({ "v": 1, "op": "preview", "thread": "thread-1", "lease": grant.lease, "window": grant.window, "generation": grant.generation }),
    );
    assert_eq!(claimed["ok"], false, "{claimed}");
    uninstall();
}
