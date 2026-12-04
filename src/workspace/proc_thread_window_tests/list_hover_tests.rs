//! The pointer on the first row of the list at the side, in the window a person has: the tabs in a list at the left, its head (the clock of Sessions, the button that puts the list away) put away until the
//! pointer comes to the top of the window (`chrome_when_list_away = hover`), and a Thread in the row that runs one program. The row lights (its close button comes) and, after the rest of half a
//! second, the card of its tab opens beside it. A pointer that comes to the first row comes to the top of the window too, and what it brings there must not take the row from under it.

use super::*;
use crate::config::{ChromeWhenListAway, TabsLayout};
use crate::testkit::config::OwnWindow;
use crate::notify::pretend_active;
use crate::workspace::popover_kit::spots;
use crate::workspace::sidebar_hide_tests::{Scene, draw, open_with, pass, point_at, settle};
use std::collections::BTreeMap;

/// What the window is told runs in the Thread: the one program of a dev server (the words of `Workspace::seed_procs`).
const PROGRAM: &str = "npm run dev | 13M | /work/web";

/// A window that is not in front, as one is that a script has not said `active yes` of, and as a person's is while another program has the keyboard.
struct Behind;

impl Behind {
    fn now() -> Behind {
        pretend_active(Some(false));
        Behind
    }
}

impl Drop for Behind {
    fn drop(&mut self) {
        pretend_active(None);
    }
}

/// The window of a person's own, 900 by 520 points, with one tab whose pane shows a Thread, and the Thread's engine tells of one program.
fn the_window(cx: &mut TestAppContext) -> Scene {
    let scene = open_with(cx, 900.0, 1, |config| {
        config.tabs = TabsLayout::Vertical;
        config.chrome_when_list_away = Some(ChromeWhenListAway::Hover);
    });
    let (_, handle, workspace) = &scene;
    cx.update(|cx| {
        let pane = workspace.read(cx).tabs[0].focused;
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        // What a program that began a conversation would have told. What a Thread has written is kept under its session and its folder (and by the whole
        // test process), so these are this test's own.
        let hello = crate::chat::Event::Hello {
            who: "omp".into(),
            cwd: "/w/list-hover-first-row".into(),
            ready: true,
            session: Some("list-hover-first-row-test".into()),
        };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    let told = cx.update(|cx| workspace.update(cx, |ws, cx| ws.seed_procs(PROGRAM, cx)));
    assert_eq!(told, Ok(1), "the window takes the one program");
    cx.update_window(*handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(900.0), gpui_kit::px(520.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, *handle);
    scene
}

/// What the pointer found: the row where the last frame before the move had it (what a script that points at a control by its name aims at), and what the frames
/// drew after the pointer had rested on it for as long as the card waits.
struct Rested {
    before: [f32; 4],
    seen: BTreeMap<String, [f32; 4]>,
}

impl Rested {
    /// The row lit: its close button is drawn.
    fn lit(&self) -> bool {
        self.seen.contains_key("side-close-0")
    }

    /// The card of its tab is up.
    fn has_the_card(&self) -> bool {
        self.seen.contains_key("tab-card-procs-0")
    }

    /// What was drawn of the list and of the card, for a message that says what was there.
    fn report(&self) -> String {
        let near: Vec<String> = self
            .seen
            .iter()
            .filter(|(name, _)| name.starts_with("side-") || name.starts_with("tab-card") || name.starts_with("sessions-") || name.starts_with("strip-") || name.starts_with("new-tab"))
            .map(|(name, at)| format!("{name} {at:?}"))
            .collect();
        format!("the row stood at {:?} before the pointer came and at {:?} after; drawn:\n{}", self.before, self.seen.get("side-tab-0"), near.join("\n"))
    }
}

/// The pointer comes to the middle of the first row ONCE (what the step `ctlhover` of a script does) and rests there.
fn rest_on_the_first_row(cx: &mut TestAppContext, in_front: bool) -> Rested {
    let _own = OwnWindow::now();
    let _behind = (!in_front).then(Behind::now);
    let (_held, handle, _workspace) = the_window(cx);
    spots(cx, handle, "side-tab-");
    let (x, y) = crate::probe::centre("side-tab-0").unwrap_or_else(|| panic!("the first row is not drawn; seen:\n{}", crate::probe::all()));
    let before = spots(cx, handle, "side-tab-")["side-tab-0"];
    point_at(cx, handle, x, y);
    pass(cx, handle, 600);
    let seen = spots(cx, handle, "");
    Rested { before, seen }
}

#[gpui_kit::test]
fn a_pointer_that_comes_to_the_first_row_of_the_list_lights_it_and_brings_the_card_of_its_tab(cx: &mut TestAppContext) {
    let rested = rest_on_the_first_row(cx, true);
    assert!(rested.lit(), "the row is lit under the pointer: {}", rested.report());
    assert!(rested.has_the_card(), "and its card opens after the rest: {}", rested.report());
}

#[gpui_kit::test]
fn the_same_in_a_window_that_is_not_in_front(cx: &mut TestAppContext) {
    let rested = rest_on_the_first_row(cx, false);
    assert!(rested.lit(), "the row is lit under the pointer: {}", rested.report());
    assert!(rested.has_the_card(), "and its card opens after the rest: {}", rested.report());
}
