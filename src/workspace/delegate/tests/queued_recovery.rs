use super::*;
use crate::assistant_tasks::{ports::FollowUpRequest, steer::{FollowUp, Followed}};

#[derive(Default)]
struct Resting(Mutex<Vec<String>>);

impl Starter for Resting {
    fn computer(&self) -> &str { "" }
    fn start(&self, _: &StartRequest<'_>) -> Result<Started, Failed> { panic!("unexpected start") }
    fn follow_up(&self, request: &FollowUpRequest<'_>) -> Result<(), Failed> {
        lock(&self.0).push(request.message.to_string());
        Ok(())
    }
}

impl Finder for Resting {
    fn find(&self, lookup: &Lookup<'_>) -> Found {
        Found::Resting { native: lookup.native.unwrap().to_string(), last: None }
    }
}

#[gpui_kit::test]
fn a_delivered_round_releases_only_the_first_message_and_account_drift_invalidates_the_rest(cx: &mut TestAppContext) {
    let world = world(cx, "carry-revisit");
    let op = begin_by_press(cx, &world, "Check the parser");
    let task = task_of(&world, &op);
    let place = world.ws.read_with(cx, |ws, _| ws.delegate_where(&task.owner));
    let stores = &world.stores;
    let worker = Resting::default();
    let cover = crate::assistant_grants::authority::Covering { grants: &stores.grants, people: &stores.people };
    let door = Dispatcher::new(&stores.tasks, &stores.people, &worker, &worker, "revisit")
        .granting(&cover).reporting_to(&*world.wires).metered(&*world.wires);
    for press in ["first", "first", "second"] {
        let ask = FollowUp { id: &task.id, by: Actor::Person, press, text: press };
        assert_eq!(door.queue_follow_up(&ask, &place.here()).unwrap(), Followed::Queued);
    }
    assert_eq!(task_of(&world, &op).carry().unwrap().len(), 2);
    assert_eq!(door.wake_queued(&task.id, &place.here(), false).unwrap(), None);
    door.finished(&link_of(&world, &op), &End { how: Ending::Done, words: "Checked" }).unwrap();
    assert!(matches!(door.wake_queued(&task.id, &place.here(), false).unwrap(), Some(Followed::Sent { .. })));
    assert_eq!(task_of(&world, &op).carry().unwrap().len(), 1);
    let mut changed = place.here();
    changed.account = "another";
    assert_eq!(door.wake_queued(&task.id, &changed, false).unwrap(), None);
    assert!(!task_of(&world, &op).queued());
    assert_eq!(lock(&worker.0).as_slice(), ["first"]);
}
