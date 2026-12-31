use super::*;
use crate::testkit::wire::pane_info_for_test;

/// A project folder of this run's own, with a source file that has one function in it.
pub(super) fn a_project(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("chat-{name}"));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/lib.rs"), "/// Offers.\npub fn offer_me() {\n}\n").unwrap();
    std::fs::write(dir.join("README.md"), "hello").unwrap();
    dir
}

#[gpui_kit::test]
fn an_at_offers_more_than_files_and_what_is_chosen_goes_along_with_the_message_as_a_pill(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("mentions");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    view.update(cx, |view, _| view.set_terminal_source(std::rc::Rc::new(|_, _| Some(("zsh".to_string(), "$ cargo test\nok\n".to_string())))));
    let write = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text(text, window, cx))).unwrap();
        cx.run_until_parked();
    };
    let offered = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows));
    write(cx, "see @");
    // The files are read away from the keys; the offers are made again when they are there.
    assert_eq!(offered(cx).unwrap(), ["@terminal", "@folder:", "@symbol:", "@url:", "README.md", "lib.rs"]);
    // The terminal that is nearest goes along as a pill with its name, and the words stay in the field.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "see @terminal ");
        assert_eq!(view.files.len(), 1);
        let pill = view.files[0].pill.clone().expect("a pill");
        assert_eq!((pill.kind, pill.label.as_str()), (context::Kind::Terminal, "zsh"));
        let kept = std::fs::read_to_string(&view.files[0].path).unwrap();
        assert!(kept.starts_with("# Terminal: zsh\n") && kept.ends_with("$ cargo test\nok\n"), "{kept}");
        assert!(crate::os_paths::with_slashes(&view.files[0].path).contains("cursio-context/terminal-"), "{}", view.files[0].path);
    });
    // A function is named by `@symbol:`: the source is read once, and what is chosen is the function with its comment.
    write(cx, "and @symbol:offer");
    assert_eq!(offered(cx).unwrap(), ["offer_me"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.files.len(), 2);
        assert_eq!(view.files[1].pill.as_ref().map(|pill| (pill.kind, pill.label.as_str())), Some((context::Kind::Symbol, "offer_me")));
        assert_eq!(std::fs::read_to_string(&view.files[1].path).unwrap(), "// src/lib.rs:1-3  (fn offer_me)\n/// Offers.\npub fn offer_me() {\n}\n");
        assert!(view.mentions.reading.is_empty(), "nothing is waited for any more");
    });
    // A folder is named by what is typed of it; the files that it has go along as a list.
    write(cx, " and @folder:sr");
    assert_eq!(offered(cx).unwrap(), ["src/"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let view = view.read(cx);
        let folder = view.files.iter().find_map(|file| file.pill.as_ref().filter(|pill| pill.kind == context::Kind::Folder)).expect("a pill for the folder");
        assert_eq!(folder.label, "src/");
    });
    // The pills are drawn as controls of their own, each with a way to take it back.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let drawn = crate::probe::all();
        for name in ["chat-context-0:", "chat-context-1:", "chat-context-2:"] {
            assert!(drawn.contains(name), "{name} is drawn:\n{drawn}");
        }
        assert!(!drawn.contains("chat-file-0:"), "a mention is not a file");
        view.update(cx, |view, cx| view.detach(0, cx));
        assert_eq!(view.read(cx).files.len(), 2, "the pill is taken back");
    })
    .unwrap();
    // A message goes along with what its mentions named.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.update(|cx| assert!(view.read(cx).files.is_empty() && view.read(cx).draft(cx).is_empty()));
}

#[gpui_kit::test]
fn what_a_mention_could_not_read_is_said_in_the_chat_and_a_message_waits_for_what_is_read(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("mentions-failed");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    // No terminal is near: it is not offered, and asking for it by hand says so.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.add_text("see @", window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(!view.read(cx).offers().unwrap().0.contains(&"@terminal".to_string())));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.read_terminal(cx))).unwrap();
    // Thread has its capital (fix6_thread_capital).
    cx.update(|cx| assert_eq!(notes(&terminal, cx), ["@terminal: there is no terminal beside this Thread"]));
    // A message is held back while what a mention names is read, and goes when it is.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.mentions.reading.push((context::Kind::Url, "https://example.com".into()));
            view.composer.update(cx, |input, cx| input.set_value("summarise it", window, cx));
            view.send(window, cx);
            assert_eq!(view.draft(cx), "summarise it", "it waits");
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(crate::probe::all().contains("chat-context-reading-0:"), "the pill that waits is drawn");
        view.update(cx, |view, cx| {
            view.mentions.reading.clear();
            view.send(window, cx);
            assert_eq!(view.draft(cx), "", "and goes once there is nothing to wait for");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_slash_offers_the_skills_of_every_agent_with_whose_they_are_and_a_foreign_one_goes_along_as_its_file(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("skills");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    // The folders of the agents are read from the home of whoever runs this, which is not what a test is about: the skills are put where
    // they would have been read into.
    let skill = dir.join("ship.md");
    std::fs::write(&skill, "Ship it").unwrap();
    view.update(cx, |view, _| {
        view.mentions.skilling = false;
        view.mentions.skills = Some(Arc::new(vec![
            chat_offer::Skill { name: "ship".into(), about: "Ship it".into(), badge: "Cursor".into(), path: skill.clone(), foreign: true },
            chat_offer::Skill { name: "review".into(), about: "Review a change".into(), badge: "Claude".into(), path: dir.join("review.md"), foreign: false },
        ]));
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        // What the window does for the thread comes first (a thread with no settings and no message yet has these three), then the skills.
        // Mended by build11_agent_settings_sheet: Claude Code has a settings sheet now, so the window's `/settings` row stands after the
        // window's own commands (as omp's does), and the skills are one place further.
        // Mended by b2398: `/copy` is the window's own and stands after them, so the skills are one place further; and by b2400 for `/skills`, another, and by b2401 for `/help`, another.
        // Mended by b3392: `/shell` is the window's own and stands after `/diff`, so the skills are one place further.
        // Mended by b4552: `/fireworks` is the window's own and stands after `/shell`, so the skills are one place further.
        // Mended to the new fact: `/restart` is the window's own and stands after `/fireworks`, so the skills are one place further again.
        assert_eq!(view.read(cx).offers().unwrap().0, ["/compact", "/new", "/diff", "/shell", "/fireworks", "/restart", "/settings", "/copy", "/skills", "/help", "/ship", "/review"]);
        let mut drawn = false;
        for _ in 0..4 {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            if crate::probe::all().contains("offer-0:") {
                drawn = true;
                break;
            }
        }
        assert!(drawn, "the rows are drawn");
        // The one of another agent's goes along as its file; the one of this agent's is only a word.
        view.update(cx, |view, cx| view.offer_accept(Some(10), window, cx));
        assert_eq!(view.read(cx).draft(cx), "/ship ");
        assert_eq!(view.read(cx).attached(), [skill.to_str().unwrap()]);
        view.update(cx, |view, cx| {
            view.detach(0, cx);
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.add_text("/rev", window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/review"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).draft(cx), "/review ");
        assert!(view.read(cx).attached().is_empty(), "this agent knows its own skill by its name");
    })
    .unwrap();
}

/// A click on the control that a script knows by this name, through the window's real input path.
pub(super) fn click_on(window: &mut Window, cx: &mut App, name: &str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                window.render_frame(cx);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is drawn"));
    // The box a probe records is where the control stands in the window, in real points: the interface size is not applied to it a second time.
    let position = gpui_kit::point(crate::scale::raw(x), crate::scale::raw(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
            button: gpui_kit::MouseButton::Left,
            position,
            modifiers: gpui_kit::Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// The window at the width a chat is read at, drawn until it settles, and the boxes of what is named in it.
pub(super) fn drawn_boxes(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(860.0), px(760.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// What the agent says when it asks leave for a call: that it began, and the question.
pub(super) fn permission(id: u64, title: &str, kind: &str, details: Vec<Detail>) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: format!("call-{id}"), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None },
        Event::Ask {
            id,
            what: AskKind::Permission,
            title: title.into(),
            details,
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: chat::Shape::default(),
        },
    ]
}

#[gpui_kit::test]
fn always_allow_answers_the_ask_and_the_later_ones_of_its_kind_and_nothing_that_could_do_more(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }];
    said.extend(permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]));
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    // The ask has the button, named by its number, and there is no chip before anything was allowed.
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-ask-session-1"), "{:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-ask-1-0") && boxes.contains_key("chat-ask-1-2"), "the agent's own buttons are as they were");
        assert!(!boxes.contains_key("chat-footer-allow"), "nothing is allowed yet");
        click_on(window, cx, "chat-ask-session-1");
        let view = view.read(cx);
        assert!(view.session_allowed_tools.contains("execute:cargo test"), "{:?}", view.session_allowed_tools);
        assert!(view.govern.answered.contains(&1), "its own ask was answered");
    })
    .unwrap();
    // The agent heard it. Of the asks that come together, the one for the same program is answered at once and the other is not.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            let mut told = vec![Event::Answered { id: 1, label: Some("Allow once".into()), ok: true }];
            told.extend(permission(2, "cargo test -p cursio", "execute", vec![Detail::Output("$ cargo test -p cursio".into())]));
            told.extend(permission(3, "rm -rf target", "execute", vec![Detail::Output("$ rm -rf target".into())]));
            terminal.hears(&told, cx);
            // What the pane does at the end of what it heard.
            cx.notify();
        });
    });
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.govern.answered.contains(&2), "the same program is answered for the user");
        assert!(!view.govern.answered.contains(&3), "another command is asked about");
        assert_eq!(view.govern.auto, 1);
    });
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-footer-allow"), "the chip says that something is allowed: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-ask-session-3"), "a command that deletes has no such button");
        // Mended to the new fact (the chips of what the Thread was given are chips of the card's bar, and no strip hangs under it): the chip stood in a strip under the foot row.
        let (chip, line) = (boxes["chat-footer-allow"], boxes["chat-field"]);
        assert!(chip.0 >= line.0 - 1.0 && chip.0 + chip.2 <= line.0 + line.2 + 1.0 && chip.1 >= line.1 - 1.0 && chip.1 + chip.3 <= line.1 + line.3 + 1.0, "the chip is in the card: {chip:?} {line:?}");
        assert!(!boxes.contains_key("chat-footer-bar"), "no strip stands under the card: {:?}", boxes.keys().collect::<Vec<_>>());
        // Mended to the new fact: the chip opens a list, and what the list's `Forget` does is what asks about the kind again (`foot_row_chips.rs` presses it); here it is done as that row does it.
        view.update(cx, |view, cx| view.forget_allowed("execute:cargo test", cx));
        assert!(view.read(cx).session_allowed_tools.is_empty());
    })
    .unwrap();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&permission(4, "cargo test", "execute", vec![Detail::Output("$ cargo test".into())]), cx);
            cx.notify();
        });
    });
    cx.update(|cx| assert!(!view.read(cx).govern.answered.contains(&4), "after the reset it is asked again"));
}

#[gpui_kit::test]
fn always_allow_is_not_offered_for_a_call_that_names_a_private_file_or_goes_outside_the_project(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "tidy up".into(), queued: false, files: Vec::new() }];
    said.extend(permission(1, "Read .env", "read", Vec::new()));
    said.extend(permission(2, "rm -rf target", "execute", vec![Detail::Output("$ rm -rf target".into())]));
    said.extend(permission(3, "Edit /etc/hosts", "edit", vec![Detail::File("/etc/hosts".into()), Detail::Added("x".into())]));
    said.extend(permission(4, "Edit src/a.rs", "edit", vec![Detail::File("/w/src/a.rs".into()), Detail::Added("x".into())]));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        // Four asks do not fit in the window: what is in the log is asked, and the last, which is in sight, is drawn.
        let place = |id: u64, cx: &App| {
            view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Ask(ask) if ask.id == id)).unwrap()
        };
        for id in 1..=3 {
            assert_eq!(view.read(cx).allowance(place(id, cx), cx), None, "ask {id} is not safe to give for a session");
        }
        assert_eq!(view.read(cx).allowance(place(4, cx), cx), Some(("edit".to_string(), 0)), "a change inside the project is");
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key("chat-ask-session-4") && boxes.contains_key("chat-ask-4-0"), "{:?}", boxes.keys().filter(|name| name.starts_with("chat-ask")).collect::<Vec<_>>());
        for id in 1..=3 {
            assert!(!boxes.contains_key(&format!("chat-ask-session-{id}")), "ask {id} has no such button, where it is drawn");
        }
        // What is not allowed for the session is never answered for the user, whatever else is.
        view.update(cx, |view, cx| {
            view.session_allowed_tools.insert("edit".to_string());
            view.auto_allow(cx);
        });
        let view = view.read(cx);
        assert!(view.govern.answered.contains(&4) && !view.govern.answered.contains(&1) && !view.govern.answered.contains(&2) && !view.govern.answered.contains(&3));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_that_changed_files_its_plan_does_not_speak_of_says_so_and_a_click_accepts_them_into_the_plan(cx: &mut TestAppContext) {
    let edit = |id: &str, path: &str| {
        vec![
            Event::ToolBegan { id: id.into(), title: format!("Edit {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: id.into(), title: format!("Edit {path}"), ok: true, details: vec![Detail::File(path.into()), Detail::Added("x".into())], stopped: false },
        ]
    };
    let step = |what: &str| Step { what: what.into(), status: StepStatus::Done };
    let mut said = vec![
        Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
        Event::Plan { steps: vec![step("Move the lexer into src/lexer.rs"), step("Fix its tests")] },
    ];
    said.extend(edit("e1", "/w/src/lexer.rs"));
    said.extend(edit("e2", "/w/src/network.rs"));
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let reviewed = std::rc::Rc::new(std::cell::Cell::new(0));
    let heard = reviewed.clone();
    cx.update(|cx| cx.subscribe(&view, move |_, event: &ChatEvent, _| if matches!(event, ChatEvent::Review) { heard.set(heard.get() + 1) }).detach());
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Footer { .. })).unwrap());
    cx.update_window(handle, |_, window, cx| {
        let strays = view.read(cx).strays_of(footer, cx).expect("a file went outside the plan");
        assert_eq!(strays.pending, ["/w/src/network.rs"], "the lexer is the plan's, the network is not");
        let boxes = drawn_boxes(window, cx);
        let banner = boxes["chat-drift-banner"];
        for name in ["chat-drift-accept", "chat-drift-changes"] {
            let button = boxes[name];
            assert!(button.0 >= banner.0 - 1.0 && button.0 + button.2 <= banner.0 + banner.2 + 1.0, "{name} is in the banner: {button:?} {banner:?}");
        }
        assert!(boxes.contains_key(&format!("chat-footer-{footer}")), "it is in the row of the footer");
        // Open in Changes asks the window for the list of changes (heard once the click is over) and leaves the banner as it is.
        click_on(window, cx, "chat-drift-changes");
        assert!(crate::probe::all().contains("chat-drift-banner:"));
    })
    .unwrap();
    assert_eq!(reviewed.get(), 1, "the list of changes was asked for");
    cx.update_window(handle, |_, window, cx| {
        // Accept into Plan: the banner is a quiet line that says how many files were accepted.
        click_on(window, cx, "chat-drift-accept");
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.contains_key("chat-drift-banner") && !boxes.contains_key("chat-drift-accept"), "the banner is gone");
        assert!(boxes.contains_key("chat-drift-accepted"), "a line says what was accepted");
        let strays = view.read(cx).strays_of(footer, cx).expect("what was accepted is remembered");
        assert!(strays.pending.is_empty() && strays.accepted == 1);
    })
    .unwrap();
    assert_eq!(reviewed.get(), 1, "and accepting is not a review");
}

#[gpui_kit::test]
fn a_turn_with_no_plan_has_nothing_to_drift_from(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "fix it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "e1".into(), title: "Edit /w/src/a.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e1".into(), title: "Edit /w/src/a.rs".into(), ok: true, details: vec![Detail::File("/w/src/a.rs".into()), Detail::Added("x".into())], stopped: false },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let footer = view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Footer { .. })).unwrap();
        let boxes = drawn_boxes(window, cx);
        assert!(boxes.contains_key(&format!("turn-changes-{footer}")), "the card of the changes is there: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.keys().any(|name| name.starts_with("chat-drift-")), "but no banner");
        assert!(view.read(cx).strays_of(footer, cx).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_mode_a_chat_holds_is_what_handoff_choice_says_and_no_handoff_pill_or_bar_is_drawn(cx: &mut TestAppContext) {
    use crate::acp::plan::{Phase, Todo, TodoStatus};
    use crate::handoff::HandoffMode;
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-handoff") || name == "chat-footer-handoff"), "{:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
    let todo = Todo { content: "Split the lexer".into(), status: TodoStatus::InProgress, blocker: None, notes: Vec::new(), details: None };
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
                    Event::Said { text: "Starting with the lexer.".into(), fresh: true },
                    Event::Todos { phases: vec![Phase { name: "Parser".into(), tasks: vec![todo] }] },
                    Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
            cx.notify();
        });
    });
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(
            !boxes.keys().any(|name| name.starts_with("chat-handoff") || name == "chat-footer-handoff"),
            "a chat with a message in it draws no hand-off pill or bar: {:?}",
            boxes.keys().collect::<Vec<_>>()
        );
        assert_eq!(view.read(cx).handoff_choice(cx).0, HandoffMode::Full, "what nobody chose carries all of it, as it always did");
        // Plan & To-dos Only: the to-dos go along, the changes do not, and still no pill or bar is drawn.
        view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::PlanOnly, cx));
        let (mode, extras) = view.read(cx).handoff_choice(cx);
        assert_eq!(mode, HandoffMode::PlanOnly);
        assert_eq!(extras.todos.len(), 1);
        assert_eq!(extras.diff, None);
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-handoff") || name == "chat-footer-handoff"), "{:?}", boxes.keys().collect::<Vec<_>>());
        view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::Full, cx));
        assert_eq!(view.read(cx).handoff_choice(cx).0, HandoffMode::Full);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_model_menu_lists_its_models_and_has_no_rows_to_switch_agent(cx: &mut TestAppContext) {
    let model = chat::Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: "sonnet".into(),
        choices: vec![
            chat::Choose { value: "sonnet".into(), name: "Claude Sonnet".into(), note: String::new(), group: String::new() },
            chat::Choose { value: "opus".into(), name: "Claude Opus".into(), note: String::new(), group: String::new() },
        ],
        note: String::new(),
    };
    let (_guard, handle, _terminal, _view) = chat_window(
        cx,
        true,
        vec![
            Event::Settings { items: vec![model] },
            Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
        ],
    );
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.click(("setting", 0usize), cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(boxes.contains_key("chat-setting-model-sonnet") && boxes.contains_key("chat-setting-model-opus"), "the models are in the menu: {boxes:?}");
        assert!(
            !boxes.keys().any(|name| name.starts_with("chat-setting-agent-")),
            "the model menu has no rows to switch agent: {:?}",
            boxes.keys().collect::<Vec<_>>()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn summary_and_git_diff_reads_the_changes_of_the_folder_away_from_the_keys_and_again_when_a_turn_has_ended(cx: &mut TestAppContext) {
    use crate::handoff::HandoffMode;
    let said = vec![
        Event::User { text: "change the readme".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Changed it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, _handle, terminal, view) = chat_window(cx, true, said);
    let dir = a_project("handoff-changes");
    let git = |args: &[&str]| {
        let ran = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("git runs");
        assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "first"]);
    std::fs::write(dir.join("README.md"), "hello again").unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    // The whole of it carries no changes, and nothing is read for it.
    cx.update(|cx| assert_eq!(view.read(cx).handoff_choice(cx).1.diff, None));
    cx.update(|cx| view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::SummaryAndDiff, cx)));
    cx.run_until_parked();
    let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("the changes were read");
    assert!(diff.contains("+hello again") && diff.contains("README.md"), "{diff}");
    // A turn that ends after it was read has it read again, and it is what the next turn left.
    std::fs::write(dir.join("src/lib.rs"), "pub fn changed() {}\n").unwrap();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::User { text: "and the library".into(), queued: false, files: Vec::new() },
                    Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                ],
                cx,
            );
            cx.notify();
        });
    });
    cx.run_until_parked();
    let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("they were read again");
    assert!(diff.contains("+pub fn changed() {}"), "{diff}");
    // Getting ready for the door reads the changes again; a mode that does not carry the changes has none of them.
    std::fs::write(dir.join("src/lib.rs"), "pub fn changed_again() {}\n").unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
    cx.run_until_parked();
    let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("prepare_handoff read them");
    assert!(diff.contains("+pub fn changed_again() {}"), "{diff}");
    cx.update(|cx| {
        view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::PlanOnly, cx));
        assert_eq!(view.read(cx).handoff_choice(cx).1.diff, None);
    });
}

#[gpui_kit::test]
fn a_chat_on_another_computer_does_not_read_a_folder_of_this_one_for_its_changes(cx: &mut TestAppContext) {
    use crate::handoff::HandoffMode;
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }]);
    let dir = a_project("handoff-far");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    view.update(cx, |view, _| view.local = false);
    cx.update(|cx| view.update(cx, |view, cx| view.set_handoff_mode(HandoffMode::SummaryAndDiff, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        let (mode, extras) = view.read(cx).handoff_choice(cx);
        assert_eq!((mode, extras.diff), (HandoffMode::SummaryAndDiff, None), "the brief says that they could not be read, and says nothing of another folder");
    });
}

#[gpui_kit::test]
fn stop_resolves_open_ask_as_not_answered_and_ends_with_stopped_and_try_again_keeps_recall(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s-stop".into()) },
        Event::User { text: "run the migration".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Ask {
            id: 42,
            what: chat::AskKind::Permission,
            title: "Run migration".into(),
            details: vec![Detail::Output("sqlx migrate run".into())],
            offers: vec!["Allow once".into(), "Reject".into()],
            shape: chat::Shape::default(),
        },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // Initial prompt from replay is in Recall.
        view.update(cx, |view, _| {
            assert_eq!(view.recall.said, ["run the migration"]);
        });
        // Stopping the turn resolves the open ask with `label: None, ok: false` and renders `chat-stopped-line-2`.
        let stopped = [Event::Done { how: How::Stopped, words: "cancelled".into(), secs: 2 }];
        terminal.update(cx, |terminal, cx| terminal.hears(&stopped, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            let log = view.terminal.read(cx).chat().unwrap();
            match &log.items[1] {
                Item::Ask(ask) => assert_eq!(ask.answer, Some(chat::Answer { label: None, ok: false })),
                other => panic!("expected Item::Ask, got {other:?}"),
            }
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-stopped-line-2:"), "missing chat-stopped-line-2 in:\n{all}");
        assert!(all.contains("chat-retry:"), "stopped turn offers Try again in:\n{all}");

        // Now fail a turn with a long error and verify `chat-error-card-more-4` and `Try again` preserving `Recall`.
        let failed = [
            Event::User { text: "deploy to staging".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Done {
                how: How::Failed,
                words: format!("it failed: Connection reset by peer [request_id: req_019abcdef01] {}", "detail ".repeat(40)),
                secs: 1,
            },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&failed, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            assert_eq!(view.recall.said, ["run the migration", "deploy to staging"]);
            assert_eq!(view.recall.older("", 0).as_deref(), Some("deploy to staging"));
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("chat-error-line-4:"), "missing chat-error-line-4 in:\n{all}");
        // Mended to the new fact (b3988): the card over the field holds the `more` of a failure while it stands, and the line of the turn has none.
        assert!(all.contains("chat-error-card-more-4:"), "missing chat-error-card-more-4 in:\n{all}");
        assert!(all.contains("chat-retry:"), "missing chat-retry in:\n{all}");
        assert!(all.contains("chat-error-copy-request-id:"), "missing chat-error-copy-request-id in:\n{all}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_picture_for_an_agent_that_takes_none_is_offered_as_its_path_and_a_large_file_is_refused(cx: &mut TestAppContext) {
    let said = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-pics".into()) },
        Event::Takes { image: false },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let dir = crate::testkit::scratch::fresh("attach");
    let (shot, huge, note) = (dir.join("shot.png"), dir.join("huge.bin"), dir.join("note.txt"));
    std::fs::write(&shot, [0x89, b'P', b'N', b'G']).unwrap();
    std::fs::write(&note, "hello").unwrap();
    std::fs::File::create(&huge).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let text = |path: &std::path::Path| path.to_string_lossy().into_owned();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&[shot.clone(), huge.clone(), note.clone()], cx));
        view.update(cx, |view, _| {
            // Only the file goes along; the picture is offered as its path, and the large one is refused.
            assert_eq!(view.attached(), vec![text(&note)]);
            assert_eq!(view.path_offers, vec![text(&shot)]);
        });
        {
            let log = terminal.read(cx).chat().unwrap();
            let said: Vec<&str> = log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.as_str()) } else { None }).collect();
            assert!(said.contains(&"Cursor Agent takes no pictures, so shot.png was not attached"), "{said:?}");
            assert!(said.contains(&"huge.bin is larger than 50 MB, so it was not attached"), "{said:?}");
        }
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        assert!(crate::probe::all().contains("chat-path-offer-0:"), "the offer is a pill over the field:\n{}", crate::probe::all());
        // Taking the offer puts the path in the words, and the offer is gone.
        view.update(cx, |view, cx| {
            view.use_path_offer(0, window, cx);
            assert_eq!(view.composer.read(cx).value().as_ref(), text(&shot));
            assert!(view.path_offers.is_empty());
        });
        // An agent that takes pictures is given the picture as any file.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Takes { image: true }], cx));
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&shot), cx);
            assert_eq!(view.attached(), vec![text(&note), text(&shot)]);
            assert!(view.path_offers.is_empty());
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn composer_draft_persists_across_chat_view_reopen_with_caret_at_end_and_clears_on_send(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("persist-reopen");
    let sess_id = format!("s-draft-restore-{}", std::process::id());
    let (_guard, handle, terminal, view) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-draft".into(),
            ready: true,
            session: Some(sess_id.clone()),
        }],
    );

    // 1. Type a draft in the first ChatView and save on blur/type.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_text("half-typed prompt\nsecond line", window, cx);
            assert_eq!(view.draft(cx), "half-typed prompt\nsecond line");
        });
    })
    .unwrap();

    // 2. Open a fresh ChatView over the same session/terminal (as after a window crash and reopen):
    //    the draft is restored into the composer with the caret at the end.
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view2.update(cx, |view2, cx| {
            assert_eq!(view2.draft(cx), "half-typed prompt\nsecond line");
            let cursor = view2.composer.read(cx).cursor();
            assert_eq!(
                cursor,
                "half-typed prompt\nsecond line".len(),
                "caret is placed at the end of the restored draft"
            );
            // 3. Sending the message clears the draft both in the composer and on disk.
            view2.send(window, cx);
            assert_eq!(view2.draft(cx), "");
        });
    })
    .unwrap();

    // 4. Reopening a third ChatView now starts with an empty composer.
    let view3 = cx
        .update_window(handle, |_, window, cx| {
            cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view3.read(cx).draft(cx), "");
    });
}

#[gpui_kit::test]
fn two_threads_in_one_folder_never_share_a_draft(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("two-threads");
    let (_guard, handle, _terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-same-folder".into(),
            ready: true,
            session: Some("s-thread-1".into()),
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.type_text("unsent draft in thread one", window, cx);
            assert_eq!(view.draft(cx), "unsent draft in thread one");
        });
    })
    .unwrap();

    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info2 = PaneInfo { process: "cursio".into(), cwd: Some("/w-same-folder".into()), ..pane_info_for_test(4) };
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| Terminal::attach(&session, &info2, theme.term, cx));
            terminal2.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w-same-folder".into(),
                            ready: true,
                            session: Some("s-thread-2".into()),
                        },
                    ],
                    cx,
                );
            });
            cx.new(|cx| ChatView::new(terminal2, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "", "a second Thread in the same folder starts empty");
        assert_eq!(view1.read(cx).draft(cx), "unsent draft in thread one");
    });
}

#[gpui_kit::test]
fn a_restart_with_the_old_pane_id_restores_the_old_draft(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("revive");
    let (_guard, handle, _terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-revive".into(),
            ready: true,
            session: None,
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.type_text("draft before server restart", window, cx);
            assert_eq!(view.draft(cx), "draft before server restart");
        });
    })
    .unwrap();

    // After a restart, the new Terminal gets a fresh pane id (19) and `revive: Some(3)`. Mended to the new fact (`build258`): `Workspace::restore` moves the words from the key of
    // pane 3 to the key of pane 19 before any Thread is up (`carry_drafts_of_a_restart`), and the Thread reads its own keys only.
    crate::chat_ui::ChatView::carry_drafts_of_a_restart("", &[(3, 19)]);
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 19, Some(PathBuf::from("/w-revive")), None, 100, theme.term, cx);
                t.revive = Some(3);
                t.set_size(80, 24, 8.0, 16.0);
                t.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w-revive".into(),
                            ready: true,
                            session: None,
                        },
                    ],
                    cx,
                );
                t
            });
            assert_eq!(terminal2.read(cx).revive, Some(3), "launch keeps revive readable");
            cx.new(|cx| ChatView::new(terminal2, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "draft before server restart");
    });
}

#[gpui_kit::test]
fn draft_and_attached_files_survive_a_switch(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("switch");
    let first = a_file("first_switch.rs");
    let second = a_file("second_switch.txt");
    let (_guard, handle, terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-switch".into(),
            ready: true,
            session: Some("s-switch-1".into()),
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.attach(&[first.clone(), second.clone()], cx);
            view.type_text("review these two attached files", window, cx);
            assert_eq!(view.draft(cx), "review these two attached files");
            assert_eq!(view.attached(), [first.to_str().unwrap(), second.to_str().unwrap()]);
        });
        // As `Workspace::drop_pane` does when switching Thread -> Terminal: flush draft, then close the old pane.
        view1.read(cx).draft_save_now(cx);
        terminal1.read(cx).close();
    })
    .unwrap();

    // Switching back Terminal -> Thread spawns a new pane (id 24) resuming the same session.
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            let terminal2 = cx.new(|cx| {
                let mut t = Terminal::spawn(&session, 24, Some(PathBuf::from("/w-switch")), None, 100, theme.term, cx);
                t.resumes("s-switch-1".into());
                t.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w-switch".into(),
                            ready: true,
                            session: Some("s-switch-1".into()),
                        },
                        Event::Resumed { loaded: true, told: 0 },
                    ],
                    cx,
                );
                t
            });
            cx.new(|cx| ChatView::new(terminal2, theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "review these two attached files");
        assert_eq!(
            view2.read(cx).attached(),
            [first.to_str().unwrap(), second.to_str().unwrap()],
            "attached files survive the Thread -> Terminal -> Thread switch"
        );
    });
}

#[gpui_kit::test]
fn a_close_within_300ms_of_the_last_key_keeps_the_last_key(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("fast-close");
    let (_guard, handle, terminal1, view1) = chat_window(
        cx,
        true,
        vec![Event::Hello {
            who: "Claude".into(),
            cwd: "/w-fast-close".into(),
            ready: true,
            session: Some("s-fast-close".into()),
        }],
    );
    cx.update_window(handle, |_, window, cx| {
        view1.update(cx, |view, cx| {
            view.type_text("almost done", window, cx);
            // Simulate a keystroke that updated the composer and started the 300 ms debounce timer (`draft_touch`)
            // without yet flushing the last character to disk.
            view.composer.update(cx, |input, cx| {
                input.set_value("almost done!", window, cx);
            });
            view.draft_edited = true;
            view.draft_touch(cx);
            assert!(view.draft_task.is_some(), "the 300 ms debounce timer is still pending");
        });
        // Flush on pane close / quit before 300 ms elapses.
        view1.read(cx).draft_save_now(cx);
        terminal1.read(cx).close();
    })
    .unwrap();

    let theme = Theme::new(Appearance::Dark);
    let view2 = cx
        .update_window(handle, |_, window, cx| {
            cx.new(|cx| ChatView::new(terminal1.clone(), theme, "Menlo".into(), true, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        assert_eq!(view2.read(cx).draft(cx), "almost done!", "the last key before close is kept");
    });
}

#[gpui_kit::test]
fn the_thread_has_no_pins_chip_even_when_a_pins_file_for_the_session_exists(cx: &mut TestAppContext) {
    let pins_dir = crate::config::data_dir().join("pins");
    std::fs::create_dir_all(&pins_dir).unwrap();
    let hash = crate::sha256::hex(b"Claude\ns1");
    let pins_file = pins_dir.join(format!("claude-{}.json", &hash[..16]));
    std::fs::write(
        &pins_file,
        r#"{"agent":"Claude","session":"s1","pins":[{"key":"u85944171f73967e8.0","first":"Pinned item","at":1}]}"#,
    )
    .unwrap();
    let said = vec![
        Event::User { text: "Pinned item".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Reply to it.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        // Mended to the new fact (design19_find_strip): the find button is a sign in the head of the pane, not a strip over the Thread.
        assert!(!all.contains("chat-find-open:"), "the Thread has no find button of its own in:\n{all}");
        assert!(!all.contains("chat-pins:"), "unexpected chat-pins chip in:\n{all}");
        assert!(!all.contains("msg-pin-0:"), "unexpected msg-pin-0 in:\n{all}");
    })
    .unwrap();
    let _ = std::fs::remove_file(&pins_file);
}

#[gpui_kit::test]
fn message_strip_has_one_copy_button_and_no_copy_more_caret(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "What is in app.rs?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "## Summary\n\nTake **care** of `app.rs`.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let all = crate::probe::all();
        assert!(all.contains("msg-copy-0:"), "missing msg-copy-0 on user message in:\n{all}");
        assert!(!all.contains("msg-copy-more-0:"), "unexpected msg-copy-more-0 on user message in:\n{all}");
        assert!(all.contains("msg-copy-1:"), "missing msg-copy-1 on answer in:\n{all}");
        assert!(all.contains("chat-copy-1:"), "missing chat-copy-1 on answer in:\n{all}");
        assert!(!all.contains("msg-copy-more-1:"), "unexpected msg-copy-more-1 on answer in:\n{all}");
    })
    .unwrap();
}

/// What the row of the footer draws for each of the agents, as the pure model of it (`chat_options::footer`) says it: ONE chip for the
/// model, with how much it thinks inside it (after its name, and only where the agent has a level to say) and the caret always; the access chip for
/// an agent that has a mode, whatever the mode is; a chip of its own for every other setting that is not at its usual; and no chip for how much it thinks.
#[gpui_kit::test]
fn footer_chips_today_for_each_of_the_seven_agents_real_payloads(cx: &mut TestAppContext) {
    // Each entry is `(agent_label, who, settings_after_learn_settings, says_level, has_mode)`: whether the chip of the model has how much it
    // thinks after its name, and whether the agent has a mode (a row of the model's first menu: the mode is no chip of the bar, the owner's A1399).
    // The words are `level_words`' to say: see `the_chip_of_the_model_says_how_much_it_thinks_...` in `chat_ui.rs`.
    use crate::testkit::chat_options::fixtures;
    let mut claude_low = fixtures::learned(&fixtures::claude_code());
    claude_low.iter_mut().find(|setting| setting.id == "effort").expect("Claude Code has an effort").current = "low".into();
    let cases = vec![
        ("omp (DeepSeek-V4.1-Flash, non-reasoning)", "omp", fixtures::learned(&fixtures::omp_non_reasoning()), false, true),
        ("omp (GLM-5.3-FlashX, reasoning)", "omp", fixtures::learned(&fixtures::omp_reasoning()), true, true),
        ("Claude Code (claude-agent-acp), Default effort", "Claude", fixtures::learned(&fixtures::claude_code()), false, true),
        ("Claude Code (claude-agent-acp), Low effort", "Claude", claude_low, true, true),
        ("Codex (codex-acp)", "Codex", fixtures::learned(&fixtures::codex()), true, true),
        ("Cursor Agent (parameterized select effort)", "Cursor", fixtures::learned(&fixtures::cursor_select()), true, true),
        ("OpenCode (opencode acp)", "OpenCode", fixtures::learned(&fixtures::opencode()), false, true),
        ("Pi (pi-acp without duplicate thinking mode)", "Pi", fixtures::learned(&fixtures::pi()), true, false),
        ("dsh (@deepseek-ai/dsh-acp after flattened groups)", "dsh", fixtures::learned(&fixtures::dsh()), false, true),
    ];

    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        for (agent, who, items, says_level, has_mode) in cases {
            terminal.update(cx, |terminal, cx| {
                let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
                terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
            });
            let footer = crate::chat_options::footer(who, &items);
            let entries = view.update(cx, |view, cx| {
                cx.notify();
                view.settings_row(cx).expect("settings_row returns Some for non-empty settings")
            });
            // Every agent here is in the mode that it begins in, and the bar has no chip of the mode for any (it is a row of the model's menu, `window_tests/form_calm_rest.rs`);
            // each of the other settings has a chip only while it is not at its usual value (`OtherControl::chip`).
            let picks = entries.iter().filter(|entry| matches!(entry.slot(), Slot::Model | Slot::Mode)).count();
            let chips = entries.iter().filter(|entry| matches!(entry.slot(), Slot::Other(_))).count();
            let differing: Vec<&crate::chat_options::OtherControl> = footer.others.iter().filter(|other| other.chip.is_some()).collect();
            assert_eq!(picks, 1, "{agent}: the model is the one pick of the bar, whether the agent has modes ({has_mode}) or not");
            assert_eq!(footer.mode.is_some(), has_mode, "{agent}: the agent has a mode where the case says so");
            assert_eq!(chips, differing.len(), "{agent}: a chip for each of the other settings that is not at its usual, and for no other");
            drop(entries);

            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            let chip = *boxes.get("chat-setting-model").unwrap_or_else(|| panic!("{agent}: no chip of the model in {boxes:?}"));
            // The name of the model, then how much it thinks where there is a level to say, then the caret: all inside the one chip.
            let name = *boxes.get("chat-model-name").unwrap_or_else(|| panic!("{agent}: the chip of the model has no name in {boxes:?}"));
            assert!(chip.0 <= name.0 + 0.5 && name.0 + name.2 <= chip.0 + chip.2, "{agent}: the name is inside the chip: {name:?} {chip:?}");
            assert_eq!(boxes.contains_key("chat-model-level"), says_level, "{agent}: how much it thinks is said after the name where it has a level: {boxes:?}");
            let words_end = match boxes.get("chat-model-level") {
                Some(level) => {
                    assert!(level.0 >= name.0 + name.2 - 0.5 && level.0 + level.2 <= chip.0 + chip.2, "{agent}: the level is after the name, inside the chip: {level:?} {name:?} {chip:?}");
                    level.0 + level.2
                }
                None => name.0 + name.2,
            };
            assert!(chip.0 + chip.2 - words_end >= 12.0, "{agent}: the caret is always there, after the words: the chip ends {} after them", chip.0 + chip.2 - words_end);
            // How much it thinks is not a chip of its own, under whatever id the agent gives it.
            if let Some(id) = footer.model.as_ref().and_then(|model| model.levels_id.as_ref()) {
                assert!(!boxes.contains_key(&format!("chat-setting-{id}")), "{agent}: how much it thinks (`{id}`) has no chip of its own: {boxes:?}");
            }
            // No chip of the access stands in the bar, and the agent's own start leaves no mark on the chip of the model.
            assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-setting-mode"), "{agent}: the mode is no chip of the bar: {boxes:?}");
            assert!(!boxes.contains_key("chat-opt-mode-mark"), "{agent}: the mode that it begins in leaves nothing: {boxes:?}");
            // On the screen: the model, then the others that are not at their usual, each after the one before.
            let mut order = vec![("model".to_string(), chip)];
            for other in differing {
                let name = format!("chat-setting-{}", other.id);
                let there = *boxes.get(&name).unwrap_or_else(|| panic!("{agent}: no chip {name} in {boxes:?}"));
                order.push((name, there));
            }
            for pair in order.windows(2) {
                assert!(pair[0].1.0 + pair[0].1.2 <= pair[1].1.0 + 1.0, "{agent}: {} stands before {}: {:?} {:?}", pair[0].0, pair[1].0, pair[0].1, pair[1].1);
            }
        }
    })
    .unwrap();
}

/// How much of the plan is left: for an agent that has told, a row of the model's menu (`chat-model-row-left`, also known as `chat-plan-left`),
/// and a chip after the model in the bar only where the plan is nearly gone (the rail's danger, from nine in ten used); nowhere for one that has
/// not, or when nothing was told. Mended for `build16_form_calm` (it was `the_chip_of_how_much_is_left_is_after_the_model_where_the_agent_has_told_and_is_not_there_where_it_has_not`:
/// the chip stood in the bar whenever the agent had told, before the mode, the first thing the bar gave up where the room was short).
#[gpui_kit::test]
fn how_much_of_the_plan_is_left_is_a_row_of_the_models_menu_and_a_chip_of_the_bar_only_where_it_is_nearly_gone(cx: &mut TestAppContext) {
    use crate::testkit::chat_options::fixtures;
    let part = |percent: u32| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace: crate::limits::Pace::On, resets_in: "31m".into(), at: "13:29".into() };
    let told = crate::limits::Said { pools: Vec::new(), five: Some(part(8)), week: Some(part(45)), month: None, resets: Some("13:29".into()), old: None };
    let nearly_gone = crate::limits::Said { pools: Vec::new(), five: Some(part(95)), week: Some(part(45)), month: None, resets: Some("13:29".into()), old: None };
    let hello = |who: &str| Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // A menu is gone after the update that pressed Escape, so each menu is opened in a step of its own and shut in the next.
    let drawn = |window: &mut Window, cx: &mut App| {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    };
    let shut = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| super::menus_and_slash::close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }], cx));

        // Nothing was told: no chip and no row of the plan, and the bar has the model and no chip of the access.
        let none = drawn(window, cx);
        assert!(!none.contains_key("chat-plan-left"), "an agent that has told nothing has no chip: {none:?}");
        assert!(none.contains_key("chat-model-picker") && !none.contains_key("chat-opt-mode"), "{none:?}");
        click_on(window, cx, "chat-setting-model");
        let first = drawn_again(window, cx);
        assert!(!first.contains_key("chat-model-row-left"), "and the first menu has no row of the plan: {:?}", names_with(&first, "chat-model-row-"));
    })
    .unwrap();
    shut(cx);

    // Claude Code has told, with plenty left: the bar says nothing of it, the first menu has the words, one row below the second hairline.
    let plenty = crate::testkit::limits::told_in_test("Claude Code", told.clone());
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx);
        assert!(!boxes.contains_key("chat-plan-left"), "plenty left is no chip of the bar: {boxes:?}");
        click_on(window, cx, "chat-setting-model");
        let first = drawn_again(window, cx);
        // MENDED to the new fact: the mode is the access button of the fixed row, which stands after the ordinary rows, so the plan's row is between the model's and the access.
        let (row, model) = (first["chat-model-row-left"], first["chat-model-row-model"]);
        assert!(first["chat-model-row-mode"].1 > row.1 && row.1 > model.1, "the plan's row stands between the model's and the access: {:?}", names_with(&first, "chat-model-row-"));
        assert_eq!(first["chat-plan-left"], row, "the row is known by the name of the chip that it replaces: {:?}", names_with(&first, "chat-"));
        assert!(row.1 > model.1, "after the model, below the second hairline: {model:?} {row:?}");
    })
    .unwrap();
    shut(cx);

    // The plan is nearly gone: the chip stands in the card's row, at its left before the model, as high as the row's chips, and it stands in the menu as well.
    // (Mended to the new fact, the owner's A1395: it stood in the foot line under the card, and that line is gone.)
    drop(plenty);
    let danger = crate::testkit::limits::told_in_test("Claude Code", nearly_gone.clone());
    cx.update_window(handle, |_, window, cx| {
        let all = drawn(window, cx);
        let at = |name: &str| all.get(name).copied().unwrap_or_else(|| panic!("`{name}` is drawn: {all:?}"));
        let (chip, model, field) = (at("chat-plan-left"), at("chat-model-picker"), at("chat-field"));
        assert!(model.1 + model.3 <= field.1 + field.3 + 0.5 && chip.1 >= field.1 - 0.5 && chip.1 + chip.3 <= field.1 + field.3 + 0.5, "the model and the chip are in the card: {model:?} {chip:?} {field:?}");
        let ring = all.get("chat-usage").copied();
        assert!(((chip.1 + chip.3 / 2.0) - (model.1 + model.3 / 2.0)).abs() <= 1.0, "in the line of the model's chip: {chip:?} {model:?}");
        assert!(chip.0 + chip.2 <= model.0 + 0.5, "before the model's chip: {chip:?} {model:?}");
        assert!((chip.3 - slots::HEIGHT).abs() <= 0.5, "as high as a chip of the row: {chip:?}");
        assert!(ring.is_none_or(|ring| chip.0 + chip.2 <= ring.0 + 0.5), "before the ring: {chip:?} {ring:?}");
        assert!((40.0..110.0).contains(&chip.2), "as wide as `5% left` and a chip's padding: {chip:?}");
        click_on(window, cx, "chat-setting-model");
        assert!(drawn_again(window, cx).contains_key("chat-model-row-left"), "the menu still has its row of the plan");
    })
    .unwrap();
    shut(cx);

    cx.update_window(handle, |_, window, cx| {
        // Where the room is short the chip is the first to go and the model stays. (Mended to the new fact, the owner's A1395: the chip stands in the card's row, and it is the first
        // of the row that the overflow takes.)
        window.resize(gpui_kit::size(px(200.0), px(760.0)));
        window.bounds_changed(cx);
        let narrow = drawn(window, cx);
        assert!(narrow.contains_key("chat-model-picker"), "the model stays: {narrow:?}");
        assert!(!narrow.contains_key("chat-plan-left"), "the chip has given way to it: {narrow:?}");
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);

        // An agent that tells nothing has no chip, whatever another has told.
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Cursor Agent"), Event::Settings { items: fixtures::learned(&fixtures::cursor_select()) }], cx));
        let other = drawn(window, cx);
        assert!(other.contains_key("chat-model-picker"), "{other:?}");
        assert!(!other.contains_key("chat-plan-left"), "Cursor Agent tells nothing of its plan: {other:?}");
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello("Claude Code"), Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }], cx));
        assert!(drawn(window, cx).contains_key("chat-plan-left"), "Claude Code again has it");

        // What was told is no more: the chip is gone.
        drop(danger);
        assert!(!drawn(window, cx).contains_key("chat-plan-left"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn pi_footer_does_not_duplicate_thinking_level_as_a_mode_chip(cx: &mut TestAppContext) {
    let items = crate::testkit::chat_options::fixtures::learned(&crate::testkit::chat_options::fixtures::pi());
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![Event::Settings { items }]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let boxes = boxes_drawn();
        // What pi calls its modes are its thinking levels: the agent has no mode, so no chip and no mark where one would be, and the level
        // is where it belongs, in the chip of the model.
        assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-setting-mode"), "the thinking levels of pi are not a mode: {boxes:?}");
        assert!(boxes.contains_key("chat-model-level"), "the thinking level of pi is in the chip of the model: {boxes:?}");
        assert!(!boxes.contains_key("chat-setting-thought_level"), "and has no chip of its own: {boxes:?}");
    })
    .unwrap();
}

/// What the probe knows is what is drawn: a level that the chip stops saying (the agent is back at its own Default) and the mark of a mode that
/// the agent stops having or is back from (the next agent has none) are not found where they were. The tests above clear the probe before they look; a scripted
/// run does not, and found `chat-model-level` still there after the level had gone.
#[gpui_kit::test]
fn a_level_or_a_mode_that_the_footer_no_longer_has_is_not_known_to_the_probe_any_more(cx: &mut TestAppContext) {
    use crate::testkit::chat_options::fixtures;
    let mut low = fixtures::learned(&fixtures::claude_code());
    low.iter_mut().find(|setting| setting.id == "effort").expect("Claude Code has an effort").current = "low".into();
    // This Thread begins in Plan; going back to its own Default takes the mark off the chip of the model, and the probe must not know the level that went.
    low.iter_mut().find(|setting| setting.id == "mode").expect("Claude Code has a mode").current = "plan".into();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Settings { items: low }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(boxes.contains_key("chat-model-level") && boxes.contains_key("chat-opt-mode-mark"), "Claude Code at Low in Plan has a level and the mark of its mode: {boxes:?}");
        // The agent goes back to its own Default: nothing is said after the name, and the mark is gone with it.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }], cx));
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(!boxes.contains_key("chat-model-level"), "a level that is not said any more is not known: {boxes:?}");
        assert!(!boxes.contains_key("chat-opt-mode-mark"), "a mark that the chip does not carry any more is not known: {boxes:?}");
        assert!(boxes.contains_key("chat-model-name"), "the name stays: {boxes:?}");
        // The next agent is Pi, which has no mode: its mark and its setting are gone, and its level is in the chip of the model.
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Pi".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) };
            terminal.hears(&[hello, Event::Settings { items: fixtures::learned(&fixtures::pi()) }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.render_frame(cx);
        let boxes = boxes_drawn();
        assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-opt-mode-mark"), "a mode that the agent has no more is not known: {boxes:?}");
        assert!(!boxes.contains_key("chat-setting-effort-default"), "the rows of a menu that is not open are not known: {boxes:?}");
        assert!(boxes.contains_key("chat-model-level"), "Pi has its level in the chip of the model: {boxes:?}");
    })
    .unwrap();
}

// Mended with build305 (the owner's A910, way C; it was `a_chip_of_the_model_that_is_wider_than_the_row_gives_up_how_much_it_thinks_first_and_then_its_name`): the chip of the model is in
// the card's row and says less in a new order, the WHOLE chip (the mark, the name and how much it thinks), then the mark with the level, then the mark alone, each as the words of the
// field would have less than their least (`field::TEXT_LEAST`); it is the level that stays and the name that goes first, and a name is never cut in half.
#[gpui_kit::test]
fn a_chip_of_the_model_that_is_wider_than_the_row_says_less_in_the_order_of_its_forms_and_never_half_of_itself(cx: &mut TestAppContext) {
    // The longest names that agents have: an omp model with its notes, and one of forty characters; each with a level that the agent says.
    let names = [("llm-router/deepseek", "DeepSeek-V4.1-Flash (auto, off-peak)"), ("a-40-character-model-name-from-a-gateway", "a-40-character-model-name-from-a-gateway")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    for (value, name) in names {
        let items = vec![
            setting("mode", "Mode", "mode", "default", "Default"),
            setting("model", "Model", "model", value, name),
            setting("thinking", "Thinking", "thought_level", "medium", "Medium"),
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx));
        // The form of the chip for each width, from the widest pane down: 0 the whole chip, 1 the mark with the name (how much it thinks has gone first, and then the name is cut by the room), 2 the mark
        // alone; and whether the card is the row there (it is the stacked card under a pane of about 268, `field::shape`). Mended to the new fact (the chip gives up how much it thinks before its name:
        // it was the name that went first and the level stayed after the mark), and the widths have steps of ten where the two forms in the middle are.
        let mut seen: Vec<(f32, u8, bool)> = Vec::new();
        // (Mended to the new fact, the owner's A959, P2: the bare microphone is not in the row at rest, so the row stands down to about 236 and the widths go on to 200, where the card is the stacked one.)
        for width in [900.0f32, 480.0, 420.0, 400.0, 390.0, 380.0, 370.0, 360.0, 350.0, 340.0, 320.0, 300.0, 280.0, 260.0, 240.0, 220.0, 200.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                let boxes = boxes_drawn();
                let (field, chip) = (boxes["chat-field"], boxes["chat-setting-model"]);
                let (words, level) = (boxes.get("chat-model-name").copied(), boxes.get("chat-model-level").copied());
                let rank = if words.is_some() && level.is_some() { 0 } else if words.is_some() { 1 } else { 2 };
                assert!(
                    chip.0 >= field.0 - 1.0 && chip.0 + chip.2 <= field.0 + field.2 + 1.0 && chip.1 >= field.1 - 0.5 && chip.1 + chip.3 <= field.1 + field.3 + 0.5,
                    "{name}: the chip is inside the card at {width}px: {chip:?} {field:?}"
                );
                if let Some(level) = level {
                    assert!(level.0 >= chip.0 - 0.5 && level.0 + level.2 <= chip.0 + chip.2 + 0.5, "{name}: the level is inside the chip at {width}px: {level:?} {chip:?}");
                    // How much it thinks is there whole or is not there: it is never half of itself.
                    assert!(level.2 >= 20.0, "{name}: the level is cut at {width}px: {} wide", level.2);
                }
                if let (Some(words), Some(level)) = (words, level) {
                    assert!(level.0 >= words.0 + words.2 - 0.5, "{name}: the level is after the name at {width}px: {level:?} {words:?}");
                }
                // The words of the field keep their least where the chip says more than its mark: the mark alone is the last that it gives up.
                if let Some(input) = boxes.get("chat-input")
                    && (field.3 - field::ONE_ROW).abs() <= 0.5
                    && rank < 2
                {
                    assert!(input.2 >= field::TEXT_LEAST - 0.5, "{name}: the words have {} points at {width}px while the chip still says more than its mark: {input:?}", input.2);
                }
                if width >= 900.0 {
                    assert_eq!(rank, 0, "{name}: a pane of {width}px has room for the whole chip");
                }
                if width <= 240.0 {
                    assert!(rank >= 1, "{name}: how much it thinks has given way in a pane of {width}px");
                }
                // In the stacked card the model is in its bottom row, under the words.
                let in_the_row = (field.3 - field::ONE_ROW).abs() <= 0.5;
                if !in_the_row && let Some(input) = boxes.get("chat-input") {
                    assert!(chip.1 >= input.1 + input.3 - 0.5, "{name}: in the stacked card the chip is in the bottom row, under the words, at {width}px: {chip:?} {input:?}");
                }
                seen.push((width, rank, in_the_row));
            })
            .unwrap();
        }
        // Narrowing only takes away while the card is the row: no form comes back after it went. (Mended with build305: the stacked card, which a pane under about 268 points has, puts the chip in a
        // bottom row of its own where the words are not beside it, and there it says more again: 260 and 240 points had the level where 280 had the mark alone.)
        let row_only: Vec<(f32, u8)> = seen.iter().filter(|&&(_, _, in_the_row)| in_the_row).map(|&(width, rank, _)| (width, rank)).collect();
        assert!(row_only.windows(2).all(|pair| pair[1].1 >= pair[0].1), "{name}: in the row the chip says less as the pane narrows, never more: {seen:?}");
        assert!(seen.iter().any(|&(_, _, in_the_row)| !in_the_row), "{name}: there is a width where the card is the stacked one: {seen:?}");
        assert!(seen.iter().any(|&(_, rank, _)| rank == 1), "{name}: there is a width where how much it thinks has gone and the name stays: {seen:?}");
        assert!(seen.iter().any(|&(_, rank, _)| rank == 2), "{name}: there is a width where the chip is its mark alone: {seen:?}");
    }
}

#[gpui_kit::test]
fn the_chip_of_the_model_opens_the_first_menu_and_its_list_of_models_has_the_models_and_no_agents(cx: &mut TestAppContext) {
    use crate::testkit::chat_options::fixtures;
    // The menu of every other chip is the menu of its setting; the model's is a short menu of rows (Model for Claude Code, with the block of its
    // levels under the row: MENDED for `build43_effort_in_menu`, it had a row Effort too), and what the row says is chosen in the list that opens
    // beside it.
    let items = fixtures::learned(&fixtures::claude_code());
    let at = items.iter().position(|setting| setting.id == "model").expect("Claude Code has a model");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![Event::Settings { items: items.clone() }]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.click(("setting", at), cx);
        let first = drawn_again(window, cx);
        assert!(first.contains_key("chat-model-menu") && first.contains_key("chat-effort-card") && first.contains_key("chat-model-row-model") && !first.contains_key("chat-model-row-effort"), "{first:?}");
        assert!(names_with(&first, "chat-setting-model-").is_empty() && !first.contains_key("chat-model-side"), "no list is open before a row is pressed: {first:?}");
        // The five levels are the stops of the block, in the agent's order from the left, the first menu has them as it opens.
        let stops = names_with(&first, "chat-setting-effort-");
        assert_eq!(stops, ["default", "low", "medium", "high", "max"].map(|level| format!("chat-setting-effort-{level}")), "{first:?}");
        // Every model, the one in use checked, and nothing after them (going on with another agent is the door of the head's name).
        let boxes = open_part(window, cx, "model");
        let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in the open menu: {boxes:?}")).1;
        let (first_model, last_model) = (top("chat-setting-model-default"), top("chat-setting-model-haiku"));
        assert!(first_model < last_model, "the models are in the agent's order: {first_model} {last_model}");
        // MENDED for `build43_effort_in_menu`: the levels are the stops of the block that stands in the menu while this list is open as well, not rows of the list.
        let block = boxes["chat-effort-card"];
        assert!(
            !boxes.keys().any(|name| name.starts_with("chat-level-")) && names_with(&boxes, "chat-setting-effort-").iter().all(|stop| super::effort_menu_block::within(boxes[stop], block)),
            "the levels are the stops of the block, no rows of the list of models: {boxes:?}"
        );
        assert!(!boxes.keys().any(|name| name.starts_with("chat-setting-agent-")), "the model's menu has no rows to switch agent: {boxes:?}");
        assert!(!boxes.contains_key("chat-model-levels-note"), "an agent that has levels to choose says nothing of them: {boxes:?}");
        // The five levels stay the stops of the block, in the agent's order from the left, while the list of models is open.
        let rows = names_with(&boxes, "chat-setting-effort-");
        assert_eq!(rows, ["default", "low", "medium", "high", "max"].map(|level| format!("chat-setting-effort-{level}")), "{boxes:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_with_nothing_to_choose_has_its_name_in_the_chip_of_the_model_as_a_label_that_opens_nothing(cx: &mut TestAppContext) {
    // An agent that says nothing of its models or of how much it thinks: the chip has its name, and a press on it opens no menu, since
    // the agents are not in it any more (the door of the head's name is the way to another one).
    let items: Vec<chat::Setting> = Vec::new();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, 0);
    let (picker, name) = (boxes.get("chat-model-picker").expect("the chip is there"), boxes.get("chat-model-name").expect("with the agent's name"));
    assert!(name.0 >= picker.0 && name.0 + name.2 <= picker.0 + picker.2 + 0.5, "the name is inside the chip: {name:?} {picker:?}");
    // Mended to the new fact: the card's model chip has `field::CARD_CHIP_SIDE` (10) at its sides, where it had `S2` (8).
    assert!(picker.0 + picker.2 - (name.0 + name.2) <= field::CARD_CHIP_SIDE + 1.0, "no caret after the name, only the room of the chip: {name:?} {picker:?}");
    assert!(!boxes.contains_key("chat-model-level"), "and nothing after it: the agent says nothing of thinking: {boxes:?}");
    assert!(names_with(&boxes, "chat-setting-model-").is_empty() && names_with(&boxes, "chat-setting-agent-").is_empty(), "the press opened no row: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-thinking") && !boxes.contains_key("chat-model-search"), "and no part of a menu: {boxes:?}");
}
