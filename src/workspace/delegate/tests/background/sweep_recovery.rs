use super::*;
use crate::assistant_triggers::event::{SWEEP, WHEN_FOUR_HOURS};

#[gpui_kit::test]
fn sleeping_through_two_empty_sweeps_advances_the_cursor_without_a_thread_row(cx: &mut TestAppContext) {
    let world = world(cx, "empty-sweep");
    resize(cx, world.handle, (1000.0, 1700.0));
    let folder = crate::testkit::scratch::fresh("empty-sweep-clock");
    let triggers = Triggers::at(crate::assistant_triggers::file::place_in(&folder));
    let seed = world.ws.read_with(cx, |ws, cx| ws.seed_for_script("Mira", cx)).unwrap();
    let ask = Make { assistant: seed.owner.clone(), folder: seed.folder, name: "Review".into(),
        when: WHEN_FOUR_HOURS.into(), tz: None, brief: SWEEP.into(), access: Access::Read,
        source: seed.source, quota: Quota::default() };
    let trigger = triggers.make_check_in(&seed.people, &seed.tasks, ask, MOMENT).unwrap();
    let watch = Watch { mira: seed.owner, trigger, triggers };
    cx.update(|cx| world.ws.update(cx, |ws, _| {
        ws.assistants.notes.wake = Rc::new(Engine::at_file(world.stores.clone(), crate::assistant_triggers::file::place_in(&folder), ws.assistants.notes.look.clone()));
    }));
    let clock = on_clock(cx, &world, MOMENT + 1);
    allow_runs(cx, &world, &watch);
    let before = (tasks_kept(&world), world.wires.begun().len(), world.wires.told().len());
    clock.set(MOMENT + 9 * 3600);
    tick(cx, &clock, 10);
    let book = watch.triggers.read();
    assert!(book.get(&watch.trigger).unwrap().cursor.handled.is_some_and(|due| due > MOMENT + 4 * 3600));
    tick(cx, &clock, 10);
    assert_eq!((tasks_kept(&world), world.wires.begun().len(), world.wires.told().len()), before);
}
