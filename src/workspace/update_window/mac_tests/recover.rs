//! The update from the window on a Mac when what it chose or what it did is no longer so (`update_window/mac.rs`): the restart that the last look refuses after the new app is in place, the app that was moved
//! or replaced by another copy since the card was ready, the folder that can no longer be written to, and the press that tries again after any of them or after a start that did not come up. The kit, the
//! windows and the stand-ins for `hdiutil`, `ditto`, `curl` and the helper's `sh` are those of the tests above (`mac_tests.rs`); every place is the test's own, and nothing here starts a program of the system.

use super::*;

/// The version of a copy that the person put in the place of the app: later than the one that runs, and than the one that is out.
const ANOTHER: &str = "0.1.0-alpha.9";

/// How many times the stand-in for `hdiutil` was asked to open the image: the copy is made once, and a press that tries again meets it where it is.
fn images_opened(kit: &Kit) -> usize {
    kit.lines().iter().filter(|line| line.starts_with("hdiutil attach")).count()
}

/// Where the way back of an update is kept.
fn previous_of(kit: &Kit) -> PathBuf {
    mac_install::previous_of(&kit.root, &kit.app).unwrap()
}

/// A window with its card ready (the copy made and checked, the app that runs untouched) and counting its quits.
fn ready(cx: &mut TestAppContext, name: &str) -> (Kit, crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Rc<Cell<usize>>) {
    let kit = kit(name, Image::Good(crate::wire::VERSION));
    let (guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    (kit, guard, handle, view, quits)
}

/// The words that the update stopped with, where it did.
fn stopped_with(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    match phase(cx, view) {
        Some(Phase::Failed(words)) => words,
        other => panic!("the update did not stop: {other:?}"),
    }
}

/// What a restart that stopped, or was put back, leaves: the copy whole in its stage, no way back made, no helper, no marker, and the window still there. What stands in the place of the app is for the test to say.
fn left_as_it_was(kit: &Kit, quits: &Rc<Cell<usize>>) {
    assert_eq!(kit.version_of(&kit.stage()), NEWEST, "the copy waits in its stage, so that a press can try again");
    assert!(!previous_of(kit).exists(), "no way back was made, as no app was replaced");
    assert!(helper_words(kit, false).is_empty(), "no helper was started");
    assert!(!mac_install::pending_file(&kit.root).exists(), "no start is under way");
    assert_eq!(quits.get(), 0, "the window stays");
}

/// The names in a folder of the install, none where the folder is not there.
fn names_in(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// A press of the button of the card, with no time for a line to be read: the card is as it is drawn.
fn press_now(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_press(0, window, cx))).expect("the window is open");
}

/// The restart is stopped at its last look, after the new app is in place and before anything is ended or started, because more would end than the card showed (a program started in the quick terminal since
/// the press was taken): the old app is put back and the copy is in its stage again, no helper is started, the window does not quit, and the card asks, with the program on its own line. The press after
/// the time to read it is the answer, and the same copy goes in once, from the same one opening of the image.
#[gpui_kit::test]
fn a_restart_that_the_last_look_refuses_puts_the_old_app_back_keeps_the_copy_and_asks_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-refused-late");
    // The press is taken: nothing is in the way, so the copy begins to be put in place in the background.
    press_now(cx, handle, &view);
    // Before that step is heard a program starts in the quick terminal, which the restart would end.
    let _shell = a_shell_of_the_panel(cx, &view, "sleep");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the card is at its button again");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "and says what would end");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    left_as_it_was(&kit, &quits);
    assert!(!cx.update(|cx| view.read(cx).update_is_leaving()));
    // The answer: the press after the line could be read goes on with the copy that waited, and the image is not opened a second time.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(kit.version_of(&previous_of(&kit)), INSTALLED, "the old app is the way back");
    assert_eq!(quits.get(), 1);
    assert!(!helper_words(&kit, true).is_empty());
    assert_eq!(images_opened(&kit), 1, "one copy, made once");
}

/// The same pane began a Thread after the press. The old app and the conversation must still be there when the window asks again.
#[gpui_kit::test]
fn a_thread_that_begins_during_the_swap_keeps_its_reply_and_stops_the_restart(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _own = crate::workspace::update_window::impact::OwnRun::begins();
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-late-thread");
    let terminal = cx.update(|cx| view.read(cx).panes[&1].terminal.clone());
    press_now(cx, handle, &view);
    let mut events = crate::workspace::agent_window_move_tests::a_session("during-swap");
    events.push(crate::chat::Event::Said { text: "late reply".into(), fresh: true });
    terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    settle(cx, handle);
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    left_as_it_was(&kit, &quits);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.update.inside.as_ref().unwrap().asked.is_some());
        let pane = ws.panes[&1].terminal.read(cx);
        assert_eq!(pane.session(), Some("during-swap"));
        assert!(pane.chat().unwrap().items.iter().any(|item| matches!(item, crate::chat::Item::Said(text) if text.contains("late reply"))));
    });
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(kit.version_of(&previous_of(&kit)), INSTALLED);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 1);
}

/// Text that was changed in a file and not saved after the press was taken is held by the window alone, and the quit that the restart ends in asks nothing: the last look refuses as it does for a program
/// that began since, the old app is put back, the copy is in its stage again, nothing is started and the text is still there. The press that comes next asks about the text as any press does, and the
/// one after the time to read the question goes on from the same copy.
#[gpui_kit::test]
fn a_text_changed_after_the_press_stops_the_restart_at_its_last_look_and_the_next_press_asks_about_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-refused-late-text");
    // The press is taken: nothing is in the way, so the copy begins to be put in place in the background.
    press_now(cx, handle, &view);
    // Before that step is heard the person changes a file and does not save it.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.unsaved_text_for_test(Path::new("notes.txt"), window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the card is at its button again");
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 1, "and the text is where it was");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    left_as_it_was(&kit, &quits);
    // The press that comes next asks about the text and moves nothing.
    crate::widgets::advance_clock(READ_FOR);
    press_now(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the first press asks and begins nothing");
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 1, "asking lets nothing go");
    left_as_it_was(&kit, &quits);
    // The press after the time to read the question lets the text go and goes on with the copy that waited, which is not opened a second time.
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 0, "the text was let go, as the question said");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 1, "one copy, made once");
}

/// Review comments that no prompt has taken are asked about at the press, and the yes is for what they said then: words written over one of them after it, with as many comments as there were, are not
/// covered by it. The last look stops the restart as it does for a text that came since, the old app is put back, the copy is in its stage again and nothing is started; the comments are where they
/// were, and the press that comes next asks about them again, and the one after the time to read the question goes on from the same copy.
#[gpui_kit::test]
fn comments_written_over_at_the_same_count_after_the_yes_stop_the_restart_at_its_last_look_and_the_next_press_asks_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-refused-late-comments");
    cx.update(|cx| view.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 2, 0)));
    // The first press asks about the two comments and moves nothing.
    press_now(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the comments are asked about before anything is moved");
    left_as_it_was(&kit, &quits);
    // The press after the time to read the question says yes: the copy begins to be put in place in the background.
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press_now(cx, handle, &view);
    // Before that step is heard the person writes over the words of one of the comments: there are as many as there were, and one of them says something else.
    cx.update(|cx| view.update(cx, |ws, _| ws.files.card.review.as_mut().expect("the review is there").comments[0].rewrite("words 0, and more".to_string())));
    assert_eq!(cx.update(|cx| view.read(cx).comments_waiting()), 2, "as many as were confirmed");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the card is at its button again");
    assert_eq!(cx.update(|cx| view.read(cx).comments_waiting()), 2, "and the comments are where they were");
    assert_eq!(detail(cx, &view), Phase::Ready(Language::Same).sentence(), "the card asks about no program: none ends, and the next press asks about the comments");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    left_as_it_was(&kit, &quits);
    // The press that comes next asks about the comments again, and moves nothing.
    crate::widgets::advance_clock(READ_FOR);
    press_now(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the first press asks and begins nothing");
    left_as_it_was(&kit, &quits);
    // The press after the time to read the question goes on from the same copy, which is not opened a second time.
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 1, "one copy, made once");
}

/// Text that was changed in a file and not saved is asked about at the press, and the yes lets it go: what the person confirmed holds no text, so a text that stands at the last look is one that the yes did
/// not cover, even where there are as many as there were and it is of the same file. The last look stops the restart as it does for a text that came since, the old app is put back, the copy is in its
/// stage again and nothing is started; the text is where it was, and the press that comes next asks about it again, and the one after the time to read the question goes on from the same copy.
#[gpui_kit::test]
fn text_changed_again_at_the_same_count_after_the_yes_stops_the_restart_at_its_last_look_and_the_next_press_asks_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-refused-late-same-text");
    let notes = Path::new("notes.txt");
    // The file was read as it was, and its text was changed and not saved.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.unsaved_text_on_a_base_for_test(notes, "one\n", "two\n", window, cx))).expect("the window is open");
    // The first press asks about the text and moves nothing.
    press_now(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the text is asked about before anything is moved");
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 1, "asking lets nothing go");
    left_as_it_was(&kit, &quits);
    // The press after the time to read the question says yes: the text is let go, and the copy begins to be put in place in the background.
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press_now(cx, handle, &view);
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 0, "the yes let the text go");
    // Before that step is heard the person changes the file again: there is as much to lose as there was, and it is other words.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.unsaved_text_on_a_base_for_test(notes, "one\n", "six\n", window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 1, "as many files with text that is not saved as were asked about");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the card is at its button again");
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 1, "and the text is where it was");
    assert_eq!(detail(cx, &view), Phase::Ready(Language::Same).sentence(), "the card asks about no program: none ends, and the next press asks about the text");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    left_as_it_was(&kit, &quits);
    // The press that comes next asks about the text again, and moves nothing.
    crate::widgets::advance_clock(READ_FOR);
    press_now(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the first press asks and begins nothing");
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 1, "asking lets nothing go");
    left_as_it_was(&kit, &quits);
    // The press after the time to read the question lets the text go and goes on from the same copy, which is not opened a second time.
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(cx.update(|cx| view.read(cx).unsaved_texts()), 0, "the text was let go, as the question said");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 1, "one copy, made once");
}

/// Review comments that the person said yes to and that stand as they were at the last look are no reason to stop the restart, though the yes leaves them in the window until it quits (it lets go of
/// their files and nothing else): the press after the time to read the question goes on, once, with the comments still there.
#[gpui_kit::test]
fn comments_that_were_confirmed_and_stand_as_they_were_do_not_stop_the_restart_at_its_last_look(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-confirmed-comments");
    cx.update(|cx| view.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 2, 0)));
    press_now(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the comments are asked about before anything is moved");
    left_as_it_was(&kit, &quits);
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "nothing that the yes did not cover stands at the last look");
    assert_eq!(cx.update(|cx| view.read(cx).comments_waiting()), 2, "the comments stand as the person confirmed them");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 1, "one copy, made once");
}

/// A copy that fails after the update was chosen (the disk is full) leaves the app that runs where it was and nothing half made in the stage or beside it, and the card says why. Where the cause is gone the
/// press that tries again makes the copy anew (there is none that is whole to go on from): the image is opened a second time, once, and the update goes on from there and replaces the app once.
#[gpui_kit::test]
fn a_copy_that_fails_leaves_the_app_and_the_stage_as_they_were_and_the_press_after_the_cause_is_gone_copies_again(cx: &mut TestAppContext) {
    let kit = kit("mac-window-copy-fails", Image::Good(crate::wire::VERSION));
    let mut programs = kit.programs();
    programs.ditto = ditto(&kit.dir.join("ditto-full"), &kit.log, Ditto::Full);
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", programs);
    let quits = count_quits(cx, &view);
    let stopped = to_ready(cx, handle, &view);
    assert!(matches!(&stopped, Some(Phase::Failed(said)) if said.contains(tr!("the disk is full"))), "{stopped:?}");
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    let install = mac_install::install_dir(&kit.root);
    assert!(names_in(&install.join("stage")).is_empty(), "no half copy and no folder of a try is left in the stage: {:?}", names_in(&install.join("stage")));
    assert!(!names_in(&install).iter().any(|name| name.starts_with("mount-")), "the folder that the image was opened at is taken away: {:?}", names_in(&install));
    assert!(!previous_of(&kit).exists() && helper_words(&kit, false).is_empty() && !mac_install::pending_file(&kit.root).exists());
    assert_eq!(quits.get(), 0);
    // The disk has room again: the press makes the copy anew, and the next press puts it in place.
    ditto(&kit.dir.join("ditto-full"), &kit.log, Ditto::Copies);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    assert_eq!(kit.version_of(&kit.stage()), NEWEST);
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 2, "the one that failed, and the one that made the copy");
}

/// An app that was moved since the card was ready is not there to be replaced: the update stops with words that say where it was, nothing is moved (the app is where the person put it, the copy waits in its
/// stage), and where the app is put back the press that tries again goes on from the same copy: the image is not opened a second time, and the new app is put in place once.
#[gpui_kit::test]
fn an_app_that_was_moved_since_the_card_was_ready_is_not_replaced_and_a_press_after_it_is_back_makes_no_second_copy(cx: &mut TestAppContext) {
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-moved");
    let elsewhere = kit.dir.join("Moved").join("Cursio.app");
    std::fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    std::fs::rename(&kit.app, &elsewhere).unwrap();
    press(cx, handle, &view);
    let words = stopped_with(cx, &view);
    assert!(words.contains("is not at") && words.contains(&kit.app.display().to_string()) && words.contains("nothing was replaced"), "{words}");
    assert_eq!(kit.version_of(&elsewhere), INSTALLED, "the app is where the person put it, as it was");
    assert!(!kit.app.exists(), "and nothing was put in the place that it left");
    left_as_it_was(&kit, &quits);
    // The person puts it back: the button of the card is `Retry`, and the press goes on with the copy that waits.
    std::fs::rename(&elsewhere, &kit.app).unwrap();
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the same copy is checked again");
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 1, "the copy was made once, for the first try and the second");
}

#[gpui_kit::test]
fn a_renamed_bundle_is_rechecked_only_on_retry(cx: &mut TestAppContext) {
    let (kit, _guard, handle, view, quits) = ready(cx, "renamed-bundle");
    let renamed = kit.app.with_file_name("Studio & notes.app");
    std::fs::rename(&kit.app, &renamed).unwrap();
    press(cx, handle, &view);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))));
    assert_eq!(quits.get(), 0);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    assert_eq!(kit.version_of(&renamed), INSTALLED);
    assert!(!kit.app.exists());
    assert_eq!(quits.get(), 0);
}

#[gpui_kit::test]
fn retry_does_not_adopt_a_same_version_copy(cx: &mut TestAppContext) {
    let (kit, _guard, handle, view, quits) = ready(cx, "origin-retry");
    let saved = kit.app.with_extension("saved");
    std::fs::rename(&kit.app, &saved).unwrap();
    put_app(kit.app.parent().unwrap(), kit.app.file_name().unwrap().to_str().unwrap(), INSTALLED, crate::wire::VERSION);
    for _ in 0..2 {
        press(cx, handle, &view);
        assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))));
        left_as_it_was(&kit, &quits);
    }
    std::fs::rename(&kit.app, kit.app.with_extension("other")).unwrap();
    std::fs::rename(saved, &kit.app).unwrap();
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    assert_eq!(images_opened(&kit), 1);
}

/// Another copy that the person put in the place since the card was ready (a build of their own, later than the one that is out) is not the app that runs: the update stops with words that say so, and the
/// copy is neither replaced nor kept as the way back, which the next update would take away. It is left where the person put it, with the app that ran beside it.
#[gpui_kit::test]
fn another_copy_that_was_put_in_the_place_of_the_app_is_not_replaced_and_not_kept_as_the_way_back(cx: &mut TestAppContext) {
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-another");
    let elsewhere = kit.dir.join("Moved").join("Cursio.app");
    std::fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    std::fs::rename(&kit.app, &elsewhere).unwrap();
    put_app(kit.app.parent().unwrap(), "Cursio.app", ANOTHER, crate::wire::VERSION);
    press(cx, handle, &view);
    let words = stopped_with(cx, &view);
    assert!(words.contains("is not the one that runs") && words.contains(&kit.app.display().to_string()) && words.contains("nothing was replaced"), "{words}");
    assert_eq!(kit.version_of(&kit.app), ANOTHER, "the person's copy is in its place, as it was");
    assert_eq!(kit.version_of(&elsewhere), INSTALLED, "the app that ran is where it was put");
    left_as_it_was(&kit, &quits);
}

/// What stands at the place is not asked to say more than it does: an app whose plist cannot be read as one (a binary one, which a tool of the person's may have made of it) is still replaced, as every app was
/// before the place was looked at. The control of the two above.
#[gpui_kit::test]
fn an_app_whose_plist_says_no_version_is_still_replaced_as_before(cx: &mut TestAppContext) {
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-binary-plist");
    std::fs::write(kit.app.join("Contents").join("Info.plist"), b"bplist00\x00\x01\x02 not a text").unwrap();
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert!(mac_install::previous_of(&kit.root, &kit.app).is_some_and(|previous| previous.join("Contents").join("MacOS").join("cursio").is_file()), "the app that ran is the way back");
    assert_eq!(quits.get(), 1);
    assert!(!helper_words(&kit, true).is_empty());
}

/// A folder that can no longer be written to cannot give up its app: the update stops with the words of the system, the app that runs and the copy are as they were, and where the folder is writable again the
/// press that tries again goes on from the same copy, with no second opening of the image.
#[gpui_kit::test]
fn a_folder_that_cannot_be_written_to_when_the_press_comes_stops_the_update_and_a_press_after_it_is_mended_goes_on(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    // SAFETY: `geteuid` only reads the number of the user of this process.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-locked");
    let folder = kit.app.parent().unwrap().to_path_buf();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    // The folder is given back its rights whatever this test finds, so that its own folder can be taken away.
    struct Mended(PathBuf);
    impl Drop for Mended {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let _mended = Mended(folder.clone());
    press(cx, handle, &view);
    let words = stopped_with(cx, &view);
    assert!(words.contains("permission was denied"), "{words}");
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    left_as_it_was(&kit, &quits);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert_eq!(images_opened(&kit), 1);
}

/// A start that did not come up is told by the old build on the card, with the failed build waiting in its stage where the helper put it. The switch that goes by itself does nothing with a card that stopped, in sight or
/// not; the press of the person tries once more from the copy that is there (no second opening of the image, no second copy), and goes on as a first press would.
#[gpui_kit::test]
fn a_start_that_did_not_come_up_is_not_begun_again_by_itself_and_a_press_goes_on_from_the_copy_that_waits(cx: &mut TestAppContext) {
    let kit = kit("mac-window-did-not-come-up", Image::Good(crate::wire::VERSION));
    let said = "the new build did not start, so the old one was put back".to_string();
    // The helper put the failed build in its stage.
    let copy = mac_install::staged(&kit.root, &kit.app, NEWEST).unwrap();
    put_app(copy.parent().unwrap(), "Cursio.app", NEWEST, crate::wire::VERSION);
    let (file, app, curl, version, programs, told) = (kit.root.join("update.json"), kit.app.clone(), kit.curl.clone(), kit.version, kit.programs(), said.clone());
    let (_guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.config = Config::parse("install_updates = true\n").expect("a config");
        ws.update.installed = INSTALLED.to_string();
        ws.update.repo = Some(REPO.to_string());
        ws.update.path = file;
        ws.update.mac_origin = mac_install::origin_of(&app);
        ws.update.mac = Some(app);
        ws.update.programs = programs;
        ws.update.program = Some(curl.into_os_string());
        ws.update.stopped = Some((version.to_string(), told));
        // A restart is written down as tried before the new app is opened, and stays so while no window of that build has worked (`update_tried`): the switch leaves that version to a press, and so
        // nothing starts it again by itself once the person's press has made the copy ready. A test's window reads none of its own, so it is said here.
        ws.update.tried = Some(version.to_string());
        let downloaded = download::tag_for(version).unwrap();
        ws.update.learn(Record { answered: update_check::now(), newest: version.to_string(), downloaded, ..Record::default() });
        ws.update.see_download();
        ws
    });
    settle(cx, handle);
    let quits = count_quits(cx, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Failed(said.clone())), "the card says that the start did not come up");
    for in_sight in [true, false] {
        seen(cx, &view, in_sight);
        settle(cx, handle);
        assert_eq!(phase(cx, &view), Some(Phase::Failed(said.clone())), "nothing is begun by itself (in sight: {in_sight})");
    }
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    assert!(kit.lines().iter().all(|line| !line.starts_with("hdiutil ") && !line.starts_with("ditto ")), "no image was opened and nothing was copied: {:?}", kit.lines());
    assert_eq!(quits.get(), 0);
    assert!(helper_words(&kit, false).is_empty());
    assert!(!cx.update(|cx| view.read(cx).update_goes_by_itself()), "the switch leaves a version that did not come up to a press");
    // The press of the person tries once more: the copy that waits is checked, and the next press puts it in place. Nothing begins by itself meanwhile, though the window cannot be seen and nothing holds it.
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    assert_eq!(quits.get(), 0, "the copy that waits is ready, and the window stays for the next press");
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert!(kit.lines().iter().all(|line| !line.starts_with("hdiutil ") && !line.starts_with("ditto ")), "the copy that waited was the one that went in: {:?}", kit.lines());
}

/// The update puts the new app in the place of the app of the window and in no other place: a copy of Cursio that stands in another folder (an older one that the person keeps) is not read, moved or kept as the way back.
#[gpui_kit::test]
fn the_app_that_is_replaced_is_the_one_of_the_window_and_a_copy_in_another_folder_is_not_touched(cx: &mut TestAppContext) {
    let kit = kit("mac-window-chosen", Image::Good(crate::wire::VERSION));
    let (decoys, older) = (kit.dir.join("Other Apps"), "0.1.0-alpha.0");
    put_app(&decoys, "Cursio.app", older, crate::wire::VERSION);
    let before = std::fs::read(decoys.join("Cursio.app").join("Contents").join("Info.plist")).unwrap();
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    seen(cx, &view, false);
    settle(cx, handle);
    assert_eq!(quits.get(), 1);
    assert_eq!(kit.version_of(&kit.app), NEWEST, "the app of the window is the one that was replaced");
    assert_eq!(kit.version_of(&previous_of(&kit)), INSTALLED, "and it is the way back");
    let decoy = decoys.join("Cursio.app");
    assert_eq!(kit.version_of(&decoy), older, "the copy in the other folder says what it said");
    assert_eq!(std::fs::read(decoy.join("Contents").join("Info.plist")).unwrap(), before, "and was not written");
    assert!(helper_words(&kit, true).iter().any(|word| word == &kit.app.display().to_string()), "the helper opens the app of the window");
    assert!(!helper_words(&kit, true).iter().any(|word| word.contains("Other Apps")), "and names no other");
}

#[gpui_kit::test]
fn a_blocked_draft_rolls_back_before_launch_and_retry_keeps_the_edit(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("restart-rollback");
    let (kit, _guard, handle, view, quits) = ready(cx, "mac-window-draft-retry");
    let events = crate::workspace::agent_window_move_tests::a_session("rollback-session");
    let (chat, _) = handle.update(cx, |_, window, cx| {
        view.update(cx, |ws, cx| ws.fields_for_test(71, 72, &events, window, cx))
    }).unwrap();
    let keys = cx.update(|cx| chat.read(cx).draft_keys_all(cx));
    let blocked = crate::scrollsave::draft_path(drafts.path(), &keys[0]);
    std::fs::create_dir_all(&blocked).unwrap();
    handle.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.typed_apart("unfinished work", window, cx))).unwrap();
    press(cx, handle, &view);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))));
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    left_as_it_was(&kit, &quits);
    std::fs::remove_dir(blocked).unwrap();
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    press(cx, handle, &view);
    assert_eq!(quits.get(), 1);
    assert_eq!(crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).unwrap().text, "unfinished work");
}
