//! Every computer's tabs in the one list (`build131_tab_list_computers_and_eye`, b754): with more than one Computer open the list draws a heading for each
//! and the rows of each under it; a press on a row of another computer asks the shell to bring that computer to the front and go to the tab; the length
//! of the list counts every computer's rows; a heading folds; a computer with no row says one quiet line; a computer whose link dropped keeps its rows,
//! veiled, and a press on one goes no further than the computer; and with ONE computer the list is what it was. A window of GPUI's test platform with
//! stand-in panes for this Mac's own tabs; the rows of the other computers are what their windows tell the shared `Machines` (`Shell::publish_far_tabs`,
//! `shell/far_tabs_tests.rs`), told here by hand.

use super::computers::QUIET;
use super::*;
use crate::machines::{Chip, Machines, MachinesEvent, Status};
use crate::rail::Look;
use crate::workspace::popover_kit::{click, spots};
use crate::workspace::tab_list_rows_tests::{middle_of, open, point_at};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const FRONT: PaneId = 9950;
const SECOND: PaneId = 9951;
const THIRD: PaneId = 9952;

/// A computer over ssh as the list has it.
pub(in crate::workspace) fn remote(name: &str, status: Status) -> Chip {
    Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status, attention: 0 }
}

/// A tab of the computer `machine` as its window tells it: its number there is its place, and it is grouped under `project`.
pub(in crate::workspace) fn told(machine: &str, tab: u64, title: &str, look: Look, project: Option<&str>) -> Row {
    model::as_far(Row {
        tab,
        place: tab as usize,
        title: title.to_string(),
        second: look.word().to_string(),
        folder: None,
        face: crate::widgets::Face::Initials("X".to_string()),
        tint: 0x888888.into(),
        look,
        agents: usize::from(look != Look::Idle),
        held: None,
        unread: false,
        limit: false,
        machine: Some(machine.to_string()),
        project: project.map(PathBuf::from),
        front: false,
        facts: Default::default(),
        pinned: false,
        started_by: None,
        parent: None,
        panes: 0,
        marks: Vec::new(),
        others: 0,
        idle: model::Idle::Nothing,
        each: Vec::new(),
        colour: true,
        wash: None,
        model: None,
        kept: Default::default(),
        sleep: None,
        called: false,
    })
}

/// A computer is opened beside this Mac and its window tells these rows.
pub(in crate::workspace) fn add(cx: &mut TestAppContext, view: &Entity<Workspace>, name: &str, status: Status, rows: Vec<Row>) {
    cx.update(|cx| {
        let machines = view.read(cx).machines.clone();
        machines.update(cx, |machines, cx| {
            machines.push(remote(name, status), cx);
            machines.set_tabs(name, rows, cx);
        });
    });
}

fn machines_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Entity<Machines> {
    cx.update(|cx| view.read(cx).machines.clone())
}

fn dump(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_sidebar(cx))
}

/// What the shell is asked, in order, as the list asks it of the shared `Machines`.
type Asked = Rc<RefCell<Vec<String>>>;

fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Asked, gpui_kit::Subscription) {
    let asked: Asked = Rc::default();
    let seen = asked.clone();
    let machines = machines_of(cx, view);
    let sub = cx.update(|cx| {
        cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
            seen.borrow_mut().push(match event {
                MachinesEvent::Selected(ix) => format!("selected {ix}"),
                MachinesEvent::OpenTab { machine, tab } => format!("open {machine} tab {tab}"),
                MachinesEvent::Closed(ix) => format!("closed {ix}"),
                MachinesEvent::Browse => "browse".to_string(),
                MachinesEvent::Reconnect(ix) => format!("reconnect {ix}"),
                MachinesEvent::SetUp(ix) => format!("set up {ix}"),
                MachinesEvent::Answer(ix) => format!("answer {ix}"),
                MachinesEvent::SetUpForward { ix, local, remote } => format!("set up {ix} for {local}:{remote}"),
            });
        })
    });
    (asked, sub)
}

fn say(cx: &mut TestAppContext, view: &Entity<Workspace>, name: &str, status: Status) {
    let machines = machines_of(cx, view);
    machines.update(cx, |machines, cx| machines.set_status(name, status, cx));
}

fn top(seen: &std::collections::BTreeMap<String, [f32; 4]>, name: &str) -> f32 {
    seen.get(name).unwrap_or_else(|| panic!("{name} is drawn; what is: {:?}", seen.keys().collect::<Vec<_>>()))[1]
}

/// How long the list is as the last frame left it: the second number of the line `list: scrolled X of Y` of the dump.
fn length(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> f32 {
    spots(cx, handle, "side-");
    let text = dump(cx, view);
    let line = text.lines().find(|line| line.trim_start().starts_with("list: scrolled")).expect("the list says how far it is scrolled");
    line.rsplit(" of ").next().and_then(|number| number.trim().parse().ok()).expect("a number of points")
}

#[gpui_kit::test]
fn with_two_computers_the_rows_of_both_stand_under_their_own_headings_and_are_in_the_dump(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(
        cx,
        &view,
        "studio",
        Status::Ready,
        vec![told("studio", 0, "api", Look::Working, Some("/w/api")), told("studio", 1, "web", Look::Waiting, Some("/w/web"))],
    );
    let seen = spots(cx, handle, "side-");
    // This Mac's heading and its row, then the other computer's heading and, under it, a heading and the row of each of its projects.
    let order = ["side-machine-0", "side-tab-0", "side-machine-1", "side-far-heading-1-0", "side-far-tab-1-0", "side-far-heading-1-1", "side-far-tab-1-1"];
    for pair in order.windows(2) {
        assert!(top(&seen, pair[0]) < top(&seen, pair[1]), "{} stands over {}: {:?}", pair[0], pair[1], seen);
    }
    assert_eq!(seen["side-far-tab-1-0"][3], row_height(false, false), "a row of another computer is a row high, as the rows of this one are");
    assert_eq!(seen["side-far-heading-1-0"][3], HEADING);
    assert_eq!(seen["side-far-tab-1-0"][2], seen["side-tab-0"][2], "and as wide");
    let text = dump(cx, &view);
    let (working, asks) = (Look::Working.word(), Look::Waiting.word());
    assert!(text.contains("  machine This Mac (front)\n      row 0 tab"), "the front computer's rows are as they were:\n{text}");
    let studio = format!("  machine studio\n    heading api\n      row 0 tab 0: api | {working} | {working}\n    heading web\n      row 1 tab 1: web | {asks} | {asks}\n");
    assert!(text.contains(&studio), "the other computer's rows are in the dump, under its own heading:\n{text}");
    assert!(!text.contains("picked | after") && !text.contains("studio (front)"), "{text}");
}

#[gpui_kit::test]
fn with_three_computers_each_has_its_rows_under_its_heading_in_the_order_they_were_opened(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    add(cx, &view, "lab", Status::Ready, vec![told("lab", 0, "bench", Look::Idle, None), told("lab", 1, "logs", Look::Working, None)]);
    let seen = spots(cx, handle, "side-");
    let order = ["side-machine-0", "side-tab-0", "side-machine-1", "side-far-tab-1-0", "side-machine-2", "side-far-tab-2-0", "side-far-tab-2-1"];
    for pair in order.windows(2) {
        assert!(top(&seen, pair[0]) < top(&seen, pair[1]), "{} stands over {}: {:?}", pair[0], pair[1], seen);
    }
    let text = dump(cx, &view);
    assert!(text.contains("  machine studio\n      row 0 tab 0: api |"), "{text}");
    assert!(text.contains("  machine lab\n      row 0 tab 0: bench |") && text.contains("      row 1 tab 1: logs |"), "{text}");
    // A press on a row of the third asks for that computer and that tab, and no other.
    let (asked, _listening) = listen(cx, &view);
    click(cx, handle, "side-far-tab-", "side-far-tab-2-1");
    assert_eq!(*asked.borrow(), ["open 2 tab 1"]);
}

#[gpui_kit::test]
fn a_press_on_a_row_of_another_computer_asks_for_that_computer_and_that_tab_and_a_press_on_a_row_of_this_one_asks_for_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine"), (SECOND, "second")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 7, "api", Look::Working, None), told("studio", 9, "web", Look::Waiting, None)]);
    let (asked, _listening) = listen(cx, &view);
    click(cx, handle, "side-far-tab-", "side-far-tab-1-9");
    assert_eq!(*asked.borrow(), ["open 1 tab 9"], "the tab's own number is what is asked for, not its place in the list");
    click(cx, handle, "side-far-tab-", "side-far-tab-1-7");
    assert_eq!(*asked.borrow(), ["open 1 tab 9", "open 1 tab 7"]);
    // This computer's own rows go to the window as they always did: the shell is asked for nothing.
    click(cx, handle, "side-tab-", "side-tab-1");
    assert_eq!(asked.borrow().len(), 2, "nothing was asked: {:?}", asked.borrow());
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 1, "the window went to its own tab");
}

#[gpui_kit::test]
fn the_length_of_the_list_counts_the_rows_of_every_computer(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(300.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let rows = |n: u64| (0..n).map(|tab| told("studio", tab, &format!("tab {tab}"), Look::Working, None)).collect::<Vec<_>>();
    add(cx, &view, "studio", Status::Ready, rows(4));
    let four = length(cx, handle, &view);
    assert!(four > 0.0, "the window is short enough for the list to scroll: {four}");
    let machines = machines_of(cx, &view);
    machines.update(cx, |machines, cx| machines.set_tabs("studio", rows(9), cx));
    let nine = length(cx, handle, &view);
    assert_eq!(nine - four, 5.0 * row_height(false, false), "five rows more of the other computer make the list five rows longer: {four} then {nine}");
    // With the eye on the rows are two lines.
    view.update(cx, |ws, cx| {
        ws.sidebar.activity = true;
        cx.notify();
    });
    let eye = length(cx, handle, &view);
    assert!(eye > nine, "two lines a row make the list longer still: {nine} then {eye}");
    // A heading of a project of the other computer is part of the length too.
    machines.update(cx, |machines, cx| {
        let two_projects: Vec<Row> = (0..9).map(|tab| told("studio", tab, &format!("tab {tab}"), Look::Working, Some(if tab < 4 { "/w/a" } else { "/w/b" }))).collect();
        machines.set_tabs("studio", two_projects, cx)
    });
    let headed = length(cx, handle, &view);
    assert_eq!(headed - eye, 2.0 * HEADING, "two project headings of the other computer: {eye} then {headed}");
}

#[gpui_kit::test]
fn with_one_computer_the_list_is_what_it_was_no_heading_and_no_new_word_in_the_dump(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine"), (SECOND, "second")], false);
    let seen = spots(cx, handle, "side-");
    assert!(seen.keys().all(|name| !name.starts_with("side-machine-") && !name.starts_with("side-far-")), "one computer has no heading and no far row: {:?}", seen.keys());
    let text = dump(cx, &view);
    // The head of the dump is what it was before there were rows of other computers: the width, the length of the list, the line of what is hidden above, and the one
    // machine line, with nothing said of a fold or a veil. The length depends on the window, so only its words are pinned.
    let head: Vec<&str> = text.lines().take(4).collect();
    assert_eq!(head.len(), 4, "{text}");
    assert_eq!(head[0], "sidebar: 240 wide, 0 unread", "{text}");
    assert!(head[1].starts_with("  list: scrolled 0 of "), "{text}");
    // Mended to the new fact (his A1089a, rule 8): the line that said `earlier: none` for the group says `past: on | none` for the past rows (the switch is on at the defaults and there is no folder to list).
    assert_eq!(head[2], "  past: on | none", "{text}");
    assert_eq!(head[3], "  machine This Mac (front)", "{text}");
    assert!(text.lines().all(|line| !line.contains("[folded") && !line.contains("[veiled]") && !line.contains("quiet:")), "{text}");
    let rows: Vec<&str> = text.lines().filter(|line| line.starts_with("      row ")).collect();
    assert_eq!(rows.len(), 2, "{text}");
    assert!(rows[0].ends_with("| picked") && !rows[1].contains("picked"), "{rows:?}");
    // Pressing the one computer's chip-less list does nothing new either: no fold, whatever the machines say of the one that is not there.
    let machines = machines_of(cx, &view);
    machines.update(cx, |machines, cx| machines.toggle_fold(0, cx));
    let folded = dump(cx, &view);
    assert!(!folded.contains("[folded") && folded.lines().filter(|line| line.starts_with("      row ")).count() == 2, "with one computer there is no heading to fold:\n{folded}");
}

#[gpui_kit::test]
fn a_computer_whose_link_dropped_keeps_its_rows_veiled_and_a_press_on_one_goes_no_further_than_the_computer(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None), told("studio", 1, "web", Look::Waiting, None)]);
    let veiled = |cx: &mut TestAppContext| spots(cx, handle, "side-far-veiled-").into_keys().collect::<Vec<_>>();
    assert!(veiled(cx).is_empty(), "a computer that is up has its rows as they are");
    assert!(!dump(cx, &view).contains("[veiled]"));
    let (asked, _listening) = listen(cx, &view);

    say(cx, &view, "studio", Status::Reconnecting(2));
    assert_eq!(veiled(cx), ["side-far-veiled-1-0", "side-far-veiled-1-1"], "its rows are still there, and veiled");
    let text = dump(cx, &view);
    assert!(text.contains("  machine studio [veiled]\n      row 0 tab 0: api |") && text.contains("      row 1 tab 1: web |"), "{text}");
    click(cx, handle, "side-far-tab-", "side-far-tab-1-1");
    assert_eq!(*asked.borrow(), ["selected 1"], "the press goes to the computer, as its heading does, and no tab is asked for while nothing typed there is sent");

    say(cx, &view, "studio", Status::Stuck("needs a login"));
    assert_eq!(veiled(cx).len(), 2, "a computer that no waiting mends keeps its rows veiled too");
    click(cx, handle, "side-far-tab-", "side-far-tab-1-0");
    assert_eq!(*asked.borrow(), ["selected 1", "selected 1"]);

    say(cx, &view, "studio", Status::Ready);
    assert!(veiled(cx).is_empty(), "the link is back: the rows are what they were");
    click(cx, handle, "side-far-tab-", "side-far-tab-1-0");
    assert_eq!(asked.borrow().last().map(String::as_str), Some("open 1 tab 0"));
}

#[gpui_kit::test]
fn a_computer_with_no_row_to_list_says_one_quiet_line_and_it_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, Vec::new());
    add(cx, &view, "lab", Status::Connecting, Vec::new());
    add(cx, &view, "attic", Status::Failed, Vec::new());
    let seen = spots(cx, handle, "side-machine-");
    for ix in 1..=3 {
        assert!(seen.contains_key(&format!("side-machine-empty-{ix}")), "computer {ix} says a line: {:?}", seen.keys());
        assert_eq!(seen[&format!("side-machine-empty-{ix}")][3], QUIET);
    }
    assert!(!seen.contains_key("side-machine-empty-0"), "this Mac has its row");
    let text = dump(cx, &view);
    assert!(text.contains("  machine studio\n    quiet: No tabs open\n"), "{text}");
    assert!(text.contains("  machine lab\n    quiet: Not connected\n") && text.contains("  machine attic\n    quiet: Not connected\n"), "{text}");
    // With the eye on the list is what the agents do: a computer where none is at work says that, in the words of the front computer's own block.
    view.update(cx, |ws, cx| {
        ws.sidebar.activity = true;
        cx.notify();
    });
    assert!(dump(cx, &view).contains("  machine studio\n    quiet: No agent is running here\n"));
    // A computer that gets a row has no line.
    let machines = machines_of(cx, &view);
    machines.update(cx, |machines, cx| machines.set_tabs("studio", vec![told("studio", 0, "api", Look::Working, None)], cx));
    assert!(!spots(cx, handle, "side-machine-").contains_key("side-machine-empty-1"));
}

#[gpui_kit::test]
fn with_the_eye_on_the_rows_of_another_computer_are_what_the_agents_do_two_lines_each(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], true);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None), told("studio", 1, "shell", Look::Idle, None)]);
    let seen = spots(cx, handle, "side-far-");
    assert!(seen.contains_key("side-far-tab-1-0") && !seen.contains_key("side-far-tab-1-1"), "a shell is left out by the eye, as it is in this computer's list: {:?}", seen.keys());
    assert_eq!(seen["side-far-tab-1-0"][3], row_height(true, false), "the eye's row is the eye's height");
    let text = dump(cx, &view);
    assert!(text.contains("      row 0 tab 0: api |") && !text.contains("tab 1: shell"), "{text}");
    view.update(cx, |ws, cx| {
        ws.sidebar.activity = false;
        cx.notify();
    });
    let seen = spots(cx, handle, "side-far-");
    assert!(seen.contains_key("side-far-tab-1-0") && seen.contains_key("side-far-tab-1-1"), "with the eye off every row is listed: {:?}", seen.keys());
    assert_eq!(seen["side-far-tab-1-1"][3], row_height(false, false));
}

#[gpui_kit::test]
fn a_press_on_the_heading_of_a_computer_that_is_not_in_front_goes_there_and_a_press_on_the_front_one_folds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "front"), (SECOND, "second"), (THIRD, "third")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    let (asked, _listening) = listen(cx, &view);
    click(cx, handle, "side-machine-", "side-machine-1");
    assert_eq!(*asked.borrow(), ["selected 1"], "as it always did");
    assert!(!machines_of(cx, &view).read_with(cx, |machines, _| machines.is_folded("studio")), "going to a computer does not fold it");

    // The heading of this Mac, which is in front: a press folds it. The tab in front stays; the two quiet tabs go, and the heading says so.
    click(cx, handle, "side-machine-", "side-machine-0");
    assert!(asked.borrow().len() == 1, "a press on the front heading asks the shell for nothing: {:?}", asked.borrow());
    let text = dump(cx, &view);
    assert!(text.contains("  machine This Mac (front) [folded, 2 away]\n      row 0 tab"), "{text}");
    assert_eq!(text.lines().filter(|line| line.starts_with("      row ") && line.contains("tab")).count(), 2, "this Mac's tab in front and the other computer's one row: {text}");
    let seen = spots(cx, handle, "side-");
    assert!(seen.contains_key("side-machine-away-0") && !seen.contains_key("side-tab-1") && !seen.contains_key("side-tab-2"), "{:?}", seen.keys());
    // The list is shorter, and a second press lists them again.
    click(cx, handle, "side-machine-", "side-machine-0");
    let text = dump(cx, &view);
    assert!(!text.contains("[folded") && text.contains("tab 1:") || text.matches("      row ").count() == 4, "{text}");
    assert!(!spots(cx, handle, "side-machine-").contains_key("side-machine-away-0"));
}

#[gpui_kit::test]
fn the_heading_of_a_computer_that_is_not_in_front_folds_by_its_chevron_and_what_waits_stays_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(
        cx,
        &view,
        "studio",
        Status::Ready,
        vec![
            told("studio", 0, "api", Look::Working, None),
            told("studio", 1, "web", Look::Waiting, None),
            told("studio", 2, "docs", Look::Idle, None),
            told("studio", 3, "boom", Look::Error, None),
        ],
    );
    // At rest the heading has no chevron and says nothing of a fold.
    assert!(!spots(cx, handle, "side-machine-").contains_key("side-machine-chevron-1"));
    // Under the pointer it has one.
    let (x, y) = middle_of(cx, handle, "side-machine-1");
    point_at(cx, handle, x, y);
    assert!(spots(cx, handle, "side-machine-").contains_key("side-machine-chevron-1"), "the chevron is built while the pointer is on the heading");
    let (asked, _listening) = listen(cx, &view);
    click(cx, handle, "side-machine-", "side-machine-chevron-1");
    assert!(asked.borrow().is_empty(), "the chevron folds and does not go to the computer: {:?}", asked.borrow());
    assert!(machines_of(cx, &view).read_with(cx, |machines, _| machines.is_folded("studio")));
    let text = dump(cx, &view);
    assert!(text.contains("  machine studio [folded, 2 away]\n"), "what works and an agent that said nothing went; what asks and what failed stayed: {text}");
    assert!(text.contains("tab 1: web |") && text.contains("tab 3: boom |") && !text.contains("tab 0: api") && !text.contains("tab 2: docs"), "{text}");
    let seen = spots(cx, handle, "side-");
    assert!(seen.contains_key("side-machine-away-1") && seen.contains_key("side-far-tab-1-1") && seen.contains_key("side-far-tab-1-3"), "{:?}", seen.keys());
    assert!(!seen.contains_key("side-far-tab-1-0") && !seen.contains_key("side-far-tab-1-2"), "{:?}", seen.keys());
    // A computer whose rows all went has its heading with the number and nothing under it, and no quiet line: it is not empty, it is folded.
    machines_of(cx, &view).update(cx, |machines, cx| machines.set_tabs("studio", vec![told("studio", 0, "api", Look::Working, None), told("studio", 1, "docs", Look::Idle, None)], cx));
    let text = dump(cx, &view);
    assert!(text.contains("  machine studio [folded, 2 away]\n") && !text.contains("quiet:"), "{text}");
    assert!(!spots(cx, handle, "side-machine-").contains_key("side-machine-empty-1"));
    // A second press on the chevron lists them all again.
    let (x, y) = middle_of(cx, handle, "side-machine-1");
    point_at(cx, handle, x, y);
    click(cx, handle, "side-machine-", "side-machine-chevron-1");
    assert!(!machines_of(cx, &view).read_with(cx, |machines, _| machines.is_folded("studio")));
    assert!(dump(cx, &view).contains("tab 0: api |"));
}

/// What the list asks of the shell for a start (`WorkspaceEvent::StartOnComputer`), as `computer | id | folder | words`.
fn listen_for_starts(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Asked, gpui_kit::Subscription) {
    let asked: Asked = Rc::default();
    let seen = asked.clone();
    let sub = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::StartOnComputer { computer, id, folder, words } = event {
                seen.borrow_mut().push(format!("{computer} | {id} | {folder:?} | {words:?}"));
            }
        })
    });
    (asked, sub)
}

/// Whether the plus of the heading at `ix` is built while the pointer is on that heading.
fn plus_is_built(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> bool {
    let (x, y) = middle_of(cx, handle, &format!("side-machine-{ix}"));
    point_at(cx, handle, x, y);
    spots(cx, handle, "side-machine-").contains_key(&format!("side-machine-new-{ix}"))
}

#[gpui_kit::test]
fn the_heading_of_a_computer_has_a_plus_under_the_pointer_that_asks_for_a_new_tab_on_it_and_is_not_a_press_on_the_heading(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    // At rest the heading has no plus; under the pointer it has one.
    assert!(!spots(cx, handle, "side-machine-").contains_key("side-machine-new-1"));
    assert!(plus_is_built(cx, handle, 1), "the plus is built while the pointer is on the heading");
    let (starts, _heard) = listen_for_starts(cx, &view);
    let (asked, _listening) = listen(cx, &view);
    click(cx, handle, "side-machine-", "side-machine-new-1");
    assert_eq!(*starts.borrow(), [r#"studio | new-tab | None | """#], "the window of that computer is asked for a tab, with no agent, no folder and no words");
    assert!(asked.borrow().is_empty(), "the plus is not a press on the heading, which would go to the computer or fold it: {:?}", asked.borrow());
    assert!(!machines_of(cx, &view).read_with(cx, |machines, _| machines.is_folded("studio")), "and folds nothing");
    // This Mac's own heading has it too: a computer is a place to go to, this one as the others.
    assert!(plus_is_built(cx, handle, 0), "the heading of this Mac has the plus");
    click(cx, handle, "side-machine-", "side-machine-new-0");
    assert_eq!(starts.borrow().len(), 2, "{:?}", starts.borrow());
    assert!(starts.borrow()[1].ends_with(" | new-tab | None | \"\""), "{:?}", starts.borrow());
}

#[gpui_kit::test]
fn a_computer_that_cannot_be_reached_has_no_plus_for_a_new_tab_and_one_that_is_being_reached_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    for (status, built) in [
        (Status::Ready, true),
        (Status::Connecting, true),
        (Status::Failed, false),
        (Status::Reconnecting(2), false),
        (Status::Stuck("sign in"), false),
        (Status::Ready, true),
    ] {
        say(cx, &view, "studio", status);
        assert_eq!(plus_is_built(cx, handle, 1), built, "{status:?}: a new tab can be asked of a computer that is reached or being reached, and of none that is down");
    }
}

/// Whether the chevron of the heading at `ix` is built while the pointer is on that heading.
fn chevron_is_built(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> bool {
    let (x, y) = middle_of(cx, handle, &format!("side-machine-{ix}"));
    point_at(cx, handle, x, y);
    spots(cx, handle, "side-machine-").contains_key(&format!("side-machine-chevron-{ix}"))
}

#[gpui_kit::test]
fn a_heading_with_no_rows_to_fold_has_no_chevron_under_the_pointer_and_one_with_rows_veiled_or_not_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 0, "api", Look::Working, None)]);
    for (status, built) in [
        (Status::Ready, true),
        (Status::Connecting, false),
        (Status::Failed, false),
        (Status::Reconnecting(2), true),
        (Status::Stuck("sign in"), true),
        (Status::Ready, true),
    ] {
        say(cx, &view, "studio", status);
        assert_eq!(chevron_is_built(cx, handle, 1), built, "{status:?}: a computer that is being reached, or could not be, has no rows, and nothing for a chevron to fold");
    }
    assert!(chevron_is_built(cx, handle, 0), "this Mac always has rows to fold");
}

#[gpui_kit::test]
fn what_a_window_tells_again_unchanged_draws_nothing_again_and_a_closed_computer_is_forgotten(cx: &mut TestAppContext) {
    let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
    let changes = Rc::new(Cell::new(0_usize));
    let seen = changes.clone();
    let _watching = cx.update(|cx| cx.observe(&machines, move |_, _| seen.set(seen.get() + 1)));
    machines.update(cx, |machines, cx| {
        machines.push(remote("studio", Status::Ready), cx);
    });
    let base = changes.get();
    let rows = vec![told("studio", 0, "api", Look::Working, None)];
    assert!(machines.read_with(cx, |machines, _| machines.tabs_of("studio").is_empty()), "nothing is known of a computer before its window tells");
    machines.update(cx, |machines, cx| machines.set_tabs("studio", rows.clone(), cx));
    assert_eq!(changes.get(), base + 1, "news is drawn");
    machines.update(cx, |machines, cx| machines.set_tabs("studio", rows.clone(), cx));
    assert_eq!(changes.get(), base + 1, "the same rows told again are no news: nothing is drawn again");
    machines.update(cx, |machines, cx| machines.set_tabs("studio", vec![told("studio", 0, "api", Look::Waiting, None)], cx));
    assert_eq!(changes.get(), base + 2, "a look that changed is");
    assert_eq!(machines.read_with(cx, |machines, _| machines.tabs_of("studio").len()), 1);
    machines.update(cx, |machines, cx| machines.set_tabs("studio", Vec::new(), cx));
    assert_eq!(changes.get(), base + 3, "and so is a computer that has none now (the one that came to the front)");
    machines.update(cx, |machines, cx| machines.set_tabs("studio", Vec::new(), cx));
    assert_eq!(changes.get(), base + 3, "none told again is nothing");
    // A fold is the computer's, by its place, and goes with the computer when it is closed.
    machines.update(cx, |machines, cx| machines.set_tabs("studio", rows, cx));
    machines.update(cx, |machines, cx| machines.toggle_fold(1, cx));
    assert!(machines.read_with(cx, |machines, _| machines.is_folded("studio")));
    machines.update(cx, |machines, cx| machines.remove(1, cx));
    assert!(machines.read_with(cx, |machines, _| !machines.is_folded("studio") && machines.tabs_of("studio").is_empty()), "what was known of a closed computer is gone with it");
    machines.update(cx, |machines, cx| machines.toggle_fold(9, cx));
    assert!(machines.read_with(cx, |machines, _| !machines.is_folded("here")), "a place that is not there folds nothing");
}

/// b885: a row of another computer that knows the model of its Thread has it as a second line with `list_rows = "with_model"` and the eye off, and then it is as
/// tall as the eye's row; a row that has no Thread is what it was, the default choice draws what it always drew, and the eye's own second line is not replaced.
#[gpui_kit::test]
fn a_row_of_another_computer_has_the_line_of_its_thread_with_the_choice_and_the_eye_off(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    let thread = Row { model: Some("Claude Code, Sonnet 4.5".to_string()), ..told("studio", 0, "api", Look::Working, None) };
    add(cx, &view, "studio", Status::Ready, vec![thread, told("studio", 1, "web", Look::Idle, None)]);
    let (one, two) = (row_height(false, false), row_height(true, false));
    // The default choice: a line a row, whatever the computer knows of its Thread.
    let seen = spots(cx, handle, "side-far-");
    assert_eq!((seen["side-far-tab-1-0"][3], seen["side-far-tab-1-1"][3]), (one, one));
    assert!(!seen.keys().any(|name| name.starts_with("side-far-model-")), "no line: {:?}", seen.keys());
    // With the choice the Thread's row has its line and the room of it, and the row under it stands lower by that; the other row is as it was.
    view.update(cx, |ws, cx| {
        ws.config.list_rows = crate::config::ListRows::WithModel;
        cx.notify();
    });
    let seen = spots(cx, handle, "side-far-");
    assert_eq!((seen["side-far-tab-1-0"][3], seen["side-far-tab-1-1"][3]), (two, one));
    let (line, row) = (seen["side-far-model-1-0"], seen["side-far-tab-1-0"]);
    assert!(line[1] >= row[1] && line[1] + line[3] <= row[1] + row[3], "the line {line:?} is inside its row {row:?}");
    assert!(!seen.contains_key("side-far-model-1-1"), "a tab that holds no Thread has no line");
    assert_eq!(top(&seen, "side-far-tab-1-1") - top(&seen, "side-far-tab-1-0"), two, "the next row stands under the taller one");
    // With the eye on the row says how its agent stands and no more: the line is not a third, and the quiet tab is left out by the eye as it was.
    view.update(cx, |ws, cx| {
        ws.sidebar.activity = true;
        cx.notify();
    });
    let seen = spots(cx, handle, "side-far-");
    assert!(!seen.keys().any(|name| name.starts_with("side-far-model-")), "the eye's row has its own second line: {:?}", seen.keys());
    assert_eq!(seen["side-far-tab-1-0"][3], two, "the eye's row is the eye's height and no taller");
    assert!(!seen.contains_key("side-far-tab-1-1"), "{:?}", seen.keys());
}

/// A key that is pressed in the list: where the keyboard is, and the frames after it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// b900: the keys go down the rows of EVERY computer as the list draws them, not only down this window's own rows. This Mac's two tabs stand first, then studio's two:
/// the third number and the ninth (the last row, as in a browser) go to rows of studio and ask the shell for them as a press on the row does, the second is still a tab of
/// this window; Next Tab from the last tab of this window goes on into studio and Previous Tab from the first goes round to the last row of the list; and the arrow keys
/// walk the same rows, the row of the other computer that they picked has the ring, and Return presses it.
#[gpui_kit::test]
fn the_number_keys_next_tab_and_the_arrow_keys_go_down_the_rows_of_every_computer_as_the_list_draws_them(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine"), (SECOND, "second")], false);
    add(cx, &view, "studio", Status::Ready, vec![told("studio", 7, "api", Look::Working, None), told("studio", 9, "web", Look::Waiting, None)]);
    let (asked, _listening) = listen(cx, &view);
    spots(cx, handle, "side-");
    let run = |cx: &mut TestAppContext, what: &dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| what(ws, window, cx))).expect("the window is open");
    };
    let last = |asked: &Asked| asked.borrow().last().cloned().unwrap_or_default();
    run(cx, &|ws, window, cx| ws.on_select_tab(&crate::actions::SelectTab(2), window, cx));
    assert_eq!(*asked.borrow(), ["open 1 tab 7"], "the third row of the list is the first row of studio");
    run(cx, &|ws, window, cx| ws.on_select_tab(&crate::actions::SelectTab(8), window, cx));
    assert_eq!(*asked.borrow(), ["open 1 tab 7", "open 1 tab 9"], "the last number goes to the last row of the list");
    run(cx, &|ws, window, cx| ws.on_select_tab(&crate::actions::SelectTab(1), window, cx));
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 1, "the second row is a tab of this window: it is gone to");
    assert_eq!(asked.borrow().len(), 2, "and the shell is asked for nothing");
    run(cx, &|ws, window, cx| ws.step_tab(1, window, cx));
    assert_eq!(last(&asked), "open 1 tab 7", "Next Tab from the last tab of this window goes on into studio");
    run(cx, &|ws, window, cx| {
        ws.select_tab_at(0, window, cx);
        ws.step_tab(-1, window, cx);
    });
    assert_eq!(last(&asked), "open 1 tab 9", "Previous Tab from the first goes round to the last row of the list");

    // The arrow keys: the keyboard is on the row of the tab in front (what F6 gives it), and Down walks on from the last tab of this window into studio's rows.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.card_stop_handle("side-tab-0", cx).focus(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let picked = |cx: &mut TestAppContext| view.read_with(cx, |ws, _| (ws.areas.pick().and_then(|id| ws.tabs.iter().position(|tab| tab.id == id)), ws.areas.far_pick()));
    press(cx, handle, "down");
    assert_eq!(picked(cx), (Some(1), None), "the first Down picks the second tab of this window");
    press(cx, handle, "down");
    assert_eq!(picked(cx), (None, Some((1, 7))), "the next picks the first row of studio");
    press(cx, handle, "down");
    assert_eq!(picked(cx), (None, Some((1, 9))));
    assert!(spots(cx, handle, "side-far-ring-").contains_key("side-far-ring-1-9"), "the row of the other computer that is picked has the ring");
    press(cx, handle, "up");
    assert_eq!(picked(cx), (None, Some((1, 7))));
    assert!(!spots(cx, handle, "side-far-ring-").contains_key("side-far-ring-1-9"), "and the ring went with the pick");
    let before = asked.borrow().len();
    press(cx, handle, "enter");
    assert_eq!(asked.borrow().len(), before + 1, "Return presses the row, once");
    assert_eq!(last(&asked), "open 1 tab 7");
    assert_eq!(picked(cx), (None, None), "and the pick is let go");
}

/// b1004, MENDED to the new fact (A1572): a row of another computer draws the pile of its tab (`side_mark`) and says the quiet number of the panes that the stack holds after its title, as the rows
/// of this computer do (`stack_count_tests`): a tab of two panes or more says it, however many cards the pile has, and a tab of one pane or none says nothing, in every look. It said `+N` for the
/// agents that the pile had no card for, and nothing for three or fewer.
#[gpui_kit::test]
fn a_row_of_another_computer_says_how_many_panes_its_stack_holds_after_its_title_and_says_nothing_for_a_tab_of_one(cx: &mut TestAppContext) {
    crate::widgets::set_agent_icons(crate::config::AgentIcons::Plain);
    let (_guard, handle, view, _clock) = open(cx, &[(FRONT, "mine")], false);
    let held = |tab: u64, panes: usize| Row { panes, ..told("studio", tab, &format!("tab {tab}"), Look::Working, None) };
    add(cx, &view, "studio", Status::Ready, vec![held(0, 0), held(1, 1), held(2, 3), held(3, 4), held(4, 7)]);
    for _ in 0..2 {
        spots(cx, handle, "side-far-");
    }
    let all = spots(cx, handle, "side-far-");
    for tab in [0, 1] {
        assert!(!all.contains_key(&format!("side-far-more-1-{tab}")), "a tab of {} panes is no stack and says no number: {:?}", [0, 1][tab as usize], all.keys().collect::<Vec<_>>());
    }
    for tab in [2, 3, 4] {
        let more = *all.get(&format!("side-far-more-1-{tab}")).unwrap_or_else(|| panic!("the row of tab {tab} says its number: {:?}", all.keys().collect::<Vec<_>>()));
        let row = all[&format!("side-far-tab-1-{tab}")];
        assert!(more[0] + more[2] <= row[0] + row[2] + 0.5, "the number of tab {tab} is inside its row: {more:?}, row {row:?}");
        assert!(more[0] > row[0] + row[2] / 3.0, "and at the end of the title's line, not before it: {more:?}, row {row:?}");
        assert!((more[1] + more[3] / 2.0 - (row[1] + row[3] / 2.0)).abs() <= 2.0, "and on the line of the title, in the middle of a row of one line: {more:?}, row {row:?}");
        assert_eq!(row[3], row_height(false, false), "the row keeps its pitch: {row:?}");
    }
    // The words are the rule's (`model::count_words`), the same for every list.
    assert_eq!((model::count_words(1), model::count_words(2).as_deref(), model::count_words(7).as_deref()), (None, Some("2"), Some("7")));
}
