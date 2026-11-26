//! The Changes list and the setting `file_icons` (`build148`): in `Calm` a row has no glyph before its name and nothing about it is as it was not; the
//! command of the palette goes to `Colour`, the key it writes is read back by the window, and the rows have their glyphs at once; the command again goes
//! back, the key is taken out of the file and the glyphs go with it. In `Colour` the glyph is 16 points and the row's gap, the name moves right by that and
//! by nothing else, no row grows taller and a name that was whole is still whole at 300, 410 and 700 points. What the Files tree draws for the same key is
//! pinned by `files_list`'s own test of the ink and by the picture `golden_files_tree_colour`.

use super::window_tests::five;
use super::*;
use crate::config::{Config, FileIcons};
use crate::config_edit::Pick;
use crate::palette::{Command, Show};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::rc::Rc;

/// What the window's rows say: for each row of `five` the box of the row, of its glyph (none in `Calm`) and of its name.
struct Rows {
    row: Vec<[f32; 4]>,
    icon: Vec<Option<[f32; 4]>>,
    name: Vec<[f32; 4]>,
}

fn rows_of(boxes: &BTreeMap<String, [f32; 4]>) -> Rows {
    let at = |prefix: &str, ix: usize| boxes.get(&format!("{prefix}{ix}")).copied();
    Rows {
        row: (0..5).map(|ix| at("change-", ix).unwrap_or_else(|| panic!("row {ix} is drawn: {:?}", boxes.keys().collect::<Vec<_>>()))).collect(),
        icon: (0..5).map(|ix| at("change-icon-", ix)).collect(),
        name: (0..5).map(|ix| at("change-name-", ix).unwrap_or_else(|| panic!("name {ix} is drawn: {:?}", boxes.keys().collect::<Vec<_>>()))).collect(),
    }
}

/// The panel `width` points wide, settled (it eases in and out in about 200 ms of the window's own clock), and its rows read.
fn read_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, width: f32) -> Rows {
    view.update(cx, |ws, _| ws.files.width = Some(files_panel::Made::Points(width)));
    for _ in 0..2 {
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        spots(cx, handle, "change-");
    }
    rows_of(&spots(cx, handle, "change-"))
}

/// What the shell does with a pick: the key is written into the text of the file, which is read again, and the window is told what it says.
fn written(cx: &mut TestAppContext, view: &Entity<Workspace>, text: &str, pick: &Pick) -> String {
    let text = crate::config_edit::apply(text, &pick.changes()).expect("the file takes the key");
    let config = Config::parse(&text).expect("the file reads");
    view.update(cx, |ws, cx| ws.apply_config(&config, cx));
    cx.run_until_parked();
    text
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(command, window, cx))).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_command_writes_the_key_and_the_rows_have_their_glyphs_at_once_and_going_back_takes_the_key_out_and_the_glyphs_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    let heard = Rc::new(std::cell::RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    let title = |cx: &mut TestAppContext| view.read_with(cx, |ws, _| ws.command_entry(Command::ToggleFileIcons, &[])).title;
    // Calm, as the file says nothing: five rows and no glyph in any of them.
    let calm = read_at(cx, handle, &view, 410.0);
    assert!(calm.icon.iter().all(Option::is_none), "no row has a glyph before its name while the file says nothing: {:?}", calm.icon);
    assert_eq!(title(cx), "Use colour file icons");
    // The command asks the shell to write the key and draws nothing itself.
    run(cx, handle, &view, Command::ToggleFileIcons);
    assert_eq!(*heard.borrow(), [Pick::FileIcons(FileIcons::Colour)]);
    assert!(read_at(cx, handle, &view, 410.0).icon.iter().all(Option::is_none), "until the file says it");
    // The file says it: the key is one line at the top, and the rows have their glyphs in the next frame.
    let text = written(cx, &view, crate::config::TEMPLATE, &heard.borrow()[0]);
    assert!(text.lines().any(|line| line == "file_icons = \"colour\""), "{text}");
    let colour = read_at(cx, handle, &view, 410.0);
    assert!(colour.icon.iter().all(Option::is_some), "every row has its glyph: {:?}", colour.icon);
    let entry = view.read_with(cx, |ws, _| ws.command_entry(Command::ToggleFileIcons, &[]));
    assert_eq!((entry.title.as_str(), entry.show), ("Use calm file icons", Show::On), "the row of the palette says what a press does now");
    // The command again goes back: the pick takes the key out, and the window is as it was.
    run(cx, handle, &view, Command::ToggleFileIcons);
    assert_eq!(heard.borrow().last(), Some(&Pick::FileIcons(FileIcons::Calm)));
    let back = written(cx, &view, &text, heard.borrow().last().unwrap());
    assert!(!back.lines().any(|line| line.starts_with("file_icons")), "calm takes the key out of the file:\n{back}");
    assert_eq!(Config::parse(&back).unwrap().file_icons, FileIcons::Calm);
    let after = read_at(cx, handle, &view, 410.0);
    assert!(after.icon.iter().all(Option::is_none), "the glyphs are gone: {:?}", after.icon);
    assert_eq!((after.row, after.name), (calm.row, calm.name), "and every row and every name is where it was");
}

#[gpui_kit::test]
fn colour_puts_the_glyph_before_the_name_and_moves_the_name_by_it_and_by_nothing_else_at_324_410_and_700_points(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    // 16 points of glyph, and the gap that the row puts between what stands in it.
    let moves = crate::controls::ICON + crate::design::SM;
    // Mended to the new fact (his A1089a, rule 8): the panel is never under 324 points (`PANEL_LEAST`), where the narrowest read here was 300.
    for width in [324.0, 410.0, 700.0] {
        view.update(cx, |ws, cx| ws.apply_config(&Config::default(), cx));
        let calm = read_at(cx, handle, &view, width);
        view.update(cx, |ws, cx| ws.apply_config(&Config { file_icons: FileIcons::Colour, ..Config::default() }, cx));
        let colour = read_at(cx, handle, &view, width);
        let whole = cx
            .update_window(handle, |_, window, _| {
                let run = window.text_style().to_run("mod_0.rs".len());
                f32::from(window.text_system().shape_line(SharedString::from("mod_0.rs".to_string()), px(13.0), &[run], None).width) / crate::scale::factor()
            })
            .expect("the window is open");
        for ix in 0..5 {
            let (row, icon) = (colour.row[ix], colour.icon[ix].unwrap_or_else(|| panic!("row {ix} has its glyph at {width} points")));
            assert_eq!(colour.row[ix][3], calm.row[ix][3], "row {ix} is as tall as it was at {width} points");
            assert_eq!(colour.row[ix][2], calm.row[ix][2], "and as wide");
            assert!((icon[2] - crate::controls::ICON).abs() < 0.5 && (icon[3] - crate::controls::ICON).abs() < 0.5, "the glyph is 16 points: {icon:?}");
            assert!(icon[1] >= row[1] && icon[1] + icon[3] <= row[1] + row[3] + 0.5, "the glyph is inside its row: {icon:?} {row:?}");
            let (before, after) = (calm.name[ix], colour.name[ix]);
            assert!((after[0] - before[0] - moves).abs() < 0.5, "the name moves right by the glyph and the gap at {width} points: {before:?} {after:?}");
            assert!((icon[0] + icon[2] + crate::design::SM - after[0]).abs() < 0.5, "the glyph stands before the name with the row's gap: {icon:?} {after:?}");
            // A name that was whole is whole: the box of `mod_N.rs` is the width of its letters in both.
            if before[2] >= whole - 0.5 {
                assert!(after[2] >= whole - 0.5, "the name of row {ix} was whole and is cut at {width} points: {before:?} {after:?} (whole is {whole:.1})");
            }
        }
    }
}
