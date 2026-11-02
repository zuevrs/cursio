//! The card of a tab whose programs all ended, in the Grid (b506). Its picture used to be drawn as the screen of a program that goes on: the last
//! thing the shell printed, bright, with nothing to say that nothing writes to it. Now the picture is veiled, the card says what became of the
//! program in the words of the pane's own head (`Exited with code 1`, `Cursio's background server went away`), a shell that can be started
//! again has one `Restart` button on the card, and the close button of such a card is not hidden until the pointer comes. A tab where one pane
//! still runs is as it was. GPUI's test window; no program runs (the panes are stand-ins whose ends are set by hand).

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click_at, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What became of the program of a pane: its exit code, and whether the server that held it went away.
type End = (Option<i32>, bool);

/// A window with a tab for each list of panes in `tabs` and the Grid open over them, drawn. `ends` is what became of the program of some of the
/// panes before the first frame; the others run.
fn opened(cx: &mut TestAppContext, tabs: &[&[PaneId]], ends: &[(PaneId, End)]) -> Opened {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|panes| panes.to_vec()).collect();
    let ends = ends.to_vec();
    let opened = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in tabs.iter().enumerate() {
            tab_of(&mut ws, panes, &format!("tab{n}"), window, cx);
        }
        for (id, (exited, lost)) in &ends {
            ws.panes[id].terminal.update(cx, |terminal, _| {
                terminal.exited = *exited;
                terminal.lost = *lost;
            });
        }
        ws.active = 0;
        ws.open_overview_in(ViewMode::Grid, window, cx);
        ws
    });
    settle(cx, opened.1);
    opened
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }
}

/// What the overview says of itself.
fn described(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> String {
    workspace.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The lines that say what became of a tab (`ended: WORDS (restart: yes|no)`), each with the number of the card above it.
fn ended_lines(said: &str) -> Vec<(usize, String)> {
    let mut card = None;
    let mut found = Vec::new();
    for line in said.lines() {
        if let Some((_, rest)) = line.split_once(" card ") {
            card = rest.split(':').next().and_then(|number| number.trim().parse::<usize>().ok());
        } else if let Some(words) = line.trim_start().strip_prefix("ended: ") {
            found.push((card.expect("a card line comes before it"), words.to_string()));
        }
    }
    found
}

/// What the pane `id` says in its note, if it says anything.
fn note_of(cx: &mut TestAppContext, (_, _, workspace): &Opened, id: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes[&id].note.as_ref().map(|note| note.text.clone()))
}

fn is_open(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> bool {
    cx.update(|cx| workspace.read(cx).overview.is_some())
}

#[gpui_kit::test]
fn a_card_says_what_became_of_a_tab_whose_program_ended_and_says_nothing_of_one_that_runs(cx: &mut TestAppContext) {
    let opened = opened(cx, &[&[1], &[2], &[3]], &[(2, (Some(1), false)), (3, (None, true))]);
    let said = described(cx, &opened);
    assert_eq!(
        ended_lines(&said),
        vec![(1, "Exited with code 1 (restart: yes)".to_string()), (2, "Cursio's background server went away (restart: no)".to_string())],
        "the tab that runs says nothing, a shell that exited can be restarted, a server that went away cannot: {said}"
    );
}

#[gpui_kit::test]
fn a_tab_is_ended_only_when_every_one_of_its_panes_is(cx: &mut TestAppContext) {
    let opened = opened(cx, &[&[1], &[2, 4]], &[(2, (Some(3), false))]);
    assert_eq!(ended_lines(&described(cx, &opened)), vec![], "pane 4 of the second tab still runs: the tab did not end");
    opened.2.update(cx, |ws, cx| ws.panes[&4].terminal.update(cx, |terminal, _| terminal.exited = Some(3)));
    settle(cx, opened.1);
    assert_eq!(
        ended_lines(&described(cx, &opened)),
        vec![(1, "Exited with code 3 (restart: yes)".to_string())],
        "both panes ended, with the same code: the tab says it once"
    );
}

#[gpui_kit::test]
fn the_picture_of_an_ended_pane_is_veiled_and_that_of_one_that_runs_is_not(cx: &mut TestAppContext) {
    let opened = opened(cx, &[&[1], &[2], &[3]], &[(2, (Some(0), false)), (3, (None, true))]);
    let flags: Vec<Vec<bool>> = opened.2.update(cx, |ws, cx| {
        let picture = Rect::new(0.0, 0.0, 240.0, 150.0);
        ws.tabs.iter().map(|tab| ws.tab_arts(tab, picture, cx).iter().map(|art| art.ended).collect()).collect()
    });
    assert_eq!(flags, vec![vec![false], vec![true], vec![true]], "the pane that exited and the one whose server went away are veiled");
}

#[gpui_kit::test]
fn a_press_on_restart_asks_for_the_shell_of_that_card_and_does_not_open_the_tab(cx: &mut TestAppContext) {
    let opened = opened(cx, &[&[1], &[2]], &[(2, (Some(1), false))]);
    let (_, handle, workspace) = &opened;
    assert!(spots(cx, *handle, "overview-restart-").contains_key("overview-restart-1"), "the card of the tab that ended has the button");
    assert!(!spots(cx, *handle, "overview-restart-").contains_key("overview-restart-0"), "and the card of the tab that runs has none");
    let (x, y) = crate::probe::centre("overview-restart-1").expect("the button was drawn");
    // The server is made to say no after the frame was drawn, and the press is made on the frame that was drawn, so that what the press reaches is
    // told in the note of the pane in front of the window: it is the restart of pane 2 that is asked for (the refusal is the one a server that does
    // not read `restart` gives), and it is asked for by this press and not by the press that would open the tab.
    workspace.update(cx, |ws, _| ws.session.set_reads_for_test(&["float"]));
    click_at(cx, *handle, x, y);
    assert_eq!(
        note_of(cx, &opened, 1).as_deref(),
        Some(crate::workspace::restart::OLDER_SERVER.says),
        "the press reached the restart of the shell: its refusal is said in the pane in front, which is that of the first tab, for the overview is still over it"
    );
    assert!(is_open(cx, &opened), "and it did not open the tab: the overview is still there");
    assert_eq!(cx.update(|cx| workspace.read(cx).active), 0, "the first tab is still the one in front");
}

#[gpui_kit::test]
fn every_card_has_its_close_button_and_the_tab_that_ended_is_the_one_that_shows_it(cx: &mut TestAppContext) {
    let opened = opened(cx, &[&[1], &[2], &[3]], &[(2, (Some(1), false))]);
    let seen = spots(cx, opened.1, "overview-close-");
    assert_eq!(seen.keys().cloned().collect::<Vec<_>>(), ["overview-close-0", "overview-close-1", "overview-close-2"], "each card has its button");
    let ended = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (0..3).map(|ix| ws.ended_of(&ws.tabs[ix], cx).is_some()).collect::<Vec<_>>()
    });
    assert_eq!(ended, [false, true, false], "which card the button of is shown for (`close_opacity`)");
}

#[test]
fn the_close_button_is_seen_on_the_picked_card_and_on_a_card_that_ended_and_on_no_other() {
    assert_eq!(close_opacity(false, false), 0.0);
    assert_eq!(close_opacity(true, false), 0.7);
    assert_eq!(close_opacity(false, true), 0.7, "the way out of a tab that ended is not hidden until the pointer comes");
    assert_eq!(close_opacity(true, true), 0.7);
}

#[gpui_kit::test]
fn restart_is_not_offered_for_an_agent_and_the_card_still_says_what_happened(cx: &mut TestAppContext) {
    let opened = opened(cx, &[&[1], &[2]], &[(2, (Some(1), false))]);
    // An agent's program was in the pane: it is not a shell, and a press would only be refused (`restart_not_now`).
    opened.2.update(cx, |ws, cx| ws.panes[&2].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string())));
    settle(cx, opened.1);
    assert_eq!(ended_lines(&described(cx, &opened)), vec![(1, "Exited with code 1 (restart: no)".to_string())]);
    assert!(!spots(cx, opened.1, "overview-restart-").contains_key("overview-restart-1"), "no button where a press would be refused");
}

/// Where the words and the button of an ended card stand: inside the picture's part of the card (over the title row's line, inside its sides),
/// the button under the words and neither on the other, at the least card that the Grid lets be (one column in a window just wide enough for
/// it, where the longest words do not fit on a line and wrap) and in a wide window.
#[gpui_kit::test]
fn the_words_and_the_button_stand_in_the_picture_of_their_card_at_the_least_card_and_in_a_wide_window(cx: &mut TestAppContext) {
    // Card 1 is a shell that exited with a code (words and a Restart button); card 2 is a server that went away (the longest words, no button).
    let opened = opened(cx, &[&[1], &[2], &[3]], &[(2, (Some(1), false)), (3, (None, true))]);
    for width in [2.0 * PANEL_PAD + CARD_MIN, 1100.0] {
        cx.update_window(opened.1, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(900.0)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        settle(cx, opened.1);
        let boxes = spots(cx, opened.1, "overview-");
        let at = |name: String| -> [f32; 4] {
            *boxes.get(&name).unwrap_or_else(|| panic!("{width}: {name} is not drawn; what is: {:?}", boxes.keys().collect::<Vec<_>>()))
        };
        for (ix, restart) in [(1, true), (2, false)] {
            let [card_x, card_y, card_w, card_h] = at(format!("overview-card-{ix}"));
            // The window has the width that was asked for, or what is measured here is not the card that is meant.
            if width < 400.0 {
                assert!(card_w <= CARD_MIN + 0.5, "{width}: card {ix} is the least card, and is {card_w} wide");
            } else {
                assert!(card_w > CARD_MIN + 20.0, "{width}: card {ix} has room to grow, and is {card_w} wide");
            }
            let picture_bottom = card_y + card_h - TITLE_HEIGHT;
            let [x, y, w, h] = at(format!("overview-ended-{ix}"));
            assert!(x >= card_x - 0.5 && x + w <= card_x + card_w + 0.5, "{width}: the words of card {ix} (from {x}, {w} wide) are in the card (from {card_x}, {card_w} wide)");
            assert!(y >= card_y - 0.5 && y + h <= picture_bottom + 0.5, "{width}: the words of card {ix} (from {y}, {h} tall) are in its picture, which ends at {picture_bottom}");
            let button = boxes.get(&format!("overview-restart-{ix}")).copied();
            assert_eq!(button.is_some(), restart, "{width}: card {ix} has a Restart button only where a press can start the shell");
            if let Some([bx, by, bw, bh]) = button {
                assert!(bx >= card_x - 0.5 && bx + bw <= card_x + card_w + 0.5, "{width}: the button of card {ix} is in the card");
                assert!(by >= y + h - 0.5 && by + bh <= picture_bottom + 0.5, "{width}: the button of card {ix} (from {by}, {bh} tall) is under the words (which end at {}) and in the picture (which ends at {picture_bottom})", y + h);
            }
        }
    }
}
