//! `/plan` typed in a Thread of omp over rpc (`fix170_omp_plan_twin_bubble_pinned_card`, b619). On 2026-11-01 a person in such a Thread chose Plan in the Mode
//! chip and sent a message: omp's RPC has no Plan mode, so the `/plan` that went to omp was answered by its model as words, the chip said Plan, and omp was
//! not in plan mode. The bridge offers no `mode` any more, so there is no chip and no row; and what is typed is held, with ONE quiet note that says where
//! omp's Plan mode is, and nothing is said to the model, with or without a file in the message. Where omp's session DOES name a `plan` mode (`omp acp`),
//! `/plan` is the window's own, as it is for every agent. No agent runs: what the window says to its agent is read from `said_so`.

use super::*;

const WHERE_IT_IS: &str = "omp's Plan mode is in its own screen: Show Terminal opens it.";

/// The Thread of omp over rpc, as its bridge tells it: a model and a thinking level, and no mode; with one turn in it.
fn omp_over_rpc(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![
        Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) },
        Event::Settings {
            items: vec![
                slash_setting("model", "Model", "model", "anthropic/claude-sonnet-4-5", &[("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5")]),
                slash_setting("thinking", "Thinking", "thought_level", "medium", &[("off", "Off"), ("low", "low"), ("medium", "medium"), ("high", "high")]),
            ],
        },
    ];
    events.extend(one_turn());
    slash_window(cx, events)
}

#[gpui_kit::test]
fn plan_typed_in_a_thread_of_omp_over_rpc_is_never_said_to_the_model_and_is_said_once_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_over_rpc(cx);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/plan add a retry", window, cx);
        assert!(said_so().is_empty(), "nothing is said to omp, and no Mode is set: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "/plan add a retry", "the words stay in the field, since nothing was done with them");
        assert_eq!(quiet_notes(&terminal, cx), [WHERE_IT_IS]);
        // Return again over the words that stayed does not fill the Thread with the same line.
        view.update(cx, |view, cx| view.send(window, cx));
        view.update(cx, |view, cx| view.send(window, cx));
    })
    .unwrap();
    assert_eq!(cx.update(|cx| quiet_notes(&terminal, cx)), [WHERE_IT_IS], "said once");
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert!(seen.borrow().is_empty(), "a typed command is not a choice in the list: the terminal is not opened behind the person's back");
}

#[gpui_kit::test]
fn plan_typed_with_a_file_in_the_message_is_no_more_said_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_over_rpc(cx);
    forget_told();
    view.update(cx, |view, _| view.files.push(Attached { path: "/w/notes.txt".into(), size: 12, lines: Some(1), pill: None }));
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/plan", window, cx);
        assert_eq!(view.read(cx).draft(cx), "/plan", "the words stay");
        assert_eq!(view.read(cx).files.len(), 1, "and so does the file");
    })
    .unwrap();
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(cx.update(|cx| quiet_notes(&terminal, cx)), [WHERE_IT_IS]);
}

#[gpui_kit::test]
fn the_thread_of_omp_over_rpc_has_no_mode_chip_and_no_plan_row(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = omp_over_rpc(cx);
    let settings = cx.update(|cx| terminal.read(cx).chat().map(|log| log.settings.clone())).expect("a conversation");
    assert!(settings.iter().all(|setting| setting.id != "mode"), "no mode is told");
    let talk = view.read_with(cx, |view, cx| view.talk(cx)).expect("a Thread that is ready");
    assert!(chat_offer::offers(&talk, &[], "pl", 40).iter().all(|row| !matches!(row, chat_offer::Offer::Builtin(own) if own.which == chat_offer::Builtin::Plan)));
    assert!(chat_offer::offers(&talk, &[], "mo", 40).iter().all(|row| !matches!(row, chat_offer::Offer::Builtin(own) if own.which == chat_offer::Builtin::Mode)));
}

#[gpui_kit::test]
fn where_omps_session_names_a_plan_mode_the_slash_is_the_windows_own(cx: &mut TestAppContext) {
    // What `omp acp` says in its session start: the same words of its own (`chat_options.rs`, `omp_reasoning`).
    let events = vec![
        Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) },
        Event::Settings {
            items: vec![
                slash_setting("mode", "Mode", "mode", "default", &[("default", "Default"), ("plan", "Plan")]),
                slash_setting("model", "Model", "model", "anthropic/claude-sonnet-4-5", &[("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5")]),
            ],
        },
    ];
    let (_guard, handle, terminal, view) = slash_window(cx, events);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/plan", window, cx);
        assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "plan".into() }]);
        assert_eq!(quiet_notes(&terminal, cx), ["Plan mode on."], "no word of omp's screen: the mode is switched, as it is for every agent that has one");
    })
    .unwrap();
}
