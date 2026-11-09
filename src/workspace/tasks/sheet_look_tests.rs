//! The sheet of a new task and the question of an archive are cards of the calm way (`design::card`), and what they draw is read here: the
//! corner and the one ring are the frame's own, the padding is a sheet's (16, all round), the name is the head of every card (14 over 20,
//! medium), and the card's actions are ONE foot at the right end of their row, the main one last. The boxes are read exact, in the dark
//! scheme and in the light one. Where the sheet opens and what it holds are `stay_tests`; its words are `archive_button_tests`; and that
//! it still fits at 560 x 360 is `newtask_tight_gui.sh` and the last test here.

use super::*;
use crate::design::card as anatomy;
use crate::design::{SHADOW_SHEET, Tone, edge, edge_ring};
use crate::theme::{Appearance, schemes};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AbsoluteLength, AnyWindowHandle, Bounds, DefiniteLength, Div, StyleRefinement, TestAppContext, WindowBounds, WindowOptions, point, size};
use std::process::Command;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a part was told, to read it back.
fn style_of(mut part: Div) -> StyleRefinement {
    part.style().clone()
}

fn points(value: f32) -> Option<AbsoluteLength> {
    Some(px(value).into())
}

fn line(value: f32) -> Option<DefiniteLength> {
    Some(px(value).into())
}

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

/// The side padding of `widgets::button`: a probe name on a button marks what is inside it, so the box a button is seen in is its named
/// box and this much more at each side.
const BUTTON_PX: f32 = 14.0;

/// The box a button is seen in, from the box it is named by.
fn outer((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    (x - BUTTON_PX, y, w + 2.0 * BUTTON_PX, h)
}

/// A folder of its own in the temp folder with a repository in it that has a commit, so that the sheet offers a worktree and has its
/// whole row: the agent, the choice, and Start.
fn repo(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(format!("cursio-sheet-look-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    for args in [&["init", "-q"][..], &["commit", "-q", "--allow-empty", "-m", "start"][..]] {
        // An identity and no signing of its own: a person's global settings may sign every commit with a key that is not there (b988).
        let done = Command::new("git")
            .args(["-c", "user.name=cursio", "-c", "user.email=cursio@example.invalid", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("git runs");
        assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    }
    dir
}

/// A folder of its own in the temp folder with no git in it: the sheet is for the folder itself, and its row is the agent and Start.
fn folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(format!("cursio-sheet-look-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// A window of `(width, height)` points with one tab, `work`, in the scheme `appearance`, in which nothing is a project yet.
fn scene(cx: &mut TestAppContext, window: (f32, f32), appearance: Appearance) -> Scene {
    let guard = crate::probe::lock_window();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(gpui_kit::px(0.0), gpui_kit::px(0.0)), size(gpui_kit::px(window.0), gpui_kit::px(window.1))))),
        ..Default::default()
    };
    let (handle, workspace) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.theme = Theme::new(appearance);
                // The scan of the window must not read the folders of the Mac the test runs on, nor what it remembers of its projects.
                ws.config.project_roots = vec![std::env::temp_dir().join("cursio-sheet-look-no-such-folder").display().to_string()];
                ws.projects.recents = projects::Recents::new(&[]);
                tab_of(&mut ws, &[40], "work", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, workspace)
}

/// The card has come to rest: what mounts is a moment of the wall clock, and what is measured is where it comes to.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// New Task is asked for in `dir`, git looks, and the card is drawn at rest. The Mac the test runs on may have no agent, and the card
/// then says so in a line of words: it has one, so that the row is the row of a person who has.
fn open_sheet(cx: &mut TestAppContext, scene: &Scene, dir: &Path) {
    let (_, handle, workspace) = scene;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&40].terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.to_path_buf()));
                ws.open_new_task(window, cx);
                if let Some(Dialog::New(form)) = ws.task.as_mut() {
                    form.agents = vec![crate::agents::Agent { name: "Claude Code".to_string(), command: "claude".to_string(), listed: true, twin: None }];
                    form.agent = Some(0);
                }
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    settle(cx, *handle);
}

#[test]
fn the_panel_of_the_sheet_is_the_frame_of_a_floating_card_with_a_padding_of_16_and_12_between_its_parts_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let style = style_of(sheet::panel(&theme));
        let corner = &style.corner_radii;
        assert_eq!(
            [corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left],
            [points(anatomy::CORNER); 4],
            "{}: the corner of a card that stands alone, in all four",
            scheme.name
        );
        // Mended by `halo_and_line`: a sheet keeps the far shadow of `SHADOW_SHEET`, which what else floats no longer casts (the tight one of `SHADOW_POP`).
        let mut wanted = SHADOW_SHEET.of(&theme);
        wanted.push(edge_ring(edge(&theme, Tone::Floating)));
        assert_eq!(style.box_shadow, Some(wanted), "{}: what a sheet casts and the one ring, and no shadow of its own", scheme.name);
        let border = &style.border_widths;
        assert!(border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(), "{}: no border", scheme.name);
        let padding = &style.padding;
        assert_eq!(
            [padding.top, padding.right, padding.bottom, padding.left],
            [line(anatomy::SHEET_PAD); 4],
            "{}: the padding of a sheet, 16, all round (it was `controls::LG`, which a restyle of the controls would have moved)",
            scheme.name
        );
        assert_eq!(style.gap.height, line(controls::MD), "{}: and 12 between its parts", scheme.name);
    }
    // A sheet's padding is the second step of the ladder after the card's, which is why it may not be the card's.
    assert_eq!((anatomy::SHEET_PAD, anatomy::PAD), (16.0, 12.0));
}

#[gpui_kit::test]
fn the_sheet_has_a_padding_of_16_a_head_of_14_medium_and_one_foot_at_the_right_end_of_its_row_in_both_schemes(cx: &mut TestAppContext) {
    let dir = repo("sheet");
    for appearance in [Appearance::Dark, Appearance::Light] {
        let scene = scene(cx, (1280.0, 900.0), appearance);
        open_sheet(cx, &scene, &dir);
        let boxes = spots(cx, scene.1, "task-");
        let at = format!("{appearance:?}");
        let (sheet, title, close) = (exact("task-sheet"), exact("task-title"), exact("task-close"));
        let (prompt, foot, start) = (exact("task-prompt"), exact("task-foot"), exact("task-create"));
        let pad = anatomy::SHEET_PAD;
        assert!(near(sheet.2, TASK_WIDTH), "{at}: the sheet is {TASK_WIDTH} wide: {sheet:?}");

        // The head: the name is the head of a card (14 over 20) one padding in from the left, and shares its middle with the cross, which
        // is the tallest of the head and stands one padding from the top and from the right.
        assert!(near(title.0, sheet.0 + pad), "{at}: the name is a padding from the left: {title:?} in {sheet:?}");
        assert!(near(title.3, anatomy::HEAD_LINE), "{at}: the name stands on a line of {}, as the head of a card does (the 15-point one was 24): {title:?}", anatomy::HEAD_LINE);
        assert!(near(close.1, sheet.1 + pad), "{at}: the cross is a padding from the top: {close:?} in {sheet:?}");
        assert!(near(close.0 + close.2, sheet.0 + sheet.2 - pad), "{at}: and from the right: {close:?} in {sheet:?}");
        assert!(near(title.1 + title.3 / 2.0, close.1 + close.3 / 2.0), "{at}: the name and the cross share their middle: {title:?} {close:?}");

        // The body: the prompt has the sheet's width less its padding at both sides.
        assert!(near(prompt.0, sheet.0 + pad) && near(prompt.0 + prompt.2, sheet.0 + sheet.2 - pad), "{at}: the prompt is a padding from each side: {prompt:?} in {sheet:?}");
        let details = exact("task-details");
        assert!(near(details.1 + details.3, sheet.1 + sheet.3 - pad), "{at}: Details, the last of the sheet, is a padding from its foot: {details:?} in {sheet:?}");

        // The foot: Start alone, at the right end of the row of what is chosen, which it shares the middle of, and a padding from the right.
        let choice = exact("task-copy");
        assert!(near(foot.0 + foot.2, prompt.0 + prompt.2), "{at}: the foot ends where the prompt does, a padding from the right: {foot:?} {prompt:?}");
        assert!(near(outer(start).0, foot.0) && near(outer(start).2, foot.2), "{at}: Start is the whole of the foot: {start:?} in {foot:?}");
        assert!(near(foot.1 + foot.3 / 2.0, choice.1 + choice.3 / 2.0), "{at}: the foot and the choice share the middle of their row: {foot:?} {choice:?}");
        assert!(foot.0 > choice.0 + choice.2, "{at}: the choice is at the left of the row, and the foot at its right end");
        assert!(boxes.contains_key("task-create") && boxes.contains_key("task-prompt"), "{at}: the card was not opened whole");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn while_the_worktree_is_made_the_one_foot_keeps_its_place_with_what_is_done_and_cancel_in_it_the_last_at_the_right(cx: &mut TestAppContext) {
    // A folder with no git, so that the row is the agent and the foot: with the choice too the words of the test platform's text are
    // wider than a real font's and the busy row of 580 points does not fit 608 (`newtask_gui.sh` and `newtask_tight_gui.sh` read that).
    let dir = folder("busy");
    for appearance in [Appearance::Dark, Appearance::Light] {
        let scene = scene(cx, (1280.0, 900.0), appearance);
        open_sheet(cx, &scene, &dir);
        let before = {
            let _ = spots(cx, scene.1, "task-");
            (exact("task-foot"), exact("task-agent"))
        };
        let (handle, workspace) = (scene.1, &scene.2);
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    if let Some(Dialog::New(form)) = ws.task.as_mut() {
                        form.making = Some(MAKING.to_string());
                        form.step = Step::Git;
                    }
                    cx.notify();
                })
            })
            .expect("the window is open");
        cx.run_until_parked();
        settle(cx, handle);
        let _ = spots(cx, handle, "task-");
        let at = format!("{appearance:?}");
        let (foot, making, cancel, prompt, agent) = (exact("task-foot"), exact("task-making"), exact("task-cancel"), exact("task-prompt"), exact("task-agent"));
        assert!(near(foot.0 + foot.2, prompt.0 + prompt.2), "{at}: the foot is still at the right end of the row: {foot:?} {prompt:?}");
        assert!(near(outer(cancel).0 + outer(cancel).2, foot.0 + foot.2), "{at}: Cancel is last, at the right of the foot: {cancel:?} in {foot:?}");
        // What is being done is a plain box that is named as it is seen; the button is named inside its padding.
        assert!(near(making.0 + making.2 + anatomy::GAP, outer(cancel).0), "{at}: what is being done is one gap before it: {making:?} {cancel:?}");
        assert!(near(making.0, foot.0), "{at}: and it is the first of the foot: {making:?} in {foot:?}");
        assert!(near(foot.1, before.0.1) && near(foot.1 + foot.3 / 2.0, agent.1 + agent.3 / 2.0), "{at}: the foot stays on the line of the row, which does not grow by a line at Start: {foot:?} was {:?}", before.0);
        assert!(near(agent.1, before.1.1), "{at}: and the agent does not move");
        for part in [making, cancel] {
            assert!(near(part.1 + part.3 / 2.0, foot.1 + foot.3 / 2.0), "{at}: both share the middle of the foot: {part:?} in {foot:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_question_of_an_archive_has_the_same_padding_the_same_head_and_one_foot_with_the_main_action_last(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let scene = scene(cx, (1280.0, 900.0), appearance);
        let (handle, workspace) = (scene.1, &scene.2);
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    let here = worktree::Here { root: PathBuf::from("/projects/alpha-worktrees/fix"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
                    let state = worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), merged: true, ..Default::default() };
                    let ask = ArchiveTask { here, standing: Some(Ok((state, None))), working: false, problem: None, focus: cx.focus_handle(), work: None, merged_pr: None };
                    ws.task = Some(Dialog::Archive(Box::new(ask)));
                    cx.notify();
                })
            })
            .expect("the window is open");
        cx.run_until_parked();
        settle(cx, handle);
        let _ = spots(cx, handle, "task-");
        let at = format!("{appearance:?}");
        let pad = anatomy::SHEET_PAD;
        let (card, title, foot) = (exact("task-archive-card"), exact("task-archive-title"), exact("task-archive-foot"));
        let (cancel, confirm) = (exact("task-archive-cancel"), exact("task-archive-confirm"));
        assert!(near(title.0, card.0 + pad) && near(title.1, card.1 + pad), "{at}: the name is a padding from the top and from the left: {title:?} in {card:?}");
        assert!(near(title.3, anatomy::HEAD_LINE), "{at}: the name is the head of a card, on a line of {}: {title:?}", anatomy::HEAD_LINE);
        assert!(near(foot.0 + foot.2, card.0 + card.2 - pad) && near(foot.1 + foot.3, card.1 + card.3 - pad), "{at}: the foot is a padding from the right and from the bottom: {foot:?} in {card:?}");
        assert!(near(outer(confirm).0 + outer(confirm).2, foot.0 + foot.2), "{at}: the main action is last, at the corner: {confirm:?} in {foot:?}");
        assert!(near(outer(cancel).0 + outer(cancel).2 + anatomy::GAP, outer(confirm).0), "{at}: and Cancel is one gap before it: {cancel:?} {confirm:?}");
        assert!(near(outer(cancel).0, foot.0 + foot.2 - (outer(confirm).2 + anatomy::GAP + outer(cancel).2)), "{at}: and the two are all there is in the foot, at its right end");
        assert!(near(cancel.1 + cancel.3 / 2.0, confirm.1 + confirm.3 / 2.0), "{at}: the two share their middle");
    }
}

#[gpui_kit::test]
fn the_sheet_still_fits_a_window_of_560_by_360_with_its_head_and_what_scrolls_under_it(cx: &mut TestAppContext) {
    let dir = repo("tight");
    let scene = scene(cx, (560.0, 360.0), Appearance::Dark);
    open_sheet(cx, &scene, &dir);
    let _ = spots(cx, scene.1, "task-");
    let (sheet, body, close) = (exact("task-sheet"), exact("task-body"), exact("task-close"));
    assert!(sheet.1 >= 0.0 && sheet.1 + sheet.3 <= 360.0 + 0.05, "the card ends inside the window: {sheet:?}");
    assert!(sheet.0 >= 0.0 && sheet.0 + sheet.2 <= 560.0 + 0.05, "and is not wider than it: {sheet:?}");
    assert!(near(close.1, sheet.1 + anatomy::SHEET_PAD), "the head keeps its padding at the top: {close:?} in {sheet:?}");
    assert!(body.1 + body.3 <= sheet.1 + sheet.3 + 0.05 && body.3 > 0.0, "what is under the head is the room that is left, and it scrolls: {body:?} in {sheet:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
