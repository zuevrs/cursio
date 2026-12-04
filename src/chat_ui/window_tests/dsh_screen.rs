//! A Thread of dsh in a window, and the two doors of it that go to the agent's own screen: the commands of the `/` menu that only a screen
//! has, and `Sign in` on the line of a turn that failed. dsh has a screen only where the person made its `tui` profile, and only on this
//! computer as far as the window can tell (`Product::has_screen`), so each is a door there and says something else elsewhere. The home of
//! dsh is a folder made for the test (`vendors::dsh::TestHome`), never the home of the person who runs it.

use super::*;
use crate::testkit::vendors::dsh::TestHome;

/// What an agent says when it is up and has taken one turn.
fn said_by(who: &str) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("s-{who}")) }];
    said.extend(one_turn());
    said
}

/// What a Thread of `who`, on this computer or on another, does with a command of the agent's screen typed in full and with one chosen in the
/// list: the quiet notes it leaves, and what it asks of its owner.
fn typed_and_chosen(cx: &mut TestAppContext, who: &str, local: bool) -> (Vec<String>, Vec<String>) {
    let (_guard, handle, terminal, view) = slash_window(cx, said_by(who));
    view.update(cx, |view, _| view.local = local);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/setup", window, cx);
        view.update(cx, |view, cx| view.add_text("/the", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/theme"], "{who}");
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert!(said_so().is_empty(), "a command of the screen never reaches the agent: {:?}", said_so());
    })
    .unwrap();
    let notes = cx.update(|cx| quiet_notes(&terminal, cx));
    let seen = seen.borrow().clone();
    (notes, seen)
}

#[gpui_kit::test]
fn the_menu_of_a_dsh_thread_is_a_door_to_its_screen_only_where_dsh_has_one(cx: &mut TestAppContext) {
    let home = TestHome::new("slash-window");
    // Five profiles and none is `tui`: dsh has no screen to go to. Typed, it is said where it is; chosen, it is said again and nothing opens.
    let (notes, seen) = typed_and_chosen(cx, "dsh", true);
    assert_eq!(notes, ["/setup is not available in a Thread with dsh.", "/theme is not available in a Thread with dsh."]);
    assert!(seen.is_empty(), "nothing was opened behind the person's back: {seen:?}");

    // The profile is made: a command that is typed says where it is, and one that is chosen opens the terminal, as for the other agents.
    home.make_the_screen();
    let (notes, seen) = typed_and_chosen(cx, "dsh", true);
    assert_eq!(notes, ["/setup is a screen of dsh's terminal: type /setup and pick Open in Terminal, or use Show Terminal."]);
    assert_eq!(seen, ["terminal"]);

    // On another computer the window cannot look into dsh's home, whatever this one has.
    let (notes, seen) = typed_and_chosen(cx, "dsh", false);
    assert_eq!(notes, ["/setup is not available in a Thread with dsh.", "/theme is not available in a Thread with dsh."]);
    assert!(seen.is_empty(), "{seen:?}");
}

#[gpui_kit::test]
fn the_menu_of_the_other_agents_is_a_door_to_their_screen_wherever_dsh_is(cx: &mut TestAppContext) {
    // Claude Code is the agent of these windows, and has its screen on another computer too. No `tui` profile is made.
    let _home = TestHome::new("slash-others");
    for local in [true, false] {
        let (notes, seen) = typed_and_chosen(cx, "Claude", local);
        assert_eq!(notes, ["/setup is a screen of Claude's terminal: type /setup and pick Open in Terminal, or use Show Terminal."], "local {local}");
        assert_eq!(seen, ["terminal"], "local {local}");
    }
}

/// Whether the line of a turn that failed for want of a sign-in offers `Sign in`, `Try again` and the page of the agent in Settings, Agents, in a Thread of `who`.
fn the_line_offers(cx: &mut TestAppContext, who: &str, local: bool) -> (bool, bool, bool) {
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("s-{who}")) }];
    said.extend([
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Failed, words: "HTTP 401 Unauthorized".into(), secs: 1 },
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    view.update(cx, |view, _| view.local = local);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-error-line-"), "the turn that failed has its line, in:\n{all}");
        (all.contains("chat-error-sign-in:"), all.contains("chat-retry:"), all.contains("chat-error-agent-settings:"))
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_line_of_a_failed_turn_of_dsh_signs_in_only_where_there_is_a_screen_to_do_it_in(cx: &mut TestAppContext) {
    let home = TestHome::new("line-window");
    // No `tui` profile: nowhere to sign in in a screen. Mended to the new fact (b5339): the line offers the page of dsh in Settings, Agents, where its `Sign in` is, and not the retry, which cannot pass before the sign-in.
    assert_eq!(the_line_offers(cx, "dsh", true), (false, false, true));
    // The profile is made: the line goes to the screen, as the others' do.
    home.make_the_screen();
    assert_eq!(the_line_offers(cx, "dsh", true), (true, false, false));
    // Another computer's dsh has no screen from here, and its page in Settings is this computer's: the retry that every line has.
    assert_eq!(the_line_offers(cx, "dsh", false), (false, true, false));
    // The other agents are as they were, here and there, and so is one that Cursio does not know.
    assert_eq!(the_line_offers(cx, "Claude", true), (true, false, false));
    assert_eq!(the_line_offers(cx, "Claude", false), (true, false, false));
    assert_eq!(the_line_offers(cx, "Helper", true), (false, true, false));
}
