//! What the window tells the Terminals of the panes that their own tab does not draw (`Workspace::panes_in_sight`): the panes that a zoom leaves out, and a float that is put away. They run as ever
//! and nobody can look at them, so they stand as a pane in a tab behind does and ask the window to draw them about once a second for what their programs print, and everything else that they hear
//! is told at once. The window and its stand-in panes are those of `hidden_terminals_tests`, but the four shells are the panes of ONE tab, in a row. The clock is moved by hand, nothing is
//! started and nothing is asked of the system. `old` is the window as it was before it knew which panes of its tab it draws, that leaves each pane of the tab in front as a pane in front is;
//! `told` is the window as it is. The counts are of the times a Terminal asked to be drawn again: what the program costs the machine is no count and is not claimed here.

use super::*;
use super::{quiet_workspace, tab_of, window};
use crate::terminal::TerminalEvent;

/// What the panes of the window are, the ones in `front` standing in front and the others not.
fn only_of(front: &[PaneId]) -> BTreeMap<PaneId, bool> {
    PANES.iter().map(|pane| (*pane, front.contains(pane))).collect()
}

/// A window with ONE tab of the four shells in a row, the first with the keyboard, drawn once. `told` is as for `Scene`.
fn four_in_a_tab(cx: &mut TestAppContext, told: bool) -> Scene {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &PANES, "four shells", window, cx);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    Scene { _guard: guard, handle, workspace, told }
}

/// What a person does to the tab in front, as a command of the window does it, and a frame is drawn.
fn do_in_window(cx: &mut TestAppContext, scene: &Scene, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| act(ws, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The zoom of `pane` is put on, or taken off where it is on.
fn zoom(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    do_in_window(cx, scene, |ws, window, cx| ws.toggle_zoom(pane, window, cx));
}

/// The four-pane tab with `zoomed` zoomed, or not zoomed at all. A window that is not `told` leaves each Terminal as a Terminal in front is (`forget_where_they_stand`), as it did.
fn four_panes(cx: &mut TestAppContext, told: bool, zoomed: Option<PaneId>) -> Scene {
    let scene = four_in_a_tab(cx, told);
    if let Some(pane) = zoomed {
        zoom(cx, &scene, pane);
    }
    if !told {
        forget_where_they_stand(cx, &scene.workspace);
    }
    scene
}

/// A step of the window's clock, as the platform runs it: what is due runs.
fn tick(cx: &mut TestAppContext) {
    crate::widgets::advance_clock(STEP);
    cx.executor().advance_clock(STEP);
    cx.run_until_parked();
}

/// How often the Terminals that `Watch` counts asked to be drawn again while the programs of `printers` printed `lines_a_step` lines in each step, for `seconds` of the window's clock.
fn asks_while_printing(cx: &mut TestAppContext, scene: &Scene, printers: &[PaneId], lines_a_step: u32, seconds: u32) -> BTreeMap<&'static str, u32> {
    let watch = Watch::of(cx, &scene.workspace);
    for step in 0..seconds * 100 {
        for pane in printers {
            print(cx, &scene.workspace, *pane, &lines(step, lines_a_step));
        }
        tick(cx);
    }
    watch.read()
}

/// Whether the line that `lines` made for `number` is on the screen. The four panes of a tab in a row are narrow and a line wider than a pane is broken over its rows, so the screen is read without
/// its breaks and its spaces.
fn is_on_screen(screen: &str, number: u32) -> bool {
    let flat: String = screen.chars().filter(|c| !c.is_whitespace()).collect();
    flat.contains(&format!("compilingcrate{number:06}"))
}

/// A zoom leaves three of four panes of a tab out, and a float that is put away is a chip of the strip: the window tells each of them that it is out of sight, and tells it that it stands in
/// front again at once when it is drawn.
#[gpui_kit::test]
fn a_pane_that_its_own_tab_does_not_draw_is_told_that_it_is_out_of_sight(cx: &mut TestAppContext) {
    let scene = four_in_a_tab(cx, true);
    assert_eq!(standing(cx, &scene.workspace), only_of(&PANES), "the four panes of the tab in front are drawn, and in front");
    zoom(cx, &scene, 43);
    assert_eq!(standing(cx, &scene.workspace), only_of(&[43]), "a zoom gives one pane the room: the three that it leaves out are out of sight");
    zoom(cx, &scene, 43);
    assert_eq!(standing(cx, &scene.workspace), only_of(&PANES), "put back, the four are drawn again and stand in front at once");
    do_in_window(cx, &scene, |ws, window, cx| assert!(ws.pop_out(42, window, cx)));
    assert_eq!(standing(cx, &scene.workspace), only_of(&PANES), "a float that is drawn stands in front");
    do_in_window(cx, &scene, |ws, window, cx| assert!(ws.minimize_float(42, window, cx)));
    assert_eq!(standing(cx, &scene.workspace), only_of(&[41, 43, 44]), "a float that is put away is a chip of the strip: out of sight");
    do_in_window(cx, &scene, |ws, window, cx| assert!(ws.restore_float(42, window, cx)));
    assert_eq!(standing(cx, &scene.workspace), only_of(&PANES), "brought back, it is drawn and stands in front");
    close_window(cx, &scene);
}

/// The window that can be seen again tells its panes where they stand as it did at each change of tab, and with the same answer.
#[gpui_kit::test]
fn the_window_tells_the_panes_that_its_tab_does_not_draw_whenever_it_tells_where_panes_stand(cx: &mut TestAppContext) {
    let scene = four_in_a_tab(cx, true);
    zoom(cx, &scene, 44);
    forget_where_they_stand(cx, &scene.workspace);
    assert_eq!(standing(cx, &scene.workspace), only_of(&PANES), "every Terminal was left as one in front is");
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.tell_the_panes_where_they_stand(cx)));
    cx.run_until_parked();
    assert_eq!(standing(cx, &scene.workspace), only_of(&[44]), "told again, only the pane that the zoom draws stands in front");
    close_window(cx, &scene);
}

/// The shell that a zoom leaves out, whose program prints without end, asks the window to draw about once a second and not for each look at what it printed; the shell that is drawn is told
/// for each look as ever, whether or not the window tells where the panes stand, and so are four panes that are all drawn.
#[gpui_kit::test]
fn a_shell_that_a_zoom_leaves_out_asks_the_window_to_draw_about_once_a_second(cx: &mut TestAppContext) {
    let run = |cx: &mut TestAppContext, told: bool, zoomed: Option<PaneId>, printers: &[PaneId], seconds: u32| {
        let scene = four_panes(cx, told, zoomed);
        let _clock = crate::widgets::step_clock_in_test();
        let _surroundings = Surroundings::set(cx);
        let _ = asks_while_printing(cx, &scene, printers, 40, WARM);
        let asks = asks_while_printing(cx, &scene, printers, 40, seconds);
        eprintln!("undrawn_panes: zoomed {zoomed:?} told {told} printing {printers:?}: {asks:?} in {seconds} s");
        close_window(cx, &scene);
        asks
    };
    // The pane of the zoom and one that it leaves out print together.
    let old = run(cx, false, Some(FRONT), &[PRINTER, FRONT], 3);
    let told = run(cx, true, Some(FRONT), &[PRINTER, FRONT], 3);
    assert!(
        old["terminal printer"] >= 250 && (2..=5).contains(&told["terminal printer"]),
        "the shell that the zoom leaves out asked for a drawing {} times in three seconds, and {} times when the window tells it where it stands",
        old["terminal printer"],
        told["terminal printer"]
    );
    assert!(told["terminal front"] >= 250, "the pane that is drawn is told for each look at what it prints: {}", told["terminal front"]);
    assert!(told["terminal front"].abs_diff(old["terminal front"]) <= 3, "as often as it was: {} against {}", told["terminal front"], old["terminal front"]);

    // Nothing is zoomed: four panes are drawn, and each of two that print is told for each look.
    let all = run(cx, true, None, &[PRINTER, FRONT], 3);
    assert!(all["terminal printer"] >= 250 && all["terminal front"] >= 250, "four panes that are all drawn are told for each look: {all:?}");
}

/// A program that falls silent leaves nothing to ask for, in a pane that is drawn and in one that is not, and the first printing after the quiet is asked for at once in both.
#[gpui_kit::test]
fn a_shell_that_falls_silent_asks_for_nothing_and_what_it_prints_next_is_told_at_once(cx: &mut TestAppContext) {
    let scene = four_panes(cx, true, Some(FRONT));
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx);
    let watch = Watch::of(cx, &scene.workspace);
    for step in 0..200 {
        print(cx, &scene.workspace, PRINTER, &lines(step, 5));
        print(cx, &scene.workspace, FRONT, &lines(step, 5));
        tick(cx);
    }
    let busy = watch.read();
    assert!((1..=4).contains(&busy["terminal printer"]), "two seconds of printing out of sight asked for a few drawings: {busy:?}");
    assert!(busy["terminal front"] >= 150, "and in front for each look: {busy:?}");

    for _ in 0..500 {
        tick(cx);
    }
    let quiet = watch.read();
    assert_eq!((quiet["terminal printer"], quiet["terminal front"]), (busy["terminal printer"], busy["terminal front"]), "five seconds of silence asked for nothing: {busy:?} then {quiet:?}");

    print(cx, &scene.workspace, PRINTER, &lines(900, 1));
    print(cx, &scene.workspace, FRONT, &lines(900, 1));
    tick(cx);
    let woke = watch.read();
    assert_eq!(woke["terminal printer"], quiet["terminal printer"] + 1, "the first printing out of sight after a quiet is asked for at once: {quiet:?} then {woke:?}");
    assert_eq!(woke["terminal front"], quiet["terminal front"] + 1, "and so is the first printing in front: {quiet:?} then {woke:?}");
    close_window(cx, &scene);
}

/// What a shell printed while a zoom left it out is on its screen when the zoom is put back, to the row, and it is told for each look again from then on.
#[gpui_kit::test]
fn what_a_shell_printed_while_a_zoom_left_it_out_is_on_its_screen_when_the_zoom_is_put_back(cx: &mut TestAppContext) {
    let scene = four_panes(cx, true, Some(FRONT));
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx);
    let (printer, _) = parts(cx, &scene.workspace, PRINTER);
    let watch = Watch::of(cx, &scene.workspace);
    for step in 0..300 {
        print(cx, &scene.workspace, PRINTER, &lines(step, 4));
        tick(cx);
    }
    let asked = watch.read()["terminal printer"];
    assert!(asked <= 5, "three seconds of printing out of sight asked for a few drawings, not for each: {asked}");

    zoom(cx, &scene, FRONT);
    let screen = cx.update(|cx| printer.read(cx).screen_text());
    let last = 300 * 4 - 1;
    assert!(is_on_screen(&screen, last), "the last line that the shell printed while it was out is on its screen: line {last} in {screen:?}");
    assert_eq!(standing(cx, &scene.workspace), only_of(&PANES), "and the four panes stand in front");

    let before = watch.read()["terminal printer"];
    for step in 0..50 {
        print(cx, &scene.workspace, PRINTER, &lines(step, 2));
        tick(cx);
    }
    assert!(watch.read()["terminal printer"] - before >= 40, "back in front it is told for each look again: {}", watch.read()["terminal printer"] - before);
    close_window(cx, &scene);
}

fn name_of(event: &TerminalEvent) -> &'static str {
    match event {
        TerminalEvent::Bell => "bell",
        TerminalEvent::Notice(_) => "notice",
        TerminalEvent::Asked => "asked",
        TerminalEvent::CommandDone { .. } => "command done",
        TerminalEvent::CommandEnded => "command ended",
        TerminalEvent::Title => "title",
        _ => "other",
    }
}

/// What the window and the pane heard of a build in the shell that a zoom leaves out: the window's banners, notices, mark and question, the events that the pane told, and the folder it ended in.
/// `away` is the person being in another program, for which the system is asked for banners.
fn what_was_heard_of_a_build(cx: &mut TestAppContext, told: bool, away: bool) -> (Heard, Vec<&'static str>, Option<std::path::PathBuf>) {
    let scene = four_panes(cx, told, Some(FRONT));
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx);
    crate::notify::pretend_active(Some(!away));
    let banners: Rc<RefCell<Vec<crate::notify::Note>>> = Rc::default();
    let events: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let (printer, _) = parts(cx, &scene.workspace, PRINTER);
    cx.update(|cx| {
        let sink = banners.clone();
        cx.subscribe(&scene.workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Notify(note) | WorkspaceEvent::Tone(note) = event {
                sink.borrow_mut().push(note.clone());
            }
        })
        .detach();
        let heard = events.clone();
        cx.subscribe(&printer, move |_, event: &TerminalEvent, _| heard.borrow_mut().push(name_of(event))).detach();
        printer.update(cx, |terminal, _| {
            // The end of a command is news at once, as the setting for it makes it for a command of any length.
            terminal.notify_commands = true;
            terminal.told_after = Some(Duration::ZERO);
        });
    });
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
    let mut step = 0;
    let mut flood = |cx: &mut TestAppContext, steps: u32| {
        for _ in 0..steps {
            print(cx, &scene.workspace, PRINTER, &lines(step, 40));
            tick(cx);
            step += 1;
        }
    };
    flood(cx, 100);
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::Notice(crate::osc::Notice { title: Some("Build".to_string()), body: "it is over".to_string() })]);
    flood(cx, 20);
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::Pty(alacritty_terminal::event::Event::Bell)]);
    flood(cx, 20);
    let task = crate::tsp::Event::TaskStart { id: "t1".to_string(), title: "Fix it".to_string() };
    let ask = crate::tsp::Event::Ask {
        id: "a1".to_string(),
        kind: crate::tsp::AskKind::Confirm,
        title: "Deploy now?".to_string(),
        body: None,
        options: Vec::new(),
        placeholder: None,
        other: false,
        multi: false,
    };
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::TspEvent { line: 0, event: task }, Incoming::TspEvent { line: 0, event: ask }]);
    flood(cx, 20);
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::CommandDone(crate::osc::Finished { exit: Some(1), started: Some(ms.saturating_sub(5_000)), ended: ms })]);
    flood(cx, 20);
    say_to(cx, &scene.workspace, PRINTER, vec![Incoming::Info { process: "zsh".to_string(), cwd: Some("/work/the-new-folder".to_string()), status: None, ports: Vec::new(), password: false }]);
    flood(cx, 100);
    let heard = cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        Heard {
            banners: banners.borrow().clone(),
            notices: ws.notices_list.list.newest_first().map(|notice| notice.words.clone()).collect(),
            marked: ws.panes[&PRINTER].attention,
            asked: ws.panes[&PRINTER].terminal.read(cx).ask.is_some(),
        }
    });
    // The zoom is put back: the pane is in front again, and what it heard stays as it was.
    zoom(cx, &scene, FRONT);
    let folder = cx.update(|cx| printer.read(cx).cwd.clone());
    close_window(cx, &scene);
    let events = events.borrow().clone();
    (heard, events, folder)
}

/// What a shell that a zoom leaves out says while it prints (a notice, a bell, a question, the end of a command, a new folder) reaches the window as it did before the window told the shell
/// that it is out of sight, and is still the pane's when the zoom is put back.
#[gpui_kit::test]
fn what_a_shell_that_a_zoom_leaves_out_says_while_it_prints_reaches_the_window_as_before(cx: &mut TestAppContext) {
    for away in [false, true] {
        let before = what_was_heard_of_a_build(cx, false, away);
        let after = what_was_heard_of_a_build(cx, true, away);
        eprintln!("undrawn_panes: the window heard (away: {away}) {after:?}");
        assert_eq!(before, after, "the window and the pane heard the same of what the shell said (away: {away})");
        for wanted in ["notice", "bell", "asked", "command done", "title"] {
            assert!(after.1.contains(&wanted), "the pane out of sight told {wanted} (away: {away}): {:?}", after.1);
        }
        assert_eq!(after.2, Some(std::path::PathBuf::from("/work/the-new-folder")), "the folder that the server said is the pane's when it comes back (away: {away})");
    }
}

/// The Board is a panel over every pane of the tab in front, which are drawn under it and looked at by nobody: while it is open they stand out of sight, from the frame that draws it, and ask the
/// window to draw about once a second for what they print; once it is gone, however it goes, the frame that finds it gone tells them that they stand in front, and what they printed is on their
/// screens. `Ended` is how a button of a card sends it away when the tab of the card is the one in front: no change of tab, and so no change of focus, comes with it.
#[gpui_kit::test]
fn the_panes_under_the_board_stand_out_of_sight_until_it_is_gone_however_it_goes(cx: &mut TestAppContext) {
    let scene = four_in_a_tab(cx, true);
    let _clock = crate::widgets::step_clock_in_test();
    let _surroundings = Surroundings::set(cx);
    let (printer, _) = parts(cx, &scene.workspace, PRINTER);
    let open = |cx: &mut TestAppContext| cx.update(|cx| scene.workspace.read(cx).overview.is_some());
    let mut step = 0;
    for how_it_goes in ["closed", "ended"] {
        do_in_window(cx, &scene, |ws, window, cx| ws.open_overview(window, cx));
        assert!(open(cx), "the Board is open over the tab ({how_it_goes})");
        assert_eq!(standing(cx, &scene.workspace), only_of(&[]), "the frame that draws the Board tells every pane that it is out of sight ({how_it_goes})");

        let watch = Watch::of(cx, &scene.workspace);
        for _ in 0..300 {
            print(cx, &scene.workspace, PRINTER, &lines(step, 4));
            print(cx, &scene.workspace, FRONT, &lines(step, 4));
            tick(cx);
            step += 1;
        }
        let asked = watch.read();
        assert!(
            asked["terminal printer"] <= 5 && asked["terminal front"] <= 5,
            "three seconds of printing under the Board asked for a few drawings, not for each look ({how_it_goes}): {asked:?}"
        );

        if how_it_goes == "closed" {
            do_in_window(cx, &scene, |ws, window, cx| ws.close_overview(window, cx));
        } else {
            do_in_window(cx, &scene, |ws, _, _| ws.end_overview());
        }
        assert!(!open(cx), "the Board is gone ({how_it_goes})");
        assert_eq!(standing(cx, &scene.workspace), only_of(&PANES), "the four panes stand in front once the Board is gone ({how_it_goes})");
        let screen = cx.update(|cx| printer.read(cx).screen_text());
        let last = step * 4 - 1;
        assert!(is_on_screen(&screen, last), "the last line that the shell printed under the Board is on its screen ({how_it_goes}): line {last} in {screen:?}");
    }
    close_window(cx, &scene);
}
