//! The card of the update from the window on Windows (`update_window.rs`, build238 item 6), in the three states that a person sees: the file is coming, the new build is ready and speaks the
//! language of the panes that run, and the new build is ready and speaks another, so that the card asks first. Each is drawn in a window 520 and in one 720 points wide on GPUI's test platform:
//! where the card stands, which buttons it has and that they are inside it, what it says under its name, and the word that a script reads of it. The window is one that runs from the folders of
//! an install: its notice is given folders of the test's own (there is nothing in them), and the steps are given as they stand, so nothing here fetches, opens or starts a program, and no file of
//! the person who runs the tests is read or written. No picture of a window of Windows is taken by this: it holds the boxes of the window of the test platform.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::click;
use super::update_card_tests::{boxes, drawn, near};
use super::update_window::{Choice, Inside, LAUNCHER_NOTE, Phase};
use super::*;
use crate::design;
use crate::update_check::{self, Record};
use crate::win_install::Install;
use crate::win_install::says::Language;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

const REPO: &str = "cursio-dev/cursio";
const INSTALLED: &str = "0.1.0-alpha.1";
const NEWEST: &str = "0.1.0-alpha.2";

/// The language of a build that is not the one of the panes that run.
fn another() -> Phase {
    Phase::Ready(Language::Another { theirs: 99 })
}

/// A window `width` points wide that runs from the folders of an install and has been told that `NEWEST` is out, with its card up and the update from the window at `phase`. The folders and the
/// file of the notice are the test's own, in a folder that is new and empty.
fn open(cx: &mut TestAppContext, width: f32, name: &str, phase: Phase) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let dir = crate::testkit::scratch::fresh(&format!("update-window-{name}"));
    let (file, root) = (dir.join("update.json"), dir.join("Cursio"));
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[1], "agent", window, cx);
                ws.update.installed = INSTALLED.to_string();
                ws.update.repo = Some(REPO.to_string());
                ws.update.path = file;
                ws.update.install = Some(Install::at(root));
                ws.update.learn(Record { answered: update_check::now(), newest: NEWEST.to_string(), ..Record::default() });
                ws.update.inside = Some(Inside::new(NEWEST, phase));
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// What a window shows of the card, and what the window says of it in words.
struct Seen {
    boxes: BTreeMap<String, [f32; 4]>,
    choice: Option<Choice>,
    detail: String,
    note: Option<&'static str>,
    said: String,
}

/// Opens a window `width` points wide with the update at `phase` and reads what it shows; the window is closed to the next test when this returns.
fn look(cx: &mut TestAppContext, width: f32, name: &str, phase: Phase) -> Seen {
    let (_guard, handle, workspace) = open(cx, width, name, phase);
    let all = boxes(cx, handle);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let card = ws.update.card.clone();
        Seen {
            boxes: all,
            choice: card.first().and_then(|row| ws.update_choice(row)),
            detail: ws.update_card_detail(&card),
            note: ws.update_inside_note(&card),
            said: ws.describe(cx),
        }
    })
}

/// Whether `part` lies whole inside `card`.
fn inside(part: [f32; 4], card: [f32; 4]) -> bool {
    part[0] >= card[0] - 0.5 && part[1] >= card[1] - 0.5 && part[0] + part[2] <= card[0] + card[2] + 0.5 && part[1] + part[3] <= card[1] + card[3] + 0.5
}

/// Where the panes keep running the card says what that costs a Thread that is open, in the sentence that already tells that they stay: an update does not touch the programs that
/// the server holds, and the engine of a Thread is one of them. Where the panes end instead, their engines end with them and the card does not say it.
#[test]
fn the_card_that_leaves_the_panes_running_says_that_an_open_thread_keeps_its_old_engine() {
    assert_eq!(
        Phase::Ready(Language::Same).sentence(),
        "Downloaded and checked. Restart to update opens the new build and closes this window; your panes and agents keep running. A Thread that is open keeps its old engine until you start a new one."
    );
    assert!(!another().sentence().contains("engine"), "the panes end with the update, and their engines with them: {}", another().sentence());
}

#[gpui_kit::test]
fn the_card_of_the_update_from_the_window_says_downloading_ready_and_another_language_with_its_buttons_inside_it_at_520_and_720_points(cx: &mut TestAppContext) {
    let states = [
        ("downloading", Phase::File, Choice::Nothing),
        ("ready", Phase::Ready(Language::Same), Choice::Restart),
        ("another", another(), Choice::EndPanes),
    ];
    let mut heights = Vec::new();
    for (name, phase, choice) in states {
        let mut both = Vec::new();
        for width in [520.0_f32, 720.0] {
            let at = format!("{name} at {width}");
            let seen = look(cx, width, &format!("{name}-{width}"), phase.clone());
            let all = &seen.boxes;

            // The card stands under the bar at the right, 320 wide, whole inside the window, and the mark that stays is in the bar.
            let card = all["update-card"];
            // MENDED to the new fact (`pack_strip_rex_numbers_1121`, rule 8): the bar that holds the strip is the strip's own row (`strip_row()`, 46 in the comfortable look), not the 44 of every place.
            assert!(near(card[1], strip_row() + design::SM), "{at}: under the bar: {card:?}");
            assert!(near(card[0] + card[2], width - INSET), "{at}: at the right: {card:?}");
            assert!(near(card[2], 320.0), "{at}: the width of the sheet: {card:?}");
            assert!(card[0] >= 0.0 && card[1] + card[3] <= 700.0, "{at}: whole inside the window: {card:?}");
            assert!(drawn(all, "update-mark"), "{at}: the mark is there");
            both.push(card[3]);

            // What it says is what the step says, and what it offers is what the step allows: nothing to press while the file comes, `Restart to update` where the panes can stay, and where they
            // cannot, `Not now` before `Update and end the panes`.
            assert_eq!(seen.choice, Some(choice), "{at}");
            assert!(seen.detail.contains(&phase.sentence()), "{at}: {}", seen.detail);
            assert_eq!(seen.note, matches!(phase, Phase::Ready(_)).then_some(LAUNCHER_NOTE), "{at}: the launcher is spoken of once the new build is there, and not before");
            let line = format!("update: Cursio {INSTALLED} -> {NEWEST} [{}] (card up)\n", phase.word());
            assert!(seen.said.contains(&line), "{at}: {}", seen.said);

            // Its buttons stand at its bottom right, the main one last, and inside it: in one row, and for the two that ask about the panes (`Not now` and `Update and end the panes`, which
            // came to 307 points in a row for the 288 that the card has inside) the first over the second, their right edges together.
            let later = all["update-card-later"];
            assert!(inside(later, card), "{at}: the first button is inside the card: {later:?} {card:?}");
            if choice.label().is_none() {
                assert!(!drawn(all, "update-card-update"), "{at}: nothing to press while a step goes on");
            } else {
                let update = all["update-card-update"];
                assert!(inside(update, card), "{at}: the second button is inside the card: {update:?} {card:?}");
                if choice == Choice::EndPanes {
                    assert!(near(later[0] + later[2], update[0] + update[2]) && later[1] + later[3] < update[1], "{at}: the first button over the second, at the right: {later:?} {update:?}");
                } else {
                    assert!(near(later[1], update[1]) && later[0] + later[2] < update[0], "{at}: the first button, then the second: {later:?} {update:?}");
                }
            }
        }
        // It is the same card at both widths: 320 wide, with its words wrapped alike.
        assert!(near(both[0], both[1]), "{name}: the card is as tall at 520 as at 720: {both:?}");
        heights.push(both[0]);
    }
    // A card with a sentence and the note under it is taller than one with a line, and the sentence that asks is not shorter than the one that tells.
    assert!(heights[1] > heights[0] && heights[2] >= heights[1] - 0.5, "the heights of the three: {heights:?}");

    // Where the language is another, `Update and end the panes` is a press that ends things: it first finds out whether the new build can be started, and where it cannot (here there is no
    // build in the folders, and no small program), the card says that the update stopped, nothing is ended and nothing is started. (One window at a time: each is let go of before the next.)
    {
        let (_guard, handle, workspace) = open(cx, 720.0, "press", another());
        assert!(drawn(&boxes(cx, handle), "update-card"));
        click(cx, handle, "", "update-card-update");
        let all = boxes(cx, handle);
        let (phase, said, panes) = cx.update(|cx| {
            let ws = workspace.read(cx);
            (ws.update.inside.as_ref().map(|inside| inside.phase.clone()), ws.describe(cx), ws.panes.contains_key(&1))
        });
        assert!(matches!(phase, Some(Phase::Failed(_))), "the update stopped, and said why: {phase:?}");
        assert!(said.contains("[update stopped] (card up)\n") && panes, "nothing was ended: {said}");
        assert!(drawn(&all, "update-card-update") && drawn(&all, "update-mark"), "the card is back with Update: {:?}", all.keys().collect::<Vec<_>>());
    }

    // `Not now` is what puts a card away that asked about the panes: the update stays where it was, and the mark, which says so, stays.
    let (_guard, handle, workspace) = open(cx, 720.0, "not-now", another());
    assert!(drawn(&boxes(cx, handle), "update-card"));
    click(cx, handle, "", "update-card-later");
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card") && drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
    let (phase, said) = cx.update(|cx| (workspace.read(cx).update.inside.as_ref().map(|inside| inside.phase.clone()), workspace.read(cx).describe(cx)));
    assert_eq!(phase, Some(another()), "Not now leaves the update as it was");
    assert!(said.contains("[ready, panes must end] (mark only)\n"), "{said}");
}
