//! Window tests for the Sessions panel's list and the Usage foot under it (`card_sessions`, `usage_foot`): the foot is ONE line of 32 points at
//! every height of the window, width of the panel and scale of the interface, the list gives way to it and never the other way round, and a
//! hairline lies between the two. The fixtures here (a panel with a long list and a spend, the host that draws it, the window that opens it) are
//! the ones that `usage_foot_tests`, `usage_card_tests` and `usage_place_tests` use too.

use super::*;
use crate::config::{Density, UiScale};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Bounds, Render, TestAppContext, WindowBounds, WindowOptions, point, size};

pub(super) fn part(model: Option<&str>, fresh: u64, out: u64) -> sessions::ByModel {
    sessions::ByModel { model: model.map(str::to_string), usage: sessions::Usage { fresh, out, cached: 0 } }
}

/// What the agents used in the last `days` days, in three folders, by six models: today is 336k whatever the number of days (today is
/// today), and each day before it is 48k less than the one before.
pub(super) fn spend_fixture(days: usize) -> sessions::Spend {
    let used = |claude: u64| sessions::Kinds { claude: sessions::Usage { fresh: claude, out: claude / 5, cached: 0 }, ..sessions::Kinds::default() };
    sessions::Spend {
        today: 20_000,
        days: (0..days).map(|ago| used(if ago == 0 { 280_000 } else { 40_000 * (days as u64 - ago as u64) })).collect(),
        projects: ["/work/cursio", "/work/notes", "/work/site"].iter().map(|root| (PathBuf::from(root), used(90_000))).collect(),
        models: vec![
            part(Some("claude-sonnet-5-5"), 500_000, 50_000),
            part(Some("claude-opus-4-6"), 200_000, 20_000),
            part(Some("gpt-5-codex"), 100_000, 9_000),
            part(Some("claude-haiku-4-5-20251001"), 80_000, 8_000),
            part(None, 30_000, 3_000),
            part(Some("gpt-5-mini"), 10_000, 1_000),
        ],
        sessions: 9,
    }
}

/// What an agent told of its two windows, as the card says them: the 5 hours resets in `1h 12m`, the week on `Sun 21:32`.
pub(super) fn told(name: &'static str, five: u32, week: u32) -> usage_words::Told {
    let part = |percent: u32, resets_in: &str, at: &str| limits::Part {
        percent,
        fill: percent as f32 / 100.0,
        pace: if percent >= 90 { limits::Pace::Over } else { limits::Pace::On },
        resets_in: resets_in.into(),
        at: at.into(),
    };
    usage_words::Told {
        name,
        said: limits::Said { five: Some(part(five, "1h 12m", "14:00")), week: Some(part(week, "3d 4h", "Sun 21:32")), resets: Some("14:00".into()), old: None },
    }
}

/// A panel of `count` sessions in a folder, with a spend of 7 days and of 30 (the foot says it), and the panel open.
pub(super) fn seed_panel(ws: &mut Workspace, count: usize) {
    let root = PathBuf::from("/tmp/panel-foot-test");
    ws.files.tree = Some(files::Tree::far(root.clone()));
    ws.files.sessions.open = true;
    ws.files.card.more = true;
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
    ws.files.card.spend = Some(Spent {
        week: spend_fixture(7),
        month: spend_fixture(30),
        at: Instant::now() + Duration::from_secs(3600),
        trouble: None,
    });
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
    pub(super) in_sidebar: bool,
}

impl Layout {
    /// A panel of the narrowest width in a window of the usual size at 100 percent, with a long list.
    pub(super) fn new(window: (f32, f32)) -> Layout {
        let panel_h = (window.1 - 56.0 - 38.0).max(160.0);
        Layout { scale: 100, window, panel: (244.0, panel_h), left: 8.0, sessions: 30, in_sidebar: false }
    }

    /// The panel of a window at `scale` percent: the window is the same size on the screen, so the panel is as tall in points as it
    /// is in a window of fewer of them.
    pub(super) fn scaled(mut self, scale: u32) -> Layout {
        self.scale = scale;
        self.panel.1 = ((self.window.1 / (scale as f32 / 100.0)) - 56.0 - 38.0).max(160.0);
        self
    }

    pub(super) fn factor(&self) -> f32 {
        self.scale as f32 / 100.0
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
        let body = self.ws.update(cx, |ws, cx| ws.card_sessions(rect, layout.in_sidebar, window, cx));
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
fn the_foot_is_one_line_of_32_points_at_every_height_width_and_scale_and_the_list_ends_above_it(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71), told("Codex", 19, 38)]);
    // What the foot is, whatever the window: the same height, and the same block round it, so that it is the list that gives way.
    let mut blocks: std::collections::HashMap<(u32, u32, bool), f32> = std::collections::HashMap::new();
    for &scale in &[100u32, 140] {
        for &height in &[836.0_f32, 640.0, 520.0] {
            for &width in &[244.0_f32, 340.0] {
                for &in_sidebar in &[false, true] {
                    for &count in &[30usize, 3] {
                        let at = format!("scale {scale}%, window {height}, panel {width}, sidebar {in_sidebar}, {count} rows");
                        let _guard = crate::probe::lock_window();
                        let mut layout = Layout::new((1280.0, height)).scaled(scale);
                        layout.panel.0 = width;
                        layout.in_sidebar = in_sidebar;
                        layout.sessions = count;
                        let factor = layout.factor();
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
                        let of = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn at {at}; drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
                        let (panel, list, block, foot) = (of("card-test-panel"), of("card-sessions-list"), of("card-usage-block"), of("card-usage"));

                        // The one line is 32 points, at every height, and whatever the list has in it.
                        assert!((foot[3] - 32.0 * factor).abs() <= 0.6, "the foot is not 32 points at {at}: {foot:?}");
                        // The block round it is as tall at every height of the window and for as many rows: the list is what is left over.
                        let key = (scale, width as u32, in_sidebar);
                        let was = *blocks.entry(key).or_insert(block[3]);
                        assert!((block[3] - was).abs() <= 0.6, "the block is not as tall as it was in another window at {at}: {} and {was}", block[3]);
                        // It is inside the panel and stands on its foot.
                        assert!(block[1] >= panel[1] - 1.0 && block[1] + block[3] <= panel[1] + panel[3] + 1.0, "the foot's block is not in the panel at {at}: {block:?} in {panel:?}");
                        // The list's own box ends at the block's top, and the last row, at the end of the list, is whole above it.
                        let step = block[1] - (list[1] + list[3]);
                        assert!((-1.0..=crate::scale::lens(design::SM) + 1.5).contains(&step), "the list does not end at the foot at {at}: list {list:?}, block {block:?} (step {step})");
                        let last = of(&format!("session-row-{}", count - 1));
                        assert!(last[1] + last[3] <= block[1] + 0.5, "the last row is under the foot at {at}: {last:?}, {block:?}");
                        // What is told is in the foot's line, not under it.
                        assert!(foot[1] >= block[1] - 1.0 && foot[1] + foot[3] <= block[1] + block[3] + 1.0, "the foot is out of its block at {at}: {foot:?} in {block:?}");
                    }
                }
            }
        }
    }
}

#[gpui_kit::test]
fn in_a_narrow_panel_the_foot_gives_up_the_word_usage_and_then_its_words_and_never_cuts_what_it_says(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71)]);
    // The panel the app starts with has the room for all of it, one of 200 points has none for the word, and the least panel (180) keeps the
    // meter and the chevron: a number cut to `3...` says nothing, so it is whole or it is not there. Still 32 points tall in each.
    for &scale in &[100u32, 140] {
        for &(width, label, words) in &[(244.0_f32, true, true), (200.0, false, true), (180.0, false, false)] {
            let at = format!("scale {scale}%, panel {width}");
            let _guard = crate::probe::lock_window();
            let mut layout = Layout::new((1280.0, 800.0)).scaled(scale);
            layout.panel.0 = width;
            let factor = layout.factor();
            let (handle, _host) = open(cx, &layout, |_| {});
            let boxes = spots(cx, handle, "card-usage");
            let foot = boxes["card-usage"];
            assert!((foot[3] - 32.0 * factor).abs() <= 0.6, "the foot is not 32 points at {at}: {foot:?}");
            assert_eq!(boxes.contains_key("card-usage-label"), label, "the word Usage at {at}: {:?}", boxes.keys().collect::<Vec<_>>());
            assert_eq!(boxes.contains_key("card-usage-words"), words, "the words at {at}: {:?}", boxes.keys().collect::<Vec<_>>());
            assert!(boxes.contains_key("card-usage-meter"), "the meter is always there at {at}");
            if let Some(cell) = boxes.get("card-usage-words") {
                assert!(cell[2] >= 52.0 * factor, "`336k today` is cut at {at}: its cell is {} px wide", cell[2]);
            }
            for name in ["card-usage-label", "card-usage-meter", "card-usage-words"] {
                if let Some(part) = boxes.get(name) {
                    assert!(part[0] >= foot[0] - 0.5 && part[0] + part[2] <= foot[0] + foot[2] + 0.5, "{name} is out of the foot at {at}: {part:?} in {foot:?}");
                }
            }
        }
    }
}

#[gpui_kit::test]
fn the_list_and_the_foot_have_a_hairline_between_them_in_both_looks_and_both_forms(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    for appearance in [crate::theme::Appearance::Dark, crate::theme::Appearance::Light] {
        for in_sidebar in [false, true] {
            let _guard = crate::probe::lock_window();
            let mut layout = Layout::new((1280.0, 700.0));
            layout.in_sidebar = in_sidebar;
            layout.sessions = 6;
            let (handle, _host) = open(cx, &layout, |ws| ws.theme = Theme::new(appearance));
            let boxes = spots(cx, handle, "card-usage");
            let at = format!("{appearance:?}, sidebar {in_sidebar}");
            let (edge, block) = (boxes["card-usage-edge"], boxes["card-usage-block"]);
            assert!(edge[3] <= 2.0, "the edge is a hairline at {at}: {edge:?}");
            assert!((edge[0] - block[0]).abs() <= 0.5 && (edge[2] - block[2]).abs() <= 0.5, "the edge is as wide as the block at {at}: {edge:?} {block:?}");
            assert!(edge[1] <= block[1] + 0.5 && edge[1] >= block[1] - 0.5, "the edge is the top of the block at {at}: {edge:?} {block:?}");
            // The foot's line begins under it, and not on it.
            assert!(boxes["card-usage"][1] >= edge[1] + edge[3] - 0.5, "the foot is on its hairline at {at}");
        }
    }
}
