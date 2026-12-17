//! Who has the keyboard while it moves between the panes of a window, and where what is typed, composed, pasted, undone or put on a pane for later goes meanwhile (the owner's A1537). One window of GPUI's
//! test platform, with the keys of the system that runs the test (`chords::as_the_system`: a PC's on Windows): a shell and two Threads side by side in the first tab, and a shell in the second. Nothing
//! runs in the panes (stand-ins; a Thread is a pane that was told what an agent says). Every key goes through the window's own input path (`dispatch_keystroke`: the keymap first, then the text to the
//! handler of the element that has the keyboard), the clipboard is the test platform's own memory, an input method is told as it tells (`replace_and_mark_text_in_range` for what it is composing,
//! `replace_text_in_range` for what ends it), and what a shell was sent is read from its `Terminal`. No real keyboard layout, input method or clipboard is used or changed: a Russian letter is the event that
//! Windows makes of it, the key it is on and the text that its layout makes of it. What a real input method does when the keyboard leaves a field it is composing in is for a device, and is not said here.
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use crate::testkit::{chords, steps};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::run;
use crate::workspace::popover_kit::{click_at, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ClipboardEntry, ClipboardItem, EntityInputHandler as _, ExternalPaths, Keystroke, Modifiers, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

/// The shell, the two Threads and the shell of the second tab. The first three are one tab, in a row; the keyboard starts in the shell.
const SHELL: PaneId = 1;
const ASK: PaneId = 2;
const OTHER: PaneId = 3;
const BEHIND: PaneId = 4;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the agent says of a session that is ready: a question and its answer, so that the Thread has rows and a field, and takes pictures.
fn a_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("owner-{pane}")) },
        crate::chat::Event::Takes { image: true },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of 1500 by 700 with the tabs described above, drawn, the keyboard in the shell of the first.
fn scene(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL, ASK, OTHER], "owner", window, cx);
        tab_of(&mut ws, &[BEHIND], "behind", window, cx);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for pane in [ASK, OTHER] {
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(pane), cx)));
    }
    cx.run_until_parked();
    steps::settle(cx, handle);
    give(cx, handle, &workspace, SHELL);
    (guard, handle, workspace)
}

/// The keyboard goes to `pane` as a key of the rail or a click on a disc sends it.
fn give(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    run(cx, handle, workspace, |ws, window, cx| ws.focus_pane(pane, window, cx));
}

/// A frame is drawn twice, so that what the window asks of the next frame (`sync_focus`) is done.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Whether the window reads its keys as a PC's.
fn pc() -> bool {
    crate::os_words::windows_keys()
}

/// The chords that move the keyboard between the panes, as the system of the test has them.
fn pane_right() -> &'static str {
    if pc() { "alt-right" } else { "alt-cmd-right" }
}
fn pane_left() -> &'static str {
    if pc() { "alt-left" } else { "alt-cmd-left" }
}
fn pane_next() -> &'static str {
    if pc() { "ctrl-shift-]" } else { "cmd-]" }
}
fn pane_previous() -> &'static str {
    if pc() { "ctrl-shift-[" } else { "cmd-[" }
}

/// The pane that the tab in front says has the keyboard.
fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The panes that have the keyboard in what they take it with: a Thread's field, a Terminal's screen, and the screen that a Thread has under it (which never should).
fn holders(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        let mut held: Vec<PaneId> = ws.panes.iter().filter(|(_, pane)| pane.holds_keyboard(window, cx) || pane.view.read(cx).focus.is_focused(window)).map(|(id, _)| *id).collect();
        held.sort_unstable();
        held
    })
    .expect("the window is open")
}

/// What a pane was given: what is in its field to write in, what its program was sent (a shell's keys and words; for a Thread the screen that is under it), and the files that go with its next message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Seen {
    draft: String,
    sent: String,
    files: Vec<String>,
}

fn seen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> BTreeMap<PaneId, Seen> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes
            .iter()
            .map(|(id, pane)| {
                let sent = String::from_utf8_lossy(&pane.terminal.read(cx).written_bytes().concat()).into_owned();
                let (draft, files) = match pane.chat.as_ref() {
                    Some(chat) => (chat.read(cx).draft(cx), chat.read(cx).attached()),
                    None => (String::new(), Vec::new()),
                };
                (*id, Seen { draft, sent, files })
            })
            .collect()
    })
}

/// The keyboard is in `who` and in no other pane, and the tab says so.
fn owner_is(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, step: &str, who: PaneId) {
    frames(cx, handle);
    assert_eq!(holders(cx, handle, workspace), [who], "{step}: the panes that have the keyboard");
    assert_eq!(focused(cx, workspace), who, "{step}: the pane that the tab in front says has it");
}

/// A key that types text, as the system hands it to the app: the key it is on, and the text that the layout makes of it.
#[derive(Clone, Copy)]
struct Letter {
    key: &'static str,
    typed: &'static str,
    shift: bool,
}

const LATIN_Q: Letter = Letter { key: "q", typed: "q", shift: false };

fn type_key(cx: &mut TestAppContext, handle: AnyWindowHandle, letter: Letter) {
    cx.update_window(handle, |_, window, cx| {
        let modifiers = Modifiers { shift: letter.shift, ..Modifiers::none() };
        window.dispatch_keystroke(Keystroke { modifiers, key: letter.key.to_string(), key_char: Some(letter.typed.to_string()) }, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// `letter` is typed and what it adds is added once to `who` and to no pane else: a Thread's field gets it (and the screen under the Thread nothing), a shell is sent it.
fn lands_only_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, step: &str, who: PaneId, letter: Letter) {
    let thread = cx.update(|cx| workspace.read(cx).panes[&who].shows_chat());
    let before = seen(cx, workspace);
    type_key(cx, handle, letter);
    let after = seen(cx, workspace);
    for (pane, now) in &after {
        let was = &before[pane];
        let wanted = if *pane != who {
            was.clone()
        } else if thread {
            Seen { draft: format!("{}{}", was.draft, letter.typed), ..was.clone() }
        } else {
            Seen { sent: format!("{}{}", was.sent, letter.typed), ..was.clone() }
        };
        assert_eq!(*now, wanted, "{step}: {} was typed {:?}; pane {pane} {}", if thread { "a Thread's field" } else { "a shell" }, letter.typed, if *pane == who { "has the keyboard" } else { "has not" });
    }
}

/// None of the panes of the window was given something that has `needle` in it.
fn nobody_has(cx: &mut TestAppContext, workspace: &Entity<Workspace>, step: &str, needle: &str) {
    for (pane, now) in seen(cx, workspace) {
        assert!(!now.draft.contains(needle) && !now.sent.contains(needle) && !now.files.iter().any(|file| file.contains(needle)), "{step}: pane {pane} was given {needle:?}: {now:?}");
    }
}

/// A press on the screen of `pane`, as the hand makes it: across the middle of its head, and well below it.
fn click_in(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) {
    let head = spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    click_at(cx, handle, head[0] + head[2] / 2.0, head[1] + head[3] + 150.0);
    steps::settle(cx, handle);
}

#[gpui_kit::test]
fn the_keyboard_is_in_one_pane_after_each_way_of_moving_it_and_what_is_typed_goes_only_there(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        let check = |cx: &mut TestAppContext, step: &str, who: PaneId| {
            owner_is(cx, handle, &workspace, step, who);
            lands_only_in(cx, handle, &workspace, step, who, LATIN_Q);
        };
        check(cx, "the start", SHELL);

        // The keys of the pane beside, and the keys that go on and back through the panes of the tab in their order.
        steps::press_keys(cx, handle, pane_right());
        check(cx, "the key for the pane on the right", ASK);
        steps::press_keys(cx, handle, pane_right());
        check(cx, "the key for the pane on the right, again", OTHER);
        steps::press_keys(cx, handle, pane_right());
        check(cx, "the key for the pane on the right where there is none", OTHER);
        steps::press_keys(cx, handle, pane_left());
        check(cx, "the key for the pane on the left", ASK);
        steps::press_keys(cx, handle, pane_left());
        check(cx, "the key for the pane on the left, again", SHELL);
        steps::press_keys(cx, handle, pane_next());
        check(cx, "next pane", ASK);
        steps::press_keys(cx, handle, pane_next());
        check(cx, "next pane, again", OTHER);
        steps::press_keys(cx, handle, pane_next());
        check(cx, "next pane after the last", SHELL);
        steps::press_keys(cx, handle, pane_previous());
        check(cx, "previous pane before the first", OTHER);

        // A pane asked for by its number (a disc of the rail, a bell, the palette), and a press on the screen of the shell.
        give(cx, handle, &workspace, ASK);
        check(cx, "asked for by number", ASK);
        click_in(cx, handle, SHELL);
        check(cx, "a press on the screen of the shell", SHELL);

        // The other tab, and back: each tab remembers the pane that had the keyboard in it.
        run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(1, window, cx));
        check(cx, "the other tab", BEHIND);
        run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(0, window, cx));
        check(cx, "back to the first tab", SHELL);

        // The pane that had it before, across the tabs and then inside the one that is in front.
        run(cx, handle, &workspace, |ws, window, cx| ws.go_to_recent_pane(false, window, cx));
        check(cx, "go to recent pane (it was in the other tab)", BEHIND);
        run(cx, handle, &workspace, |ws, window, cx| ws.go_to_recent_pane(false, window, cx));
        check(cx, "go to recent pane, back again", SHELL);
        run(cx, handle, &workspace, |ws, window, cx| ws.go_to_recent_pane(true, window, cx));
        let recent = focused(cx, &workspace);
        assert_ne!(recent, SHELL, "go to recent pane in the tab leaves the pane that has the keyboard for another pane of the tab");
        assert_ne!(recent, BEHIND, "and stays in the tab");
        check(cx, "go to recent pane in the tab", recent);

        // A zoom: the pane is alone on the screen and has the keyboard, and the panes that are not drawn are not given it; the zoom button of a pane that has not the keyboard makes it the pane that has.
        run(cx, handle, &workspace, move |ws, window, cx| ws.toggle_zoom(recent, window, cx));
        check(cx, "zoomed", recent);
        run(cx, handle, &workspace, move |ws, window, cx| ws.toggle_zoom(recent, window, cx));
        check(cx, "put back", recent);
        let beside = if recent == ASK { OTHER } else { ASK };
        run(cx, handle, &workspace, move |ws, window, cx| ws.toggle_zoom(beside, window, cx));
        check(cx, "the zoom button of a pane that had not the keyboard", beside);
        run(cx, handle, &workspace, move |ws, window, cx| ws.toggle_zoom(beside, window, cx));
        check(cx, "put back again", beside);

        // A pane that is zoomed is alone on the screen: the keys that go on through the panes leave the keyboard in a pane that is drawn (the zoom is let go of where they go to another), and what is typed arrives.
        run(cx, handle, &workspace, move |ws, window, cx| ws.toggle_zoom(beside, window, cx));
        check(cx, "zoomed once more", beside);
        for (keys, step) in [
            (pane_next(), "next pane with a pane zoomed"),
            (pane_previous(), "previous pane with a pane zoomed"),
            (pane_right(), "the key for the pane on the right with a pane zoomed"),
            (pane_left(), "the key for the pane on the left with a pane zoomed"),
        ] {
            steps::press_keys(cx, handle, keys);
            let now = focused(cx, &workspace);
            let zoomed = cx.update(|cx| workspace.read(cx).tabs[workspace.read(cx).active].zoomed);
            assert!(zoomed.is_none() || zoomed == Some(now), "{step}: the keyboard is in pane {now}, which is not the pane that is zoomed ({zoomed:?}) and so is not drawn");
            check(cx, step, now);
        }
        let zoomed = cx.update(|cx| workspace.read(cx).tabs[workspace.read(cx).active].zoomed);
        if let Some(id) = zoomed {
            run(cx, handle, &workspace, move |ws, window, cx| ws.toggle_zoom(id, window, cx));
        }
        let kept = focused(cx, &workspace);
        check(cx, "the zoom is let go of", kept);

        // A pane put away to the pile gives up the keyboard to a pane that is drawn, and is given nothing after it.
        let away = focused(cx, &workspace);
        run(cx, handle, &workspace, move |ws, window, cx| assert!(ws.park_pane(away, window, cx)));
        let after_park = focused(cx, &workspace);
        assert_ne!(after_park, away, "the pane that was put away has not the keyboard");
        check(cx, "a pane was put away", after_park);

        // A pane that is closed: the keyboard goes to a pane that is still there.
        run(cx, handle, &workspace, move |ws, window, cx| ws.close_pane_of_test(after_park, window, cx));
        let after_close = focused(cx, &workspace);
        assert_ne!(after_close, after_park, "the pane that was closed has not the keyboard");
        cx.update(|cx| assert!(!workspace.read(cx).panes.contains_key(&after_park), "the pane is closed"));
        check(cx, "a pane was closed", after_close);
    });
}

/// "привет": the keys that Windows names for the letters of the Russian layout are the Latin ones they are on (the text is what the layout makes of them).
const PRIVET: [Letter; 6] = [
    Letter { key: "g", typed: "п", shift: false },
    Letter { key: "h", typed: "р", shift: false },
    Letter { key: "b", typed: "и", shift: false },
    Letter { key: "d", typed: "в", shift: false },
    Letter { key: "t", typed: "е", shift: false },
    Letter { key: "n", typed: "т", shift: false },
];
const HELLO: [Letter; 5] = [
    Letter { key: "h", typed: "h", shift: false },
    Letter { key: "e", typed: "e", shift: false },
    Letter { key: "l", typed: "l", shift: false },
    Letter { key: "l", typed: "l", shift: false },
    Letter { key: "o", typed: "o", shift: false },
];

#[gpui_kit::test]
fn a_word_typed_in_russian_and_one_in_english_is_split_by_a_switch_of_pane_with_no_letter_lost_doubled_or_sent_to_a_neighbour(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        // The first letters of one word are the shell's, the keyboard goes on, and the rest are the Thread's; and the same the other way round, in the other layout's letters.
        for letter in &PRIVET[..3] {
            lands_only_in(cx, handle, &workspace, "the start of the Russian word, in the shell", SHELL, *letter);
        }
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "on to the Thread", ASK);
        for letter in &PRIVET[3..] {
            lands_only_in(cx, handle, &workspace, "the end of the Russian word, in the Thread", ASK, *letter);
        }
        steps::press_keys(cx, handle, pane_left());
        owner_is(cx, handle, &workspace, "back to the shell", SHELL);
        for letter in &HELLO[..2] {
            lands_only_in(cx, handle, &workspace, "the start of the English word, in the shell", SHELL, *letter);
        }
        steps::press_keys(cx, handle, pane_right());
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "on to the second Thread", OTHER);
        for letter in &HELLO[2..] {
            lands_only_in(cx, handle, &workspace, "the end of the English word, in the second Thread", OTHER, *letter);
        }
        // A capital is the key with Shift and the capital that the layout makes of it, and a word with a letter of each layout is the pane's alone.
        steps::press_keys(cx, handle, pane_left());
        owner_is(cx, handle, &workspace, "back to the first Thread", ASK);
        lands_only_in(cx, handle, &workspace, "a capital", ASK, Letter { key: "g", typed: "П", shift: true });
        lands_only_in(cx, handle, &workspace, "a Latin letter after it", ASK, Letter { key: "x", typed: "x", shift: false });
        lands_only_in(cx, handle, &workspace, "a Russian letter after that", ASK, Letter { key: "x", typed: "ч", shift: false });

        let all = seen(cx, &workspace);
        assert_eq!(all[&SHELL], Seen { sent: "приhe".to_string(), ..Seen::default() }, "the shell was sent the letters that were typed while it had the keyboard, and no others");
        assert_eq!(all[&ASK], Seen { draft: "ветПxч".to_string(), ..Seen::default() }, "the first Thread has the letters that were typed while it had the keyboard, in their order");
        assert_eq!(all[&OTHER], Seen { draft: "llo".to_string(), ..Seen::default() }, "the second Thread has the rest of the English word");
        assert_eq!(all[&BEHIND], Seen::default(), "the pane of the other tab was given nothing");
    });
}

/// What a shell shows of what is being composed in it (the underlined letters that are not typed yet), if anything.
fn composing_in_shell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes[&pane].view.read(cx).composing().map(str::to_string))
}

/// The input method composes `text` in the shell `pane`, as it does while a word is made up (`replace_and_mark_text_in_range` of the handler that has the keyboard).
fn compose_in_shell(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let view = workspace.read(cx).panes[&pane].view.clone();
        view.update(cx, |view, cx| view.compose_input(text, None, window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The input method composes `text` in the field of the Thread `pane`.
fn compose_in_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the pane is a Thread");
        let composer = chat.read(cx).composer.clone();
        let end = text.encode_utf16().count();
        composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, text, Some(end..end), window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What ends a composition: the text that the input method chose, which it hands the window as the text of the key that was pressed.
const NI_HAO: Letter = Letter { key: "n", typed: "你", shift: false };

#[gpui_kit::test]
fn what_a_shell_was_composing_is_over_when_the_keyboard_leaves_and_the_text_that_ends_it_goes_to_the_pane_that_has_the_keyboard(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        // The window is the one in front, as the person's is: GPUI tells a view that the keyboard left it only in the window that is in front, and the test platform has none until one is asked for.
        cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
        steps::settle(cx, handle);
        compose_in_shell(cx, handle, &workspace, SHELL, "ni");
        assert_eq!(composing_in_shell(cx, &workspace, SHELL).as_deref(), Some("ni"), "the letters are shown in the shell while they are composed");
        assert_eq!(seen(cx, &workspace)[&SHELL].sent, "", "and are not typed to its program");

        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "the keyboard went to the Thread", ASK);
        assert_eq!(composing_in_shell(cx, &workspace, SHELL), None, "the shell that lost the keyboard shows nothing of what it was composing");
        assert_eq!(seen(cx, &workspace)[&SHELL].sent, "", "and was not typed what was only composed");

        // The text that the input method then chooses is the text of the pane that has the keyboard now.
        lands_only_in(cx, handle, &workspace, "the text that ends the composition", ASK, NI_HAO);
        assert_eq!(composing_in_shell(cx, &workspace, SHELL), None, "nothing is composed in the shell after it");
        assert_eq!(seen(cx, &workspace)[&SHELL].sent, "", "and nothing was typed to it");

        // The shell hears the next words as it did, from a clean start.
        steps::press_keys(cx, handle, pane_left());
        lands_only_in(cx, handle, &workspace, "the shell again", SHELL, NI_HAO);
        assert_eq!(composing_in_shell(cx, &workspace, SHELL), None);

        // The hand does what the key did: a press on another pane ends what the shell was composing, and types none of it.
        compose_in_shell(cx, handle, &workspace, SHELL, "wo");
        assert_eq!(composing_in_shell(cx, &workspace, SHELL).as_deref(), Some("wo"), "the letters are shown while they are composed");
        click_in(cx, handle, ASK);
        owner_is(cx, handle, &workspace, "a press on the Thread", ASK);
        assert_eq!(composing_in_shell(cx, &workspace, SHELL), None, "the shell shows nothing of what it was composing after the press");
        assert_eq!(seen(cx, &workspace)[&SHELL].sent, "\u{4f60}", "and nothing of it was typed to the shell");
    });
}

#[gpui_kit::test]
fn what_a_thread_was_composing_keeps_its_letters_when_the_keyboard_leaves_and_the_text_that_ends_it_goes_to_the_pane_that_has_the_keyboard(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        // The window is the one in front, as the person's is, so that the field is told that the keyboard left it (`composer_let_go`).
        cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
        give(cx, handle, &workspace, ASK);
        compose_in_thread(cx, handle, &workspace, ASK, "ni");
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "ni", "the letters are in the field while they are composed");

        // The keyboard goes to the shell: the letters are in the field of the Thread still (nothing was lost by the switch), and the text that ends the composition is the shell's.
        steps::press_keys(cx, handle, pane_left());
        owner_is(cx, handle, &workspace, "the keyboard went to the shell", SHELL);
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "ni", "the Thread keeps the letters that were being made");
        lands_only_in(cx, handle, &workspace, "the text that ends the composition, in the shell", SHELL, NI_HAO);
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "ni", "and it does not end what the Thread was composing, nor replace it");

        // The same to the Thread beside: the text goes where the keyboard is, and the other Thread is left as it was.
        steps::press_keys(cx, handle, pane_right());
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "the keyboard went to the second Thread", OTHER);
        lands_only_in(cx, handle, &workspace, "the text that ends the composition, in the second Thread", OTHER, NI_HAO);
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "ni", "the first Thread still has its letters");
        assert_eq!(seen(cx, &workspace)[&BEHIND], Seen::default(), "the pane of the other tab was given nothing");
    });
}

#[gpui_kit::test]
fn a_composition_in_a_pane_that_is_closed_ends_in_the_pane_that_has_the_keyboard_after_it(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        compose_in_shell(cx, handle, &workspace, SHELL, "ni");
        run(cx, handle, &workspace, |ws, window, cx| ws.close_pane_of_test(SHELL, window, cx));
        cx.update(|cx| assert!(!workspace.read(cx).panes.contains_key(&SHELL), "the shell is closed"));
        let heir = focused(cx, &workspace);
        assert_ne!(heir, SHELL);
        owner_is(cx, handle, &workspace, "after the close", heir);
        // What was being composed is gone with the pane, and is typed nowhere; what the input method then ends it with is the heir's.
        nobody_has(cx, &workspace, "after the close", "ni");
        lands_only_in(cx, handle, &workspace, "the text that ends the composition", heir, NI_HAO);
        assert_eq!(seen(cx, &workspace)[&BEHIND], Seen::default(), "the pane of the other tab was given nothing");
    });
}

/// What a shell holds for the person to say yes to, when it was pasted more than a line and no program there asked for them as one paste.
fn held_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes.get(&pane).and_then(|pane| pane.view.read(cx).pending_paste.clone()))
}

fn copy(cx: &mut TestAppContext, item: ClipboardItem) {
    cx.update(|cx| cx.write_to_clipboard(item));
}

const TWO_LINES: &str = "echo one\necho two";

#[gpui_kit::test]
fn a_paste_that_waits_for_a_yes_in_a_shell_is_that_shells_and_the_keys_and_pastes_of_the_other_panes_neither_answer_it_nor_take_it(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        copy(cx, ClipboardItem::new_string(TWO_LINES.to_string()));
        steps::press_keys(cx, handle, &chords::secondary("v"));
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES), "two lines wait in the shell for a yes");
        nobody_has(cx, &workspace, "while it waits", "echo");

        // The keyboard goes to the Thread: its keys are its own, the paste that waits is not answered by them, and a paste there is the Thread's.
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "the Thread", ASK);
        steps::press_keys(cx, handle, "escape");
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES), "Escape in the Thread is not the shell's answer");
        steps::press_keys(cx, handle, "enter");
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES), "nor is Enter");
        steps::press_keys(cx, handle, &chords::secondary("v"));
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES), "and a paste in the Thread is not the shell's");
        let all = seen(cx, &workspace);
        assert_eq!(all[&SHELL].sent, "", "the shell was sent nothing yet");
        assert!(all[&ASK].draft.contains("echo one") && all[&ASK].draft.contains("echo two"), "the paste in the Thread is in the Thread's field: {:?}", all[&ASK].draft);
        assert_eq!(all[&OTHER], Seen::default(), "the second Thread was given nothing");
        assert_eq!(all[&BEHIND], Seen::default(), "and neither was the shell of the other tab");

        // The other tab's shell has its own Enter, which is only its own.
        run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(1, window, cx));
        owner_is(cx, handle, &workspace, "the other tab", BEHIND);
        steps::press_keys(cx, handle, "enter");
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES), "Enter in the shell of the other tab is not the first shell's yes");
        assert_eq!(seen(cx, &workspace)[&SHELL].sent, "", "and the first shell was sent nothing");
        assert!(seen(cx, &workspace)[&BEHIND].sent.contains('\r'), "it is that shell's own Enter");

        // Back at the shell that holds the paste: the yes is its own, and the lines go to it once and in their order.
        run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(0, window, cx));
        give(cx, handle, &workspace, SHELL);
        owner_is(cx, handle, &workspace, "back in the shell", SHELL);
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES), "the paste waited");
        steps::press_keys(cx, handle, "enter");
        assert_eq!(held_in(cx, &workspace, SHELL), None, "Enter was the yes");
        let sent = seen(cx, &workspace)[&SHELL].sent.clone();
        let (one, two) = (sent.find("echo one"), sent.find("echo two"));
        assert!(one.is_some() && one < two, "both lines were sent to the shell, in their order: {sent:?}");
        assert_eq!(sent.matches("echo").count(), 2, "each of them once: {sent:?}");
        assert_eq!(seen(cx, &workspace)[&OTHER], Seen::default(), "the second Thread was given nothing");
    });
}

#[gpui_kit::test]
fn a_paste_that_waits_in_a_shell_is_cancelled_by_its_own_escape_only_and_is_let_go_of_with_its_pane_and_not_given_to_a_neighbour(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        copy(cx, ClipboardItem::new_string(TWO_LINES.to_string()));
        steps::press_keys(cx, handle, &chords::secondary("v"));
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES));
        steps::press_keys(cx, handle, pane_right());
        steps::press_keys(cx, handle, pane_left());
        owner_is(cx, handle, &workspace, "back in the shell", SHELL);
        steps::press_keys(cx, handle, "escape");
        assert_eq!(held_in(cx, &workspace, SHELL), None, "Escape in the shell that holds the paste cancels it");
        nobody_has(cx, &workspace, "after the cancel", "echo");

        // A paste that waits, and the pane is closed before the yes: it goes with the pane and is not given to the pane that has the keyboard after it.
        steps::press_keys(cx, handle, &chords::secondary("v"));
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some(TWO_LINES));
        run(cx, handle, &workspace, |ws, window, cx| ws.close_pane_of_test(SHELL, window, cx));
        let heir = focused(cx, &workspace);
        assert_ne!(heir, SHELL);
        owner_is(cx, handle, &workspace, "after the close", heir);
        steps::press_keys(cx, handle, "enter");
        nobody_has(cx, &workspace, "the heir's Enter after the close", "echo");
        assert_eq!(held_in(cx, &workspace, SHELL), None, "the pane and what it held are gone");
    });
}

#[gpui_kit::test]
fn lines_pasted_into_a_shell_that_asked_for_one_paste_go_in_at_once_and_only_to_that_shell(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        // The program of the first shell turns bracketed paste on, as an editor or a shell with its own line editor does.
        let terminal = cx.update(|cx| workspace.read(cx).panes[&SHELL].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"\x1b[?2004h")));
        copy(cx, ClipboardItem::new_string(TWO_LINES.to_string()));
        steps::press_keys(cx, handle, &chords::secondary("v"));
        assert_eq!(held_in(cx, &workspace, SHELL), None, "a program that asked for one paste is not asked for a yes");
        let all = seen(cx, &workspace);
        let sent = all[&SHELL].sent.clone();
        let (one, two) = (sent.find("echo one"), sent.find("echo two"));
        assert!(one.is_some() && one < two, "both lines were sent, in their order: {sent:?}");
        assert_eq!(sent.matches("echo").count(), 2, "each of them once: {sent:?}");
        assert!(sent.contains("\u{1b}[200~") && sent.contains("\u{1b}[201~"), "as one paste, between the marks that the program asked for: {sent:?}");
        assert_eq!((&all[&ASK], &all[&OTHER], &all[&BEHIND]), (&Seen::default(), &Seen::default(), &Seen::default()), "no other pane was given anything");

        // The keyboard goes on to the Thread and the same keys paste there: the shell is not sent them a second time.
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "the Thread", ASK);
        steps::press_keys(cx, handle, &chords::secondary("v"));
        let after = seen(cx, &workspace);
        assert_eq!(after[&SHELL].sent, sent, "the shell was not sent the paste of the Thread");
        assert_eq!(after[&ASK].draft, TWO_LINES, "the Thread has the lines in its field");
    });
}

const PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00,
    0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[gpui_kit::test]
fn text_and_files_that_are_pasted_go_only_to_the_pane_that_has_the_keyboard_whichever_pane_that_is(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        let paste = chords::secondary("v");

        // Lines of text: the first Thread's field, then the second's (each is given them once), and the shell holds them for a yes, as the keyboard comes to each of them.
        copy(cx, ClipboardItem::new_string("alpha\nbeta".to_string()));
        give(cx, handle, &workspace, ASK);
        steps::press_keys(cx, handle, &paste);
        let all = seen(cx, &workspace);
        assert_eq!(all[&ASK].draft, "alpha\nbeta", "the first Thread has the lines in its field");
        assert_eq!((all[&SHELL].clone(), all[&OTHER].clone(), all[&BEHIND].clone()), (Seen::default(), Seen::default(), Seen::default()), "and no other pane has anything");
        assert_eq!(held_in(cx, &workspace, SHELL), None, "the shell holds no paste for a yes");
        give(cx, handle, &workspace, OTHER);
        steps::press_keys(cx, handle, &paste);
        let all = seen(cx, &workspace);
        assert_eq!(all[&OTHER].draft, "alpha\nbeta", "the second Thread has them in its field");
        assert_eq!(all[&ASK].draft, "alpha\nbeta", "and the first has them still, once");
        assert_eq!((all[&SHELL].clone(), all[&BEHIND].clone()), (Seen::default(), Seen::default()), "the shells have nothing");
        give(cx, handle, &workspace, SHELL);
        steps::press_keys(cx, handle, &paste);
        assert_eq!(held_in(cx, &workspace, SHELL).as_deref(), Some("alpha\nbeta"), "the shell holds them for a yes");
        let all = seen(cx, &workspace);
        assert_eq!((all[&ASK].draft.as_str(), all[&OTHER].draft.as_str()), ("alpha\nbeta", "alpha\nbeta"), "the Threads have no more than they had");
        steps::press_keys(cx, handle, "escape");
        assert_eq!(held_in(cx, &workspace, SHELL), None);

        // A copied picture file, as the Explorer leaves it (the file and its name as words): the pane that has the keyboard takes it as it takes any file, and no other pane is given it.
        let picture = crate::testkit::scratch::fresh("keyboard-owner").join("shot.png");
        std::fs::write(&picture, PNG).expect("a file of the test's own");
        copy(cx, ClipboardItem { entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths([picture].into_iter().collect())), ClipboardEntry::from("shot.png".to_string())] });
        let before = seen(cx, &workspace);
        steps::press_keys(cx, handle, &paste);
        let after = seen(cx, &workspace);
        assert!(after[&ASK].files.is_empty() && after[&OTHER].files.is_empty(), "the shell had the keyboard: no Thread has the file: {after:?}");
        assert_eq!((after[&ASK].draft.as_str(), after[&OTHER].draft.as_str()), (before[&ASK].draft.as_str(), before[&OTHER].draft.as_str()), "and no Thread's field has anything of it");
        assert_eq!(after[&BEHIND], Seen::default(), "and the shell of the other tab was given nothing");

        give(cx, handle, &workspace, ASK);
        let before = seen(cx, &workspace);
        steps::press_keys(cx, handle, &paste);
        let after = seen(cx, &workspace);
        assert!(after[&ASK].files.len() == 1 && after[&ASK].files[0].ends_with("shot.png"), "the Thread that has the keyboard has the picture along with its next message: {:?}", after[&ASK].files);
        assert_eq!(after[&ASK].draft, before[&ASK].draft, "and no word of its path is in its field");
        assert!(after[&OTHER].files.is_empty(), "the other Thread has none");
        assert_eq!((&after[&SHELL], &after[&OTHER], &after[&BEHIND]), (&before[&SHELL], &before[&OTHER], &before[&BEHIND]), "no other pane was given anything by the paste");
    });
}

#[gpui_kit::test]
fn undo_and_redo_in_a_threads_field_are_that_fields_and_the_pane_beside_is_not_undone_by_them(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        steps::press_keys(cx, handle, pane_right());
        for letter in &HELLO[..3] {
            lands_only_in(cx, handle, &workspace, "typing in the first Thread", ASK, *letter);
        }
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "hel");

        // Undo in the field takes back what was typed there, and is the field's: the screen under the Thread is not sent the key.
        steps::press_keys(cx, handle, &chords::secondary("z"));
        let undone = seen(cx, &workspace)[&ASK].draft.clone();
        assert!(undone != "hel" && "hel".starts_with(&undone), "undo took back some of what was typed in the field: {undone:?}");
        assert_eq!(seen(cx, &workspace)[&ASK].sent, "", "the key was the field's: the screen under the Thread was sent nothing");
        steps::press_keys(cx, handle, chords::field_redo());
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "hel", "redo put it back");
        assert_eq!(seen(cx, &workspace)[&ASK].sent, "");

        // The keyboard is in the shell: its undo and redo are the shell's own keys (a PC's Ctrl+Z and Ctrl+Y are bytes for the program), and what the Thread has in its field is not touched by them.
        steps::press_keys(cx, handle, pane_left());
        owner_is(cx, handle, &workspace, "the shell", SHELL);
        steps::press_keys(cx, handle, &chords::secondary("z"));
        steps::press_keys(cx, handle, chords::field_redo());
        let all = seen(cx, &workspace);
        assert_eq!(all[&ASK].draft, "hel", "the Thread's field was not undone by the shell's undo or redo");
        assert_eq!((all[&ASK].sent.as_str(), all[&OTHER].sent.as_str(), all[&BEHIND].sent.as_str()), ("", "", ""), "no other pane was sent them");
        if pc() {
            assert_eq!(all[&SHELL].sent, "\u{1a}\u{19}", "on a PC they are the bytes of Ctrl+Z and Ctrl+Y, for the program of the shell, and nothing else");
        }

        // Back in the Thread: its undo is as it was before the shell had the keyboard, and goes on from there.
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "the Thread again", ASK);
        steps::press_keys(cx, handle, &chords::secondary("z"));
        assert_eq!(seen(cx, &workspace)[&ASK].draft, undone, "the same step is taken back as the first time");

        // The second Thread has typed nothing: its undo takes nothing from the first, and is not sent on to the screen under it.
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "the second Thread", OTHER);
        steps::press_keys(cx, handle, &chords::secondary("z"));
        let all = seen(cx, &workspace);
        assert_eq!(all[&ASK].draft, undone, "the first Thread's field is as it was");
        assert_eq!(all[&ASK].sent, "", "and the screen under it was sent nothing");
        assert_eq!(all[&OTHER], Seen::default(), "the second Thread has nothing, and its screen was sent nothing");
    });
}

/// A pane as the list of agents names it.
fn recipient(pane: PaneId, name: &str) -> Recipient {
    Recipient {
        pane,
        name: name.to_string(),
        place: Some("owner".to_string()),
        tint: widgets::Tint::from(0x4488cc),
        face: widgets::Face::Initials("AG".to_string()),
        look: rail::Look::Idle,
    }
}

#[gpui_kit::test]
fn a_choice_in_the_list_of_agents_made_as_the_program_of_its_pane_ends_sends_nothing_to_a_neighbour(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        let line = "what calls new()";
        run(cx, handle, &workspace, |ws, window, cx| ws.open_pick(Send::Ask(line.to_string()), vec![recipient(ASK, "Claude"), recipient(OTHER, "Claude 2")], window, cx));
        cx.update(|cx| assert!(workspace.read(cx).pick.is_some(), "the list is open"));
        // While the list is open it has the keyboard: what is typed goes to no pane.
        let before = seen(cx, &workspace);
        type_key(cx, handle, LATIN_Q);
        assert_eq!(seen(cx, &workspace), before, "what is typed with the list open is typed in no pane");

        // The program of the first agent ends in the moment of the choice, before the list is drawn again (a press on the row that was drawn before): the pane is gone, the choice is of nothing,
        // and the pane beside it is not sent the words in its place.
        let mut left = seen(cx, &workspace);
        left.remove(&ASK);
        run(cx, handle, &workspace, |ws, window, cx| {
            ws.on_news(News::Gone(ASK), window, cx);
            ws.pick_do(0, window, cx);
        });
        cx.update(|cx| assert!(!workspace.read(cx).panes.contains_key(&ASK), "the pane of the agent is closed"));
        assert_eq!(seen(cx, &workspace), left, "nothing was sent to any of the panes that are left");
        nobody_has(cx, &workspace, "after the choice of a closed pane", line);
        cx.update(|cx| assert!(workspace.read(cx).pick.is_none(), "the list is closed by the choice"));
        let heir = focused(cx, &workspace);
        owner_is(cx, handle, &workspace, "after the choice", heir);
        lands_only_in(cx, handle, &workspace, "typed after the choice", heir, LATIN_Q);
    });
}

#[gpui_kit::test]
fn a_list_of_agents_that_is_drawn_again_after_the_program_of_one_ended_has_the_others_and_the_keyboard_and_the_choice_is_of_what_is_drawn(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        let line = "what calls new()";
        run(cx, handle, &workspace, |ws, window, cx| ws.open_pick(Send::Ask(line.to_string()), vec![recipient(ASK, "Claude"), recipient(OTHER, "Claude 2")], window, cx));
        // The program of the first agent ends while the list is open, and the window draws the list again: it is the agent that is left, and what ended was nobody's asking, so the keyboard stays in the list.
        run(cx, handle, &workspace, |ws, window, cx| ws.on_news(News::Gone(ASK), window, cx));
        frames(cx, handle);
        cx.update(|cx| {
            let rows: Vec<PaneId> = workspace.read(cx).pick.as_ref().map(|pick| pick.choices.iter().map(|choice| choice.pane).collect()).unwrap_or_default();
            assert_eq!(rows, [OTHER], "the list has the agent that is left");
        });
        assert!(holders(cx, handle, &workspace).is_empty(), "no pane has the keyboard: the list has it");
        let before = seen(cx, &workspace);
        type_key(cx, handle, LATIN_Q);
        assert_eq!(seen(cx, &workspace), before, "what is typed meanwhile is typed in no pane");

        // The choice is of the row that is drawn: the first is the agent that is left, which is sent the words once, in its field, and no other pane is.
        run(cx, handle, &workspace, |ws, window, cx| ws.pick_do(0, window, cx));
        let after = seen(cx, &workspace);
        assert_eq!(after[&OTHER].draft, format!("{line} "), "the pane that was chosen has the words, with the space that a line is left with");
        assert_eq!((&after[&SHELL], &after[&BEHIND]), (&before[&SHELL], &before[&BEHIND]), "no other pane has anything");
        owner_is(cx, handle, &workspace, "after the choice", OTHER);

        // The only agent of a list ends: the list goes with it, the keyboard is in a pane that is there, and the words that it was to be sent are in no pane.
        run(cx, handle, &workspace, |ws, window, cx| ws.open_pick(Send::Ask("second words".to_string()), vec![recipient(OTHER, "Claude 2")], window, cx));
        run(cx, handle, &workspace, |ws, window, cx| ws.on_news(News::Gone(OTHER), window, cx));
        frames(cx, handle);
        cx.update(|cx| assert!(workspace.read(cx).pick.is_none(), "the list with no agent in it is gone"));
        nobody_has(cx, &workspace, "after the last agent of the list ended", "second words");
        let heir = focused(cx, &workspace);
        owner_is(cx, handle, &workspace, "after the list went", heir);
        lands_only_in(cx, handle, &workspace, "typed after the list went", heir, LATIN_Q);
    });
}

#[gpui_kit::test]
fn a_line_that_waits_for_a_thread_to_start_is_dropped_with_its_pane_and_lands_in_the_pane_it_was_for_and_does_not_take_the_keyboard(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        // A Thread that is up takes the line at once, in its own field and after the words that the person left there, and the keyboard stays in the shell where the person is by then: a caret put
        // in a field takes the keyboard, and a line that comes late is not to take it from whoever is typing elsewhere.
        give(cx, handle, &workspace, OTHER);
        lands_only_in(cx, handle, &workspace, "written in the second Thread", OTHER, LATIN_Q);
        give(cx, handle, &workspace, SHELL);
        run(cx, handle, &workspace, |ws, window, cx| ws.put_on_line_when_up(OTHER, "explain this".to_string(), window, cx));
        steps::settle(cx, handle);
        let draft = seen(cx, &workspace)[&OTHER].draft.clone();
        assert!(draft.starts_with('q') && draft.ends_with("explain this "), "the Thread that is up has what was written in it, and the line after it: {draft:?}");
        assert_eq!(seen(cx, &workspace)[&ASK], Seen::default(), "and the Thread beside it has nothing");
        owner_is(cx, handle, &workspace, "the line landed in the Thread that is up", SHELL);
        lands_only_in(cx, handle, &workspace, "typed after the line landed in the Thread beside", SHELL, LATIN_Q);

        // A pane that is no Thread yet, waited for, while the keyboard goes to the Thread beside: the line is the future Thread's and the keyboard stays where the person put it.
        run(cx, handle, &workspace, |ws, window, cx| ws.put_on_line_when_up(SHELL, "and this".to_string(), window, cx));
        steps::press_keys(cx, handle, pane_right());
        owner_is(cx, handle, &workspace, "the keyboard moved on while the line waits", ASK);
        lands_only_in(cx, handle, &workspace, "typed while the line waits", ASK, LATIN_Q);
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&SHELL].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(SHELL), cx));
        });
        for _ in 0..4 {
            steps::settle(cx, handle);
        }
        assert_eq!(seen(cx, &workspace)[&SHELL].draft, "and this ", "the Thread that started has the line in its field");
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "q", "the Thread that has the keyboard has only what was typed there");
        owner_is(cx, handle, &workspace, "after the line landed", ASK);
        lands_only_in(cx, handle, &workspace, "typed after the line landed", ASK, LATIN_Q);
    });
}

#[gpui_kit::test]
fn a_line_that_waits_for_a_pane_that_is_closed_before_it_starts_is_given_to_no_other_pane(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        run(cx, handle, &workspace, |ws, window, cx| ws.put_on_line_when_up(SHELL, "explain this".to_string(), window, cx));
        run(cx, handle, &workspace, |ws, window, cx| ws.close_pane_of_test(SHELL, window, cx));
        let heir = focused(cx, &workspace);
        let before = seen(cx, &workspace);
        // The wait looks again every 200 ms; it finds the pane gone and ends, and none of the panes that are left is told or given the line.
        for _ in 0..6 {
            steps::settle(cx, handle);
        }
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        assert_eq!(seen(cx, &workspace), before, "no pane was given anything by the wait");
        nobody_has(cx, &workspace, "after the wait", "explain");
        owner_is(cx, handle, &workspace, "after the wait", heir);
        lands_only_in(cx, handle, &workspace, "typed after the wait", heir, LATIN_Q);
    });
}

#[gpui_kit::test]
fn a_pane_that_is_closed_beside_the_one_that_has_the_keyboard_leaves_the_keyboard_where_it_is(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        give(cx, handle, &workspace, ASK);
        for (closed, step) in [(OTHER, "the Thread on its right was closed"), (SHELL, "the shell on its left was closed")] {
            run(cx, handle, &workspace, move |ws, window, cx| ws.close_pane_of_test(closed, window, cx));
            cx.update(|cx| assert!(!workspace.read(cx).panes.contains_key(&closed), "{step}: the pane is closed"));
            owner_is(cx, handle, &workspace, step, ASK);
            lands_only_in(cx, handle, &workspace, step, ASK, LATIN_Q);
        }
        assert_eq!(seen(cx, &workspace)[&ASK].draft, "qq", "what was typed after each close is in the Thread that kept the keyboard, once each");
        assert_eq!(seen(cx, &workspace)[&BEHIND], Seen::default(), "the pane of the other tab was given nothing");
    });
}

#[gpui_kit::test]
fn a_pane_that_is_closed_in_a_tab_that_is_behind_leaves_the_tab_in_front_its_keyboard_and_the_tab_behind_another_pane_to_come_back_to(cx: &mut TestAppContext) {
    chords::as_the_system(|| {
        let (_guard, handle, workspace) = scene(cx);
        // The first tab remembers the Thread as the pane that has the keyboard in it, and goes behind.
        give(cx, handle, &workspace, ASK);
        run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(1, window, cx));
        owner_is(cx, handle, &workspace, "the other tab", BEHIND);
        // Its program ends while the tab is behind, as a program that ends closes its pane.
        run(cx, handle, &workspace, |ws, window, cx| ws.close_pane_of_test(ASK, window, cx));
        cx.update(|cx| assert!(!workspace.read(cx).panes.contains_key(&ASK), "the Thread is closed"));
        owner_is(cx, handle, &workspace, "the tab in front after it", BEHIND);
        lands_only_in(cx, handle, &workspace, "typed in the tab in front", BEHIND, LATIN_Q);
        // Back in the first tab: the keyboard is in a pane that is still there, and what is typed arrives in it.
        run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(0, window, cx));
        let heir = focused(cx, &workspace);
        assert!(heir == SHELL || heir == OTHER, "the first tab remembers a pane that is still there: {heir}");
        owner_is(cx, handle, &workspace, "back in the first tab", heir);
        lands_only_in(cx, handle, &workspace, "typed in the first tab", heir, LATIN_Q);
    });
}
