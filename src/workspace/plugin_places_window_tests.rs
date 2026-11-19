//! The chip that a plugin put next to the title of a pane's head, in a window (b2701). The window is GPUI's test platform with stand-in panes, and the plugins are stand-ins too: what a
//! plugin sets reaches the window as the server tells it (`plugin_place`), and a press is read from the commands that the window asked of plugins (`asked_lately`). Nothing is started,
//! and no program of a plugin runs. A window that shows another Computer draws no chip: the plugins it would hear are the other machine's.

use super::chrome_window_tests::scene;
use super::plugin_places::PlaceView;
use super::popover_kit::{click, spots};
use super::*;
use crate::plugin_proto::{PLACE_PANE_CHIP, PlaceChip, PluginStatus, PluginSummary, Tone, picture};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};

fn plugin(id: &str, status: PluginStatus) -> PluginSummary {
    PluginSummary { id: id.into(), name: format!("Chips {id}"), status, ..PluginSummary::default() }
}

fn chip(text: &str) -> PlaceChip {
    PlaceChip { text: text.into(), ..PlaceChip::default() }
}

/// Frames are drawn, so that what changed is what the next read sees.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The server says which plugins there are.
fn list(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, plugins: Vec<PluginSummary>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_plugins(plugins, cx)));
    frames(cx, handle);
}

/// The server says what `plugin` put in the place of the heads, or that it took it away.
fn put(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, plugin: &str, chip: Option<PlaceChip>) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.plugin_place(plugin.into(), PLACE_PANE_CHIP.into(), chip, cx)));
    frames(cx, handle);
}

/// Whether GPUI draws the chip of a head: not clear, not hidden, and with a box (the part that the head's pointer decides).
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(("pane-place", pane)).map(|part| part.visible())).expect("the window is open").unwrap_or_else(|| panic!("the chip of pane {pane} is not in the window"))
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    frames(cx, handle);
}

/// A point of the body of the pane, well under its head, and a point of the head's own band.
fn in_the_body_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (f32, f32) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(pane)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + rect.h - 60.0)
}

fn on_the_head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (f32, f32) {
    let head = spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0)
}

fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> Option<f32> {
    spots(cx, handle, "pane-place-").get(&PlaceView::probe(pane)).map(|at| at[2])
}

#[gpui_kit::test]
fn a_chip_that_a_running_plugin_put_is_in_the_head_of_every_pane_after_the_name_and_a_press_runs_its_command(cx: &mut TestAppContext) {
    // Two panes of 750 points: a tab's panes are halved one after the other, so that three would be 750, 375 and 375, and the head of 375 has no room for a chip.
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    assert!(spots(cx, handle, "pane-place-").is_empty(), "no chip until a plugin puts one");
    let said = PlaceChip { icon: "check".into(), tone: Some(Tone::Warn), command: Some("sync".into()), tip: "Push the branch".into(), ..chip("3 ahead") };
    put(cx, handle, &workspace, "chips", Some(said));
    let (chips, heads, names, closes) = (spots(cx, handle, "pane-place-"), spots(cx, handle, "pane-head-"), spots(cx, handle, "pane-head-name-"), spots(cx, handle, "pane-close-"));
    assert_eq!(chips.len(), 2, "the chip is the plugin's, and the head of each pane has it: {chips:?}");
    let apart = |a: [f32; 4], b: [f32; 4]| a[0] + a[2] <= b[0] + 0.5 || b[0] + b[2] <= a[0] + 0.5;
    for pane in [91, 92] {
        let (at, head) = (chips[&PlaceView::probe(pane)], heads[&format!("pane-head-{pane}")]);
        let (name, close) = (names[&format!("pane-head-name-{pane}")], closes[&format!("pane-close-{pane}")]);
        assert!(at[0] >= head[0] && at[0] + at[2] <= head[0] + head[2] + 0.5, "pane {pane}: the chip is in the head, between its sides: {at:?} in {head:?}");
        assert!(at[1] >= head[1] - 0.5 && at[1] + at[3] <= head[1] + head[3] + 0.5, "pane {pane}: and within its height: {at:?} in {head:?}");
        assert!(at[0] >= name[0], "pane {pane}: the chip stands after the name is begun, not before the tile: {at:?} / {name:?}");
        assert!(apart(at, name) && apart(at, close), "pane {pane}: and over neither the name nor the close button: {at:?} / {name:?} / {close:?}");
        assert!(at[2] > 30.0 && at[3] > 10.0, "pane {pane}: it has a box: {at:?}");
    }
    // The report that scripts read says what the heads draw.
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("plugin place pane.chip: chips \"3 ahead\"") && report.contains("command=sync"), "{report}");
    // A press runs the plugin's command, for the pane whose head it is in.
    assert!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately().is_empty()));
    click(cx, handle, "pane-place-", "pane-place-92");
    assert_eq!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately()), [("chips".to_string(), "sync".to_string())]);
    // It goes when the plugin takes it away.
    put(cx, handle, &workspace, "chips", None);
    assert!(spots(cx, handle, "pane-place-").is_empty(), "the plugin took it away");
}

#[gpui_kit::test]
fn a_chip_with_no_command_is_only_said_and_a_press_on_it_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    put(cx, handle, &workspace, "chips", Some(PlaceChip { tone: Some(Tone::Bad), ..chip("2 failed") }));
    assert!(width_of(cx, handle, 91).is_some());
    click(cx, handle, "pane-place-", "pane-place-91");
    assert!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately().is_empty()), "a chip that says something and runs nothing");
}

#[gpui_kit::test]
fn a_warning_or_a_fault_is_drawn_at_rest_and_the_other_tones_come_with_the_pointer_on_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    let away = in_the_body_of(cx, &workspace, 91);
    for (tone, asks) in [(Some(Tone::Warn), true), (Some(Tone::Bad), true), (Some(Tone::Good), false), (Some(Tone::Info), false), (None, false)] {
        put(cx, handle, &workspace, "chips", Some(PlaceChip { tone, ..chip("x") }));
        point_at(cx, handle, away);
        assert_eq!(drawn(cx, handle, 91), asks, "{tone:?}: at rest, with the pointer in the body of the pane");
        // With the pointer on the band of the head the chip is drawn whatever its tone, and it does not move for it.
        let before = spots(cx, handle, "pane-place-")[&PlaceView::probe(91)];
        let on = on_the_head_of(cx, handle, 91);
        point_at(cx, handle, on);
        assert!(drawn(cx, handle, 91), "{tone:?}: the pointer is on the head");
        assert_eq!(spots(cx, handle, "pane-place-")[&PlaceView::probe(91)], before, "{tone:?}: nothing moves when the pointer comes");
        assert_eq!(drawn(cx, handle, 92), asks, "{tone:?}: the head the pointer is not on is as it was");
    }
}

#[gpui_kit::test]
fn a_window_that_shows_another_computer_draws_none_of_the_chips_and_a_plugin_that_does_not_run_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    put(cx, handle, &workspace, "chips", Some(chip("here")));
    assert!(width_of(cx, handle, 91).is_some() && width_of(cx, handle, 92).is_some());
    // The window shows a computer that is not this one: what its heads draw of plugins is what the plugins of the computer the person sits at made, so none of it is drawn here.
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.machine = Some("devbox".into());
        cx.notify();
    }));
    frames(cx, handle);
    assert!(spots(cx, handle, "pane-place-").is_empty(), "no chip in a window that shows another Computer");
    assert!(cx.update(|cx| workspace.read(cx).place_chip().is_none()));
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(!report.contains("plugin place"), "{report}");
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.machine = None;
        cx.notify();
    }));
    frames(cx, handle);
    assert!(width_of(cx, handle, 91).is_some(), "and it is there again where the window is this computer's");
    // A plugin that is not running shows nothing, whatever it said before; it shows it again when it runs.
    for status in [PluginStatus::Off, PluginStatus::Failed("exited".into()), PluginStatus::SafeMode, PluginStatus::NeedsApproval] {
        list(cx, handle, &workspace, vec![plugin("chips", status.clone())]);
        assert!(spots(cx, handle, "pane-place-").is_empty(), "{status:?}: no chip");
    }
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    assert!(width_of(cx, handle, 91).is_some(), "it runs again: its chip is there");
    // A plugin that is gone from the list has no chip when it comes back.
    list(cx, handle, &workspace, Vec::new());
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    assert!(spots(cx, handle, "pane-place-").is_empty(), "what a plugin that left had put is forgotten");
}

#[gpui_kit::test]
fn the_one_place_is_the_chip_of_the_first_running_plugin_that_has_one(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91], None, None);
    list(cx, handle, &workspace, vec![plugin("first", PluginStatus::Running), plugin("second", PluginStatus::Running)]);
    put(cx, handle, &workspace, "second", Some(PlaceChip { command: Some("two".into()), ..chip("second one") }));
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("plugin place pane.chip: second \"second one\""), "only the second has a chip: {report}");
    put(cx, handle, &workspace, "first", Some(PlaceChip { command: Some("one".into()), ..chip("first one") }));
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("plugin place pane.chip: first \"first one\"") && !report.contains("second one"), "the first plugin of the list has the place: {report}");
    click(cx, handle, "pane-place-", "pane-place-91");
    assert_eq!(cx.update(|cx| workspace.read(cx).plugin_state.asked_lately()), [("first".to_string(), "one".to_string())]);
    // When the first takes its chip away the second has the place.
    put(cx, handle, &workspace, "first", None);
    assert!(cx.update(|cx| workspace.read(cx).plugins_report()).contains("plugin place pane.chip: second"));
}

#[gpui_kit::test]
fn a_chip_with_a_picture_is_wider_by_the_picture_and_a_path_that_the_host_did_not_keep_is_never_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91], None, None);
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    put(cx, handle, &workspace, "chips", Some(chip("logo")));
    let plain = width_of(cx, handle, 91).expect("a chip");
    // A file that the host kept (a real one, in the host's own folder of checked pictures) is drawn before the words.
    std::fs::create_dir_all(picture::kept_dir()).expect("the host's folder of pictures");
    let file = picture::kept_dir().join("plugin-40-0000000000000001.png");
    std::fs::write(&file, crate::term_images::encode_uncompressed_png(4, 4, 6, &[200u8; 64]).expect("a PNG")).expect("a picture");
    let file = file.to_string_lossy().into_owned();
    let with = |file: &str| PlaceChip { picture: Some(picture::Picture { file: file.into(), width: 4, height: 4 }), ..chip("logo") };
    put(cx, handle, &workspace, "chips", Some(with(&file)));
    let kept = width_of(cx, handle, 91).expect("a chip with a picture");
    assert!(kept > plain + 10.0, "the picture takes its room before the words: {kept} against {plain}");
    let report = cx.update(|cx| workspace.read(cx).plugins_report());
    assert!(report.contains("picture=kept"), "{report}");
    // Any other path is not a picture of this window's: it is not opened, and the chip is the words alone.
    for outside in ["/etc/hosts", "/tmp/not-kept.png", "relative.png"] {
        put(cx, handle, &workspace, "chips", Some(with(outside)));
        assert_eq!(width_of(cx, handle, 91), Some(plain), "{outside}: a path that the host did not keep is never drawn");
    }
    // A chip that is a picture alone is drawn too, and one whose picture is refused by the window has nothing and is not drawn at all.
    put(cx, handle, &workspace, "chips", Some(PlaceChip { text: String::new(), ..with(&file) }));
    assert!(width_of(cx, handle, 91).is_some(), "a picture alone is a chip");
    put(cx, handle, &workspace, "chips", Some(PlaceChip { text: String::new(), ..with("/etc/hosts") }));
    assert!(width_of(cx, handle, 91).is_none(), "nothing the window may draw: no chip");
    let _ = std::fs::remove_file(&file);
}

#[gpui_kit::test]
fn a_head_with_no_room_for_the_chip_has_a_line_for_its_command_in_the_menu_of_the_pane(cx: &mut TestAppContext) {
    // Four panes of 300 points: the head of a pane that has a name and a state has no room for the chip at that width, and its menu has the line.
    let (_guard, handle, workspace) = scene(cx, 1200.0, &[91, 92, 93, 94], None, None);
    list(cx, handle, &workspace, vec![plugin("chips", PluginStatus::Running)]);
    let said = PlaceChip { command: Some("sync".into()), ..chip("a chip with some words in it that does not fit") };
    put(cx, handle, &workspace, "chips", Some(said));
    let rows_of = |cx: &mut TestAppContext, pane: PaneId| cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx).into_iter().map(|row| row.1).collect::<Vec<_>>());
    // Wherever the head draws the chip its menu has no second line for it; wherever it does not, the menu has one.
    for width in [1500.0_f32, 900.0, 600.0, 420.0, 300.0, 220.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        let settle = std::time::Duration::from_millis(600);
        cx.executor().advance_clock(settle);
        crate::widgets::advance_clock(settle);
        frames(cx, handle);
        for pane in [91, 92, 93, 94] {
            let drawn = spots(cx, handle, "pane-place-").contains_key(&PlaceView::probe(pane));
            let has_row = rows_of(cx, pane).iter().any(|key| key == "plugin-chips-place");
            assert_ne!(drawn, has_row, "width {width}, pane {pane}: the chip is in the head or its command is a line of the menu, never both and never neither");
        }
    }
}
