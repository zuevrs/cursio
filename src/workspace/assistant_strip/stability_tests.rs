//! Exercise the sidebar through GPUI with local stand-in sessions.
use super::*;
use crate::assistants::{binding::Identity, opening};
use crate::testkit::assistants::of_project;
use crate::wire::AgentState;
use crate::workspace::assistants_tests::{boxes, changed, claude_thread, counts, found_agents, project_folder, scene, tie, with};
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn visiting_children_keeps_home_and_all_click_targets_in_place(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "stable-tree", &[(71882, "first"), (71883, "second"), (71884, "third")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("stable-tree");
    let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
    tie(&store, &owner, &root, "claude", "first");
    let snapshot = store.read();
    let one = snapshot.get(&owner).unwrap();
    let clear = one.check_use("", &root).unwrap();
    let who = Identity { agent: "claude".into(), ..Default::default() };
    for session in ["second", "third"] {
        opening::save_session(&store, &owner, &clear, &who, session, Some(&one.bindings[0].id)).unwrap();
    }
    let ids = store.read().get(&owner).unwrap().bindings.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
    for (pane, session) in [(71882, "first"), (71883, "second"), (71884, "third")] {
        claude_thread(cx, &ws, pane, &root, session, AgentState::Done);
        with(cx, handle, &ws, |ws, window, cx| ws.chat_changed(pane, window, cx));
    }
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    changed(cx, &ws);
    let initial = counts(cx, &ws);
    let toggle = format!("assistant-toggle-{}", owner.as_str());
    let press_toggle = |cx: &mut TestAppContext| {
        let [x, y, width, height] = boxes(cx, handle, &ws)[&toggle];
        crate::workspace::sidebar_hide_tests::point_at(cx, handle, x + width / 2.0, y + height / 2.0);
        click(cx, handle, "", &toggle);
    };
    press_toggle(cx);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.branches.open.contains(owner.as_str())));
    let older = format!("assistant-{}-older", owner.as_str());
    if boxes(cx, handle, &ws).contains_key(&older) { click(cx, handle, "", &older); }
    let keys = ids.iter().map(|id| format!("branch-{}-{}", owner.as_str(), id.as_str())).collect::<Vec<_>>();
    let positions = |cx: &mut TestAppContext| {
        let rows = boxes(cx, handle, &ws);
        keys.iter().map(|key| rows.get(key).unwrap_or_else(|| panic!("missing {key} among {:?}",
            rows.keys().filter(|name| name.starts_with("branch-")).collect::<Vec<_>>()))[1]).collect::<Vec<_>>()
    };
    let before = positions(cx);
    assert!(before[0] < before[2] && before[2] < before[1]);
    for (index, pane) in [(2, 71884), (1, 71883), (2, 71884)] {
        click(cx, handle, "", &keys[index]);
        assert_eq!(positions(cx), before);
        ws.read_with(cx, |ws, cx| {
            assert_eq!(ws.tabs[ws.active].focused, pane);
            let line = ws.assistant_lines(cx).into_iter().find(|line| line.id == owner).unwrap();
            let items = ws.assistant_items(&line, None, cx);
            assert_eq!(items.iter().filter(|item| item.order.home).map(|item| item.key.as_str()).collect::<Vec<_>>(),
                [ids[0].as_str()]);
        });
    }
    click(cx, handle, "", &format!("owner-side-assistant-{}", owner.as_str()));
    assert_eq!(positions(cx), before);
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.tabs[ws.active].focused, 71882);
        assert!(ws.assistants.branches.open.contains(owner.as_str()));
    });
    press_toggle(cx);
    assert!(!boxes(cx, handle, &ws).contains_key(&keys[0]));
    assert_eq!(counts(cx, &ws), initial);
}

#[gpui_kit::test]
fn room_disclosure_switches_the_exact_thread_and_creates_another(cx: &mut TestAppContext) {
    use crate::assistant_rooms::{record::{Room, RoomId}, store::RoomStore, threads::RoomThreadId, transcript::{RoomEntry, Sender}};
    let id = RoomId::fresh().unwrap();
    let bot = AssistantId::fresh(|_| false).unwrap();
    let mut room = Room::new(id.clone(), "Design", Room::home_project().clone(), vec![bot.clone()]);
    room.history.append(RoomEntry { sender: Sender::Assistant(bot), timestamp: 1, text: "Review".into(), turn_id: "one".into() });
    let path = RoomStore::folder(&crate::config::data_dir(), Room::home_project()).join(id.as_str()).with_extension("json");
    let mut store = RoomStore::create(path, room).unwrap();
    let child = RoomThreadId::fresh().unwrap();
    store.create_thread(store.room().revision, child.clone()).unwrap();
    let (opened, _) = scene(cx, "room-tree", &[(71885, "outside")]);
    let (_guard, handle, ws, _clock) = opened;
    let key = format!("side-{}", id.as_str());
    let current = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| {
        ws.room_summaries(cx).into_iter().find(|room| room.id == id).unwrap()
    });
    assert!(current(cx).threads.is_empty());
    click(cx, handle, "", &format!("{key}-toggle"));
    cx.run_until_parked();
    let shown = current(cx);
    assert_eq!(shown.threads.len(), 2);
    assert_eq!(shown.threads[0].unread, 1);
    assert!(shown.focused.is_none());
    for thread in [RoomThreadId::Main, child.clone()] {
        click(cx, handle, "", &format!("{key}-{}", thread.as_str()));
        cx.run_until_parked();
        assert_eq!(current(cx).focused, Some(thread));
    }
    click(cx, handle, "", &format!("{key}-new"));
    cx.run_until_parked();
    let after = current(cx);
    assert_eq!(after.threads.len(), 3);
    assert_eq!(after.focused.as_ref(), Some(&after.threads[2].id));
    assert_eq!(after.threads[0].unread, 0);
}

#[gpui_kit::test]
fn search_from_a_bot_only_lists_its_own_threads(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "search-id", &[(71886, "outside")]);
    let (_guard, handle, ws, _clock) = opened;
    let make = |tag: &str| {
        let root = project_folder(tag);
        let id = store.create(of_project("River", &root.to_string_lossy())).unwrap();
        tie(&store, &id, &root, "claude", tag);
        id
    };
    let first = make("search-north");
    let other = make("search-south");
    changed(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        assert!(ws.assistant_destinations(cx).iter().any(|row| row.assistant == other));
        let rows = ws.search_destinations(Some(&first), cx);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].assistant, first);
        assert!(rows[0].thread.is_some());
        ws.open_assistant_menu(first.clone(), store.read().get(&first).unwrap().revision, window.mouse_position(), window, cx);
    });
    click(cx, handle, "", "assistant-menu-search");
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.sidebar.menu.as_ref().is_some_and(|menu| menu.field.is_some())));
}

#[gpui_kit::test]
fn the_hover_menu_follows_an_unsent_pane_through_session_assignment_and_close(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "blank-bot-row", &[(71887, "blank"), (71888, "outside")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("blank-bot-row");
    let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
    found_agents(cx, &ws, &["claude"]);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.config.ask_before_archive = false;
        ws.select_tab_at(0, window, cx);
        ws.wait_for_test_assistant(71887, owner.clone(), &root);
        ws.panes[&71887].terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(root.clone());
            terminal.hears(&[crate::chat::Event::Reset, crate::chat::Event::Hello {
                who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: None,
            }], cx);
        });
        ws.toggle_threads(owner.as_str(), cx);
    });
    changed(cx, &ws);
    let more = |cx: &mut TestAppContext, key: &str| {
        let button = format!("branch-{}-{key}-more", owner.as_str());
        let [x, y, w, h] = boxes(cx, handle, &ws)[&button];
        crate::workspace::sidebar_hide_tests::point_at(cx, handle, x + w / 2.0, y + h / 2.0);
        click(cx, handle, "", &button);
    };
    more(cx, "pending-71887");
    click(cx, handle, "", "assistant-thread-open");
    assert!(store.read().get(&owner).unwrap().bindings.is_empty());
    claude_thread(cx, &ws, 71887, &root, "blank-bot-session", AgentState::Done);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.assistant_thread_told(71887, cx);
        ws.chat_changed(71887, window, cx);
    });
    changed(cx, &ws);
    let id = store.read().get(&owner).unwrap().bindings[0].id.clone();
    more(cx, id.as_str());
    click(cx, handle, "", "assistant-thread-close");
    changed(cx, &ws);
    ws.read_with(cx, |ws, cx| {
        assert!(!ws.panes.contains_key(&71887));
        assert!(ws.panes.contains_key(&71888));
        assert!(ws.search_destinations(Some(&owner), cx).is_empty());
    });
    assert!(store.read().sole_holder_of("blank-bot-session").is_none());
}

#[gpui_kit::test]
fn right_click_archives_the_home_pane_and_can_restore_or_remove_its_history(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::InputEvent as _;
    let (opened, store) = scene(cx, "archive-bot-row", &[(71889, "home"), (71890, "outside")]);
    let (_guard, handle, ws, _clock) = opened;
    let root = project_folder("archive-bot-row");
    let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
    found_agents(cx, &ws, &["claude"]);
    tie(&store, &owner, &root, "claude", "archive-bot-session");
    claude_thread(cx, &ws, 71889, &root, "archive-bot-session", AgentState::Done);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.config.ask_before_archive = false;
        ws.chat_changed(71889, window, cx);
        ws.select_tab_at(0, window, cx);
        ws.toggle_threads(owner.as_str(), cx);
        ws.assistants.branches.toggle_all(owner.as_str());
    });
    changed(cx, &ws);
    let key = format!("branch-{}-{}", owner.as_str(), store.read().get(&owner).unwrap().bindings[0].id.as_str());
    let choose = |cx: &mut TestAppContext, action: &str| {
        let [x, y, w, h] = boxes(cx, handle, &ws)[&key];
        let position = gpui_kit::point(px(x + w / 2.0), px(y + h / 2.0));
        cx.update_window(handle, |_, window, cx| {
            let down = MouseDownEvent { button: MouseButton::Right, position, modifiers: Default::default(), click_count: 1, first_mouse: false };
            let up = gpui_kit::MouseUpEvent { button: MouseButton::Right, position, modifiers: Default::default(), click_count: 1 };
            let _ = window.dispatch_event(down.to_platform_input(), cx);
            let _ = window.dispatch_event(up.to_platform_input(), cx);
            window.render_frame(cx);
        }).unwrap();
        click(cx, handle, "", action);
        changed(cx, &ws);
    };
    choose(cx, "assistant-thread-archive");
    ws.read_with(cx, |ws, cx| {
        assert!(!ws.panes.contains_key(&71889));
        assert!(ws.search_destinations(Some(&owner), cx)[0].archived);
    });
    assert!(store.read().sole_holder_of("archive-bot-session").is_none());
    choose(cx, "assistant-thread-restore");
    assert!(!ws.read_with(cx, |ws, cx| ws.search_destinations(Some(&owner), cx)[0].archived));
    choose(cx, "assistant-thread-home");
    assert!(store.read().sole_holder_of("archive-bot-session").is_some());
    choose(cx, "assistant-thread-archive");
    choose(cx, "assistant-thread-remove");
    assert!(!boxes(cx, handle, &ws).contains_key(&key));
    assert!(ws.read_with(cx, |ws, cx| ws.search_destinations(Some(&owner), cx).is_empty()));
}
