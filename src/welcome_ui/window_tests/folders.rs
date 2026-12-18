//! The page of folders, the second of the three steps of a first run, in GPUI's test context: what Continue does with it and without it, what its Continue, Back, Skip and Esc do, and the keys.
//! The folder that it gives goes to the review, where the Thread is opened from (`first_thread.rs`, `three_steps.rs`). The history that a card finds is given to the test (`stand_in_folders`):
//! what is looked at is never this Mac's, and a test that gives none finds none.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::sessions::Product;
#[cfg(unix)]
use crate::welcome::folders::Folder;
#[cfg(unix)]
use folders_page::stand_in_folders;

#[cfg(unix)]
fn folder(name: &str, agent: Product, ago: &str) -> Folder {
    Folder { path: PathBuf::from(format!("/work/{name}")), name: name.to_string(), shown: format!("/work/{name}"), agent: Some(agent), ago: ago.to_string(), editor: None }
}

#[cfg(unix)]
fn three() -> Vec<Folder> {
    // A row holds its age as words, in the language of the window that made the row (`elapsed::ago_at` says them when the history is read), and the page shows what a row holds: the rows of
    // a test that speaks Russian are made in Russian, as the read would make them.
    let day = 86_400;
    vec![
        folder("alpha", Product::Claude, &crate::elapsed::ago(3_600)),
        folder("beta", Product::Codex, &crate::elapsed::ago(day)),
        folder("gamma-api", Product::Pi, &crate::elapsed::ago(5 * day)),
    ]
}

/// What the test gave as the history is taken back when its card is gone, for the thread may run another test.
#[cfg(unix)]
struct History;

#[cfg(unix)]
impl Drop for History {
    fn drop(&mut self) {
        stand_in_folders(Vec::new());
    }
}

/// A first run's card over the history `found`, and the home of its agents.
#[cfg(unix)]
struct Scene {
    home: PathBuf,
    handle: AnyWindowHandle,
    view: Entity<WelcomeView>,
    _guard: WindowGuard,
    _history: History,
}

/// The card of a first run: it was told to look in the history, and Claude Code is ready, so that Continue has something to set up.
#[cfg(unix)]
fn first_run(cx: &mut TestAppContext, found: Vec<Folder>, name: &str, size: (f32, f32)) -> Scene {
    let (home, places) = home_of(name);
    // Mended to the new fact: the page asks the window whether a folder can be opened while the person can still choose another (a folder that is gone is said on the page), so the folders that
    // the history names are folders of the test's own home, where a Start can open them. A name too long to be a folder's is only drawn.
    let found = found
        .into_iter()
        .map(|mut folder| {
            if folder.name.len() < 100 {
                folder.path = home.join("work").join(&folder.name);
                std::fs::create_dir_all(&folder.path).unwrap();
            }
            folder
        })
        .collect();
    stand_in_folders(found);
    let history = History;
    let (guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], Some(places), size);
    cx.update(|cx| view.update(cx, |view, cx| view.look_for_folders(cx)));
    Scene { home, handle, view, _guard: guard, _history: history }
}

/// What the window has been asked for so far.
#[cfg(unix)]
fn asked(heard: &Rc<RefCell<Vec<Heard>>>) -> Vec<Heard> {
    std::mem::take(&mut *heard.borrow_mut())
}

/// One press of a key, as a person's is dispatched, and the frames after it.
#[cfg(unix)]
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The repeat of a key that is down (`is_held`), as the system sends it while a hand stays on the key: not a second press of it.
#[cfg(unix)]
fn held(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke, is_held: true, prefer_character_input: false }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The page has been in front of the person for a while: what takes no press just after it came takes one now.
#[cfg(unix)]
fn the_page_has_been_read(cx: &mut TestAppContext, view: &Entity<WelcomeView>) {
    let_the_failure_be_read(cx, view);
}

/// The place of the folder that is ticked, from what the card says of itself.
#[cfg(unix)]
fn ticked(said: &str) -> Option<usize> {
    said.lines().find_map(|line| line.trim().strip_prefix("folder ")?.split_once(':').filter(|(_, rest)| rest.ends_with("[ticked]")).and_then(|(n, _)| n.parse::<usize>().ok()))
}

/// Mended to the new fact (a clean machine goes on to its Thread too): with no history there was no page and Continue ended the card, so that a person with no history had no way to say where the
/// first Thread starts. The page comes all the same, says there are no folders and keeps what it always had: Skip, and one button that opens the system's dialog for a folder.
#[cfg(unix)]
#[gpui_kit::test]
fn with_no_history_the_page_comes_with_no_folder_and_its_one_button_is_the_systems_dialog(cx: &mut TestAppContext) {
    let scene = first_run(cx, Vec::new(), "folders-none", WIDE);
    let (heard, _listening) = listen(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-next");
    assert!(asked(&heard).is_empty(), "the card is still there, on its second page");
    let names = drawn(cx, scene.handle);
    assert!(!names.iter().any(|name| name.starts_with("welcome-folder-") || name == "welcome-folders-other"), "{names:?}");
    for want in ["welcome-back", "welcome-folders-start", "welcome-folders-skip"] {
        assert!(names.iter().any(|name| name == want), "{want} is not drawn: {names:?}");
    }
    let said = describe(cx, &scene.view);
    // Mended to the new fact: the page is the second of three steps, so Back stands beside Skip, and the line says that the folder is the one thing to choose.
    for line in ["  page: folders\n", "  footer: [Back] [Skip] [Choose a folder\u{2026}]\n", "  said: No folders yet. Choose the one to start in.\n"] {
        assert!(said.contains(line), "{line:?} is not in\n{said}");
    }
    assert!(!said.contains("  folder 1:") && !said.contains("  other:"), "{said}");
    finish(&scene.home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_card_that_was_not_told_to_look_has_no_page_though_there_is_a_history(cx: &mut TestAppContext) {
    // The card that the palette opens, and the one that comes back from a sign-in, never look: only the first run's card is told to.
    stand_in_folders(three());
    let _history = History;
    let (home, places) = home_of("folders-not-asked");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let heard = asked(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Continued { .. }]), "{heard:?}");
    finish(&home);
}

/// Mended to the new fact (a first run's Continue waits for the read of the history, a moment at the most, where it ended the card at once and a person whose history was slow to read lost the
/// page): the card has been told to look and the read has not ended, so the press is kept, and the page comes with the folders when the read ends, or with none when the wait runs out.
#[cfg(unix)]
#[gpui_kit::test]
fn before_the_read_has_ended_continue_waits_for_it_and_the_page_comes_with_what_it_finds(cx: &mut TestAppContext) {
    let (home, places) = home_of("folders-not-yet");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], Some(places), WIDE);
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.folders.mark_asked_for_test();
            view.begin_first_run();
        })
    });
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(asked(&heard).is_empty() && !describe(cx, &view).contains("page: folders"), "the press is kept, and nothing ends");
    // The read ends with two folders: the page comes with them, ticked first, for the agent that is chosen.
    let found = vec![folder("alpha", Product::Claude, "1h ago"), folder("beta", Product::Claude, "yesterday")];
    cx.update(|cx| view.update(cx, |view, cx| view.folders_read(found, cx)));
    let said = describe(cx, &view);
    assert!(said.contains("  page: folders\n") && said.contains("  folder 1: alpha,") && said.contains("  folder 2: beta,"), "{said}");
    assert!(said.contains("  first thread: Your first Thread is with Claude Code.\n"), "{said}");
    finish(&home);
}

/// The wait for the read has a limit: a read that is slow is a disk that is slow, and the page comes with none, where the folders that come later are put in it.
#[cfg(unix)]
#[gpui_kit::test]
fn a_read_that_is_too_slow_does_not_keep_the_card_and_what_it_finds_later_is_put_on_the_page(cx: &mut TestAppContext) {
    let (home, places) = home_of("folders-late");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], Some(places), WIDE);
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.folders.mark_asked_for_test();
            view.begin_first_run();
        })
    });
    click(cx, handle, &view, "welcome-next");
    cx.update(|cx| view.update(cx, |view, cx| view.read_waited_for(cx)));
    let said = describe(cx, &view);
    assert!(said.contains("  page: folders\n") && !said.contains("  folder 1:"), "the page came with none: {said}");
    let found = vec![folder("alpha", Product::Claude, "1h ago")];
    cx.update(|cx| view.update(cx, |view, cx| view.folders_read(found, cx)));
    let said = describe(cx, &view);
    assert!(said.contains("  folder 1: alpha,") && said.contains("  first thread: Your first Thread is with Claude Code.\n"), "{said}");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn continue_with_a_history_shows_the_page_and_ends_nothing_yet(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-page", WIDE);
    // Until Continue the card is today's: no folder is drawn.
    let names = drawn(cx, scene.handle);
    assert!(names.iter().any(|name| name == "welcome-next") && !names.iter().any(|name| name.starts_with("welcome-folder")), "{names:?}");
    let before = describe(cx, &scene.view);
    // Mended to the new fact: the first step is named, and Skip stands beside Continue.
    assert!(before.contains("  page: agent\n  footer: [Skip] [Continue]\n") && !before.contains("page: folders"), "{before}");
    let (heard, _listening) = listen(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-next");
    assert!(asked(&heard).is_empty(), "the card is still there");
    let names = drawn(cx, scene.handle);
    for want in [
        "welcome-folder-0",
        "welcome-folder-1",
        "welcome-folder-2",
        "welcome-folders-other",
        "welcome-folders-start",
        "welcome-folders-skip",
        "welcome-back",
    ] {
        assert!(names.iter().any(|name| name == want), "{want} is not drawn: {names:?}");
    }
    // The page has the Skip of its own in its foot: the first card's is not drawn there, and no cross stands in the head, so there is one way to skip and not two.
    for gone in ["welcome-next", "welcome-switch", "welcome-exactly", "welcome-update-line", "welcome-folder-3", "welcome-close"] {
        assert!(!names.iter().any(|name| name == gone), "{gone} is drawn on the page of folders: {names:?}");
    }
    let said = describe(cx, &scene.view);
    for line in [
        "  page: folders\n",
        "  footer: [Back] [Skip] [Continue]\n",
        "  line: Pick a folder to start in\n",
        "  said: Folders your agents have worked in, newest first.\n",
        "  first thread: Your first Thread is with Claude Code.\n",
        "  folder 1: alpha, /work/alpha, Claude Code, 1h ago [ticked]\n",
        "  folder 2: beta, /work/beta, Codex, yesterday\n",
        "  other: [Choose another folder\u{2026}]\n",
    ] {
        assert!(said.contains(line), "{line:?} is not in\n{said}");
    }
    assert!(!said.contains("Looking for your agents") && !said.contains("update line"), "{said}");
    finish(&scene.home);
}

/// Mended to the new fact (the page's Continue goes to the review, and the review's button opens the Thread and says what it did, as the review says it): the ticked folder is the one that the review
/// names, and the Thread opens in it for the agent that was chosen, once the person has pressed the review's button.
#[cfg(unix)]
#[gpui_kit::test]
fn continue_takes_the_ticked_folder_to_the_review_and_the_review_opens_the_thread_in_it(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-start", WIDE);
    let (heard, _listening) = listen(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-next");
    // The second folder is ticked by a click, and Continue takes it on.
    click(cx, scene.handle, &scene.view, "welcome-folder-1");
    assert_eq!(ticked(&describe(cx, &scene.view)), Some(2));
    the_page_has_been_read(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-folders-start");
    let review = describe(cx, &scene.view);
    assert!(review.contains("  page: review\n") && review.contains("  folder: beta (/work/beta)\n") && review.contains("  agent: Claude Code ("), "{review}");
    assert!(asked(&heard).is_empty(), "the folder is not started in yet");
    the_page_has_been_read(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-review-open");
    assert_eq!(asked(&heard), [Heard::Started { folder: scene.home.join("work/beta"), agent: Some(Agent::Claude), told: plan::told_after_review(&[Agent::Claude], &[]), note: true }]);
    finish(&scene.home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_click_on_start_that_is_part_of_the_click_on_continue_starts_nothing(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-double", WIDE);
    let (heard, _listening) = listen(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-next");
    // The second click of a double click on Continue lands on whatever is under it now, and the page takes no press for a moment.
    press_where_it_is(cx, scene.handle, "welcome-folders-start", 2);
    press_where_it_is(cx, scene.handle, "welcome-folders-start", 1);
    assert!(asked(&heard).is_empty(), "a press as the page comes is not a Start");
    finish(&scene.home);
}

/// Mended to the new fact (Skip is a clean launch on every step, and Esc is the same word): neither starts a Thread, though an agent is chosen, and both say once where the steps come back.
#[cfg(unix)]
#[gpui_kit::test]
fn skip_and_escape_on_the_page_of_folders_end_the_card_with_nothing_done_and_open_no_folder(cx: &mut TestAppContext) {
    for (way, name) in [("skip", "folders-skip"), ("escape", "folders-escape")] {
        let scene = first_run(cx, three(), name, WIDE);
        let (heard, _listening) = listen(cx, &scene.view);
        click(cx, scene.handle, &scene.view, "welcome-next");
        assert!(asked(&heard).is_empty());
        match way {
            "skip" => click(cx, scene.handle, &scene.view, "welcome-folders-skip"),
            _ => key(cx, scene.handle, "escape"),
        }
        assert_eq!(asked(&heard), [Heard::Continued { told: first_thread::skipped(), note: false }], "{way}");
        finish(&scene.home);
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn up_and_down_move_the_tick_and_stop_at_the_ends_and_return_takes_the_ticked_folder_to_the_review(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-keys", WIDE);
    let (heard, _listening) = listen(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-next");
    drawn(cx, scene.handle);
    assert_eq!(ticked(&describe(cx, &scene.view)), Some(1), "the newest is ticked first");
    // Return in the moment the page comes (a key that repeats) goes nowhere.
    key(cx, scene.handle, "enter");
    assert!(asked(&heard).is_empty() && describe(cx, &scene.view).contains("  page: folders\n"), "a Return as the page comes is not a Continue");
    for (press, want) in [("down", 2), ("down", 3), ("down", 3), ("up", 2), ("up", 1), ("up", 1)] {
        key(cx, scene.handle, press);
        assert_eq!(ticked(&describe(cx, &scene.view)), Some(want), "after {press}");
    }
    key(cx, scene.handle, "down");
    the_page_has_been_read(cx, &scene.view);
    // Mended to the new fact: Return is Continue, which takes the folder to the review, and a Return on the review opens the Thread in it.
    key(cx, scene.handle, "enter");
    assert!(asked(&heard).is_empty() && describe(cx, &scene.view).contains("  folder: beta (/work/beta)\n"), "{}", describe(cx, &scene.view));
    the_page_has_been_read(cx, &scene.view);
    key(cx, scene.handle, "enter");
    let heard = asked(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, .. }] if *folder == scene.home.join("work/beta")), "{heard:?}");
    finish(&scene.home);
}

/// A hand that stays on Return is the hand that pressed it: the repeats go neither from Continue to the page nor from the page to the review nor from the review into a Thread, however long
/// the page has been there (`Settling` only covers the first 600 ms after it came, and a repeat that is read later started the ticked folder).
#[cfg(unix)]
#[gpui_kit::test]
fn a_return_that_is_held_presses_nothing_on_any_step_whatever_time_has_passed(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-held-return", WIDE);
    let (heard, _listening) = listen(cx, &scene.view);
    held(cx, scene.handle, "enter");
    assert!(!is_drawn(cx, scene.handle, "welcome-folders-start") && asked(&heard).is_empty(), "a Return that repeats is not a press of Continue");
    key(cx, scene.handle, "enter");
    assert!(is_drawn(cx, scene.handle, "welcome-folders-start"), "a Return that is pressed is Continue's: the page of folders is there");
    the_page_has_been_read(cx, &scene.view);
    held(cx, scene.handle, "enter");
    assert!(asked(&heard).is_empty(), "a Return that repeats is not a Continue, though the pause after the page came is over");
    assert!(is_drawn(cx, scene.handle, "welcome-folders-start") && !is_drawn(cx, scene.handle, "welcome-review-open"), "and the page is still there");
    // Mended to the new fact: a press of it takes the ticked folder to the review, and the review is read as the page was: a repeat there is not the button, a press is.
    key(cx, scene.handle, "enter");
    assert!(is_drawn(cx, scene.handle, "welcome-review-open") && asked(&heard).is_empty(), "a press of it is Continue's: the review is there");
    the_page_has_been_read(cx, &scene.view);
    held(cx, scene.handle, "enter");
    assert!(asked(&heard).is_empty() && is_drawn(cx, scene.handle, "welcome-review-open"), "a Return that repeats opens no Thread");
    key(cx, scene.handle, "enter");
    let heard = asked(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, .. }] if *folder == scene.home.join("work/alpha")), "a press of it opens the Thread, in the ticked folder: {heard:?}");
    finish(&scene.home);
}

/// Mended to the new fact (the row that asks for the recent folders of the person's editors is one more stop, the last of the rows, for as long as it asks): the walk is the folders, the row of the
/// dialog, the row of the editors and the three buttons, and round to the first folder.
#[cfg(unix)]
#[gpui_kit::test]
fn tab_walks_the_folders_the_last_two_rows_and_the_three_buttons_and_the_tick_goes_where_the_keyboard_does(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-tab", WIDE);
    click(cx, scene.handle, &scene.view, "welcome-next");
    drawn(cx, scene.handle);
    let at = |cx: &mut TestAppContext| cx.update_window(scene.handle, |_, window, cx| scene.view.read(cx).folders.keyboard_at(window)).expect("the window is open");
    // The keyboard is on the ticked folder when the page comes.
    assert_eq!(at(cx), Some(0));
    // Tab goes to the next folder, and the tick with it (Return would start where the keyboard is).
    key(cx, scene.handle, "tab");
    assert_eq!(at(cx), Some(1));
    assert_eq!(ticked(&describe(cx, &scene.view)), Some(2));
    key(cx, scene.handle, "tab");
    key(cx, scene.handle, "tab");
    assert_eq!(at(cx), Some(3), "the row of the dialog is a stop, and is not ticked");
    assert_eq!(ticked(&describe(cx, &scene.view)), Some(3));
    // The row of the editors comes next, and is not ticked either.
    key(cx, scene.handle, "tab");
    assert_eq!(at(cx), Some(4), "the row of the editors is the last stop of the rows");
    assert_eq!(ticked(&describe(cx, &scene.view)), Some(3));
    // Then Back, Skip and Continue, which are buttons (Back is the one that the three steps added), and round to the first folder.
    for _ in 0..3 {
        key(cx, scene.handle, "tab");
        assert_eq!(at(cx), None);
    }
    key(cx, scene.handle, "tab");
    assert_eq!(at(cx), Some(0), "round from the last stop to the first");
    key(cx, scene.handle, "shift-tab");
    assert_eq!(at(cx), None, "and back to the last button");
    finish(&scene.home);
}

/// Mended to the new fact (the dialog only selects: the folder it gives is on the page, ticked, and the review and its button come after): `Choose another folder` asks the system for one folder and
/// the one it gives is the one that is ticked, started in only when the person has been through the review.
#[cfg(unix)]
#[gpui_kit::test]
fn choose_another_folder_asks_the_system_for_one_folder_and_selects_the_one_it_gives(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-other", WIDE);
    let (heard, _listening) = listen(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-next");
    assert!(!cx.did_prompt_for_paths());
    click(cx, scene.handle, &scene.view, "welcome-folders-other");
    assert!(cx.did_prompt_for_paths(), "the dialog was asked for");
    // A dialog that is cancelled changes nothing: the page is still there.
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files && !options.multiple, "one folder: {options:?}");
        None
    });
    cx.run_until_parked();
    assert!(asked(&heard).is_empty());
    assert!(is_drawn(cx, scene.handle, "welcome-folders-start"));
    // One that is chosen is ticked, on the page, ahead of the history, and nothing is started.
    click(cx, scene.handle, &scene.view, "welcome-folders-other");
    let notes = scene.home.join("elsewhere/notes");
    std::fs::create_dir_all(&notes).unwrap();
    let given = notes.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![given.clone()]));
    cx.run_until_parked();
    assert!(asked(&heard).is_empty(), "the dialog selects, and does not start");
    let said = describe(cx, &scene.view);
    assert!(said.contains("  folder 1: notes,") && ticked(&said) == Some(1) && said.contains("  folder 2: alpha,"), "{said}");
    // The Thread opens in it after the review, with the agent that was chosen.
    the_page_has_been_read(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-folders-start");
    assert!(describe(cx, &scene.view).contains("  folder: notes ("), "{}", describe(cx, &scene.view));
    the_page_has_been_read(cx, &scene.view);
    click(cx, scene.handle, &scene.view, "welcome-review-open");
    assert_eq!(asked(&heard), [Heard::Started { folder: notes, agent: Some(Agent::Claude), told: plan::told_after_review(&[Agent::Claude], &[]), note: true }]);
    finish(&scene.home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn in_a_low_window_the_foot_of_the_page_is_in_sight_and_the_folders_scroll(cx: &mut TestAppContext) {
    let scene = first_run(cx, three(), "folders-low", LOW);
    click(cx, scene.handle, &scene.view, "welcome-next");
    let spots = spots(cx, scene.handle);
    for name in ["welcome-back", "welcome-folders-skip", "welcome-folders-start"] {
        let [_, y, _, h] = spots[name];
        assert!(y >= 0.0 && y + h <= LOW.1, "{name} is at {y} and {h} high in a window {} high", LOW.1);
    }
    finish(&scene.home);
}

/// Six folders of which the first is named and placed as a hostile person might: very long, with a family of emoji, a flag and a letter
/// with its accent in it, and a path that goes on and on.
#[cfg(unix)]
fn hostile() -> Vec<Folder> {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let name = format!("{}{family}e\u{301}\u{1F1EB}\u{1F1F7}", "very-long-".repeat(40));
    let shown = format!("~/work/{}{name}", "deeper/".repeat(60));
    let mut rows = vec![Folder { path: PathBuf::from(&shown), name, shown, agent: Some(Product::Claude), ago: "1h ago".to_string(), editor: None }];
    rows.extend(["beta", "gamma-api", "delta", "epsilon", "zeta"].map(|name| folder(name, Product::Codex, "yesterday")));
    rows
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_long_name_and_a_long_path_leave_the_page_whole_at_both_sizes(cx: &mut TestAppContext) {
    for size in [WIDE, LOW] {
        let rows = hostile();
        let whole_name = rows[0].name.clone();
        let scene = first_run(cx, rows, "folders-hostile", size);
        click(cx, scene.handle, &scene.view, "welcome-next");
        let spots = spots(cx, scene.handle);
        // The card's inside ends one margin from the card's edge: it is worked out from the card, for the spot of a button is its label's, which has a margin of the button at each side.
        let side = (size.0 + WIDTH.min(0.94 * size.0)) / 2.0 - controls::XL;
        let mut heights = Vec::new();
        let mut last_bottom = f32::MIN;
        for ix in 0..6 {
            let name = format!("welcome-folder-{ix}");
            let [row_x, row_y, row_w, row_h] = spots[&name];
            assert!(row_x + row_w <= side + 1.0, "{name} at {size:?} reaches {} and the card ends at {side}", row_x + row_w);
            assert!(row_y >= last_bottom - 0.5, "{name} at {size:?} begins at {row_y}, over the row before it, which ends at {last_bottom}");
            last_bottom = row_y + row_h;
            heights.push(row_h);
            // What a row says is cut by the row, so a long name does not push the age out of it or over it.
            let [text_x, _, text_w, _] = spots[&format!("welcome-folder-text-{ix}")];
            let [ago_x, _, ago_w, _] = spots[&format!("welcome-folder-ago-{ix}")];
            assert!(text_x + text_w <= ago_x + 0.5, "{name} at {size:?}: its words end at {} and its age begins at {ago_x}", text_x + text_w);
            assert!(ago_x >= row_x && ago_x + ago_w <= row_x + row_w + 0.5, "{name} at {size:?}: its age is at {ago_x} and {ago_w} wide, outside the row");
        }
        assert!(heights.iter().all(|height| (height - heights[0]).abs() < 0.5), "a long name does not make its row taller: {heights:?}");
        for name in ["welcome-folders-other", "welcome-back", "welcome-folders-skip", "welcome-folders-start"] {
            let [other_x, _, other_w, _] = spots[name];
            assert!(other_x + other_w <= side + 1.0, "{name} at {size:?} goes past the card");
        }
        // The page cuts what it draws, never what it says: a screen reader and a script have the whole name.
        let said = describe(cx, &scene.view);
        assert!(said.contains(&whole_name), "the whole name is said at {size:?}");
        finish(&scene.home);
    }
}

/// The page that follows Continue was English in a Russian window: its title and line, the row that opens the system's dialog, Skip and Start, and the age at the end of
/// each row (`just now`, `yesterday`, `1h ago`). With English the words are the old ones, and the description keeps its labels and its order in both.
#[cfg(unix)]
#[gpui_kit::test]
fn with_russian_the_page_of_folders_and_the_ages_of_its_rows_are_russian_and_with_english_they_are_the_old_words(cx: &mut TestAppContext) {
    let page = |cx: &mut TestAppContext, name: &str| {
        let scene = first_run(cx, three(), name, WIDE);
        click(cx, scene.handle, &scene.view, "welcome-next");
        let said = describe(cx, &scene.view);
        finish(&scene.home);
        said
    };
    let english = page(cx, "folders-words-en");
    for line in [
        "  footer: [Back] [Skip] [Continue]\n",
        "  line: Pick a folder to start in\n",
        "  folder 1: alpha, /work/alpha, Claude Code, 1h ago [ticked]\n",
        "  folder 2: beta, /work/beta, Codex, yesterday\n",
        "  other: [Choose another folder\u{2026}]\n",
    ] {
        assert!(english.contains(line), "{line:?} is not in\n{english}");
    }
    let said = {
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        page(cx, "folders-words-ru")
    };
    for line in [
        "  footer: [Назад] [Пропустить] [Продолжить]\n",
        "  line: Выберите папку, с которой начать\n",
        "  said: Папки, в которых работали ваши агенты, сначала новые.\n",
        "  first thread: Ваш первый Тред будет с Claude Code.\n",
        // The units of an age are Russian too now (`1ч`, and it read `1h` at first), written as the one place that spells a time writes them: no space after the number.
        "  folder 1: alpha, /work/alpha, Claude Code, 1ч назад [ticked]\n",
        "  folder 2: beta, /work/beta, Codex, вчера\n",
        "  other: [Выбрать другую папку\u{2026}]\n",
    ] {
        assert!(said.contains(line), "{line:?} is not in\n{said}");
    }
    assert!(said.contains("5д назад"), "the third row says its age in Russian: {said}");
    for old in ["Skip", "Start", "Back", "Continue", "Pick a folder", "Folders your agents", "Choose another", "Your first Thread", " ago", "yesterday"] {
        assert!(!said.contains(old), "{old:?} is still in {said}");
    }
    let labels = |said: &str| said.lines().map(|line| line.split(": ").next().unwrap_or_default().trim().split(' ').next().unwrap_or_default().to_string()).collect::<Vec<_>>();
    assert_eq!(labels(&said), labels(&english), "the same lines in the same order in both languages:\n{said}\n{english}");
}
