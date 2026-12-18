//! The door that the code carrying an agent's words into the app calls: closed until the host installs the one controller, and never two.

use super::rig::{ALONE, Rig};
use super::{Authority, Ears, Hearing, door, install, shared, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::json;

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

#[test]
fn nobody_listens_for_the_screen_until_the_host_has_installed_the_controller() {
    let _alone = ALONE.locked();
    uninstall();
    assert!(Ears::shared("thread-1").is_none(), "a window that has no ears goes on as it did");

    let rig = Rig::new();
    assert!(install(rig.controller.clone()).is_ok());
    rig.grant("thread-1", Authority::Do);
    let mut ears = Ears::shared("thread-1").expect("the controller is installed");
    assert!(matches!(ears.said("c1", "stop"), Hearing::Taken(_)));
    assert_eq!(rig.controller.lease_of("thread-1"), None, "the one controller of the app is the one that was asked");
    uninstall();
}
