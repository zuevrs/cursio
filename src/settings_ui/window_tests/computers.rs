use super::*;


#[gpui_kit::test]
fn a_computer_has_its_name_and_what_to_do_first_on_one_line_and_its_tools_under_it(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.machines.push(config::MachineConfig {
        name: "box".into(),
        host: "me@box.example".into(),
        command: None,
        ssh_args: Vec::new(),
        watch: false,
    });
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    // A computer that was never asked is one line: the press that opens it, and Check at the right of the press.
    let (row, check) = (boxes.at("machine-row-0"), boxes.at("try-machine-0"));
    assert!((check.middle() - row.middle()).abs() <= 1.5, "{check:?} and {row:?} are not on one line");
    assert!(row.right() <= check.x + 1.0 && check.right() <= body.right());
    // Everything else is behind the press: there is no Remove, Open, Watch, Ports or Files yet.
    for gone in ["forget-machine-0", "open-machine-0", "more-machine-0", "watch-machine-0", "agents-machine-0", "ports-machine-0", "files-machine-0"] {
        assert!(!boxes.has(gone), "{gone} should not be drawn before the line is pressed");
    }
    // The press opens it: Remove is there, and not yet Open (the computer has not answered).
    click(cx, handle, "machine-row-0");
    let opened = drawn(cx, handle);
    assert!(opened.has("forget-machine-0") && !opened.has("open-machine-0") && !opened.has("more-machine-0"), "{:?}", opened.0.keys().collect::<Vec<_>>());
    // Once reached, Open, the row menu button, and Remove sit on one line under the line, and the menu offers Watch, Agents, Update Cursio, Ports and Files.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert("box".into(), Standing::Reached(None));
            cx.notify();
        });
    })
    .unwrap();
    let reached = drawn(cx, handle);
    let (open, more, remove) = (reached.at("open-machine-0"), reached.at("more-machine-0"), reached.at("forget-machine-0"));
    assert!((open.middle() - more.middle()).abs() <= 1.5 && (more.middle() - remove.middle()).abs() <= 1.5);
    assert!(open.right() <= more.x && more.right() <= remove.x && remove.right() <= body.right());
    assert!(open.y >= reached.at("machine-row-0").bottom(), "the buttons are under the line, not on it");
    click(cx, handle, "more-machine-0");
    let menu = drawn(cx, handle);
    for in_menu in ["watch-machine-0", "agents-machine-0", "update-machine-0", "ports-machine-0", "files-machine-0"] {
        assert!(menu.has(in_menu), "{in_menu} should be drawn when the row menu is open");
    }
}

#[gpui_kit::test]
fn set_theme_updates_fallback_font_and_computer_fields(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.terminal.history_file = "~/.zsh_history".into();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let light = Theme::new(Appearance::Light);
    let updates = Rc::new(RefCell::new(Vec::<usize>::new()));
    let subs: Vec<_> = cx
        .update_window(handle, |_, window, cx| {
            let fields: Vec<Entity<Field>> = {
                let view = view.read(cx);
                let mut all = vec![view.fallback.clone()];
                all.extend(view.computers.all_fields().into_iter().cloned());
                all
            };
            *updates.borrow_mut() = vec![0; fields.len()];
            let subs: Vec<_> = fields
                .iter()
                .enumerate()
                .map(|(at, field)| {
                    let updates = updates.clone();
                    cx.observe(field, move |_, _| updates.borrow_mut()[at] += 1)
                })
                .collect();
            view.update(cx, |view, cx| {
                view.set_theme(light, cx);
                view.go(Page::Terminal, window, cx);
                assert!(view.expanded_advanced.contains(terminal_folds::HISTORY_ID));
                // Manually closing an advanced group stays closed when another setting on the page saves.
                view.toggle_advanced(terminal_folds::HISTORY_ID, window, cx);
                assert!(!view.expanded_advanced.contains(terminal_folds::HISTORY_ID));
                let mut next = config.clone();
                next.terminal.visual_bell = !next.terminal.visual_bell;
                view.show(&next, ThemeChoice::Auto, cx);
                assert!(!view.expanded_advanced.contains(terminal_folds::HISTORY_ID));
            });
            subs
        })
        .expect("the window is open");
    cx.run_until_parked();
    drop(subs);
    // MENDED: the box that a computer is renamed in is a sixth field of the computers (`Rename`, `computer_rename.rs`), and it is dressed again with the others.
    // Mended to the new fact (b3511, b3513): two fields joined the six of the page, the path of the SSH agent and the filter over the list, and each is told of a theme as the others are.
    // Mended to the new fact: a field may be told more than once (the page is shown again with new words after the theme), so what is pinned is that EACH field heard of the theme, not how many
    // calls there were in all.
    // Mended to the new fact: the box that takes a folder for the Manager work of a computer (`computer_work_rows.rs`) is the ninth field of the Computers page, and it is told of a theme as the others are.
    let heard = updates.borrow().clone();
    assert_eq!(heard.len(), 10, "the fallback font and the nine fields of the Computers page");
    assert!(heard.iter().all(|times| *times >= 1), "fallback font + 9 computer fields should all be notified on set_theme: {heard:?}");
}

#[gpui_kit::test]
fn computer_meter_line_shows_each_of_the_five_state_words_and_spark_bars(cx: &mut TestAppContext) {
    use crate::loadmeter::{Reading, Ring};
    use crate::settings_ui::computers::THIS_MAC_KEY;

    let mut config = Config::default();
    for (name, host) in [
        ("livebox", "me@live"),
        ("waitbox", "me@wait"),
        ("stalebox", "me@stale"),
        ("offbox", "me@off"),
        ("oldbox", "me@old"),
    ] {
        config.machines.push(config::MachineConfig {
            name: name.into(),
            host: host.into(),
            command: None,
            ssh_args: Vec::new(),
            watch: false,
        });
    }

    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let now = 12 * 3600 + 58 * 60 + 49; // 12:58:49 UTC
    let live_at = 12 * 3600 + 58 * 60 + 47; // 12:58:47 UTC (2s ago -> Live 12:58:47)
    let stale_at = now - 20; // 20s ago (> 12s -> Stale reading)

    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.computers.meters_polling = None;
            view.computers.meters_clock = Some(now);
            // The meters are what a line says once it is pressed.
            for key in [THIS_MAC_KEY, "livebox", "waitbox", "stalebox", "offbox", "oldbox"] {
                view.computers.unfolded.insert(key.to_string());
            }

            let mut mac_ring = Ring::default();
            mac_ring.push(Reading { cpu: Some(18.0), memory: 62.0, disk: 71.0, at: live_at });
            view.computers.meters.insert(THIS_MAC_KEY.into(), mac_ring);

            // 1. Live 12:58:47
            view.standing.insert("livebox".into(), Standing::Reached(None));
            let mut live_ring = Ring::default();
            for i in 0..10 {
                live_ring.push(Reading {
                    cpu: Some(30.0 + i as f32 * 7.0),
                    memory: 64.0,
                    disk: 92.0,
                    at: live_at - (9 - i) * 5,
                });
            }
            view.computers.meters.insert("livebox".into(), live_ring);

            // 2. Waiting for metrics (first reading has cpu: None)
            view.standing.insert("waitbox".into(), Standing::Reached(None));
            let mut wait_ring = Ring::default();
            wait_ring.push(Reading { cpu: None, memory: 48.0, disk: 55.0, at: live_at });
            view.computers.meters.insert("waitbox".into(), wait_ring);

            // 3. Stale reading (older than 12s)
            view.standing.insert("stalebox".into(), Standing::Reached(None));
            let mut stale_ring = Ring::default();
            stale_ring.push(Reading { cpu: Some(41.0), memory: 59.0, disk: 73.0, at: stale_at });
            view.computers.meters.insert("stalebox".into(), stale_ring);

            // 4. Computer offline (unreached computer does not draw meter line in the row)
            let mut off_ring = Ring::default();
            off_ring.mark_offline();
            view.computers.meters.insert("offbox".into(), off_ring);

            // 5. Update Cursio for meters
            view.standing.insert("oldbox".into(), Standing::Reached(None));
            let mut old_ring = Ring::default();
            old_ring.mark_update();
            view.computers.meters.insert("oldbox".into(), old_ring);

            cx.notify();
        });
    })
    .unwrap();

    let boxes = drawn(cx, handle);
    for probe_id in [
        "computer-meters-this-mac",
        "computer-meters-livebox",
        "computer-meters-waitbox",
        "computer-meters-stalebox",
        "computer-meters-oldbox",
    ] {
        assert!(boxes.has(probe_id), "{probe_id} is not drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("computer-meters-offbox"), "unreached computer should not draw a meter line");

    let told = said(cx, &view);
    assert!(told.contains("meters This Mac (computer-meters-this-mac): CPU 18%, Memory 62%, Disk 71% | Live 12:58:47"), "{told}");
    assert!(told.contains("meters livebox (computer-meters-livebox): CPU 93%, Memory 64%, Disk 92% | Live 12:58:47 (10 samples)"), "{told}");
    assert!(told.contains("meters waitbox (computer-meters-waitbox): CPU \u{2014}, Memory \u{2014}, Disk \u{2014} | Waiting for metrics"), "{told}");
    assert!(told.contains("meters stalebox (computer-meters-stalebox): CPU 41%, Memory 59%, Disk 73% | Stale reading"), "{told}");
    assert!(told.contains("meters offbox (computer-meters-offbox): CPU \u{2014}, Memory \u{2014}, Disk \u{2014} | Computer offline"), "{told}");
    assert!(told.contains(&format!("meters oldbox (computer-meters-oldbox): CPU \u{2014}, Memory \u{2014}, Disk \u{2014} | {}", crate::loadmeter::MeterState::Update.words())), "{told}");
}


#[gpui_kit::test]
fn computer_rows_hold_still_when_a_computer_answers_and_offer_row_menu_and_unfolds(cx: &mut TestAppContext) {
    use crate::remote::Build;

    let cfg = Config {
        machines: vec![
            config::MachineConfig { name: "denied".into(), host: "me@denied".into(), command: None, ssh_args: Vec::new(), watch: false },
            config::MachineConfig { name: "changed".into(), host: "me@x".into(), command: None, ssh_args: Vec::new(), watch: false },
            config::MachineConfig { name: "good".into(), host: "me@good".into(), command: None, ssh_args: Vec::new(), watch: false },
        ],
        ..Config::default()
    };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &cfg);

    // The press that asks a computer marks it at once (`reach`), and its strip opens the room for the answer there: the rows begin from
    // that mark, so that what is measured is the answer's arrival, which moves nothing. (A computer that was never asked is one line
    // high, and the press is what opens the room: `computers_idle.rs`.)
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for name in ["denied", "changed", "good"] {
                view.standing.insert(name.into(), Standing::Trying);
            }
            cx.notify();
        });
    })
    .unwrap();

    // A sentence that is wider than the card goes on under itself (it is not cut: `P2-12`), and the strip is a line taller then. The promise
    // of this test is for the sentences that fit, and the test platform's font is wide (0.6 em a letter: 75 letters are wider than the 534
    // points that the card leaves a line, where a real font is not): the computer whose key changed has a name of one letter, so that
    // its sentence is one line.

    // Let `"settings-card"` finish its `widgets::arrive` rise before measuring row positions;
    // otherwise wall-clock progress along the 120 ms arrival curve shifts the whole card by
    // 0.5–1.5 pt between `before`, `after`, and `with_menu`.
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));

    let before = drawn(cx, handle);
    let y1_before = before.at("machine-row-1").y;
    let y2_before = before.at("machine-row-2").y;
    let y_add_before = before.at("machine-add-open").y;

    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert(
                "denied".into(),
                Standing::Failed(
                    "me@denied: Permission denied (publickey).\n\nssh could not sign in to me@denied without a password. Put your ssh key on that computer (`ssh-copy-id me@denied`), or start your ssh agent (`ssh-add`) if the key has a passphrase.".into(),
                ),
            );
            view.standing.insert(
                "changed".into(),
                Standing::Failed(
                    "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nOffending ECDSA key in /Users/me/.ssh/known_hosts:7\nHost key verification failed.\n\nThe host key of me@x has changed since ssh last went there. Someone may be in the middle, or the computer was rebuilt: check in a terminal (`ssh me@x`) before trusting the new key.".into(),
                ),
            );
            view.standing.insert("good".into(), Standing::Reached(None));
            view.builds.insert("good".into(), Build::Same);
            cx.notify();
        });
    })
    .unwrap();

    // The two that were refused keep their strip, with the sentence that says why in it: nothing under them moves when they answer.
    let after = drawn(cx, handle);
    assert_eq!(after.at("machine-row-1").y, y1_before, "machine-row-1 moved when row 0 answered");
    assert_eq!(after.at("machine-row-2").y, y2_before, "machine-row-2 moved when rows 0 and 1 answered");
    assert!(after.has("machine-told-0") && after.has("machine-told-1"), "the two that were refused say why");
    // The one that answered that it is ready has nothing more to say: it is one line, and gives the room back, once.
    assert!(!after.has("machine-told-2"), "a computer that is ready says nothing under its line");
    assert!(same(after.at("machine-add-open").y, y_add_before - crate::settings_ui::computers::ANSWER_ROOM), "the room of the answer that was ready went back: {} against {y_add_before}", after.at("machine-add-open").y);

    // The lines are shut: the unreached computers have no watch, ports, files or meters, and the reached one has them only once pressed.
    for gone in [
        "watch-machine-0",
        "ports-machine-0",
        "files-machine-0",
        "computer-meters-denied",
        "open-machine-2",
        "more-machine-2",
        "forget-machine-2",
        "computer-meters-good",
        "watch-machine-2",
        "agents-machine-2",
        "update-machine-2",
        "ports-machine-2",
        "files-machine-2",
    ] {
        assert!(!after.has(gone), "{gone} should not be in controls while the line is shut");
    }
    // Each of the refused ones has the one button that goes with its sentence, in its strip: the login that was refused is set up in a terminal, where
    // ssh can ask for what it needs, and the key that changed points to the advice first, since a second try does not mend it (P3-2).
    assert!(after.has("setup-machine-0") && !after.has("try-machine-0") && after.has("howto-machine-1") && !after.has("try-machine-1"), "Set up in a Terminal tab is in the strip of the first, See what to do in the strip of the second");

    // Pressing the line of the reached computer opens its meters, Open, the menu button and Remove, with secondary actions tucked in the menu.
    click(cx, handle, "machine-row-2");
    let opened = drawn(cx, handle);
    for present in ["open-machine-2", "more-machine-2", "menu-machine-2", "forget-machine-2", "computer-meters-good"] {
        assert!(opened.has(present), "{present} should be in controls once the line is pressed");
    }
    // The advice and what ssh said are under the line of a refused one, the second behind its own press.
    click(cx, handle, "machine-row-1");
    let opened_changed = drawn(cx, handle);
    assert!(opened_changed.has("machine-how-1") && opened_changed.has("details-machine-1") && !opened_changed.has("machine-raw-1"), "advice, and a press for what ssh said");
    click(cx, handle, "details-machine-1");
    let with_raw = drawn(cx, handle);
    assert!(with_raw.has("machine-raw-1"), "what ssh said is under the press");

    // Opening the menu on the reached computer reveals Watch, Agents, Update Cursio, Ports and Files without moving machine-add-open.
    // The two open lines are taller by the row of the picture and the switch for the tab list (b3510, b3512), so the button of the menu may be under the
    // window's edge: the page is taken to it before the place of machine-add-open is read, and the press lands on the button and not on what is on top of it.
    super::keyboard_page::point_at(cx, handle, &view, "more-machine-2");
    let y_add_open = drawn(cx, handle).at("machine-add-open").y;
    click(cx, handle, "more-machine-2");
    let with_menu = drawn(cx, handle);
    for in_menu in [
        "try-machine-2",
        "watch-machine-2",
        "agents-machine-2",
        "update-machine-2",
        "ports-machine-2",
        "files-machine-2",
    ] {
        assert!(with_menu.has(in_menu), "{in_menu} should be in controls when the row menu is open");
    }
    assert_eq!(with_menu.at("machine-add-open").y, y_add_open, "opening the floating row menu should not move machine-add-open");
}
