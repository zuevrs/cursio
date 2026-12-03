use super::*;

    #[test]
    fn the_mode_tints_no_edge_of_the_composer_and_derived_context_suggestions_reflect_recent_tools() {
        assert_eq!(mode_tone_of("default", "Default"), ModeTone::Quiet);
        assert_eq!(mode_tone_of("acceptEdits", "Accept Edits"), ModeTone::Edit);
        assert_eq!(mode_tone_of("plan", "Plan Mode"), ModeTone::Plan);
        assert_eq!(mode_tone_of("auto", "Auto"), ModeTone::Edit);
        assert_eq!(mode_tone_of("bypassPermissions", "Bypass Permissions"), ModeTone::Free);

        let theme = Theme::new(Appearance::Dark);
        let quiet = composer_border_colors(ModeTone::Quiet, theme);
        for tone in ModeTone::ALL {
            assert_eq!(composer_border_colors(tone, theme), quiet, "{tone:?} leaves the edge of the card as it is: the mode is the chip's to say");
        }

        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::ToolBegan {
            id: "r1".into(),
            title: "Read src/chat_ui.rs".into(),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        });
        log.apply(chat::Event::ToolEnded {
            id: "r1".into(),
            title: "Read src/chat_ui.rs".into(),
            ok: true,
            details: vec![Detail::File("src/chat_ui.rs".into())],
            stopped: false,
        });
        log.apply(chat::Event::ToolBegan {
            id: "e1".into(),
            title: "cargo test --locked".into(),
            kind: "execute".into(),
            parent: None,
            agent: None,
            args: None,
        });
        log.apply(chat::Event::ToolEnded {
            id: "e1".into(),
            title: "cargo test --locked".into(),
            ok: false,
            details: vec![Detail::Exit(101)],
            stopped: false,
        });
        let (files, err) = derive_suggestions(&log);
        assert_eq!(files, vec!["src/chat_ui.rs".to_string()]);
        assert_eq!(err, Some(("cargo test --locked".to_string(), Some(101))));
    }

    /// A tool as the conversation holds it once it is over (or not): what it was called, its kind, how it stands and what it printed.
    pub(super) fn tool_item(title: &str, kind: &str, state: chat::ToolState, details: Vec<Detail>) -> Item {
        Item::Tool(chat::Tool { id: title.into(), title: title.into(), kind: kind.into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
    }

    /// A command that ran and failed with a code, having printed a line.
    pub(super) fn failed_run(command: &str, code: i32) -> Item {
        tool_item(command, "execute", chat::ToolState::Failed, vec![Detail::Output("error: it broke".into()), Detail::Exit(code)])
    }

    /// A call that was refused before it ran: it failed, said no code and printed nothing.
    pub(super) fn refused_call(title: &str) -> Item {
        tool_item(title, "execute", chat::ToolState::Failed, Vec::new())
    }

    /// A call that went well.
    pub(super) fn good_call(title: &str, kind: &str) -> Item {
        tool_item(title, kind, chat::ToolState::Done, Vec::new())
    }

    /// A row of the tables below: what the Thread is called, the tools it holds, and the command that is offered (if any) with its code.
    pub(super) type Offered = (&'static str, Vec<Item>, Option<FailedRun>);

    #[test]
    fn a_failed_command_that_a_later_call_mended_is_not_offered() {
        let table: Vec<Offered> = vec![
            ("a good call after it", vec![failed_run("cargo build", 101), good_call("Read Cargo.toml", "read")], None),
            ("a good command after it", vec![failed_run("cargo build", 101), good_call("cargo build", "execute")], None),
            (
                "the owner's thread: a refused call, then eight good ones",
                std::iter::once(refused_call("opencode in pane")).chain((0..8).map(|n| good_call(&format!("pane_read {n}"), "execute"))).collect(),
                None,
            ),
            (
                "a command that failed with a code, then eight good calls",
                std::iter::once(failed_run("cargo build", 101)).chain((0..8).map(|n| good_call(&format!("pane_read {n}"), "execute"))).collect(),
                None,
            ),
            ("a call that is still at work after it", vec![failed_run("cargo build", 101), tool_item("cargo build", "execute", chat::ToolState::Running, Vec::new())], None),
            ("a call that was stopped after it", vec![failed_run("cargo build", 101), tool_item("sleep 60", "execute", chat::ToolState::Stopped, Vec::new())], None),
            ("a good call between two that failed: only the last one stands", vec![failed_run("cargo build", 101), good_call("Read a.rs", "read"), failed_run("cargo test", 2)], Some(("cargo test".to_string(), Some(2)))),
            ("a failure, a good call and a refused call: the refused one is passed over and the good one ends it", vec![failed_run("cargo build", 101), good_call("Read a.rs", "read"), refused_call("pane_send")], None),
        ];
        for (when, items, wanted) in table {
            assert_eq!(offered_error(&items), wanted, "{when}");
        }
    }

    #[test]
    fn a_refused_call_is_not_offered_as_an_error() {
        let table: Vec<Offered> = vec![
            ("a refused call is all it did", vec![refused_call("opencode in pane")], None),
            ("two refused calls", vec![refused_call("pane_send"), refused_call("pane_send")], None),
            ("a refused call, and a good call after it", vec![refused_call("pane_send"), good_call("pane_read", "execute")], None),
            ("a command that failed, then a refused call: the command is what broke last", vec![failed_run("cargo test", 101), refused_call("pane_send")], Some(("cargo test".to_string(), Some(101)))),
            ("a refused call, then a command that failed", vec![refused_call("pane_send"), failed_run("cargo test", 101)], Some(("cargo test".to_string(), Some(101)))),
            (
                "a call that failed in a tool that is no command and printed nothing",
                vec![tool_item("Read nothing.rs", "read", chat::ToolState::Failed, Vec::new())],
                None,
            ),
        ];
        for (when, items, wanted) in table {
            assert_eq!(offered_error(&items), wanted, "{when}");
        }
    }

    #[test]
    fn the_last_failed_command_is_still_offered() {
        let said = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
        let table: Vec<Offered> = vec![
            ("nothing was done", Vec::new(), None),
            ("it is the only thing the agent did", vec![failed_run("cargo test", 101)], Some(("cargo test".to_string(), Some(101)))),
            ("what was asked and what was said come between", vec![said("run it"), failed_run("cargo test", 101)], Some(("cargo test".to_string(), Some(101)))),
            ("two commands failed: the last one", vec![failed_run("cargo build", 101), failed_run("cargo test", 2)], Some(("cargo test".to_string(), Some(2)))),
            (
                "a failed read comes after it: it is no command, so the command before it is still the last that broke",
                vec![failed_run("cargo test", 101), tool_item("Read a.rs", "read", chat::ToolState::Failed, vec![Detail::Output("no such file".into())])],
                Some(("cargo test".to_string(), Some(101))),
            ),
            ("a code and nothing printed", vec![tool_item("cargo test", "execute", chat::ToolState::Failed, vec![Detail::Exit(7)])], Some(("cargo test".to_string(), Some(7)))),
            (
                "the tool printed and gave no code: it is offered, and no code is made up for it",
                vec![tool_item("cargo test", "execute", chat::ToolState::Failed, vec![Detail::Output("test result: FAILED".into())])],
                Some(("cargo test".to_string(), None)),
            ),
        ];
        for (when, items, wanted) in table {
            assert_eq!(offered_error(&items), wanted, "{when}");
        }
    }

    #[test]
    fn what_is_turned_away_is_remembered_by_the_command_and_by_the_code_that_it_had_or_had_not() {
        assert_eq!(error_key("cargo test", Some(101)), "err:cargo test:101");
        assert_eq!(error_key("cargo test", None), "err:cargo test:");
        assert_ne!(error_key("cargo test", None), error_key("cargo test", Some(0)), "no code is not a code of nought");
    }

    #[test]
    fn a_mode_is_given_the_colour_of_its_kind_by_the_words_it_goes_by() {
        for (value, name, tone) in [
            ("ask", "Ask", ModeTone::Ask),
            ("chat", "Chat", ModeTone::Ask),
            ("read-only", "Read Only", ModeTone::Ask),
            ("plan", "Plan Mode", ModeTone::Plan),
            ("architect", "Architect", ModeTone::Plan),
            ("spec", "Spec", ModeTone::Spec),
            ("debug", "Debug", ModeTone::Debug),
            ("edit", "Edit", ModeTone::Edit),
            ("auto", "Auto", ModeTone::Edit),
            ("agent", "Agent", ModeTone::Edit),
            ("code", "Code", ModeTone::Edit),
            ("acceptEdits", "Accept Edits", ModeTone::Edit),
            ("workspace-write", "Workspace Write", ModeTone::Edit),
            ("build", "Build", ModeTone::Edit),
            ("bypassPermissions", "Bypass Permissions", ModeTone::Free),
            // Mended to the NEW fact (b190): these two said `Free`, but Claude's `dontAsk` denies what is not pre-approved, so it is not
            // the mode that does what it likes. Its words give it the kind they are of: "ask" is a word of `Ask`, and "Skip prompts" is
            // a name that none of the kinds names (`Quiet`). Both are the one neutral look, without the warning colour or the shield.
            ("dontAsk", "Don't Ask", ModeTone::Ask),
            ("dontAsk", "Skip prompts", ModeTone::Quiet),
            ("full-access", "Full Access", ModeTone::Free),
            ("default", "Default (read-only)", ModeTone::Ask),
            ("mode", "Ask/Chat", ModeTone::Ask),
            ("mode", "Default (plan)", ModeTone::Plan),
            ("default", "Default", ModeTone::Quiet),
            ("something-new", "Something new", ModeTone::Quiet),
            ("", "", ModeTone::Quiet),
        ] {
            assert_eq!(mode_tone_of(value, name), tone, "{value} / {name}");
        }
    }

    // Mended to the new fact (his A1037a, 2026-11-20): the composer's line while the keyboard has the field was `theme.focus`, the 3 : 1 ring, which read 164 of 255 on the glass and
    // was the brightest line of the window; it is the outline taken one step firmer now (`design::keyed_edge`), one point, and `theme.focus` is for everything else that Tab reaches.
    #[test]
    fn the_keyed_edge_of_the_field_is_the_outline_one_step_firmer_in_every_mode_and_in_every_scheme_and_the_outline_of_the_thread_stands_where_it_comes_from() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            for tone in ModeTone::ALL {
                let (rest, ring) = composer_border_colors(tone, theme);
                assert_eq!(ring, design::keyed_edge(&theme, field_ground(theme)), "{tone:?} has the one keyed edge of the writing fields when the keyboard has the field ({})", scheme.id);
                assert_ne!(ring, theme.focus, "the 3 : 1 ring is for what Tab reaches, and no writing field of the Thread has it ({})", scheme.id);
                assert_ne!(ring, theme.accent, "the accent is for what you can press, not for where the keyboard is ({})", scheme.id);
                assert_eq!(ring.a, 1.0, "the keyed edge is one solid colour ({})", scheme.id);
                assert!(contrast(ring, field_ground(theme)) > contrast(rest, field_ground(theme)), "the keyed edge is firmer than the resting one ({})", scheme.id);
                assert_eq!(rest, theme.outline_of(field_ground(theme)), "{tone:?} has the outline of the Thread before the ring comes ({})", scheme.id);
                assert_eq!(rest.a, 1.0, "the edge is one solid colour ({})", scheme.id);
                if theme.appearance == crate::theme::Appearance::Dark {
                    assert_eq!(rest, design::edge_on(&theme, field_ground(theme)), "a Dark look has the edge of the design ({})", scheme.id);
                    let seen = contrast(rest, field_ground(theme));
                    assert!((1.10..=1.30).contains(&seen), "the edge of the card is {seen:.3} to 1 of the field: a line the eye finds, and no frame ({})", scheme.id);
                } else {
                    // A Light look: a line darker than the pane the field stands on, 1.3 to 1 of it (T2-10).
                    let pane = crate::theme::to_hsla(theme.term.bg);
                    assert!(contrast(rest, pane) >= crate::theme::OUTLINE_LEAST, "the outline of the field is {:.3} to 1 of the pane ({})", contrast(rest, pane), scheme.id);
                    assert!(crate::theme::luminance(rest) < crate::theme::luminance(pane), "and darker than it ({})", scheme.id);
                }
            }
        }
    }

    #[test]
    fn the_words_of_every_mode_chip_are_read_on_its_fill_in_every_scheme() {
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let field = field_ground(theme);
            for tone in ModeTone::ALL {
                let (ink, fill, hover) = mode_chip_look(tone, theme);
                // The chip of one kind of the foot line (the owner's A959, P8) has no fill, at rest or under the pointer, and stands on the pane under the field, in an ink that lets some of the
                // text's own through (`field::foot_ink`): the ink is read as it comes out over that ground. The mode that does what it likes has its own fill and its own solid ink, read on the field as before.
                let base = if tone.hue(theme).is_none() { pane(theme) } else { field };
                for (what, ground) in [("fill", over(fill, base)), ("fill when pointed at", over(hover, base))] {
                    let got = contrast(over(ink, ground), ground);
                    if got < READABLE {
                        wrong.push(format!("{}: the words of a {tone:?} mode on its {what} are {got:.2}", scheme.name));
                    }
                }
            }
            // The time in the pill that floats over what the user said is read on the pill.
            let stamp = contrast(legible_on(dim(theme), theme.overlay, theme), theme.overlay);
            if stamp < READABLE {
                wrong.push(format!("{}: the time of a message on its pill is {stamp:.2}", scheme.name));
            }
        }
        assert!(wrong.is_empty(), "{} things are not read:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn the_pill_over_the_field_splits_what_the_agent_is_doing_into_its_verb_and_the_rest() {
        assert_eq!(doing_parts("Reading src/main.rs"), ("Reading", "src/main.rs"));
        assert_eq!(doing_parts("  Searching   the web "), ("Searching", "the web"));
        assert_eq!(doing_parts("thinking"), ("thinking", ""));
        assert_eq!(doing_parts("   "), ("", ""));
        assert_eq!(doing_parts(""), ("", ""));
    }

    #[test]
    fn the_button_that_sends_or_stops_begins_an_animation_for_each_change_and_remembers_where_its_fill_came_from() {
        let first = Morph::default();
        assert_eq!(first.look(false, false), first, "a button that is as it was is not a change");
        let lit = first.look(true, false);
        assert_eq!((lit.now, lit.from_lit, lit.epoch), ((true, false), false, 1), "something to send lights it: its fill fades from muted");
        assert_eq!(lit.look(true, false), lit);
        let stop = lit.look(true, true);
        assert_eq!((stop.now, stop.from_lit, stop.epoch), ((true, true), true, 2), "Send becomes Stop while lit: its fill fades from the ink to the surface, and the button grows");
        // Mended with the Stop that is the round button of Send: it rests on the surface that Send has at rest, so Send after it fades from
        // that surface and not from the ink (it was `true`, and the quiet Send flashed dark for a moment when a turn ended).
        let idle = stop.look(false, false);
        assert_eq!((idle.from_lit, idle.epoch), (false, 3), "Send after a Stop comes from the surface of Stop, which is the surface of the quiet Send");
        let from_quiet = Morph::default().look(true, true);
        assert_eq!((from_quiet.from_lit, from_quiet.epoch), (false, 1), "Stop that follows the quiet Send has no lit fill to come from");
    }

    #[test]
    fn the_pane_is_the_terminals_background_in_every_scheme_and_no_grey_of_its_own() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            assert_eq!(pane(theme), crate::theme::to_hsla(theme.term.bg), "{}", scheme.id);
        }
        // Cursio's own two looks had a grey of their own (0x23232a, 0xe0e0e1) that was no colour of the pane around the conversation.
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            assert_eq!(pane(theme), crate::theme::to_hsla(theme.term.bg), "{appearance:?}");
            for old in [0x23232a, 0xe0e0e1] {
                let grey: gpui_kit::Hsla = gpui_kit::rgb(old).into();
                assert_ne!(pane(theme), grey, "{appearance:?}: the pane is not the old grey {old:06x}");
            }
        }
    }

    #[test]
    fn the_footer_that_ends_the_turn_of_an_answer_is_the_first_after_it_with_nothing_said_between() {
        let user = |text: &str, queued: bool| Item::User { text: text.into(), files: Vec::new(), queued };
        let said = |text: &str| Item::Said(text.into());
        let fine = || Item::Footer { how: How::Fine, words: String::new(), secs: 1 };
        // 0 the user, 1 a first answer, 2 a thought, 3 a second answer, 4 the end, 5 the user again, 6 an answer whose turn goes on.
        let thought = Item::Thought("hmm".into());
        let items = vec![user("a", false), said("one"), thought, said("two"), fine(), user("b", false), said("three")];
        assert_eq!(turn_end(&items, 0, true, 1), None, "the agent goes on from the first answer");
        assert_eq!(turn_end(&items, 0, true, 3), Some(4), "a thought or a tool between does not end the turn, the footer does");
        assert_eq!(turn_end(&items, 0, true, 0), None, "what the user said is not an answer");
        assert_eq!(turn_end(&items, 0, true, 4), None, "an end is not an answer");
        assert_eq!(turn_end(&items, 0, true, 6), None, "its turn is not over");
        assert_eq!(turn_end(&items, 0, true, 99), None, "there is no such item");
        // A message that waits its turn does not end the one that goes on; one that was sent does.
        let queued = vec![said("one"), user("later", true), fine()];
        assert_eq!(turn_end(&queued, 0, true, 0), Some(2));
        let sent = vec![said("one"), user("now", false), fine()];
        assert_eq!(turn_end(&sent, 0, true, 0), None);
        // Mended to the new fact (his A933g): the end of the last turn that is over no longer keeps its buttons in sight, they come with the pointer under every answer.
        // What is pinned is which answer closes the last turn that is over, which the signature of the answer's rows still reads (`code_blocks`).
        let two = vec![user("a", false), said("x"), fine(), user("b", false), said("y"), fine()];
        let last = |items: &[Item]| items.iter().rposition(|item| matches!(item, Item::Footer { .. }));
        let closes = |items: &[Item], ix: usize| closes_last_turn(items, 0, last(items), true, ix);
        assert!(!closes(&two, 1) && closes(&two, 4));
        assert!(closes(&items, 3), "the only end there is is the last");
        assert!(!closes(&items, 1) && !closes(&items, 6), "an answer that the agent goes on from, or whose turn goes on");
    }

    #[test]
    fn a_turn_that_was_told_again_from_a_session_ends_where_the_next_message_begins_and_the_last_where_the_replay_ends() {
        // build225 item 1. What a session replays has no footer (`ChatLog::history`): 0 the user, 1 a thought, 2 a tool, 3 the answer, 4 the user again,
        // 5 a first answer, 6 a tool, 7 the answer, 8 a note that the agent's replay put after it.
        let user = |text: &str| Item::User { text: text.into(), files: Vec::new(), queued: false };
        let said = |text: &str| Item::Said(text.into());
        let note = Item::Note { text: "Connected to MCP servers".into(), bad: false };
        let tool = Item::Thought("a tool stands here".into());
        let told = vec![user("a"), Item::Thought("hmm".into()), tool.clone(), said("one"), user("b"), said("first"), tool, said("second"), note];
        assert_eq!(turn_end(&told, 9, true, 3), Some(3), "the first turn ends at its answer, where the next message begins");
        assert_eq!(turn_end(&told, 9, true, 5), None, "the agent goes on from the first answer of the second turn");
        assert_eq!(turn_end(&told, 9, true, 7), Some(8), "the last turn ends at the last row that the replay told, a note after the answer or not");
        assert_eq!(turn_end(&told, 9, true, 0), None, "what the user said is not an answer");
        // The first turn is over for good; the last is over while the agent is quiet, and a turn that goes on is not closed by a replay.
        assert_eq!(turn_end(&told, 9, false, 3), Some(3), "a turn that has a message after it was left by the agent");
        assert_eq!(turn_end(&told, 9, false, 7), None, "the agent is at work: the last turn told again goes on");
        // Only the end of the last turn that was told is the one that closes the last turn that is over, and only while no turn lived after it has ended.
        assert!(closes_last_turn(&told, 9, None, true, 7));
        assert!(!closes_last_turn(&told, 9, None, true, 3), "an older turn does not close the last turn that is over");
        assert!(!closes_last_turn(&told, 9, None, false, 7), "the agent is at work");
        let mut lived = told.clone();
        lived.extend([user("c"), said("third"), Item::Footer { how: How::Fine, words: String::new(), secs: 4 }]);
        let footer = lived.iter().rposition(|item| matches!(item, Item::Footer { .. }));
        assert!(!closes_last_turn(&lived, 9, footer, true, 7), "a turn that was lived here since is the last that is over");
        assert!(closes_last_turn(&lived, 9, footer, true, 10), "and its own footer is the end that counts");
        // The agent was at work in the last turn when the session was loaded: what it says after the replay is the rest of that turn, and its end is the
        // footer that comes (the answer under which the buttons stand is the last that was said).
        let mut ended = told.clone();
        ended.push(Item::Footer { how: How::Fine, words: String::new(), secs: 7 });
        assert_eq!(turn_end(&ended, 9, false, 7), Some(9), "the turn that was at work when the session was loaded ends at the footer that comes");
        assert!(closes_last_turn(&ended, 9, Some(9), false, 7));
        let mut goes_on = told.clone();
        goes_on.push(said("and then this"));
        assert_eq!(turn_end(&goes_on, 9, true, 7), None, "it said more after the replay: the agent went on from that answer");
        assert_eq!(turn_end(&goes_on, 9, true, 9), None, "and the turn of the answer that came is not over");
        // A message that waits for the turn that the replay left at work does not say that it is over.
        let mut waits = told.clone();
        waits.push(Item::User { text: "later".into(), files: Vec::new(), queued: true });
        assert_eq!(turn_end(&waits, 9, false, 7), None, "a message that waits is no turn lived after the replay");
        assert_eq!(turn_end(&waits, 9, true, 7), Some(8));
    }

    #[test]
    fn what_a_chip_says_is_cut_and_model_parentheticals_are_compacted() {
        let long = "a very long name of a value that goes on and on";
        let setting = chat::Setting {
            id: "sandbox".into(),
            name: "Sandbox".into(),
            category: "other".into(),
            current: "a".into(),
            choices: vec![chat::Choose { value: "a".into(), name: long.into(), note: String::new(), group: String::new() }],
            note: String::new(),
        };
        let label = chat_options::chip_label(&setting);
        let most = chat_options::CHIP_WORDS;
        assert_eq!(label, format!("Sandbox: {}", short(long, most)));
        assert_eq!(label.chars().count(), "Sandbox: ".len() + most);
        assert!(label.ends_with('\u{2026}'));
        assert_eq!(most, 22);
        assert_eq!(short("Opus 4.5", most), "Opus 4.5", "a short name is as it is");
    }

    #[test]
    fn a_tool_that_was_seen_to_end_keeps_the_time_it_took_and_one_at_work_goes_on_counting() {
        let began = Instant::now().checked_sub(Duration::from_secs(10)).expect("up for more than ten seconds");
        let ended = Took { took: Some(Duration::from_secs(4)), ..Took::begun(1, began, false) };
        assert_eq!(ended.how_long(), Duration::from_secs(4));
        let at_work = Took::begun(1, began, false);
        assert!(at_work.how_long() >= Duration::from_secs(10), "{:?}", at_work.how_long());
    }

    #[test]
    fn sync_stamps_only_stamps_sent_user_messages_and_footers_even_after_queued_items_shift() {
        let mut stamps = HashMap::new();
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
        let t2 = SystemTime::UNIX_EPOCH + Duration::from_secs(300);

        let items_with_queue = vec![
            Item::User { text: "First".into(), files: Vec::new(), queued: false },
            Item::Said("Working...".into()),
            Item::User { text: "Follow up".into(), files: Vec::new(), queued: true },
        ];
        sync_stamps(&mut stamps, &items_with_queue, t0);
        assert_eq!(stamps.get(&0), Some(&t0));
        assert!(!stamps.contains_key(&2), "queued message is not stamped until sent");

        // Agent appends another item before the queued message, then finishes and sends the queued message.
        let items_after_turn = vec![
            Item::User { text: "First".into(), files: Vec::new(), queued: false },
            Item::Said("Working...".into()),
            Item::Said("Done.".into()),
            Item::Footer { how: How::Fine, words: String::new(), secs: 2 },
            Item::User { text: "Follow up".into(), files: Vec::new(), queued: true },
        ];
        sync_stamps(&mut stamps, &items_after_turn, t1);
        assert_eq!(stamps.get(&0), Some(&t0), "existing stamp preserved");
        assert_eq!(stamps.get(&3), Some(&t1), "footer stamped when it arrives");
        assert!(!stamps.contains_key(&2), "said item at old index 2 has no stale stamp");
        assert!(!stamps.contains_key(&4), "still-queued user message is not stamped");

        let items_sent = vec![
            Item::User { text: "First".into(), files: Vec::new(), queued: false },
            Item::Said("Working...".into()),
            Item::Said("Done.".into()),
            Item::Footer { how: How::Fine, words: String::new(), secs: 2 },
            Item::User { text: "Follow up".into(), files: Vec::new(), queued: false },
        ];
        sync_stamps(&mut stamps, &items_sent, t2);
        assert_eq!(stamps.get(&3), Some(&t1), "footer keeps its original stamp");
        assert_eq!(stamps.get(&4), Some(&t2), "unqueued user message receives its sent timestamp");
    }

    #[test]
    fn incremental_tree_and_slots_on_ten_thousand_items_match_full_rebuild_and_only_touch_the_active_turn() {
        let mut log = long_log(2_500, 120);
        assert_eq!(log.items.len(), 10_000);
        let heads = vec![0];
        let base_tree = chat_tools::Tree::of(&log.items);
        let base_slots = slots_with_tree(&log.items, &heads, &base_tree);

        // Append a new active turn at item 10_000.
        let turn_cut = log.items.len();
        log.items.push(Item::User { text: "New streaming turn".into(), queued: false, files: Vec::new() });
        log.items.push(Item::Thought("Planning incremental step".into()));
        log.items.push(Item::Tool(Tool {
            id: "call-10000".into(),
            title: "Read src/chat_ui.rs".into(),
            kind: "read".into(),
            state: ToolState::Running,
            details: vec![Detail::Output("line 1".into())],
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        }));
        log.items.push(Item::Said("Streaming chunk 1".into()));

        let inc_tree = chat_tools::Tree::of_from(&log.items, turn_cut, &base_tree);
        let full_tree = chat_tools::Tree::of(&log.items);
        for at in 0..log.items.len() {
            assert_eq!(inc_tree.parent(at), full_tree.parent(at), "parent at {at}");
            assert_eq!(inc_tree.state(&log.items, at), full_tree.state(&log.items, at), "state at {at}");
        }

        let inc_slots = slots_from(&log.items, &heads, &inc_tree, turn_cut, &base_slots, None);
        let full_slots = slots_with_tree(&log.items, &heads, &full_tree);
        assert_eq!(inc_slots, full_slots);

        // Operation count check: the incremental tail slice is only the 4 items of the active turn (< 50), not all 10,004 items.
        let tail_examined = log.items.len() - turn_cut;
        assert_eq!(tail_examined, 4);
        assert!(tail_examined < 50);
    }

    #[test]
    fn row_blocks_splits_paragraphs_and_keeps_code_lists_tables_quotes_and_headings_whole() {
        let text = "\
# Section One

First paragraph line one.
First paragraph line two.

Second paragraph after a blank line.

```rust
fn main() {
    let x = 1;

    let y = 2;
}
```

- first item
  - nested item a
    - nested item b

- second item after blank line

> quoted line one
> quoted line two

| Col A | Col B |
| --- | --- |
| 1 | 2 |
| 3 | 4 |

Final paragraph";
        let got = row_blocks(text);
        assert_eq!(
            got,
            vec![
                Block::Heading(1, "Section One".into()),
                Block::Prose("First paragraph line one.\nFirst paragraph line two.".into()),
                Block::Prose("Second paragraph after a blank line.".into()),
                Block::Code {
                    lang: "rust".into(),
                    code: "fn main() {\n    let x = 1;\n\n    let y = 2;\n}".into(),
                },
                Block::List(vec![
                    Bullet { depth: 0, marker: "\u{2022}".into(), text: "first item".into() },
                    Bullet { depth: 1, marker: "\u{25e6}".into(), text: "nested item a".into() },
                    Bullet { depth: 2, marker: "\u{25e6}".into(), text: "nested item b".into() },
                    Bullet { depth: 0, marker: "\u{2022}".into(), text: "second item after blank line".into() },
                ]),
                Block::Quote("quoted line one\nquoted line two".into()),
                Block::Prose("| Col A | Col B |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |".into()),
                Block::Prose("Final paragraph".into()),
            ]
        );
    }

    #[test]
    fn streaming_said_reuses_shared_string_pointers_for_earlier_blocks_and_splits_past_threshold() {
        let cache = RefCell::new(HashMap::new());
        let mut text = String::new();
        for i in 0..15 {
            text.push_str(&format!("Paragraph {i} has several words of Markdown prose that stay unchanged once finished.\n\n"));
        }
        text.push_str("Growing tail paragraph word1");
        let first = ensure_said(&cache, 1, &text);
        assert!(first.split, "16 blocks should be split into per-block list rows");
        assert_eq!(first.blocks.len(), 16);

        text.push_str(" word2 word3");
        let second = ensure_said(&cache, 1, &text);
        assert_eq!(second.blocks.len(), 16);
        for at in 0..15 {
            let (SharedBlock::Prose(a), SharedBlock::Prose(b)) = (&first.blocks[at], &second.blocks[at]) else {
                panic!("expected prose block at {at}");
            };
            assert_eq!(
                a.as_ptr(),
                b.as_ptr(),
                "unchanged block {at} must keep the exact SharedString pointer so TextView skips Markdown re-parse"
            );
            assert_eq!(first.block_sigs[at], second.block_sigs[at]);
        }
        assert_ne!(first.block_sigs[15], second.block_sigs[15], "growing tail block updates its signature");
    }

    #[test]
    fn build_rows_range_splits_long_said_and_grows_only_its_last_row_until_turn_ends() {
        let mut log = chat::ChatLog::default();
        log.apply(chat::Event::Started);
        log.items.push(user("explain the loader"));
        log.items.push(Item::Said("Short answer.".into()));
        let mut long = String::new();
        for i in 0..14 {
            long.push_str(&format!("## Section {i}\n\nParagraph {i} with enough words to cross the split threshold.\n\n"));
        }
        long.push_str("Tail paragraph word1");
        log.items.push(Item::Said(long.clone()));

        let cache = RefCell::new(HashMap::new());
        let tree = chat_tools::Tree::of(&log.items);
        let slots = slots_with_tree(&log.items, &[], &tree);
        let sigs = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_a = build_rows_range(&log, &slots, &sigs, 0, 0..log.items.len(), None, &cache);

        // Item 0 (User) = 1 row, Item 1 (short Said) = 1 row, Item 2 (long Said, 29 blocks) = 29 rows.
        assert_eq!(rows_a[0].ix, 0);
        assert_eq!(rows_a[0].parts_len, 1);
        assert_eq!(rows_a[1].ix, 1);
        assert_eq!(rows_a[1].parts_len, 1);
        let said_rows_a: Vec<_> = rows_a.iter().copied().filter(|r| r.ix == 2).collect();
        assert_eq!(said_rows_a.len(), 29);

        // Stream grows the last block: only the last row's layout signature changes.
        long.push_str(" word2 word3");
        log.items[2] = Item::Said(long.clone());
        let sigs_b = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_b = build_rows_range(&log, &slots, &sigs_b, 0, 0..log.items.len(), None, &cache);
        assert_eq!(rows_b.len(), rows_a.len());
        for i in 0..rows_a.len() - 1 {
            assert!(rows_a[i].same_layout(rows_b[i]), "row {i} must not remeasure when only the last block grows");
        }
        assert!(!rows_a.last().unwrap().same_layout(*rows_b.last().unwrap()), "last row must remeasure when its block grows");

        // Turn ends (`working = None`): only the final row of the split message changes its signature.
        log.working = None;
        let sigs_c = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_c = build_rows_range(&log, &slots, &sigs_c, 0, 0..log.items.len(), None, &cache);
        assert_eq!(rows_c.len(), rows_b.len());
        for i in 0..rows_b.len() - 1 {
            assert!(rows_b[i].same_layout(rows_c[i]), "earlier block row {i} must stay untouched when the message ends");
        }
        assert!(!rows_b.last().unwrap().same_layout(*rows_c.last().unwrap()), "final block row updates when the message ends");
    }

    #[test]
    fn fold_and_find_work_across_split_said_rows() {
        let done_tool = |id: &str, title: &str, kind: &str| {
            Item::Tool(Tool {
                id: id.into(),
                title: title.into(),
                kind: kind.into(),
                state: ToolState::Done,
                details: Vec::new(),
                whole: Vec::new(),
                parent: None,
                agent: None,
                args: None,
                purpose: None,
            })
        };
        let mut log = chat::ChatLog::default();
        log.items.push(user("run checks"));
        log.items.push(done_tool("r1", "Read a.rs", "read"));
        log.items.push(done_tool("r2", "Read b.rs", "read"));
        let mut long = String::new();
        for i in 0..14 {
            long.push_str(&format!("Paragraph {i} talks about alpha and beta in detail.\n\n"));
        }
        long.push_str("Final paragraph mentions the needle_token_xyz at the end.");
        log.items.push(Item::Said(long));

        let cache = RefCell::new(HashMap::new());
        let tree = chat_tools::Tree::of(&log.items);
        let mut slots = slots_with_tree(&log.items, &[], &tree);
        assert_eq!(slots[1].shown, Shown::Run(2));
        assert_eq!(slots[2].shown, Shown::Inside(1));

        // When the tool run fold is shut vs opened (`Slot::shut`), the split `Item::Said` at ix = 3 keeps its 15 block rows.
        let sigs_shut = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_shut = build_rows_range(&log, &slots, &sigs_shut, 0, 0..log.items.len(), None, &cache);
        slots[1].shut = false;
        let sigs_open = signatures_from_with_tree(&log, &slots, 0, &tree);
        let rows_open = build_rows_range(&log, &slots, &sigs_open, 0, 0..log.items.len(), None, &cache);
        assert_eq!(rows_shut.len(), rows_open.len());
        for r in rows_shut.iter().zip(&rows_open).filter(|(a, _)| a.ix == 3) {
            assert!(r.0.same_layout(*r.1), "toggling a tool fold must not invalidate split Said block rows");
        }

        // Find-in-chat locates the exact block part containing the query inside a split `Item::Said`.
        let mut find = find::Find::default();
        find.open(&log.items);
        find.ask(&log.items, "needle_token_xyz");
        assert_eq!(find.item(), Some(3));
        let cached = ensure_said(&cache, 3, match &log.items[3] { Item::Said(s) => s, _ => unreachable!() });
        assert_eq!(first_matching_part(&cached.blocks, find.query()), 14);
    }

    #[test]
    fn the_summary_that_goes_on_from_the_cut_of_a_turn_says_what_a_whole_pass_says() {
        let mut read = tool("t1", "Read a.rs", "read", ToolState::Done);
        if let Item::Tool(call) = &mut read {
            call.details.push(Detail::File("src/a.rs".into()));
        }
        let mut log = chat::ChatLog::default();
        log.items.push(user("first"));
        log.items.push(read);
        log.items.push(Item::Said("Open http://localhost:3000/app to see it.".into()));
        log.items.push(footer());
        log.items.push(user("second"));
        log.told = 5;
        let tree = chat_tools::Tree::of(&log.items);
        let mut previous = RenderSummary::compute(&log, &tree);
        assert_eq!(previous.last_footer, Some(3));

        // The turn that goes on says more each time: the first step has no prefix kept yet, the ones after it use the one that was kept.
        let said = [
            "Looking",
            "Looking at the loader now, it reads the title.\n\nThen it falls back to the first ask.",
            "Now it runs on http://localhost:4000 instead, and says so.",
        ];
        for (at, words) in said.iter().enumerate() {
            log.items.truncate(5);
            log.items.push(Item::Said((*words).into()));
            log.told = 6 + at as u64;
            let tree = chat_tools::Tree::of(&log.items);
            let from_cut = RenderSummary::compute_from(&log, &tree, 4, &previous);
            let whole = RenderSummary::compute(&log, &tree);
            assert_eq!(from_cut.told, whole.told, "step {at}");
            assert_eq!(from_cut.len, whole.len, "step {at}");
            assert_eq!(from_cut.last_footer, whole.last_footer, "step {at}");
            assert_eq!(from_cut.last_plan, whole.last_plan, "step {at}");
            assert_eq!(from_cut.running_subagents, whole.running_subagents, "step {at}");
            assert_eq!(from_cut.localhost_url, whole.localhost_url, "step {at}");
            assert_eq!(from_cut.derived_suggestions, whole.derived_suggestions, "step {at}");
            assert_eq!(from_cut.context_breakdown, whole.context_breakdown, "step {at}");
            assert_eq!(from_cut.queued_rows, whole.queued_rows, "step {at}");
            assert_eq!(from_cut.open_ask.as_ref().map(|(ix, _)| *ix), whole.open_ask.as_ref().map(|(ix, _)| *ix), "step {at}");
            if at > 0 {
                assert_eq!(from_cut.prefix_cut, 4, "step {at}: the prefix of the turn is the one that was kept");
            }
            previous = from_cut;
        }
        assert_eq!(previous.localhost_url.as_ref().map(|(_, label)| label.as_str()), Some("127.0.0.1:4000"), "the newest page named wins");

        // A turn that has a call in it is not a simple one: the summary is made whole again, with the call in it.
        log.items.push(tool("t2", "Run the tests", "execute", ToolState::Failed));
        log.told += 1;
        let tree = chat_tools::Tree::of(&log.items);
        let after_call = RenderSummary::compute_from(&log, &tree, 4, &previous);
        let whole = RenderSummary::compute(&log, &tree);
        assert_eq!(after_call.derived_suggestions, whole.derived_suggestions);
        assert_eq!(after_call.context_breakdown, whole.context_breakdown);
        assert_eq!(after_call.prefix_cut, 0, "a whole pass keeps no prefix");
    }

    #[test]
    fn slots_from_and_signatures_mark_the_carrier_slot_fresh_in_both_full_and_incremental_paths() {
        let mut log = chat::ChatLog::default();
        log.items.push(user("first"));
        log.items.push(Item::Said("first answer".into()));
        log.items.push(footer());
        let first_len = log.items.len();
        let base_tree = chat_tools::Tree::of(&log.items);
        let base_slots = slots_from(&log.items, &[], &base_tree, 0, &[], Some(first_len));
        assert!(base_slots.iter().all(|slot| !slot.fresh), "nothing is unread at first_len");

        // Second turn arrives with a shut run (`Thought` at 4, `Tool` at 5 and 6: two calls, since one is a row and no run, Cursor's way,
        // fix7_thread_look) followed by `Said` at 7 and `Footer` at 8.
        log.items.push(user("second"));
        log.items.push(Item::Thought("looking".into()));
        log.items.push(tool("t1", "Read a.rs", "read", ToolState::Done));
        log.items.push(tool("t1b", "Read b.rs", "read", ToolState::Done));
        log.items.push(Item::Said("second answer".into()));
        log.items.push(footer());
        let tree = chat_tools::Tree::of(&log.items);

        // Mark at `first_len` (before the second turn's `User`) or at `5` (inside the shut run `4..7`): both carry the line on slot `4`.
        for mark in [first_len, 5] {
            let full = slots_from(&log.items, &[], &tree, 0, &[], Some(mark));
            let inc = slots_from(&log.items, &[], &tree, first_len, &base_slots, Some(mark));
            assert_eq!(inc, full, "incremental tail and full path agree for mark {mark}");
            assert!(full[4].fresh, "carrier slot 4 (shut run head) is fresh for mark {mark}");
            assert_eq!(full.iter().filter(|slot| slot.fresh).count(), 1);
        }

        // Signature at slot 4 changes when `fresh` flips from true to false (so the list remeasures the row).
        let marked = slots_from(&log.items, &[], &tree, first_len, &base_slots, Some(first_len));
        let cleared = slots_from(&log.items, &[], &tree, first_len, &marked, Some(log.items.len()));
        assert!(cleared.iter().all(|slot| !slot.fresh), "moving the mark to the end clears fresh");
        let sigs_marked = signatures_from_with_tree(&log, &marked, 0, &tree);
        let sigs_cleared = signatures_from_with_tree(&log, &cleared, 0, &tree);
        assert_ne!(sigs_marked[4], sigs_cleared[4], "slot.fresh is part of signature_at");
    }

    // ---- the chip of how much of the plan is left (plan_left_in_pickers)

    /// What an agent has told: this much of the 5 hours and of the week used, at this pace, and told a while ago when `old` is.
    pub(super) fn told_used(five: u32, week: u32, pace: crate::limits::Pace, old: Option<&str>) -> crate::limits::Said {
        let part = |percent: u32, resets_in: &str, at: &str| crate::limits::Part { percent, fill: percent as f32 / 100.0, pace, resets_in: resets_in.into(), at: at.into() };
        crate::limits::Said {
            five: Some(part(five, "31m", "13:29")),
            week: Some(part(week, "3d 4h", "Tue 08:59")),
            month: None,
            resets: Some("13:29".into()),
            old: old.map(str::to_string),
        }
    }

    #[test]
    fn the_chip_says_what_is_left_of_the_window_that_runs_out_first_with_its_tip_and_there_is_none_where_nothing_was_told() {
        let chip = left_chip(Some(&told_used(8, 45, crate::limits::Pace::On, None))).expect("a chip for an agent that has told");
        assert_eq!(chip.words, "55% left");
        assert_eq!(chip.tip, "5-hour: 92% left, resets in 31m (13:29). Weekly: 55% left, resets Tue 08:59");
        assert!(!chip.danger);
        let old = left_chip(Some(&told_used(8, 45, crate::limits::Pace::On, Some("as of 12m ago")))).unwrap();
        assert_eq!(old.words, "55% left, as of 12m ago", "a figure told a while ago says so on the chip");
        assert!(old.tip.ends_with(". As of 12m ago"), "{}", old.tip);
        assert_eq!(left_chip(None), None, "an agent that has not told has no chip");
        let nothing = crate::limits::Said { five: None, week: None, month: None, resets: None, old: None };
        assert_eq!(left_chip(Some(&nothing)), None, "and one that told of no window has none");
    }

    #[test]
    fn the_chip_is_in_the_tone_of_a_warning_from_nine_in_ten_used_and_not_before() {
        for (five, week, danger) in [(0, 0, false), (50, 50, false), (74, 40, false), (89, 10, false), (89, 89, false), (90, 10, true), (10, 90, true), (99, 99, true)] {
            let chip = left_chip(Some(&told_used(five, week, crate::limits::Pace::On, None))).unwrap();
            assert_eq!(chip.danger, danger, "5h {five}, week {week}");
        }
        // How fast it is being used is the amber of the rail's bars; this chip warns at nine in ten and at nothing else.
        assert!(!left_chip(Some(&told_used(60, 60, crate::limits::Pace::Over, None))).unwrap().danger, "over its pace is not the chip's warning");
        // And it is the rail's own level that says so, so that the two cannot drift apart.
        for used in 0..=100 {
            let said = told_used(used, 0, crate::limits::Pace::On, None);
            let level = crate::rail::Level::of(said.five.as_ref().unwrap());
            assert_eq!(left_chip(Some(&said)).unwrap().danger, level == crate::rail::Level::Danger, "{used} used");
        }
    }

    #[test]
    fn the_words_of_the_chip_are_quiet_and_read_in_every_scheme_and_in_the_rails_red_where_the_plan_is_nearly_gone() {
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let field = field_ground(theme);
            let (quiet, no_fill) = left_chip_look(false, theme);
            assert_eq!(no_fill.a, 0.0, "{}: no fill while there is plenty", scheme.id);
            // Mended to the new fact (the owner's A959, P8): the quiet label of the bar has the ink of the foot line, the text at three quarters of itself (`field::foot_ink`), no longer `dim`.
            assert_eq!(quiet, field::foot_ink(theme).rest, "{}: the ink of every quiet label of the bar", scheme.id);
            let (ink, fill) = left_chip_look(true, theme);
            assert!(fill.a > 0.0 && fill.h == theme.danger.h, "{}: nearly gone is filled with the red of the rail's bars", scheme.id);
            // The quiet chip stands on the pane under the field, in an ink that lets some of the text through: it is read as it comes out over the pane.
            for (what, ink, ground) in [("quiet", quiet, pane(theme)), ("nearly gone", ink, over(fill, field))] {
                let got = contrast(over(ink, ground), ground);
                if got < READABLE {
                    wrong.push(format!("{}: the {what} chip is {got:.2}", scheme.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{} things are not read:\n{}", wrong.len(), wrong.join("\n"));
    }

    // ---- the chips of the bar are one family (chat_footer_codex)

    #[test]
    fn every_mode_chip_has_the_one_neutral_look_of_the_chips_of_the_bar_but_the_one_that_says_risk() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let neutral = mode_chip_look(ModeTone::Quiet, theme);
            assert_eq!(neutral.1.a, 0.0, "{}: a plain mode has no fill", scheme.id);
            for tone in ModeTone::ALL {
                let look = mode_chip_look(tone, theme);
                if tone == ModeTone::Free {
                    assert!(look.1.a > 0.0 && look.1.h == theme.warn.h, "{}: the mode that does what it likes is filled with the colour of a warning", scheme.id);
                } else {
                    assert_eq!(look, neutral, "{}: {tone:?} is the one neutral look, not a colour of its own", scheme.id);
                }
            }
        }
    }

    #[test]
    fn a_mode_chip_has_a_marker_only_where_the_agent_edits_without_asking_and_the_shield_only_where_it_does_what_it_likes() {
        for (value, name, lead) in [
            ("default", "Default", ModeLead::Nothing),
            ("plan", "Plan Mode", ModeLead::Nothing),
            ("read-only", "Read-only", ModeLead::Nothing),
            ("ask", "Ask", ModeLead::Nothing),
            ("something-new", "Something new", ModeLead::Nothing),
            ("workspace-write", "Workspace access", ModeLead::Mark),
            ("agent", "Auto review", ModeLead::Mark),
            ("acceptEdits", "Accept Edits", ModeLead::Mark),
            ("autoEdit", "Auto Edit", ModeLead::Mark),
            ("agent-full-access", "Full access", ModeLead::Shield),
            ("bypassPermissions", "Bypass Permissions", ModeLead::Shield),
            ("yolo", "YOLO", ModeLead::Shield),
        ] {
            assert_eq!(mode_lead(value, name), lead, "{value} / {name}");
        }
        // The menu says what the chip says: a dot that is not seen, the quiet dot, the warning colour.
        let theme = Theme::new(Appearance::Dark);
        assert_eq!(mode_dot("read-only", "Read-only", theme).a, 0.0);
        assert_eq!(mode_dot("agent", "Auto review", theme), theme.text_dim);
        assert_eq!(mode_dot("agent-full-access", "Full access", theme), theme.warn);
    }

    #[test]
    fn a_pasted_picture_is_called_pasted_image_on_its_card_and_the_ones_after_the_first_have_a_number() {
        let dir = Path::new("/tmp/cursio-pasted");
        let names = |paths: &[&str]| pasted_names(paths, dir);
        // One picture is `Pasted image`; every other file has no name given and is called by its own.
        assert_eq!(names(&["/tmp/cursio-pasted/pasted-49bc0fdce6a1.png"]), [Some("Pasted image".to_string())]);
        assert_eq!(names(&["/work/app/src/chat.rs"]), [None]);
        assert!(names(&[]).is_empty());
        // Several are numbered from the second, in the order they stand, and the first keeps its name when another comes.
        assert_eq!(
            names(&["/tmp/cursio-pasted/pasted-aaaaaaaaaaaa.png", "/work/app/notes.md", "/tmp/cursio-pasted/pasted-bbbbbbbbbbbb.jpg", "/tmp/cursio-pasted/pasted-cccccccccccc.png"]),
            [Some("Pasted image".to_string()), None, Some("Pasted image 2".to_string()), Some("Pasted image 3".to_string())]
        );
        // A file that only looks like one is not: another folder, another name, a folder of the same name elsewhere.
        assert_eq!(
            names(&["/work/pasted-49bc0fdce6a1.png", "/tmp/cursio-pasted/screenshot.png", "/tmp/other/cursio-pasted/pasted-49bc0fdce6a1.png", "/tmp/cursio-pasted/sub/pasted-1.png"]),
            [None, None, None, None]
        );
        assert!(is_pasted("/tmp/cursio-pasted/pasted-0.png", dir) && !is_pasted("pasted-0.png", dir));
    }

    #[test]
    fn a_task_in_a_list_is_a_box_before_its_words_and_never_the_brackets_it_was_written_with() {
        let item = |depth: usize, marker: &str, text: &str| Bullet { depth, marker: marker.into(), text: text.into() };
        let tasks = blocks("- [x] a task that is done\n- [ ] one that is not\n- [X] a capital X is done too\n  - [ ] a nested one\n* [x] with a star");
        assert_eq!(
            tasks,
            vec![Block::List(vec![
                item(0, "\u{2611}", "a task that is done"),
                item(0, "\u{2610}", "one that is not"),
                item(0, "\u{2611}", "a capital X is done too"),
                item(1, "\u{2610}", "a nested one"),
                item(0, "\u{2611}", "with a star"),
            ])]
        );
        assert!(tasks.iter().all(|block| match block {
            Block::List(items) => items.iter().all(|item| is_task_box(&item.marker) && !item.text.contains('[')),
            _ => false,
        }));
        // A numbered item keeps its number and has the box before its words.
        assert_eq!(blocks("1. [x] first\n2. [ ] second"), vec![Block::List(vec![item(0, "1.", "\u{2611} first"), item(0, "2.", "\u{2610} second")])]);
        // A box with no words after it is a box.
        assert_eq!(blocks("- [ ]"), vec![Block::List(vec![item(0, "\u{2610}", "")])]);
        // What is not a box at the start of an item is what it says: in the middle of the words, stuck to them, of another letter, in
        // code, in a line that is no item, in a line that goes on under an item.
        assert_eq!(blocks("- see [x] here"), vec![Block::List(vec![item(0, "\u{2022}", "see [x] here")])]);
        assert_eq!(blocks("- [x]stuck"), vec![Block::List(vec![item(0, "\u{2022}", "[x]stuck")])]);
        assert_eq!(blocks("- [y] another letter"), vec![Block::List(vec![item(0, "\u{2022}", "[y] another letter")])]);
        assert_eq!(blocks("- `[x]` in code"), vec![Block::List(vec![item(0, "\u{2022}", "`[x]` in code")])]);
        assert_eq!(blocks("[x] not an item"), vec![Block::Prose("[x] not an item".into())]);
        assert_eq!(blocks("- one\n  [x] goes on"), vec![Block::List(vec![item(0, "\u{2022}", "one\n[x] goes on")])]);
        assert_eq!(blocks("```\n- [x] code\n```"), vec![Block::Code { lang: String::new(), code: "- [x] code".into() }]);
        assert_eq!(task_item("\u{2022}".into(), "plain words"), ("\u{2022}".to_string(), "plain words".to_string()));
    }

    #[test]
    fn the_command_of_a_failed_run_is_one_line_of_the_chip_whatever_it_was() {
        assert_eq!(suggestion_command("cargo test --locked"), "cargo test --locked", "a short command is as it is");
        assert_eq!(suggestion_command("  cargo test --locked \n"), "cargo test --locked", "and is not given an ellipsis for the line that ends it");
        assert_eq!(
            suggestion_command("python3 - <<'PY'\nimport os\nprint(os.getcwd())\nPY"),
            "python3 - <<'PY'\u{2026}",
            "a heredoc is the line that opens it and an ellipsis, never its lines"
        );
        let long = suggestion_command("cargo test --locked --release --features offscreen chat_options chat_ui card");
        assert_eq!(long.chars().count(), SUGGESTION_COMMAND, "{long}");
        assert!(long.ends_with('\u{2026}') && !long.contains('\n'));
        assert_eq!(suggestion_command(""), "");
    }

    #[test]
    fn two_suggested_files_of_one_name_show_the_folders_that_tell_them_apart_and_only_those() {
        let labels = |paths: &[&str]| chip_labels(&paths.iter().map(|path| path.to_string()).collect::<Vec<_>>());
        assert!(labels(&[]).is_empty());
        // Names that differ are the names.
        assert_eq!(labels(&["src/chat.rs"]), ["chat.rs"]);
        assert_eq!(labels(&["src/chat.rs", "src/acp.rs"]), ["chat.rs", "acp.rs"]);
        // One name twice: the nearest folder tells them apart.
        assert_eq!(labels(&["src/chat.rs", "docs/chat.rs"]), ["src/chat.rs", "docs/chat.rs"]);
        assert_eq!(labels(&["src/chat.rs", "docs/chat.rs", "README.md"]), ["src/chat.rs", "docs/chat.rs", "README.md"]);
        // Where the nearest folder is the same too, the next one is told, and no more than it takes.
        assert_eq!(labels(&["a/src/mod.rs", "b/src/mod.rs", "c.rs"]), ["a/src/mod.rs", "b/src/mod.rs", "c.rs"]);
        assert_eq!(labels(&["src/a/mod.rs", "src/b/mod.rs"]), ["a/mod.rs", "b/mod.rs"]);
        assert_eq!(labels(&["x/a/mod.rs", "y/a/mod.rs", "z/b/mod.rs"]), ["x/a/mod.rs", "y/a/mod.rs", "b/mod.rs"]);
        // A file at the root beside one of its name in a folder is the bare name, and the other has its folder.
        assert_eq!(labels(&["chat.rs", "src/chat.rs"]), ["chat.rs", "src/chat.rs"]);
        // Whole paths are cut from the front all the same, and the path of the project is not part of what tells them apart.
        assert_eq!(
            labels(&["/Users/me/app/src/chat.rs", "/Users/me/app/docs/chat.rs", "/Users/me/app/README.md"]),
            ["src/chat.rs", "docs/chat.rs", "README.md"]
        );
        // Nothing that is a name is its own path, and the same path twice is not made into two.
        assert_eq!(labels(&["/"]), ["/"]);
        assert_eq!(labels(&["src/chat.rs", "src/chat.rs"]), ["src/chat.rs", "src/chat.rs"]);
    }

    #[test]
    fn slots_from_incremental_hides_unanswered_ask_matching_full_slots() {
        let mut log = chat::ChatLog::default();
        log.items.push(user("first"));
        log.items.push(Item::Said("first answer".into()));
        log.items.push(footer());
        let first_len = log.items.len();
        let base_tree = chat_tools::Tree::of(&log.items);
        let base_slots = slots_from(&log.items, &[], &base_tree, 0, &[], None);

        log.items.push(user("second"));
        log.items.push(Item::Ask(Box::new(chat::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Run rm".into(),
            details: Vec::new(),
            offers: Vec::new(),
            shape: Default::default(),
            answer: None,
        })));
        let tree = chat_tools::Tree::of(&log.items);
        let full = slots_from(&log.items, &[], &tree, 0, &[], None);
        let inc = slots_from(&log.items, &[], &tree, first_len, &base_slots, None);
        assert_eq!(inc, full, "incremental slots_from must mark unanswered Item::Ask as Shown::Hidden like full slots_from");
    }
