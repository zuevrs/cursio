//! Window tests for the Sessions panel's list and Usage footer (`card_sessions`, `usage_block`, `spend_block`).

use super::*;
use crate::config::UiScale;
use crate::design::{self, Tone};
use crate::theme::Appearance;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Bounds, Render, TestAppContext, WindowBounds, WindowOptions, point, size};
use std::collections::HashMap;

fn part(model: Option<&str>, fresh: u64, out: u64) -> sessions::ByModel {
    sessions::ByModel { model: model.map(str::to_string), usage: sessions::Usage { fresh, out, cached: 0 } }
}

fn spend_fixture(days: usize) -> sessions::Spend {
    let used = |claude: u64| sessions::Kinds { claude: sessions::Usage { fresh: claude, out: claude / 5, cached: 0 }, ..sessions::Kinds::default() };
    sessions::Spend {
        today: 20_000,
        days: (0..days).map(|ago| used(40_000 * (days as u64 - ago as u64))).collect(),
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

fn seed_panel(ws: &mut Workspace, count: usize, open: bool) {
    let root = PathBuf::from("/tmp/panel-foot-test");
    ws.files.tree = Some(files::Tree::far(root.clone()));
    ws.files.sessions.open = true;
    ws.files.card.more = true;
    ws.files.card.spend_open = open;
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
    ws.files.card.earlier = Some(Earlier {
        id: 1,
        root: root.clone(),
        all: false,
        list,
        trouble: None,
        at: Instant::now(),
        digests: HashMap::new(),
    });
    ws.files.card.heard = Some(Heard {
        id: 1,
        root,
        roots: vec![PathBuf::from("/tmp/panel-foot-test")],
        of: Vec::new(),
        caches: Vec::new(),
        at: Instant::now(),
    });
    ws.files.card.spend = Some(Spent {
        week: spend_fixture(7),
        month: spend_fixture(30),
        at: Instant::now(),
        trouble: None,
    });
}

struct PanelHost {
    ws: Entity<Workspace>,
    width: f32,
    height: f32,
    in_sidebar: bool,
}

impl Render for PanelHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rect = Rect::new(0.0, 0.0, self.width, self.height);
        let body = self.ws.update(cx, |ws, cx| ws.card_sessions(rect, self.in_sidebar, window, cx));
        probe::named(
            div().w(px(self.width)).h(px(self.height)).flex().flex_col().child(body),
            || "card-test-panel".to_string(),
        )
    }
}

#[gpui_kit::test]
fn the_sessions_list_ends_where_the_usage_block_starts_at_every_height_and_scale(cx: &mut TestAppContext) {
    // The scale of this test's thread goes back to 100 whatever happens in the test (`scale.rs` keeps it for each thread in a test).
    struct Whole;
    impl Drop for Whole {
        fn drop(&mut self) {
            crate::scale::set(UiScale(100), crate::config::Density::Comfortable);
        }
    }
    let _whole = Whole;
    for &scale in &[100u32, 140] {
        for &win_h in &[836.0_f32, 640.0, 520.0] {
            for &count in &[30usize, 3] {
                for &open in &[false, true] {
                    let at = format!("scale {scale}%, window {win_h}, {count} rows, fold {}", if open { "open" } else { "shut" });
                    let _guard = crate::probe::lock_window();
                    let factor = scale as f32 / 100.0;
                    // `render_sessions` places `card_sessions` inside the dock card below its 38pt header.
                    let panel_h = (win_h / factor - 56.0 - 38.0).max(160.0);
                    let panel_w = 244.0_f32;
                    let options = WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                            point(px(0.0), px(0.0)),
                            size(px(1280.0), px(win_h)),
                        ))),
                        ..Default::default()
                    };
                    let (handle, host) = cx.update(|cx| {
                        gpui_kit::init(cx);
                        gpui_kit::open_window(options, cx, |window, cx| {
                            crate::scale::set(UiScale(scale), crate::config::Density::Comfortable);
                            crate::scale::apply(window);
                            let ws = cx.new(|cx| {
                                let mut ws = quiet_workspace(window, cx);
                                tab_of(&mut ws, &[1], "main", window, cx);
                                seed_panel(&mut ws, count, false);
                                ws
                            });
                            cx.new(|_| PanelHost { ws, width: panel_w, height: panel_h, in_sidebar: false })
                        })
                        .expect("a window")
                    });

                    // First render with the block shut, then scroll the list to its end.
                    let _ = spots(cx, handle, "card-");
                    cx.update_window(handle, |_, window, cx| {
                        let ws = host.read(cx).ws.clone();
                        ws.update(cx, |ws, _| {
                            let max_y = f32::from(ws.files.card.scroll_sessions.max_offset().y);
                            ws.files.card.scroll_sessions.set_offset(point(px(0.0), px(-max_y)));
                        });
                        window.render_frame(cx);
                        // If the case asks for the open fold, open it after scrolling to the end (as the user does).
                        if open {
                            ws.update(cx, |ws, cx| {
                                ws.files.card.spend_open = true;
                                cx.notify();
                            });
                            window.render_frame(cx);
                        }
                    })
                    .expect("window is open");

                    let boxes = spots(cx, handle, "");
                    let of = |name: &str| {
                        *boxes
                            .get(name)
                            .unwrap_or_else(|| panic!("{name} is not drawn at {at}; drawn: {:?}", boxes.keys().collect::<Vec<_>>()))
                    };
                    let panel = of("card-test-panel");
                    let list = of("card-sessions-list");
                    let block = of("card-usage-block");
                    let last_row = of(&format!("session-row-{}", count - 1));

                    // The block is inside the panel.
                    assert!(
                        block[1] >= panel[1] - 1.0 && block[1] + block[3] <= panel[1] + panel[3] + 1.0,
                        "the Usage block is not inside the panel at {at}: block {block:?} in panel {panel:?}"
                    );
                    // The open Usage body is inside the block and its cost line never collapses to zero height.
                    if open {
                        let body = of("card-usage-body");
                        let cost = of("card-usage-cost");
                        assert!(
                            body[1] >= block[1] - 1.0 && body[1] + body[3] <= block[1] + block[3] + 1.0,
                            "card-usage-body overflows the Usage block at {at}: {body:?} in {block:?}"
                        );
                        assert!(
                            cost[3] > 0.0,
                            "card-usage-cost collapsed inside the Usage block at {at}: {cost:?}"
                        );
                    }
                    // The list's own box ends at the block's top (within the block's top inset).
                    let step = block[1] - (list[1] + list[3]);
                    assert!(
                        step >= -1.0 && step <= crate::scale::lens(design::SM) + 1.5,
                        "the list's box does not end at the Usage block's top at {at}: list {list:?}, block {block:?} (step {step})"
                    );
                    // The bottom of the last visible row is at or above the top of the block.
                    assert!(
                        last_row[1] + last_row[3] <= block[1] + 0.5,
                        "the last row's bottom lies below the Usage block's top at {at}: row {last_row:?}, block {block:?}"
                    );
                }
            }
        }
    }
}

#[gpui_kit::test]
fn the_list_and_the_block_have_an_edge_between_them(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        // In the Sessions dock (`Tone::Raised`), the Usage block sits on `Tone::Sunken` with an explicit `edge(&theme, Tone::Sunken)`.
        let panel_fill = design::fill(&theme, Tone::Raised);
        let block_fill = design::fill(&theme, Tone::Sunken);
        let block_edge = design::edge(&theme, Tone::Sunken);
        assert_ne!(panel_fill, block_fill, "the panel and the Usage block have different surfaces in {appearance:?}");
        assert_ne!(block_edge, panel_fill, "the block's edge stands out from the panel in {appearance:?}");

        for in_sidebar in [false, true] {
            let _guard = crate::probe::lock_window();
            let (handle, _host) = cx.update(|cx| {
                gpui_kit::init(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                    let ws = cx.new(|cx| {
                        let mut ws = quiet_workspace(window, cx);
                        ws.theme = theme;
                        tab_of(&mut ws, &[1], "main", window, cx);
                        seed_panel(&mut ws, 6, false);
                        ws
                    });
                    cx.new(|_| PanelHost { ws, width: 244.0, height: 600.0, in_sidebar })
                })
                .expect("a window")
            });
            let boxes = spots(cx, handle, "card-");
            assert!(
                boxes.contains_key("card-usage-edge"),
                "the edge between the list and the Usage block is drawn in {appearance:?} (in_sidebar={in_sidebar}): {:?}",
                boxes.keys().collect::<Vec<_>>()
            );
        }
    }
}
