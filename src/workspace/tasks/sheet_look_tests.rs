//! The panel of the questions of a task and the question of an archive are cards of the calm way (`design::card`), and what they draw is read
//! here: the corner and the one ring are the frame's own, the padding is a sheet's (16, all round), the name is the head of every card (14
//! over 20, medium), and the card's actions are ONE foot at the right end of their row, the main one last. The boxes are read exact, in the
//! dark scheme and in the light one. The words of the question are `archive_button_tests`.

use super::*;
use crate::design::card as anatomy;
use crate::design::{SHADOW_SHEET, Tone, edge, edge_ring};
use crate::theme::{Appearance, schemes};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AbsoluteLength, AnyWindowHandle, Bounds, DefiniteLength, Div, StyleRefinement, TestAppContext, WindowBounds, WindowOptions, point, size};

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

#[test]
fn the_panel_of_the_sheet_is_the_frame_of_a_floating_card_with_a_padding_of_16_and_12_between_its_parts_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let style = style_of(sheet::panel(&theme));
        let corner = &style.corner_radii;
        assert_eq!(
            [corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left],
            [points(crate::design::Form::Panel.corner().points()); 4],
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
