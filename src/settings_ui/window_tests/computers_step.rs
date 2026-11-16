//! The menu of a computer's line puts it one place up or down (`computer_order.rs`, `machine_order::stepped`): the way to the order that needs no hand on a
//! pointer. The first line has no place above it and the last none below, and pressing there changes nothing.

use super::*;

fn machine(name: &str) -> crate::config::MachineConfig {
    crate::config::MachineConfig { name: name.into(), host: format!("me@{name}.example"), command: None, ssh_args: Vec::new(), watch: false }
}

fn orders(picks: &Rc<RefCell<Vec<Pick>>>) -> Vec<Vec<String>> {
    picks.borrow().iter().filter_map(|pick| if let Pick::MachineOrder(order) = pick { Some(order.clone()) } else { None }).collect()
}

#[gpui_kit::test]
fn the_menu_of_a_line_moves_the_computer_one_place_and_the_ends_have_nowhere_to_go(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("alpha"), machine("beta"), machine("gamma")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let (picks, _listening) = listen(cx, &view);
    // A computer that has answered has the line's menu, under the line once it is opened.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for name in ["alpha", "beta", "gamma"] {
                view.standing.insert(name.into(), Standing::Reached(None));
            }
            cx.notify();
        });
    })
    .unwrap();
    click(cx, handle, "machine-row-0");
    click(cx, handle, "more-machine-0");
    let menu = drawn(cx, handle);
    assert!(menu.has("move-up-machine-0") && menu.has("move-down-machine-0"), "{:?}", menu.0.keys().collect::<Vec<_>>());
    // The first has no place above it: pressing Move up changes nothing and writes nothing.
    click(cx, handle, "move-up-machine-0");
    assert!(orders(&picks).is_empty(), "{:?}", picks.borrow());
    // Move down puts it under its neighbour, and what is written is the whole list in the order it was left in.
    click(cx, handle, "more-machine-0");
    click(cx, handle, "move-down-machine-0");
    assert_eq!(orders(&picks), [["beta", "alpha", "gamma"]], "{:?}", picks.borrow());
    let names: Vec<String> = cx.update(|cx| view.read(cx).config.machines.iter().map(|machine| machine.name.clone()).collect());
    assert_eq!(names, ["beta", "alpha", "gamma"], "the list stands so at once");
}
