//! The panel at the right keeps its width and its page for each Tab (`build100_g3`, t1 and t2). The windows are GPUI's test platform and the
//! session is closed; each move is a click, a key or a drag that goes through the real input path, and what is read is what the window
//! drew (`panels:` is the width of the last frame) and what it would keep in the layout (`state`).

use super::door_tests::{quiet_workspace, tab_of};
use super::model_walk_tests::saved_tab;
use super::panel_keys_tests::setup_changes;
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::config::{NodeState, PanelState, TabsLayout};
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, point, px, size};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

/// A folder of its own, with a file in it; a `.git` folder makes it a repository for what looks (the window never asks git here).
fn folder(tag: &str, repository: bool) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("cursio-panel-memory-{tag}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.txt"), "a\n").unwrap();
    if repository {
        fs::create_dir(dir.join(".git")).unwrap();
    }
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

struct Scene {
    _guard: probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// The panel in a window of 1200 by 700 points that has `tabs` tabs of one pane each, all in `dir`, the first in front. The tree of the
/// files is made as `panel_keys_tests` makes it: the window does not ask the folder, nor git (but for the Branch scope, which asks).
fn scene(cx: &mut TestAppContext, dir: &Path, tabs: u32) -> Scene {
    let at = dir.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        for pane in 1..=tabs {
            tab_of(&mut ws, &[pane], &format!("tab {pane}"), window, cx);
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(at.clone()));
        }
        ws.files.following = Some(at.clone());
        // The files that changed, and what git said of them a moment ago, so that the Changes have their list and their scopes.
        setup_changes(&mut ws, &at);
        ws.files.open = true;
        ws.focus_current(window, cx);
        ws
    });
    let scene = Scene { _guard: guard, handle, view };
    settle(cx, &scene, 1200.0);
    scene
}

/// A window made `width` points wide, drawn until it stands still. The window is told that it was resized, as the platform does: a `resize` alone
/// leaves the layout at the old width.
fn settle(cx: &mut TestAppContext, scene: &Scene, width: f32) {
    cx.update_window(scene.handle, |_, window, cx| {
        window.resize(size(px(width), px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(400));
    crate::widgets::advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// How wide the panel was drawn in the last frame.
fn shown(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    scene.view.read_with(cx, |ws, _| ws.files.drawn.get())
}

/// The room the panel and the panes share in the window as it stands (its width less the list and the margins): the panel is a share of it.
fn room_of(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    cx.update_window(scene.handle, |_, window, cx| {
        let width = f32::from(crate::scale::viewport(window).width);
        scene.view.read_with(cx, |ws, _| width - ws.list_edges(width).list() - ws.margins(width).across())
    })
    .expect("the window is open")
}

/// How wide a layout's `ratio` makes the panel in `room`, in whole points as the panel is drawn.
fn points_of(panel: &PanelState, room: f32) -> f32 {
    (panel.ratio.expect("the layout keeps a share") * room).round()
}

fn active(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.view.read_with(cx, |ws, _| ws.active)
}

/// The page the panel shows, in the words of the layout.
fn page(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.view.read_with(cx, |ws, _| panel_memory::Page::of_card(&ws.files.card).saved().unwrap_or_else(|| "files".to_string()))
}

/// What the layout keeps for the panel of the Tab at `ix`.
fn kept(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> Option<PanelState> {
    scene.view.read_with(cx, |ws, cx| ws.state(cx).tabs[ix].panel.clone())
}

/// The edge of the panel is taken and moved `by` points (to the left is wider), with the pointer.
fn drag_edge(cx: &mut TestAppContext, scene: &Scene, by: f32) {
    spots(cx, scene.handle, "files-");
    let (x, y) = probe::centre("files-edge").unwrap_or_else(|| panic!("the edge of the panel is drawn; seen:\n{}", probe::all()));
    cx.update_window(scene.handle, |_, window, cx| window.drag(point(px(x), px(y)), point(px(x + by), px(y)), cx)).expect("the window is open");
    cx.run_until_parked();
}

fn go_to_tab(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    click(cx, scene.handle, "tab-", &format!("tab-{ix}"));
    assert_eq!(active(cx, scene), ix, "the click on tab-{ix} brings its tab to the front");
}

#[gpui_kit::test]
fn the_width_that_is_dragged_is_the_tabs_own_and_goes_into_the_layout_with_it(cx: &mut TestAppContext) {
    let dir = folder("width", false);
    let scene = scene(cx, &dir, 2);
    let begins = shown(cx, &scene);
    let room = room_of(cx, &scene);
    assert_eq!(begins, files_panel::wanted_width(None, room), "the panel begins at its share of the room: {begins} of {room}");

    // Tab 1: the edge is taken 120 points to the left, and the panel is that much wider.
    drag_edge(cx, &scene, -120.0);
    let wide = shown(cx, &scene);
    assert!(wide > begins + 100.0 && wide < begins + 140.0, "wider by about 120: {begins} to {wide}");

    // Tab 2 never had a width of its own: the panel goes on as the last one left it.
    go_to_tab(cx, &scene, 1);
    assert_eq!(shown(cx, &scene), wide, "a tab that has no width takes the last one used");
    // And there it is made narrower, by 70 points.
    drag_edge(cx, &scene, 70.0);
    let narrow = shown(cx, &scene);
    assert!(narrow < wide - 50.0 && narrow > begins, "narrower than Tab 1's and wider than it began: {wide} to {narrow}");

    // Each tab has its own, in front and behind.
    go_to_tab(cx, &scene, 0);
    assert_eq!(shown(cx, &scene), wide, "Tab 1 has the width it was made");
    go_to_tab(cx, &scene, 1);
    assert_eq!(shown(cx, &scene), narrow, "Tab 2 has the width it was made");

    // The layout says each tab's own: the front tab's is the panel's, the other's is what it put away.
    let (one, two) = (kept(cx, &scene, 0).expect("Tab 1 keeps a panel"), kept(cx, &scene, 1).expect("Tab 2 keeps a panel"));
    assert_eq!((points_of(&one, room), points_of(&two, room)), (wide, narrow), "each keeps its share of the room");
    assert_eq!((one.width, two.width), (None, None), "and no width in points, which only a layout from before has");
    assert_eq!((one.page, two.page), (None, None), "the files are the page when nothing is said");
    let _ = fs::remove_dir_all(&dir);
}

/// A width that a person made with the edge is his own: a frame at the same window leaves it, and the layout keeps it as a share of the room. (The test that said the panel begins 280 points
/// wide, `b868`, pinned a size of the window and is gone with that size, rule 8: the panel begins as half of the room now, and the table of `panel_width_tests` is where the rule is pinned.)
#[gpui_kit::test]
fn a_width_that_was_dragged_stays_when_the_window_is_drawn_again_and_the_layout_keeps_it(cx: &mut TestAppContext) {
    let dir = folder("dragged-stays", false);
    let scene = scene(cx, &dir, 1);
    settle(cx, &scene, 1440.0);
    let begins = shown(cx, &scene);

    // The edge is taken 40 points to the left: the panel is that much wider, and a window drawn again at the same width leaves it so.
    drag_edge(cx, &scene, -40.0);
    let dragged = shown(cx, &scene);
    assert!(dragged > begins + 30.0 && dragged < begins + 50.0, "wider by about 40: {begins} to {dragged}");
    settle(cx, &scene, 1440.0);
    assert_eq!(shown(cx, &scene), dragged, "a width that was dragged to stays");
    let room = room_of(cx, &scene);
    assert_eq!(points_of(&kept(cx, &scene, 0).expect("the tab keeps a panel"), room), dragged, "and the layout keeps it");
    // The same share in a wider window is a wider panel: it goes with the window and is not the same number of points.
    settle(cx, &scene, 1800.0);
    let wider_room = room_of(cx, &scene);
    assert_eq!(shown(cx, &scene), (dragged / room * wider_room).round(), "a share of the room, so the panel takes part in a window made wider");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_tab_that_is_new_takes_the_width_last_used_by_a_key_as_by_a_click(cx: &mut TestAppContext) {
    let dir = folder("new-tab", false);
    let scene = scene(cx, &dir, 1);
    let begins = shown(cx, &scene);
    drag_edge(cx, &scene, -90.0);
    let wide = shown(cx, &scene);
    assert!(wide > begins + 70.0, "the edge was moved: {wide}");

    // A tab is opened (as a stand-in pane, since no server is there) and the next-tab key brings it to the front.
    let at = dir.clone();
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            tab_of(ws, &[9], "new", window, cx);
            ws.panes[&9].terminal.update(cx, |terminal, _| terminal.cwd = Some(at.clone()));
        });
        window.press("cmd-shift-]", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(active(cx, &scene), 1, "the key moved to the new tab");
    assert_eq!(shown(cx, &scene), wide, "the new tab takes the width last used");

    // It is made wider again there, and the first tab is not moved by it.
    drag_edge(cx, &scene, -40.0);
    let wider = shown(cx, &scene);
    assert!(wider > wide + 20.0, "{wide} to {wider}");
    cx.update_window(scene.handle, |_, window, cx| {
        window.press("cmd-shift-[", cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(active(cx, &scene), 0);
    assert_eq!(shown(cx, &scene), wide, "the first tab has the width it had");
    let _ = fs::remove_dir_all(&dir);
}

/// A window that is built from a layout in which the first tab has `panel`, its pane in `dir`, and drawn at `width` points.
fn restored(cx: &mut TestAppContext, dir: &Path, panel: Option<PanelState>, width: f32) -> Scene {
    let at = dir.to_string_lossy().into_owned();
    let state = crate::config::State {
        server_id: 999_999,
        active: 0,
        files: true,
        tabs: vec![
            crate::config::TabState { name: Some("kept".into()), panel, ..saved_tab(NodeState::Leaf { pane: 1, cwd: Some(at.clone()) }, 1) },
            crate::config::TabState { name: Some("plain".into()), ..saved_tab(NodeState::Leaf { pane: 2, cwd: Some(at) }, 2) },
        ],
        ..crate::config::State::default()
    };
    let folder = dir.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        for pane in ws.tabs.iter().flat_map(|tab| tab.root.leaves()).collect::<Vec<_>>() {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
        }
        ws.config.tabs = TabsLayout::Horizontal;
        ws.files.following = Some(folder.clone());
        ws.files.tree = Some(files::Tree::new(folder));
        ws.files.open = true;
        ws
    });
    let scene = Scene { _guard: guard, handle, view };
    settle(cx, &scene, width);
    scene
}

#[gpui_kit::test]
fn the_width_of_a_tab_comes_back_from_the_layout_and_one_that_is_wider_than_the_window_is_cut(cx: &mut TestAppContext) {
    let dir = folder("restored", false);
    // A layout of this build says a share of the room.
    let scene = restored(cx, &dir, Some(PanelState { width: None, ratio: Some(0.3), page: None }), 1200.0);
    let room = room_of(cx, &scene);
    assert_eq!(shown(cx, &scene), (0.3 * room).round(), "the front tab's share is the panel's");
    assert_eq!(kept(cx, &scene, 0).map(|panel| panel.ratio), Some(Some(0.3)), "and is kept as it was");
    // The other tab has nothing of its own and takes the panel as it stands when it comes.
    go_to_tab(cx, &scene, 1);
    assert_eq!(shown(cx, &scene), (0.3 * room).round());
    drop(scene);

    // A layout from before the share said points. The first frame of the window makes them the share of the room that it has then, and the layout keeps that share and no points from then on. The
    // window of a test is another width at its first frame than the one it is made, so the number of points that is drawn here is not 333 (`panel_width_window_tests` draws a width in points once
    // the window has its width): what is read here is that the width was read, kept as a share and no longer in points.
    let scene = restored(cx, &dir, Some(PanelState { width: Some(333.0), ratio: None, page: None }), 1200.0);
    let panel = kept(cx, &scene, 0).expect("the tab keeps a panel");
    assert!(panel.width.is_none() && panel.ratio.is_some_and(|share| share > 0.0 && share <= 1.0), "kept as a share, and no longer in points: {panel:?}");
    let drawn = shown(cx, &scene);
    assert!(drawn >= PANEL_LEAST, "the width of the layout from before is read: the panel is open and is drawn {drawn} wide");
    go_to_tab(cx, &scene, 1);
    assert_eq!(shown(cx, &scene), drawn, "the other tab takes the panel as it stands");
    drop(scene);

    // A width or a share that is wider than any window is believed as far as the panes' least, and the panes keep their room; one that is no number is no width.
    let saved_as = [
        (Some(9_999.0), None),
        (Some(f32::MAX), None),
        (Some(f32::INFINITY), None),
        (Some(f32::NAN), None),
        (Some(-40.0), None),
        (Some(0.0), None),
        (None, None),
        (None, Some(1.0)),
        (None, Some(7.0)),
        (None, Some(f32::NAN)),
        (None, Some(-0.4)),
        (None, Some(0.0)),
        (None, Some(0.0001)),
    ];
    for (width, ratio) in saved_as {
        let saved = PanelState { width, ratio, page: None };
        let scene = restored(cx, &dir, Some(saved.clone()), 1200.0);
        let drawn_width = shown(cx, &scene);
        let room = room_of(cx, &scene);
        // What the window has for the panel, in points as the window counts them (a scale of the screen's own may be in it): all but the least of the panes and the gap.
        let most = room - PANES_LEAST - GAP;
        assert!(drawn_width.is_finite() && drawn_width >= PANEL_LEAST && drawn_width <= most + 0.5, "{saved:?} is drawn {drawn_width} wide, the most there is room for is {most}");
        // A share is a number above 0 and at most 1, and a width a number above 0; a layout that has neither says no width, and the panel begins as it does.
        let share_is_one = ratio.is_some_and(|ratio| ratio.is_finite() && ratio > 0.0 && ratio <= 1.0);
        let width_is_one = width.is_some_and(|width| width.is_finite() && width > 0.0);
        if !share_is_one && !width_is_one {
            assert_eq!(drawn_width, files_panel::wanted_width(None, room), "{saved:?} is no width: the panel begins as it does");
        }
        // And in a window that is narrow the panel gives way before the panes are left less than they need (in the window's own points, as the
        // window counts them: a scale of the screen's own may be in them).
        let wide = cx.update_window(scene.handle, |_, window, _| f32::from(crate::scale::viewport(window).width)).expect("the window is open");
        settle(cx, &scene, 640.0);
        let narrow = shown(cx, &scene);
        let room = cx.update_window(scene.handle, |_, window, _| f32::from(crate::scale::viewport(window).width)).expect("the window is open");
        assert!(room < wide, "the window was made narrower: {wide} to {room}");
        // Mended to the new fact by design34 (rule 8): the window keeps the gutter of 8 at each side, in the Classic too, and not the rim of 12.
        assert!(narrow == 0.0 || room - 2.0 * crate::design::GLASS_GUTTER - narrow - GAP >= PANES_LEAST - 0.01, "{saved:?}: {narrow} of {room} leaves the panes too little");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_page_is_the_tabs_own_and_goes_into_the_layout_with_it(cx: &mut TestAppContext) {
    let dir = folder("page", true);
    let scene = scene(cx, &dir, 2);
    assert_eq!(page(cx, &scene), "files");

    // Tab 1 shows the staged changes: the Changes, and the Staged of its switch (the Branch scope asks git, which a test leaves out).
    click(cx, scene.handle, "card-", "card-changes");
    assert_eq!(page(cx, &scene), "changes");
    click(cx, scene.handle, "changes-scope", "changes-scope-staged");
    assert_eq!(page(cx, &scene), "staged");

    // Tab 2 has no page of its own: the panel goes on as it is. It is turned to the files there.
    go_to_tab(cx, &scene, 1);
    assert_eq!(page(cx, &scene), "staged", "a tab that has no page takes the one last shown");
    click(cx, scene.handle, "card-", "card-files");
    assert_eq!(page(cx, &scene), "files");

    go_to_tab(cx, &scene, 0);
    assert_eq!(page(cx, &scene), "staged", "Tab 1 is as it was left");
    go_to_tab(cx, &scene, 1);
    assert_eq!(page(cx, &scene), "files", "Tab 2 is as it was left");
    let (one, two) = (kept(cx, &scene, 0), kept(cx, &scene, 1));
    assert_eq!(one.and_then(|panel| panel.page).as_deref(), Some("staged"));
    assert_eq!(two.and_then(|panel| panel.page), None);
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_page_that_needs_a_repository_comes_back_where_there_is_one_and_is_the_files_where_there_is_none(cx: &mut TestAppContext) {
    let (repository, plain) = (folder("repository", true), folder("plain", false));
    for (words, expected) in [("changes", "changes"), ("branch", "branch"), ("staged", "staged")] {
        let scene = restored(cx, &repository, Some(PanelState { width: None, ratio: None, page: Some(words.into()) }), 1200.0);
        assert_eq!(page(cx, &scene), expected, "{words} in a repository");
    }
    for words in ["changes", "branch", "staged"] {
        let scene = restored(cx, &plain, Some(PanelState { width: None, ratio: None, page: Some(words.into()) }), 1200.0);
        assert_eq!(page(cx, &scene), "files", "{words} where there is no repository falls back to the files");
        // The fall back is kept: the next layout says the files.
        assert_eq!(kept(cx, &scene, 0).and_then(|panel| panel.page), None);
        // A page that the person asks for is not taken away: the Changes of a folder that is no repository say so.
        click(cx, scene.handle, "card-", "card-changes");
        assert_eq!(page(cx, &scene), "changes", "the person's own click is kept");
    }
    // A word that no page has is the files.
    let scene = restored(cx, &repository, Some(PanelState { width: None, ratio: None, page: Some("somewhere else".into()) }), 1200.0);
    assert_eq!(page(cx, &scene), "files");
    let _ = (fs::remove_dir_all(&repository), fs::remove_dir_all(&plain));
}

#[gpui_kit::test]
fn the_panel_of_a_tab_that_is_closed_is_not_kept_and_the_others_are_not_moved(cx: &mut TestAppContext) {
    let dir = folder("closed", false);
    let scene = scene(cx, &dir, 3);
    drag_edge(cx, &scene, -100.0);
    let wide = shown(cx, &scene);
    go_to_tab(cx, &scene, 1);
    drag_edge(cx, &scene, 60.0);
    let narrow = shown(cx, &scene);
    go_to_tab(cx, &scene, 2);
    assert_eq!(shown(cx, &scene), narrow);
    // The tab in front is closed (as the window does it, with no server to tell) and its neighbour comes to the front with its own width.
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            let gone = ws.tabs.remove(2);
            ws.active = 1;
            ws.panes.retain(|id, _| !gone.root.leaves().contains(id));
            cx.notify();
        });
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(shown(cx, &scene), narrow, "Tab 2 has its own width");
    go_to_tab(cx, &scene, 0);
    assert_eq!(shown(cx, &scene), wide, "Tab 1 has its own width");
    let held = scene.view.read_with(cx, |ws, _| ws.files.memory.held());
    assert!(held <= 1, "only the tab that is not in front keeps anything: {held}");
    assert!(drawn(cx, scene.handle, "files-").iter().any(|name| name == "files-edge"));
    let _ = fs::remove_dir_all(&dir);
}

/// The plugin that `plugins_first_gui.sh` runs (`open-prs`, one panel): what the window must know of it to list its tab.
fn open_prs() -> crate::plugin_proto::PluginSummary {
    use crate::plugin_proto::{PluginPanelSpec, PluginStatus, PluginSummary};
    PluginSummary {
        id: "open-prs".into(),
        name: "Open PRs".into(),
        status: PluginStatus::Running,
        panels: vec![PluginPanelSpec { id: "prs".into(), title: "Open PRs".into() }],
        ..PluginSummary::default()
    }
}

#[gpui_kit::test]
fn the_pick_of_a_plugins_panel_gives_its_page_in_a_tab_whose_page_was_something_else_first(cx: &mut TestAppContext) {
    // b709. `plugins_first_gui.sh` was red on r163's binary with the dock at the right open on its Files list and no page of the plugin, and the suspect was
    // this memory of a page for each Tab. It was not: the page was the plugin's, and the plugin's document was lost on the way to the window (`session`'s
    // `what_a_plugins_panel_held_before_the_window_listened_is_told_to_it_when_it_does`). The page is pinned here all the same, for each page a Tab may
    // have shown first and for a Tab that is not the first, since a person who picks `Open PRs panel` must get the plugin's page on every Tab.
    let dir = folder("plugin-page", true);
    let scene = scene(cx, &dir, 2);
    scene.view.update(cx, |ws, _| {
        ws.plugins = vec![open_prs()];
        ws.plugin_state.panels.listed = true;
    });
    let pick = |cx: &mut TestAppContext| {
        cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.plugin_panel_open("open-prs", "prs", window, cx))).expect("the window is open");
        settle(cx, &scene, 1200.0);
    };
    let plugin_page = "plugin:open-prs:prs";
    for first in ["files", "changes", "staged"] {
        match first {
            "changes" => click(cx, scene.handle, "card-", "card-changes"),
            "staged" => {
                click(cx, scene.handle, "card-", "card-changes");
                click(cx, scene.handle, "changes-scope", "changes-scope-staged");
            }
            _ => {}
        }
        assert_eq!(page(cx, &scene), first, "the Tab shows the {first} before the pick");
        pick(cx);
        assert_eq!(page(cx, &scene), plugin_page, "after the {first}: the pick gives the plugin's page");
        let names = drawn(cx, scene.handle, "plugin-panel-");
        assert!(names.iter().any(|name| name == "plugin-panel-open-prs-prs"), "after the {first}: the dock draws the plugin's panel; seen {names:?}");
        assert!(scene.view.read_with(cx, |ws, _| ws.files.open), "after the {first}: the dock is open");
        assert_eq!(kept(cx, &scene, 0).and_then(|panel| panel.page).as_deref(), Some(plugin_page), "after the {first}: the layout keeps the plugin's page for the Tab");
    }
    // The second Tab, whose own page was the Files, and a pick made there; the first Tab is as it was left.
    go_to_tab(cx, &scene, 1);
    click(cx, scene.handle, "card-", "card-files");
    assert_eq!(page(cx, &scene), "files", "the second Tab shows the Files before the pick");
    pick(cx);
    assert_eq!(page(cx, &scene), plugin_page, "in the second Tab too");
    go_to_tab(cx, &scene, 0);
    assert_eq!(page(cx, &scene), plugin_page, "the first Tab keeps the plugin's page");
    assert_eq!(kept(cx, &scene, 1).and_then(|panel| panel.page).as_deref(), Some(plugin_page), "and the layout keeps it for the second");
    let _ = fs::remove_dir_all(&dir);
}
