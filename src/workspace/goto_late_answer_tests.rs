//! A task of an assistant that the one search found is gone to after the door of the tasks has judged it again (`open_found_task`), and the door answers after a while: a person who went to another
//! place in that time is not taken from it by the late answer, which would take the keyboard into another Thread while their words are still being typed. The scenes are those of
//! `goto_return_tests`: Threads that are stand-ins, no agent and no file of an agent.

use super::super::float_window_tests::run;
use super::goto_return_tests::{BESIDE_IN, ELSEWHERE, Held, WRITING, at, hit_in, index_of, scene, standing, writes_in};
use super::goto_search_tests::tell_lines;
use super::*;
use crate::task_find::hit::{Part, Source};
use crate::testkit::steps::settle;
use crate::testkit::task_find::stand_in::{StandIn, hit};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_task_that_opens_after_the_person_went_to_another_tab_takes_nobody_there(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let written = writes_in(cx, handle, &workspace, WRITING);
    let (heard, _listening) = tell_lines(cx, &workspace);
    let mut held = Held::default();

    let index = index_of(&[BESIDE_IN]);
    let door = StandIn::new(Vec::new());
    door.opens_as(Ok(Source::Message(Box::new(hit_in(&index, BESIDE_IN)))));
    let given: Arc<dyn crate::task_find::port::Tasks> = door.clone();
    run(cx, handle, &workspace, move |ws, _, _| {
        ws.goto.set_test_tasks(Some(given));
        ws.goto.set_test_words(index);
    });
    // The person presses the row of the task, and goes on to the other tab before the door has answered.
    let row = hit("task-1", "look at the lighthouse", Part::Reply);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.open_found_task(&row, false, false, window, cx);
            ws.select_tab_at(1, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    settle(cx, handle);
    held.that(door.opens() == ["task-1"], || format!("the door was asked once: {:?}", door.opens()));
    let place = at(cx, &workspace);
    held.that(place == (1, ELSEWHERE), || format!("the person is where they went, and the answer took them nowhere: {place:?}"));
    let kept = standing(cx, handle, &workspace, WRITING);
    held.that(kept.written_as(&written), || format!("the words and the files stay: {kept:?}"));
    let said = heard.borrow().clone();
    held.that(said.len() == 1, || format!("a line says that the task was not gone to: {said:?}"));
    held.all();
}
