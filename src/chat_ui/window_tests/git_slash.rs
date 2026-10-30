//! `/stage` and `/commit` in the menu of a Thread (`g4`, `build95_git_where_the_thread_is`): where they are offered (a folder that git has said
//! how it stands, and where the agent and the person's skills have no command of the name), what a typed one asks of the window (an event, and
//! no word of it to the agent), the note that says why where there is no repository, and the note that the window puts in the Thread.

use super::menus_and_slash::{claude_settings, one_turn, quiet_notes, slash_window, write_and_send};
use super::*;
use crate::chat_ui::{GitAsk, GitView};

/// The Thread of a Claude in a folder of which git has said how it stands (a view with no step: the menu only asks that git knows).
fn in_a_repository(view: &Entity<ChatView>, cx: &mut TestAppContext) {
    view.update(cx, |view, _| view.set_git_source(std::rc::Rc::new(|_: &gpui_kit::App, _: &[String]| GitView { known: true, bar: None })));
}

/// What a Thread asks of its window, as short words: a test reads them in order, once the update that asked is over.
fn watch(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (std::rc::Rc<std::cell::RefCell<Vec<GitAsk>>>, impl Sized + use<>) {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::GitAsk(ask) = event {
                kept.borrow_mut().push(ask.clone());
            }
        })
    });
    (seen, listening)
}

fn rows_of(view: &Entity<ChatView>, cx: &mut TestAppContext, typed: &str) -> Vec<String> {
    cx.update(|cx| {
        let _ = typed;
        view.read(cx).offers().map(|offers| offers.0).unwrap_or_default()
    })
}

#[gpui_kit::test]
fn the_menu_has_stage_and_commit_in_a_repository_and_not_elsewhere(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/sta", window, cx))).unwrap();
    cx.run_until_parked();
    let none = rows_of(&view, cx, "/sta");
    assert!(!none.iter().any(|row| row == "/stage"), "no repository, no /stage: {none:?}");

    in_a_repository(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.clear_field(window, cx);
            view.add_text("/sta", window, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rows_of(&view, cx, "/sta").iter().any(|row| row == "/stage"), "in a repository: {:?}", rows_of(&view, cx, "/sta"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.clear_field(window, cx);
            view.add_text("/comm", window, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rows_of(&view, cx, "/comm").iter().any(|row| row == "/commit"), "{:?}", rows_of(&view, cx, "/comm"));
}

#[gpui_kit::test]
fn typed_stage_and_commit_ask_the_window_and_say_nothing_to_the_agent(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    in_a_repository(&view, cx);
    let (seen, _listening) = watch(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/stage", window, cx);
        assert_eq!(view.read(cx).draft(cx), "", "a command that was run leaves the field as a message that was sent does");
        write_and_send(&view, "/commit  Fix the parser ", window, cx);
        write_and_send(&view, "/commit", window, cx);
        assert!(said_so().is_empty(), "no word of it is said to the agent: {:?}", said_so());
        let said: Vec<String> = view.read(cx).recall.said.iter().map(|message| message.text.clone()).collect();
        assert_eq!(said[said.len() - 3..], ["/stage", "/commit  Fix the parser", "/commit"], "and the arrow up brings them back");
    })
    .unwrap();
    assert_eq!(*seen.borrow(), [GitAsk::Stage, GitAsk::Commit("Fix the parser".to_string()), GitAsk::Commit(String::new())]);
}

#[gpui_kit::test]
fn in_a_folder_that_is_no_repository_a_typed_stage_says_why_in_a_note_and_nothing_goes_to_the_agent(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, terminal, view) = slash_window(cx, said);
    let (seen, _listening) = watch(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/stage", window, cx);
        write_and_send(&view, "/commit fix it", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(quiet_notes(&terminal, cx), ["This folder has no git repository to stage in.", "This folder has no git repository to commit in."]);
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "the window is not asked");
}

#[gpui_kit::test]
fn a_commit_that_the_agent_has_is_the_agents_and_the_window_offers_none_of_its_own(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "commit".into(), about: "Commit with the agent's own care".into(), hint: None }];
    let mut said = vec![claude_settings("default"), Event::Commands { items: commands }];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    in_a_repository(&view, cx);
    let (seen, _listening) = watch(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.add_text("/comm", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    let rows = rows_of(&view, cx, "/comm");
    assert_eq!(rows.iter().filter(|row| row.as_str() == "/commit").count(), 1, "one row, the agent's: {rows:?}");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.clear_field(window, cx));
        write_and_send(&view, "/commit tidy up", window, cx);
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/commit tidy up"], "the agent's own command goes to the agent as it was typed");
    })
    .unwrap();
    assert!(seen.borrow().is_empty());
}

#[gpui_kit::test]
fn the_note_that_the_window_puts_in_the_thread_is_the_threads_own_kind_quiet_or_red(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, _handle, terminal, view) = slash_window(cx, said);
    view.update(cx, |view, cx| {
        view.put_note("Staged 2 files", false, cx);
        view.put_note("Files are in conflict: settle them first", true, cx);
    });
    cx.run_until_parked();
    let items: Vec<(String, bool)> = cx.update(|cx| {
        terminal.read(cx).chat().expect("a conversation").items.iter().filter_map(|item| if let Item::Note { text, bad } = item { Some((text.clone(), *bad)) } else { None }).collect()
    });
    assert_eq!(items, [("Staged 2 files".to_string(), false), ("Files are in conflict: settle them first".to_string(), true)]);
}
