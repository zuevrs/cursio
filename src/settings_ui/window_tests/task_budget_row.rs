//! `Task budget` (the third of the plans' rows on the page of the agents, `task_budget`, b1721): what a Task may cost before the agent that works in it is stopped. Off until a person asks for a number; the plus
//! asks for the least step, the steps are `task_budget::STEPS`, and the minus under the least is off, which takes the key out. The page's search finds the row by what a person would type.

use super::agent_list::{found, scrolled_to};
use super::agents_calm::open_more;
use super::*;

#[gpui_kit::test]
fn the_row_stands_under_the_limits_rows_off_and_the_plus_asks_for_the_least_step(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // Mended to the new fact (one card for each agent): the plans' rows and the Used block stand in the fold More of the page of the agents, which is opened first.
    open_more(cx, handle, &view);
    let boxes = scrolled_to(cx, handle, &view, "task-budget-up");
    for name in ["task-budget-down", "task-budget-up", "settings-limits-in-list"] {
        assert!(boxes.has(name), "{name} is on the page: {:?}", boxes.0.keys().filter(|name| name.contains("budget") || name.contains("limits")).collect::<Vec<_>>());
    }
    let (in_list, up) = (boxes.at("settings-limits-in-list"), boxes.at("task-budget-up"));
    assert!(up.y > in_list.y, "the row is under the switch of the limits in the tab list, in the same card: {in_list:?} {up:?}");
    click(cx, handle, "task-budget-down");
    assert!(picked.borrow().is_empty(), "there is nothing below off: a press on the minus writes nothing: {:?}", picked.borrow());
    click(cx, handle, "task-budget-up");
    assert_eq!(*picked.borrow(), [Pick::TaskBudget(Some(2))], "the first press asks for the least step, and nothing else is written");
}

#[gpui_kit::test]
fn a_number_in_the_file_is_stepped_up_and_down_by_the_steps(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let ten = Config::parse("task_budget = 10\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &ten);
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "task-budget-up");
    click(cx, handle, "task-budget-up");
    click(cx, handle, "task-budget-down");
    assert_eq!(*picked.borrow(), [Pick::TaskBudget(Some(20)), Pick::TaskBudget(Some(5))], "the step over ten and the step under it");
}

#[gpui_kit::test]
fn the_minus_at_the_least_step_turns_the_budget_off_and_the_plus_stops_at_the_last(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let least = Config::parse("task_budget = 2\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &least);
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "task-budget-down");
    click(cx, handle, "task-budget-down");
    assert_eq!(*picked.borrow(), [Pick::TaskBudget(None)], "under the least step the budget is off, which takes the key out");
    drop(_guard);
    let most = Config::parse("task_budget = 500\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &most);
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "task-budget-up");
    click(cx, handle, "task-budget-up");
    assert!(picked.borrow().is_empty(), "the last step is the most that the stepper goes to: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn a_zero_in_the_file_is_off_and_the_search_finds_the_row_by_what_a_person_would_type(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let zero = Config::parse("task_budget = 0\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &zero);
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "task-budget-up");
    click(cx, handle, "task-budget-down");
    assert!(picked.borrow().is_empty(), "zero is no budget: the minus has nothing below it: {:?}", picked.borrow());
    for words in ["task budget", "spend limit", "cost cap", "dollars"] {
        let hits = found(cx, handle, &view, words);
        assert!(hits.iter().any(|hit| hit.ends_with(subscriptions_page::TASK_BUDGET)), "`{words}` finds the row: {hits:?}");
    }
    let searchable = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    assert_eq!(searchable.iter().filter(|(title, ..)| *title == subscriptions_page::TASK_BUDGET).count(), 1, "one row, listed once");
}
