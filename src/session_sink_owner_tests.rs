//! Who is told what the server says of a pane when two panes of the window have had the same number: a server that came up in the place of the old one may number a pane as one that went with the
//! old one was, and the old one, which the window keeps to be looked at, is closed after the new one has taken the number. Closing a pane lets go of its own sink and of no other (`Session::unregister_sink`).

use super::hostile_kit::*;
use super::*;

#[test]
fn a_pane_that_is_closed_after_another_took_its_number_leaves_the_other_listening() {
    let far = scripted(|_, mut write, mut read| {
        if write.write_all(&welcome_bytes(7, vec![info(3)])).is_ok() {
            while wire::read_raw(&mut read).is_ok() {}
        }
    });
    let session = far.session(Duration::from_secs(60), Duration::from_secs(60));
    // The pane that went with the old server is still there to be looked at, and a pane of the new server has the same number.
    let (old, _old_heard) = pane_of(&session, 3);
    let (new, _new_heard) = pane_of(&session, 3);
    let listening = |sink: &Arc<Sink>| lock(&session.shared.sinks).get(&3).is_some_and(|heard| Arc::ptr_eq(heard, sink));
    assert!(listening(&new), "the pane that took the number last is the one that is told");
    session.unregister_sink(3, &old);
    assert!(listening(&new), "closing the pane that went with the old server took the number from the pane of the new one");
    session.unregister_sink(3, &new);
    assert!(!lock(&session.shared.sinks).contains_key(&3), "the pane that has the number lets go of it");
    // The control: by the number alone it is whichever pane has it that is let go of.
    let (again, _again_heard) = pane_of(&session, 3);
    session.unregister(3);
    assert!(!listening(&again), "by the number alone the pane that has it is let go of");
}
