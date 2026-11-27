//! The window's side of `Disconnect` (b4147): a file that lists a computer over ssh as disconnected (`computers_disconnected`) makes the window let go of it as removing it does and keeps its entry,
//! nothing opens a computer on that list but a person who asks for it, and nothing asks what its agents do. The shell is GPUI's test platform over sessions that are closed, so nothing is started
//! or reached: a computer is "reached" by handing the shell its connection as ssh would, and a file is taken up as the window takes up a save of it. The press that asks for a computer back
//! is not run here, because it would start ssh: what it writes is `connect_pick`, and that is read.

use super::*;
use crate::config::{Config, State, TabsLayout};
use crate::layout::PaneId;
use crate::session::{Held, Session};
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const STUDIO_TAB: PaneId = 9962;
const ATTIC_TAB: PaneId = 9963;

const MACHINES: &str = "[[machine]]\nname = \"studio\"\nhost = \"me@studio.example.org\"\n\n[[machine]]\nname = \"attic\"\nhost = \"me@attic.example.org\"\n";

/// The file of a person who has two computers over ssh, with these names on the list of the disconnected, and with `attic` watched when it is told to be. A shell is never given a file that
/// watches a computer: the loop that asks would start ssh. Only the function that says which are watched reads such a file.
fn file_with(disconnected: &[&str], watched: bool) -> Config {
    let list: Vec<String> = disconnected.iter().map(|name| format!("\"{name}\"")).collect();
    let watch = if watched { "watch = true\n" } else { "" };
    let config = Config::parse(&format!("computers_disconnected = [{}]\n\n{MACHINES}{watch}", list.join(", "))).expect("a file of the test");
    Config { tabs: TabsLayout::Vertical, ..config }
}

fn file(disconnected: &[&str]) -> Config {
    file_with(disconnected, false)
}

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The shell of this file, with what the window kept of the computers that were open when it was closed.
fn opened(cx: &mut TestAppContext, config: Config, state: State) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, state, true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// A computer is reached as the shell does it: its chip and its slot stand as they do while ssh is asked, and its connection (a session that is closed) comes in as it does when ssh answers.
fn reach(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let session = Session::connect(false).expect("test session");
    session.close();
    let held = Held::new(session);
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: name.to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
                shell.connected(name, Ok(held), window, cx);
            });
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// A tab with a stand-in pane in the window of the computer at `ix`.
fn add_tab(cx: &mut TestAppContext, o: &Opened, ix: usize, pane: PaneId) {
    let workspace = o.shell.read_with(cx, |shell, _| match &shell.list[ix].slot {
        Slot::Ready { workspace, .. } => workspace.clone(),
        _ => panic!("computer {ix} is not open"),
    });
    o.handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.thread_for_test(pane, &[], window, cx);
                cx.notify();
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the list of tabs was told of the computer of this name: the number of each tab.
fn told(cx: &mut TestAppContext, o: &Opened, name: &str) -> Vec<u64> {
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.read_with(cx, |machines, _| machines.tabs_of(name).iter().map(|row| row.tab).collect())
}

/// The file is taken up as the window takes up a save of it.
fn take_up(cx: &mut TestAppContext, o: &Opened, config: Config) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.apply_config(config, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The names of the computers the window holds, in the order of its list.
fn held(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, _| shell.list.iter().map(|machine| machine.name.clone()).collect())
}

fn chips(cx: &mut TestAppContext, o: &Opened) -> usize {
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.read_with(cx, |machines, _| machines.chips.len())
}

#[gpui_kit::test]
fn a_computer_that_the_file_disconnects_is_let_go_of_with_its_tabs_and_the_other_one_and_the_entry_stay(cx: &mut TestAppContext) {
    let o = opened(cx, file(&[]), State::default());
    reach(cx, &o, "studio");
    reach(cx, &o, "attic");
    add_tab(cx, &o, 1, STUDIO_TAB);
    add_tab(cx, &o, 2, ATTIC_TAB);
    let here = held(cx, &o)[0].clone();
    assert_eq!(held(cx, &o), [here.clone(), "studio".to_string(), "attic".to_string()]);
    assert!(!told(cx, &o, "studio").is_empty() && !told(cx, &o, "attic").is_empty());

    // A name that no computer has does nothing; `studio` is let go of, as removing it lets it go of: its window, its chip and what was told of its tabs are gone.
    take_up(cx, &o, file(&["nobody"]));
    assert_eq!(held(cx, &o).len(), 3, "a name on the list that no computer has lets nothing go");
    take_up(cx, &o, file(&["nobody", "studio"]));
    assert_eq!(held(cx, &o), [here, "attic".to_string()], "the computer that was disconnected is let go of and the other one is not touched");
    assert_eq!(chips(cx, &o), 2);
    assert!(told(cx, &o, "studio").is_empty(), "what was told of its tabs goes with it");
    assert!(!told(cx, &o, "attic").is_empty(), "the other computer keeps its tabs");

    // The entry stays in the file the window has now: the computer is not removed, it is not held.
    let config = o.shell.read_with(cx, |shell, _| shell.config.clone());
    assert_eq!(config.machines.iter().map(|machine| machine.name.as_str()).collect::<Vec<_>>(), ["studio", "attic"]);
    assert_eq!(config.computers_disconnected, ["nobody", "studio"]);
}

#[gpui_kit::test]
fn the_window_that_opens_does_not_open_again_a_computer_that_was_disconnected(cx: &mut TestAppContext) {
    // What was open when the window was closed: both computers. The one that was disconnected since is not opened, and nothing is started for it.
    let state = State { machines: vec!["studio".to_string()], ..State::default() };
    let o = opened(cx, file(&["studio"]), state);
    assert_eq!(held(cx, &o).len(), 1, "this Mac alone: the computer on the list is not opened");
    assert_eq!(chips(cx, &o), 1, "and it has no chip");
}

#[gpui_kit::test]
fn nothing_that_runs_behind_the_scenes_opens_a_computer_that_was_disconnected_and_the_press_that_asks_for_it_takes_its_name_off_the_list(cx: &mut TestAppContext) {
    let o = opened(cx, file(&["studio", "attic"]), State::default());
    // `front` false is every way in that nobody asked for: it opens nothing and writes nothing.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_machine("studio", false, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(held(cx, &o).len(), 1, "the computer stays where it is");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.config.computers_disconnected.clone()), ["studio", "attic"], "and so does the list");

    // What a person's press writes is the list without its name, found as the file finds a computer; a computer that was not disconnected has nothing to take off.
    let (studio, shouted, nobody) = o.shell.read_with(cx, |shell, _| (shell.connect_pick("studio"), shell.connect_pick(" ATTIC "), shell.connect_pick("lab")));
    assert_eq!(studio, Some(Pick::ComputersDisconnected(vec!["attic".to_string()])));
    assert_eq!(shouted, Some(Pick::ComputersDisconnected(vec!["studio".to_string()])));
    assert_eq!(nobody, None);
}

#[test]
fn a_computer_that_is_disconnected_is_not_among_those_whose_agents_are_watched() {
    // Only `attic` says `watch = true`.
    assert_eq!(Shell::wanted_watches(&file_with(&[], true)), ["attic"]);
    assert_eq!(Shell::wanted_watches(&file_with(&["studio"], true)), ["attic"]);
    assert!(Shell::wanted_watches(&file_with(&["attic"], true)).is_empty(), "nothing of a computer that is disconnected is asked");
    assert!(Shell::wanted_watches(&file_with(&[" Attic"], true)).is_empty(), "found as the file finds a computer, not by the case or the blanks");
    assert!(Shell::wanted_watches(&file_with(&[], false)).is_empty(), "a computer that is not watched is not, disconnected or not");
}
