//! The echo at once as a window does it (`echo_ahead`, `view::echo`, the cursor and the letters that `element` draws): what a key typed on a
//! pane of a slow computer leaves ahead of the host, where, what the host's own text does to it at the next frame, and every case in which
//! nothing is shown. The session is a test one that is told the link's round trip by hand (`Session::set_round_trip_for_test`), as the
//! measure of a far one would tell it; the host's text is fed to the screen with the shell's own marks (`osc::advance`).
use super::*;
use crate::echo_ahead::Spot;
use crate::osc::{self, Taps};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, px};

/// What a shell with integration prints: its prompt, and the end of it where the person types.
const PROMPT: &str = "\x1b]133;A\x07$ \x1b]133;B\x07";
const SLOW: Duration = Duration::from_millis(200);

struct Pane {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
    session: Session,
}

impl Pane {
    /// A window of one pane that shows a shell's prompt, on a link that takes `trip` to answer (none: a pane on this Mac). Its session takes
    /// no key: what a test sends is not to be told, so the key goes on to nobody (`live` is the pane whose session takes them).
    fn open(cx: &mut TestAppContext, trip: Option<Duration>) -> Pane {
        Pane::open_with(cx, trip, false)
    }

    /// The same, whose session takes what is typed (the server inside the test knows no such pane, so nothing comes of it).
    fn live(cx: &mut TestAppContext, trip: Option<Duration>) -> Pane {
        Pane::open_with(cx, trip, true)
    }

    fn open_with(cx: &mut TestAppContext, trip: Option<Duration>, takes_keys: bool) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        if !takes_keys {
            session.close();
        }
        session.set_round_trip_for_test(trip);
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), ..pane_info_for_test(82) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(82);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        let pane = Pane { handle, terminal, view, session };
        pane.feed(cx, PROMPT);
        pane.draw(cx);
        pane
    }

    /// What the host prints, as the screen takes it (with the shell's marks).
    fn feed(&self, cx: &mut TestAppContext, text: &str) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                let mut parser = Processor::<StdSyncHandler>::new();
                osc::advance(&mut parser, &mut *terminal.term.lock(), &mut Taps::default(), None, text.as_bytes());
            });
        });
    }

    /// Frames are drawn, so that the host's screen is read for the guess as it is when a frame is made.
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// A plain letter was typed and the session took it (what `key_down_read` tells the view after the send).
    fn type_letter(&self, cx: &mut TestAppContext, ch: char) {
        cx.update(|cx| self.view.update(cx, |view, cx| view.echo_ahead_after_key(echo::Typed::Letter(ch), true, cx)));
    }

    fn press(&self, cx: &mut TestAppContext, typed: echo::Typed) {
        cx.update(|cx| self.view.update(cx, |view, cx| view.echo_ahead_after_key(typed, true, cx)));
    }

    fn letters(&self, cx: &mut TestAppContext) -> Option<(Spot, String)> {
        cx.update(|cx| self.terminal.read(cx).ahead().letters())
    }

    fn described(&self, cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| self.terminal.read(cx).ahead().describe(Instant::now()))
    }
}

fn spot(column: usize) -> Spot {
    Spot { line: 0, column, history: 0 }
}

#[gpui_kit::test]
fn letters_typed_at_a_prompt_on_a_slow_link_stand_ahead_where_the_host_will_print_them(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    pane.type_letter(cx, 'l');
    pane.type_letter(cx, 's');
    assert_eq!(pane.letters(cx), Some((spot(2), "ls".to_string())));
    pane.draw(cx);
    assert!(cx.update(|cx| pane.view.read(cx).letters_stand_ahead(cx)), "the grey rest of a command waits while letters stand ahead");
    assert_eq!(pane.described(cx).as_deref(), Some("ahead \"ls\""));
}

#[gpui_kit::test]
fn the_hosts_own_text_takes_the_place_of_the_letters_at_the_next_frame_and_nothing_is_left(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    pane.type_letter(cx, 'l');
    pane.type_letter(cx, 's');
    // The echo of the first letter is back: one letter is the host's now.
    pane.feed(cx, "l");
    pane.draw(cx);
    assert_eq!(pane.letters(cx), Some((spot(3), "s".to_string())));
    pane.feed(cx, "s");
    pane.draw(cx);
    assert_eq!(pane.letters(cx), None);
    assert_eq!(pane.described(cx), None, "a guess that came true leaves nothing to hold against the host");
    assert!(!cx.update(|cx| pane.view.read(cx).letters_stand_ahead(cx)));
}

#[gpui_kit::test]
fn a_letter_the_host_printed_as_another_is_taken_back_by_the_real_screen_and_no_guess_is_made_for_a_while(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    pane.type_letter(cx, 'l');
    pane.feed(cx, "x");
    pane.draw(cx);
    assert_eq!(pane.letters(cx), None, "what the host printed is all that is drawn");
    assert_eq!(pane.described(cx).as_deref(), Some("distrust"));
    pane.type_letter(cx, 'm');
    assert_eq!(pane.letters(cx), None, "and the next letter waits for the host as it always did");
}

#[gpui_kit::test]
fn a_pane_on_this_mac_a_link_not_known_to_be_slow_and_a_setting_that_is_off_show_nothing(cx: &mut TestAppContext) {
    let near = Pane::open(cx, None);
    near.type_letter(cx, 'l');
    assert_eq!(near.letters(cx), None, "a pane on this Mac has no guess to make");
    let quick = Pane::open(cx, Some(Duration::from_millis(80)));
    quick.type_letter(cx, 'l');
    assert_eq!(quick.letters(cx), None, "80 ms is not slow");
    let pane = Pane::open(cx, Some(SLOW));
    pane.type_letter(cx, 'l');
    assert!(pane.letters(cx).is_some());
    // Turning the switch off takes back what stands, and no letter is shown after it.
    cx.update(|cx| pane.view.update(cx, |view, cx| view.set_remote_echo(false, cx)));
    assert_eq!(pane.letters(cx), None);
    pane.type_letter(cx, 'm');
    assert_eq!(pane.letters(cx), None);
    cx.update(|cx| pane.view.update(cx, |view, cx| view.set_remote_echo(true, cx)));
    pane.type_letter(cx, 'n');
    assert!(pane.letters(cx).is_none(), "the one after the switch is turned on again waits for what was typed while it was off to be back");
}

#[gpui_kit::test]
fn nothing_is_shown_while_a_program_reads_a_password(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    pane.type_letter(cx, 'a');
    assert!(pane.letters(cx).is_some());
    cx.update(|cx| pane.terminal.update(cx, |terminal, _| terminal.waits_for_password = true));
    pane.type_letter(cx, 'b');
    assert_eq!(pane.letters(cx), None, "the echo is off: what was shown goes, and nothing is added");
    for ch in ['s', 'e', 'c', 'r', 'e', 't'] {
        pane.type_letter(cx, ch);
        assert_eq!(pane.letters(cx), None);
    }
}

#[gpui_kit::test]
fn a_key_that_the_session_refused_is_never_shown(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    // The conversation is down (the session was closed): a key is refused, and not kept either.
    let event = KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("l").expect("a keystroke"), is_held: false, prefer_character_input: false };
    cx.update_window(pane.handle, |_, window, cx| pane.view.update(cx, |view, cx| view.key_down(&event, window, cx))).expect("the window is open");
    assert_eq!(pane.letters(cx), None, "a letter that was never sent is not drawn");
    assert!(pane.session.round_trip().is_some(), "the link is slow, which is not why: the key was refused");
}

#[gpui_kit::test]
fn a_program_that_has_not_echoed_shows_nothing_for_its_first_letters_and_then_what_was_typed_since(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    // A command was sent from the prompt, and a program is asking for a line.
    pane.feed(cx, "run\r\n\x1b]133;C\x07Name: ");
    pane.draw(cx);
    pane.type_letter(cx, 'a');
    pane.type_letter(cx, 'b');
    assert_eq!(pane.letters(cx), None, "the first letters are only kept in mind");
    assert_eq!(pane.described(cx).as_deref(), Some("watching 2"));
    // The program printed the first of them: it echoes, and the one still on its way stands ahead now.
    pane.feed(cx, "a");
    pane.draw(cx);
    assert_eq!(pane.letters(cx).map(|(_, text)| text), Some("b".to_string()));
    pane.type_letter(cx, 'c');
    assert_eq!(pane.letters(cx).map(|(_, text)| text), Some("bc".to_string()));
}

#[gpui_kit::test]
fn a_program_that_never_prints_what_is_typed_is_never_drawn_and_a_key_that_is_not_a_letter_ends_what_stands(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    pane.feed(cx, "run\r\n\x1b]133;C\x07Password: ");
    pane.draw(cx);
    for ch in ['h', 'u', 'n', 't', 'e', 'r', '2'] {
        pane.type_letter(cx, ch);
        assert_eq!(pane.letters(cx), None, "{ch}");
    }
    // At a prompt, a key that is not a letter takes back what stands.
    let pane = Pane::open(cx, Some(SLOW));
    pane.type_letter(cx, 'l');
    assert!(pane.letters(cx).is_some());
    pane.press(cx, echo::Typed::Other);
    assert_eq!(pane.letters(cx), None);
    // Return leaves them for the host to print before it runs the line.
    let pane = Pane::open(cx, Some(SLOW));
    pane.type_letter(cx, 'p');
    pane.type_letter(cx, 'w');
    pane.press(cx, echo::Typed::Enter);
    assert_eq!(pane.letters(cx).map(|(_, text)| text), Some("pw".to_string()));
}

#[gpui_kit::test]
fn the_letters_of_a_keyboard_reach_the_pane_as_text_and_stand_ahead_but_a_word_that_arrives_whole_does_not(cx: &mut TestAppContext) {
    let pane = Pane::live(cx, Some(SLOW));
    // A plain letter is not an encoded key: the system hands it over as one character of text (`replace_text_in_range`, here `type_input`).
    for letter in ["l", "s"] {
        cx.update(|cx| pane.view.update(cx, |view, cx| view.type_input(letter, cx)));
    }
    assert_eq!(pane.letters(cx), Some((spot(2), "ls".to_string())), "the letters typed as text stand ahead");
    // A word that arrives whole (an input method's, or a script's line) is the host's to show: it ends what stood and is not guessed.
    cx.update(|cx| pane.view.update(cx, |view, cx| view.type_input("ls -la", cx)));
    assert_eq!(pane.letters(cx), None);
    assert_eq!(pane.described(cx), None);
}

#[gpui_kit::test]
fn a_letter_that_the_session_did_not_take_as_text_is_never_shown(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, Some(SLOW));
    cx.update(|cx| pane.view.update(cx, |view, cx| view.type_input("l", cx)));
    assert_eq!(pane.letters(cx), None, "a link that is down refuses the letter, and what is refused is not shown");
}
