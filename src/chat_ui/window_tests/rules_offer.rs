//! The first rules file of a project (b4769, `chat_ui/rules_offer.rs`): in the empty Thread of Codex or Gemini CLI, whose own `/init` cannot be run from the Thread, where the folder
//! has no rules file, the line under the field offers `Create` and the name of the file in the place of the tips, and a press sends ONE plain message that the person could have
//! typed. No agent runs: the Thread is told by hand, the folder is a real one under the temporary folder, and what the Thread says to the agent is read from `said_so`.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;

/// A folder of its own under the temporary one, empty.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-rules-offer-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// The file that an agent reads for the rules of a project, as the card of rules files names it (`vendors::rules_file`).
fn file_of(vendor: crate::vendors::VendorId) -> &'static str {
    crate::vendors::rules_file::offered(vendor).expect("this agent is offered a file").name
}

/// The agent `who`, up in `dir`, that has said nothing.
fn up_in(who: &str, dir: &Path) -> Vec<Event> {
    vec![Event::Hello { who: who.into(), cwd: dir.display().to_string(), ready: true, session: Some("s1".into()) }]
}

/// The Thread, made while the file of the person says `config`.
fn made_under(cx: &mut TestAppContext, config: &str, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let config = crate::config::Config::parse(config).expect("the file is right");
    with_test_config(config, || slash_window(cx, said))
}

/// The window drawn until it settles, and the boxes of what is named in it.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(900.0), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..4 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    })
    .unwrap()
}

#[gpui_kit::test]
fn codex_and_gemini_cli_offer_the_file_in_a_folder_that_has_none_and_the_agents_that_run_init_in_the_thread_do_not(cx: &mut TestAppContext) {
    for (who, offered) in [("Codex", true), ("Gemini CLI", true), ("Claude Code", false), ("omp", false), ("OpenCode", false)] {
        let dir = scratch("who");
        let (_guard, handle, _terminal, _view) = made_under(cx, "", up_in(who, &dir));
        let boxes = drawn(cx, handle);
        assert_eq!(boxes.contains_key("chat-rules"), offered, "{who}: the offer stands exactly for the agents whose /init the Thread cannot run: {:?}", boxes.keys().filter(|k| k.starts_with("chat-")).collect::<Vec<_>>());
        assert_eq!(boxes.contains_key("chat-tips"), !offered, "{who}: the offer takes the place of the tips, and the tips stand where it does not");
        if offered {
            assert!(boxes.contains_key("chat-rules-create") && boxes.contains_key("chat-rules-dismiss"), "one button and the cross");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Whether the offer and the tips are drawn in the empty Thread of `who` in `dir`, made while the file of the person says `config`. The window is gone when this returns: a test has one window at a time.
fn lines_of(cx: &mut TestAppContext, config: &str, who: &str, dir: &Path) -> (bool, bool) {
    let (_guard, handle, _terminal, _view) = made_under(cx, config, up_in(who, dir));
    let boxes = drawn(cx, handle);
    (boxes.contains_key("chat-rules"), boxes.contains_key("chat-tips"))
}

#[gpui_kit::test]
fn the_offer_is_gone_where_the_project_has_its_file_or_the_tips_are_off_or_words_are_written(cx: &mut TestAppContext) {
    // The file is in the folder.
    let dir = scratch("has");
    std::fs::write(dir.join(file_of(crate::vendors::VendorId::Codex)), "rules").unwrap();
    assert!(!lines_of(cx, "", "Codex", &dir).0, "a folder that has its rules file is offered nothing");
    // The file is at the root of the repository that the folder is in.
    let root = scratch("root");
    let inner = root.join("a").join("b");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join(file_of(crate::vendors::VendorId::Codex)), "rules").unwrap();
    assert!(!lines_of(cx, "", "Codex", &inner).0, "a folder in a repository whose root has the file has its rules");
    // The file of the other agent is not this agent's.
    let other = scratch("other");
    std::fs::write(other.join(file_of(crate::vendors::VendorId::Gemini)), "rules").unwrap();
    assert!(lines_of(cx, "", "Codex", &other).0, "the file of the other agent is not the one that Codex reads");
    // The tips are off: the line is the setting's, and it is not drawn at all.
    let off = scratch("off");
    assert_eq!(lines_of(cx, "show_tips = false\n", "Codex", &off), (false, false), "a person who sent the line away is not offered the file");
    // Words in the field: the offer gives way to what the person is writing.
    let typing = scratch("typing");
    let (_guard, handle, _terminal, view) = made_under(cx, "", up_in("Codex", &typing));
    assert!(drawn(cx, handle).contains_key("chat-rules"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("fix the build", window, cx))).unwrap();
    assert!(!drawn(cx, handle).contains_key("chat-rules"), "the first words of the person's own message put the offer away");
    for folder in [dir, root, other, off, typing] {
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[gpui_kit::test]
fn a_press_sends_one_plain_message_that_names_the_file_and_a_second_press_sends_nothing(cx: &mut TestAppContext) {
    for (who, vendor) in [("Codex", crate::vendors::VendorId::Codex), ("Gemini CLI", crate::vendors::VendorId::Gemini)] {
        let file = file_of(vendor);
        let dir = scratch("press");
        let (_guard, handle, _terminal, view) = made_under(cx, "", up_in(who, &dir));
        drawn(cx, handle);
        forget_told();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.ask_for_rules(window, cx);
                view.ask_for_rules(window, cx);
            });
        })
        .unwrap();
        let said = said_so();
        assert_eq!(said.len(), 1, "{who}: ONE message and nothing else is said: {said:?}");
        match &said[0] {
            chat::Input::Say { text, files } => {
                assert!(files.is_empty(), "{who}: no file goes with it");
                assert!(text.contains(file), "{who}: the message names {file}: {text}");
                assert_eq!(text, &super::super::rules_offer::message(file), "{who}: it is the one message of the offer, in plain words");
                assert!(!text.starts_with('/'), "{who}: it is words, and not a command that the agent would take as its own");
            }
            other => panic!("{who}: a plain message was meant: {other:?}"),
        }
        assert!(!dir.join(file).exists(), "{who}: the window writes nothing: the agent does, with its own tools");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[gpui_kit::test]
fn the_cross_sends_the_line_away_for_good_as_it_does_for_the_tips(cx: &mut TestAppContext) {
    let dir = scratch("cross");
    let (_guard, handle, _terminal, view) = made_under(cx, "", up_in("Codex", &dir));
    let heard = std::rc::Rc::new(std::cell::Cell::new(0));
    let _listening = cx.update(|cx| {
        let heard = heard.clone();
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::TipsOff) {
                heard.set(heard.get() + 1);
            }
        })
    });
    assert!(drawn(cx, handle).contains_key("chat-rules"));
    view.update(cx, |view, cx| view.tips_dismissed(cx));
    cx.run_until_parked();
    assert_eq!(heard.get(), 1, "the window is asked to write the setting off, once");
    assert!(!drawn(cx, handle).contains_key("chat-rules"), "and the offer is gone with the line");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_offer_asks_the_folder_for_its_rules_file_on_a_thread_of_its_own_and_offers_nothing_while_the_folder_does_not_answer(cx: &mut TestAppContext) {
    let dir = scratch("stuck");
    let (_guard, _handle, _terminal, view) = made_under(cx, "", up_in("Codex", &dir));
    assert!(cx.update(|cx| view.read(cx).rules_offer_now(cx).is_some()), "the folder has no rules file, so the file is offered");
    let place = crate::stuck_disk::place_of("rules", &dir);
    let release = crate::testkit::stuck_disk::hold_out(&place);
    assert!(cx.update(|cx| view.read(cx).rules_offer_now(cx).is_none()), "a folder that does not answer is not known to have none: nothing is offered for now, and nothing waits for it");
    release.send(()).unwrap();
    crate::testkit::stuck_disk::until_back(&place);
    assert!(cx.update(|cx| view.read(cx).rules_offer_now(cx).is_some()), "the file is offered again once the folder has answered");
    let _ = std::fs::remove_dir_all(&dir);
}
