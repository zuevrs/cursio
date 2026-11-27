//! What the field offers to add, drawn as what it is (design7_context_chips, A): an offer, and not a file that goes with the message. Each
//! suggestion is a ghost chip (a dashed outline and no fill, a `+`, a cross of its own) OVER the frame of the field, and a file that was attached
//! stays a solid card IN the frame. Since build125 the offers are ONE chip of the row over the field (`Files 3`, or `Error` for a command alone)
//! and the ghost chips are the list in its card, one under the other: pinned here are where the card stands, the chips as stops of the Tab key (and
//! where the ring goes when one is taken), their words, and how the row gives way to the list of `@` and the list to a narrow pane. That none of them
//! says anything to the agent until Send is `context_doors`.

use super::*;
use crate::chat::Detail;
use gpui_kit::AnyWindowHandle;
use std::collections::BTreeMap;

/// A project of this run's own (`a_project`: `src/lib.rs` and `README.md`) and these files more, each with a line in it.
fn project_with(name: &str, more: &[&str]) -> PathBuf {
    let dir = a_project(name);
    for file in more {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, format!("// {file}\n")).unwrap();
    }
    dir
}

/// A Thread in `dir` that read these files in this order and then ran `failed`, where that names a command, which ended with 101. The turn
/// is over unless it is `working` (then the working line stands on the edge of the card).
fn thread_that_read(dir: &Path, session: &str, files: &[&str], failed: Option<&str>, working: bool) -> Vec<Event> {
    let mut said = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some(session.into()) },
        Event::User { text: "look at them".into(), queued: false, files: Vec::new() },
        Event::Started,
    ];
    for (n, file) in files.iter().enumerate() {
        let id = format!("r{n}");
        said.push(Event::ToolBegan { id: id.clone(), title: format!("Read {file}"), kind: "read".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded { id, title: format!("Read {file}"), ok: true, details: vec![Detail::File((*file).into())], stopped: false });
    }
    if let Some(command) = failed {
        said.push(Event::ToolBegan { id: "x0".into(), title: command.into(), kind: "execute".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded { id: "x0".into(), title: command.into(), ok: false, details: vec![Detail::Exit(101)], stopped: false });
    }
    if !working {
        said.push(Event::Said { text: "Done with that.".into(), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The path that a file of `dir` has once it is attached (what a press on its chip makes of the relative name).
fn path_of(dir: &Path, file: &str) -> String {
    dir.join(file).to_string_lossy().into_owned()
}

/// The boxes of the chips that are drawn, in the order of the row: the files, and after them the command that failed.
fn chips_of(seen: &Boxes) -> Vec<(f32, f32, f32, f32)> {
    (0..3).filter_map(|ix| seen.get(&format!("chat-suggest-file-{ix}")).copied()).chain(seen.get("chat-suggest-error").copied()).collect()
}

/// A key, and the frame that follows it.
fn press(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

/// Where the keyboard is: the name of the stop of the Tab key that has it, `field` for the field to write in, or `nowhere`.
fn at(window: &Window, view: &Entity<ChatView>, cx: &App) -> String {
    if let Some(name) = crate::controls::stop_here(window) {
        return name;
    }
    if view.read(cx).focus.is_focused(window) { "field".to_string() } else { "nowhere".to_string() }
}

/// The keyboard put in the field to write in, as it is when a conversation opens and after a message was sent.
fn to_the_field(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    let focus = view.read(cx).focus.clone();
    window.focus(&focus, cx);
    window.render_frame(cx);
}

#[gpui_kit::test]
fn suggested_files_are_one_chip_of_the_row_whose_card_lists_them_as_ghost_chips_over_the_frame_and_an_attached_file_is_a_card_in_it(cx: &mut TestAppContext) {
    let dir = project_with("ghost-row", &["src/main.rs"]);
    let said = thread_that_read(&dir, "s-ghost-row", &["src/lib.rs", "src/main.rs", "README.md"], None, false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        // The three files that were read are ONE chip of the row, and nothing of the list is drawn until it is pressed.
        let shut = drawn_at(window, cx, 860.0);
        assert!(shut.contains_key("chat-foot-chip-files"), "the files are a chip of the row: {:?}", names_with(&shut, "chat-"));
        assert!(chips_of(&shut).is_empty(), "the list is in the card of the chip, which is shut: {:?}", names_with(&shut, "chat-suggest"));
        let seen = drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0);
        let frame = seen["chat-field"];
        let chips = chips_of(&seen);
        assert_eq!(chips.len(), 3, "the three files that were read are offered: {:?}", names_with(&seen, "chat-"));
        for (ix, chip) in chips.iter().enumerate() {
            assert!(chip.1 + chip.3 <= frame.1 + 0.5, "chip {ix} stands over the frame of the field and not in it: {chip:?}, the frame {frame:?}");
            assert!((chip.3 - CHIP).abs() <= 0.5, "chip {ix} is {CHIP} high, a line of its own: {chip:?}");
        }
        // One under the other in the card, at one left edge, a gap apart, and `Add all` under them.
        assert!(chips.windows(2).all(|two| (two[0].0 - two[1].0).abs() <= 0.5 && (two[1].1 - two[0].1 - (CHIP + S1)).abs() <= 0.5), "the chips are a list: {chips:?}");
        assert!(seen.contains_key("chat-suggest-add-all"), "more than one file has Add all: {:?}", names_with(&seen, "chat-suggest"));
        assert!(names_with(&seen, "chat-file-").is_empty(), "nothing is attached, so there is no card in the frame: {:?}", names_with(&seen, "chat-file-"));

        // A press takes the first chip: a card in the frame now, a solid one, and the two chips that are left stay in the list over the frame.
        click_on(window, cx, "chat-suggest-file-0");
        // A file in the card makes it the stacked one, which it goes to over a glide: read at its end.
        super::field_glide::settle(window, cx);
        let after = drawn_again(window, cx);
        let (frame, card) = (after["chat-field"], after.get("chat-file-0").copied().unwrap_or_else(|| panic!("the file is a card: {:?}", names_with(&after, "chat-"))));
        assert!(
            card.0 >= frame.0 - 0.5 && card.0 + card.2 <= frame.0 + frame.2 + 0.5 && card.1 >= frame.1 - 0.5 && card.1 + card.3 <= frame.1 + frame.3 + 0.5,
            "an attached file is a card in the frame: {card:?} in {frame:?}"
        );
        let left = chips_of(&after);
        assert_eq!(left.len(), 2, "the chip that was taken is gone: {:?}", names_with(&after, "chat-suggest"));
        assert!(left.iter().all(|chip| chip.1 + chip.3 <= frame.1 + 0.5), "the chips that are left still stand over the frame: {left:?} {frame:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chips_are_stops_of_the_tab_key_and_enter_and_space_take_one_with_the_ring_going_on_to_the_one_that_moves_up(cx: &mut TestAppContext) {
    let dir = project_with("ghost-keys", &["src/main.rs"]);
    let said = thread_that_read(&dir, "s-ghost-keys", &["src/lib.rs", "src/main.rs", "README.md"], None, false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // The chips are in the card of the chip `Files` (build125), and are stops of the Tab key where the card is open; the chip of the row is none.
        let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0);
        to_the_field(window, cx, &view);
        assert_eq!(at(window, &view, cx), "field");

        // Shift+Tab from the field goes back to the last chip, and again to the one before it: the order of the screen.
        press(window, cx, "shift-tab");
        assert_eq!(at(window, &view, cx), "chat-suggest-file-2", "Shift+Tab from the field reaches the last chip");
        press(window, cx, "shift-tab");
        assert_eq!(at(window, &view, cx), "chat-suggest-file-1", "and then the one before it");

        // Enter takes the file of the chip that has the ring (src/main.rs). The chip after it moves up into its place and the ring goes with it.
        press(window, cx, "enter");
        assert_eq!(view.read(cx).attached(), vec![path_of(&dir, "src/main.rs")]);
        assert_eq!(at(window, &view, cx), "chat-suggest-file-1", "the ring is on the chip that moved up into the place of the one that was taken");

        // Space takes that one (src/lib.rs). Only README.md is left, in the first place, and the place that had the ring has no chip now: the
        // keyboard is back in the field, where a person writes, and not on a stop that is gone.
        press(window, cx, "space");
        assert_eq!(view.read(cx).attached(), vec![path_of(&dir, "src/main.rs"), path_of(&dir, "src/lib.rs")]);
        assert_eq!(at(window, &view, cx), "field", "no chip is left at the place that had the ring: the keyboard is in the field");

        // The chip that is left is a stop too, and with the last one taken nothing is left to stop at.
        press(window, cx, "shift-tab");
        assert_eq!(at(window, &view, cx), "chat-suggest-file-0");
        press(window, cx, "enter");
        assert_eq!(view.read(cx).attached().len(), 3);
        assert_eq!(at(window, &view, cx), "field");
        assert!(drawn_again(window, cx).keys().all(|name| !name.starts_with("chat-suggest")), "no chip is left");
        assert!(said_so().is_empty(), "a key on a chip says nothing to the agent: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_of_the_failed_command_is_a_stop_too_and_enter_on_it_puts_its_words_in_the_field_and_the_keyboard_stays_where_a_person_writes(cx: &mut TestAppContext) {
    let dir = project_with("ghost-error-key", &[]);
    let said = thread_that_read(&dir, "s-ghost-error-key", &["src/lib.rs"], Some("cargo test"), false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0);
        to_the_field(window, cx, &view);
        press(window, cx, "shift-tab");
        assert_eq!(at(window, &view, cx), "chat-suggest-error", "the command that failed is the last chip, and the first that Shift+Tab reaches");
        press(window, cx, "enter");
        assert_eq!(view.read(cx).draft(cx), "Fix `cargo test` (exit 101)", "the words are in the field, for the person to read");
        assert!(said_so().is_empty(), "and nothing is said: {:?}", said_so());
        assert_eq!(at(window, &view, cx), "field", "the chip is gone, and the keyboard is in the field with the words in it");
        press(window, cx, "shift-tab");
        assert_eq!(at(window, &view, cx), "chat-suggest-file-0", "the file's chip is the one that is left to stop at");
    })
    .unwrap();
}

/// The key back from the field (`ChatFieldBack`, Option-Shift-Tab; a window test does not run `app.rs`'s keymap, so the action is what is dispatched) is the Thread's: from the field it goes to the
/// last chip, and from a chip on to the chip before it. It was the field's own handler once, which a chip over the field is outside of: the second press did nothing (`chat_chips_keys_gui.sh`,
/// found red by the tail of f826).
#[gpui_kit::test]
fn the_key_back_from_the_field_goes_on_from_a_chip_to_the_chip_before_it(cx: &mut TestAppContext) {
    let dir = project_with("ghost-field-back", &["src/main.rs"]);
    let said = thread_that_read(&dir, "s-ghost-field-back", &["src/lib.rs", "src/main.rs"], Some("cargo test"), false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0);
        to_the_field(window, cx, &view);
        assert_eq!(at(window, &view, cx), "field");
    })
    .unwrap();
    for (press_no, want) in ["chat-suggest-error", "chat-suggest-file-1", "chat-suggest-file-0"].into_iter().enumerate() {
        dispatch_action(cx, handle, Box::new(crate::actions::ChatFieldBack));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(at(window, &view, cx), want, "press {} of the key back reaches {want}", press_no + 1);
        })
        .unwrap();
    }
    assert!(said_so().is_empty(), "a key that only moves the keyboard says nothing to the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn the_row_is_not_drawn_while_the_list_of_an_at_is_open_but_keeps_its_place_and_is_drawn_again_when_the_list_is_shut(cx: &mut TestAppContext) {
    let dir = project_with("ghost-at", &[]);
    let said = thread_that_read(&dir, "s-ghost-at", &["src/lib.rs", "README.md"], Some("cargo test"), false);
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let at_rest = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    assert!(at_rest.contains_key("chat-foot-chip-files"), "two files and the command are one chip of the row: {:?}", names_with(&at_rest, "chat-foot"));
    // A box that is held back is measured all the same (it keeps its room): what a test is told of it is the opacity it is drawn at.
    let drawn_at_opacity = |name: &str| crate::probe::drawn_of(name).map(|drawn| drawn.4);
    assert_eq!(drawn_at_opacity("chat-foot-chip-files"), Some(1.0), "the chip is drawn at rest");

    cx.update_window(handle, |_, window, cx| {
        to_the_field(window, cx, &view);
        view.update(cx, |view, cx| view.add_text("@", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(cx.update_entity(&view, |view, _| view.offers().is_some()), "the list of `@` is open");
        let open = drawn_again(window, cx);
        assert_eq!(drawn_at_opacity("chat-foot-chip-files"), Some(0.0), "the list stands over the row, and the chip is not drawn beside it");
        assert!((open["chat-field"].1 - at_rest["chat-field"].1).abs() <= 0.5, "the row keeps its room, so the field does not move: {:?} {:?}", open["chat-field"], at_rest["chat-field"]);
        let (was, is) = (at_rest["chat-foot-chip-files"], open["chat-foot-chip-files"]);
        assert!((was.1 - is.1).abs() <= 0.5 && (was.0 - is.0).abs() <= 0.5, "and the chip keeps its place: {was:?} {is:?}");
        // Escape is bound to `OfferClose` by `app.rs`, which a window test does not run: the list is shut as that action shuts it (the script
        // `chat_chips_keys_gui.sh` presses the key).
        view.update(cx, |view, cx| view.offer_close(cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(cx.update_entity(&view, |view, _| view.offers().is_none()), "the list is shut");
        let back = drawn_again(window, cx);
        assert_eq!(drawn_at_opacity("chat-foot-chip-files"), Some(1.0), "the chip is drawn again when the list is shut");
        let (was, is) = (at_rest["chat-foot-chip-files"], back["chat-foot-chip-files"]);
        assert!((was.0 - is.0).abs() <= 0.5 && (was.1 - is.1).abs() <= 0.5 && (was.2 - is.2).abs() <= 0.5, "in the place it had: {was:?} {is:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn two_files_of_one_name_show_their_folder_and_one_alone_shows_its_name_only(cx: &mut TestAppContext) {
    let dir = project_with("ghost-dup", &["docs/lib.rs"]);
    let said = thread_that_read(&dir, "s-ghost-dup", &["docs/lib.rs", "src/lib.rs"], None, false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let both = drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0);
        let chips = chips_of(&both);
        assert_eq!(chips.len(), 2, "{:?}", names_with(&both, "chat-suggest"));
        // The one that is left when the other is turned away is called by its bare name: it is narrower by the folder it no longer shows.
        click_on(window, cx, "chat-suggest-file-1-dismiss");
        let alone = drawn_again(window, cx);
        let lone = alone["chat-suggest-file-0"];
        assert!(chips[0].2 > lone.2 + 10.0, "with another file of its name it shows its folder ({} wide) and alone it does not ({} wide)", chips[0].2, lone.2);
    })
    .unwrap();
}

#[gpui_kit::test]
fn at_320_points_the_three_chips_of_the_card_stand_one_under_the_other_as_in_a_wide_pane_and_none_is_cut_or_leaves_the_column_of_the_field(cx: &mut TestAppContext) {
    // Pinned to the new fact (build125): the chips were a row that wrapped to a second at 320 points; they are the list of a card, so they are one under the
    // other at every width, and it is the width that a narrow pane takes from none of them.
    let dir = project_with("ghost-320", &["src/main.rs"]);
    let said = thread_that_read(&dir, "s-ghost-320", &["src/lib.rs", "src/main.rs", "README.md"], None, false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let wide = chips_of(&drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0));
        let narrow = drawn_at(window, cx, 320.0);
        let (frame, chips) = (narrow["chat-field"], chips_of(&narrow));
        assert_eq!((wide.len(), chips.len()), (3, 3), "{:?}", names_with(&narrow, "chat-suggest"));
        let mut rows: Vec<f32> = chips.iter().map(|chip| chip.1).collect();
        rows.sort_by(f32::total_cmp);
        rows.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        assert_eq!(rows.len(), 3, "the chips are one under the other: {chips:?}");
        assert!(rows.windows(2).all(|two| (two[1] - two[0] - (CHIP + S1)).abs() <= 0.5), "the rows are CHIP apart and S1 between: {rows:?}");
        for (chip, natural) in chips.iter().zip(&wide) {
            assert!((chip.2 - natural.2).abs() <= 0.5, "no chip is cut: it is as wide as it is in a wide pane ({chip:?} against {natural:?})");
            assert!(chip.0 >= frame.0 - 0.5 && chip.0 + chip.2 <= frame.0 + frame.2 + 0.5, "none leaves the column of the field: {chip:?} against {frame:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chip_that_is_wider_than_the_pane_shrinks_to_it_and_keeps_its_cross_in_view(cx: &mut TestAppContext) {
    let dir = project_with("ghost-narrow", &[]);
    let said = thread_that_read(&dir, "s-ghost-narrow", &["src/lib.rs"], Some("cargo test --release --features offscreen chat_ui"), false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let wide = drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0);
        let narrow = drawn_at(window, cx, 320.0);
        let (frame, chip, cross) = (narrow["chat-field"], narrow["chat-suggest-error"], narrow["chat-suggest-error-dismiss"]);
        assert!(wide["chat-suggest-error"].2 > frame.2, "the chip would be wider than the column of the field ({}), and that is what is mended: it is {} wide", frame.2, wide["chat-suggest-error"].2);
        assert!(chip.0 >= frame.0 - 0.5 && chip.0 + chip.2 <= frame.0 + frame.2 + 0.5, "the chip stays in the column of the field: {chip:?} against {frame:?}");
        assert!(cross.0 + cross.2 <= chip.0 + chip.2 + 0.5 && cross.0 >= chip.0, "and its cross is in it, in view: {cross:?} {chip:?}");
        assert!(narrow["chat-suggest-error-command"].2 < wide["chat-suggest-error-command"].2, "it is the command that gives way, cut with an ellipsis");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_working_line_stands_at_the_left_end_of_the_row_and_the_chip_of_the_files_after_it_clear_of_it(cx: &mut TestAppContext) {
    // Pinned to the new fact (build125): the working line stood on the edge of the card, S2 clear under the row of chips that was over the frame; with a chip
    // in the row it is the first thing in the row, and the chips come after it a gap apart on the same line.
    let dir = project_with("ghost-working", &[]);
    // The working line is the pill, which is drawn where the line under the last row does not say the work (A933a): while the agent waits for its provider.
    let said = super::pill_goes::with_the_pill(thread_that_read(&dir, "s-ghost-working", &["src/lib.rs", "README.md"], None, true));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let seen = drawn_at(window, cx, 860.0);
        let edge = seen.get("chat-edge").copied().unwrap_or_else(|| panic!("the turn is at work, so the working line is drawn: {:?}", names_with(&seen, "chat-")));
        let (row, chip) = (seen["chat-foot-row"], seen["chat-foot-chip-files"]);
        assert!(edge.0 + edge.2 + 8.0 <= chip.0 + 0.5, "the chip is after the working line with a gap between: {edge:?} {chip:?}");
        for (name, at) in [("the working line", edge), ("the chip", chip)] {
            assert!(at.1 >= row.1 - 0.5 && at.1 + at.3 <= row.1 + row.3 + 0.5, "{name} is in the row: {at:?} in {row:?}");
        }
        // Pinned to the newer fact (fix206): the row is ONE line on the card's top edge that keeps 8 points at each end (12 before A1013c, mended to the new fact: `STRIP_SIDE`),
        // and the working line is the first thing of it.
        assert!((edge.0 - (row.0 + crate::chat_ui::foot_chips::STRIP_SIDE)).abs() <= 0.5, "the working line is at the left end of the row, STRIP_SIDE in from it: {edge:?} {row:?}");
    })
    .unwrap();
}

// ---- the words ----

#[test]
fn the_tips_say_what_a_press_does_and_that_nothing_is_sent_until_send() {
    assert_eq!(file_chip_tip("src/lib.rs"), ("Add to your message", "src/lib.rs \u{b7} not sent until you press Send".to_string()));
    assert_eq!(error_chip_tip("cargo test", Some(101)), ("Add to your message", "cargo test exited with 101 \u{b7} not sent until you press Send".to_string()));
    assert_eq!(error_chip_tip("cargo test", None).1, "cargo test failed \u{b7} not sent until you press Send", "no exit code is said that the tool did not give");
}

#[test]
fn a_long_name_is_cut_in_its_middle_and_keeps_its_end_and_a_short_one_is_left_alone() {
    let long = "design-notes-for-the-error-recovery-of-the-parser-and-what-it-keeps-going-after.md";
    let cut = suggestion_name(long);
    assert_eq!(cut.chars().count(), 40, "{cut}");
    assert!(cut.starts_with("design-notes-for-the") && cut.ends_with("eeps-going-after.md") && cut.contains('\u{2026}'), "the start, the ellipsis and the end with its extension: {cut}");
    assert_eq!(suggestion_name("lib.rs"), "lib.rs");
    assert_eq!(suggestion_name(&"x".repeat(40)), "x".repeat(40), "a name of the most that a chip shows is left whole");
}

/// A frame is drawn twice, and the boxes of the names that start with `prefix` are read: left and top edge, width and height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget_named(prefix);
        window.render_frame(cx);
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                if !name.starts_with(prefix) {
                    return None;
                }
                let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
            })
            .collect()
    })
    .expect("the window is open")
}

/// The pointer, put on the middle of the control of this name as a hand rests on it, and for how long a tooltip waits: the box of the card of
/// the tooltip that comes up, if one does. The pointer goes away again before this returns.
fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Option<[f32; 4]> {
    let control = boxes(cx, handle, name).get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn"));
    let point_to = |cx: &mut TestAppContext, (x, y): (f32, f32)| {
        cx.update_window(handle, |_, window, cx| {
            let position = gpui_kit::point(px(x), px(y));
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    point_to(cx, (control[0] + control[2] / 2.0, control[1] + control[3] / 2.0));
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    let card = boxes(cx, handle, "tooltip").get("tooltip").copied();
    point_to(cx, (1.0, 1.0));
    cx.run_until_parked();
    card
}

#[gpui_kit::test]
fn a_rest_on_a_chip_brings_up_its_tip_and_a_rest_on_its_cross_brings_up_its_own(cx: &mut TestAppContext) {
    let dir = project_with("ghost-tip", &[]);
    let said = thread_that_read(&dir, "s-ghost-tip", &["src/lib.rs", "README.md"], None, false);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_with_card(window, cx, &view, "chat-foot-chip-files", 860.0);
    })
    .unwrap();
    assert!(rest_on(cx, handle, "chat-suggest-file-0").is_some(), "a rest on the chip brings up a tip");
    assert!(rest_on(cx, handle, "chat-suggest-file-0-dismiss").is_some(), "a rest on the cross brings up its own");
}
