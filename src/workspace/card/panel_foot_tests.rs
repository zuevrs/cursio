//! Window tests for the Sessions panel's list (`card_sessions`) and the fixtures that the other tests of the panels stand on: a panel with a long list, the host that draws it and
//! the window that opens it. The Usage foot that stood under the list was taken out in `build280_subscriptions_place` (what the agents' plans say is the line under the field of
//! a Thread and the Subscriptions page of the settings), so the list is the whole of the panel and the test here says so.

use super::*;
use crate::config::{Density, UiScale};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Bounds, Render, TestAppContext, WindowBounds, WindowOptions, point, size};

/// A panel of `count` sessions in a folder, and the panel open.
pub(super) fn seed_panel(ws: &mut Workspace, count: usize) {
    let root = PathBuf::from("/tmp/panel-foot-test");
    ws.files.tree = Some(files::Tree::far(root.clone()));
    ws.files.sessions.open = true;
    // All that were read are listed (b3722: `more` is how many rows were asked for, so it is as many as can be read).
    ws.files.card.more = session_rows::READ_ALL;
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_791_800_000);
    let mut list = Vec::with_capacity(count);
    for ix in 0..count {
        list.push(sessions::Past {
            product: if ix % 2 == 0 { sessions::Product::Claude } else { sessions::Product::Codex },
            id: format!("foot-session-{ix:02}"),
            title: format!("Session {ix:02} of thirty in this folder"),
            cwd: root.clone(),
            at: base - Duration::from_secs(ix as u64 * 120),
            file: None,
            named: false,
            archived: false,
        });
    }
    ws.found.clear();
    ws.files.card.set_test_earlier(root, list);
}

/// The scale of this test's thread goes back to 100 whatever happens in the test (`scale.rs` keeps it for each thread in a test).
pub(super) struct Scaled;

impl Drop for Scaled {
    fn drop(&mut self) {
        crate::scale::set(UiScale(100), Density::Comfortable);
    }
}

/// Where and how the panel is put in its window: the window in the pixels of the screen, the panel in points, `left` points in from the edge
/// of the window, standing on its foot, and whether it is the section of the vertical tabs.
#[derive(Clone)]
pub(super) struct Layout {
    pub(super) scale: u32,
    pub(super) window: (f32, f32),
    pub(super) panel: (f32, f32),
    pub(super) left: f32,
    pub(super) sessions: usize,
}

impl Layout {
    /// A panel of the narrowest width in a window of the usual size at 100 percent, with a long list.
    pub(super) fn new(window: (f32, f32)) -> Layout {
        let panel_h = (window.1 - 56.0 - 38.0).max(160.0);
        Layout { scale: 100, window, panel: (244.0, panel_h), left: 8.0, sessions: 30 }
    }

    /// The panel of a window at `scale` percent: the window is the same size on the screen, so the panel is as tall in points as it
    /// is in a window of fewer of them.
    pub(super) fn scaled(mut self, scale: u32) -> Layout {
        self.scale = scale;
        self.panel.1 = ((self.window.1 / (scale as f32 / 100.0)) - 56.0 - 38.0).max(160.0);
        self
    }
}

pub(super) struct PanelHost {
    pub(super) ws: Entity<Workspace>,
    pub(super) layout: Layout,
}

impl Render for PanelHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = self.layout.clone();
        let rect = Rect::new(layout.left, 0.0, layout.panel.0, layout.panel.1);
        let body = self.ws.update(cx, |ws, cx| ws.card_sessions(rect, window, cx));
        div().size_full().relative().child(probe::named(
            div().absolute().left(px(layout.left)).bottom(px(0.0)).w(px(layout.panel.0)).h(px(layout.panel.1)).flex().flex_col().child(body),
            || "card-test-panel".to_string(),
        ))
    }
}

/// A window of the size and the scale that `layout` says, with the panel in it, and the workspace that is drawn in it prepared by `prepare`.
/// The caller holds the lock of the registry of names (`probe::lock_window`) and a `Scaled`.
pub(super) fn open(cx: &mut TestAppContext, layout: &Layout, prepare: impl FnOnce(&mut Workspace)) -> (AnyWindowHandle, Entity<PanelHost>) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            size(gpui_kit::px(layout.window.0), gpui_kit::px(layout.window.1)),
        ))),
        ..Default::default()
    };
    let layout = layout.clone();
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            crate::scale::set(UiScale(layout.scale), Density::Comfortable);
            crate::scale::apply(window);
            // An active window, as a person's is: the keyboard that leaves a card is heard only by a window that has it.
            window.activate_window();
            let ws = cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[1], "main", window, cx);
                seed_panel(&mut ws, layout.sessions);
                prepare(&mut ws);
                ws
            });
            cx.new(|_| PanelHost { ws, layout })
        })
        .expect("a window")
    })
}

#[gpui_kit::test]
fn the_list_of_sessions_is_the_whole_of_the_panel_under_its_head_and_no_piece_of_the_old_foot_is_drawn(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    // Mended to the new fact (`build280_subscriptions_place`): the three tests that stood here pinned the Usage foot (32 points at every height, the word `Usage` that
    // it gave up in a narrow panel, the hairline over it) and the list that gave way to it. The foot is gone, so what is pinned is that the list ends where the panel ends,
    // whatever the height of the window and the scale of the interface, and that the last row, at the end of the list, is whole inside the panel.
    for &scale in &[100u32, 140] {
        for &height in &[836.0_f32, 640.0, 520.0] {
            for &width in &[244.0_f32, 340.0] {
                for &count in &[30usize, 3] {
                    let at = format!("scale {scale}%, window {height}, panel {width}, {count} rows");
                    let _guard = crate::probe::lock_window();
                    let mut layout = Layout::new((1280.0, height)).scaled(scale);
                    layout.panel.0 = width;
                    layout.sessions = count;
                    let (handle, host) = open(cx, &layout, |_| {});
                    // The list is scrolled to its end, as a person does to reach the last session.
                    let _ = spots(cx, handle, "card-");
                    cx.update_window(handle, |_, window, cx| {
                        let ws = host.read(cx).ws.clone();
                        ws.update(cx, |ws, _| {
                            let max_y = f32::from(ws.files.card.scroll_sessions.max_offset().y);
                            ws.files.card.scroll_sessions.set_offset(point(gpui_kit::px(0.0), gpui_kit::px(-max_y)));
                        });
                        window.render_frame(cx);
                    })
                    .expect("window is open");
                    let boxes = spots(cx, handle, "");
                    let old: Vec<&String> = boxes.keys().filter(|name| name.starts_with("card-usage")).collect();
                    assert!(old.is_empty(), "a piece of the Usage foot is still drawn at {at}: {old:?}");
                    let of = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn at {at}; drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
                    let (panel, list) = (of("card-test-panel"), of("card-sessions-list"));
                    let step = (panel[1] + panel[3]) - (list[1] + list[3]);
                    assert!((-1.0..=1.0).contains(&step), "the list does not end where the panel ends at {at}: list {list:?}, panel {panel:?} (step {step})");
                    let last = of(&format!("session-row-{}", count - 1));
                    assert!(last[1] + last[3] <= panel[1] + panel[3] + 0.5, "the last row is under the panel's end at {at}: {last:?}, {panel:?}");
                }
            }
        }
    }
}
