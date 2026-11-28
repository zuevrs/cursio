//! `@` and the earlier Threads of the project (`build58_at_past_thread`): the group under the files, the chip that a choice puts over the
//! field, the block that goes along under the words, and Backspace taking the chip back. The agents' folders are never read: the window
//! is given the sessions by hand (`set_threads_source`), and their files are written in a folder of this run's own.

use super::*;
use crate::chat_ui::thread_refs;
use crate::sessions::{Past, Product};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn session_file(dir: &Path, id: &str, lines: &[String]) -> PathBuf {
    let file = dir.join(format!("{id}.jsonl"));
    std::fs::write(&file, lines.join("\n")).unwrap();
    file
}

/// A line of a Claude Code session: what the person said is a string, what Claude said a list of parts.
fn claude_said(role: &str, text: &str) -> String {
    let content = if role == "user" { json!(text) } else { json!([{"type": "text", "text": text}]) };
    json!({"type": role, "message": {"role": role, "content": content}}).to_string()
}

/// A line of a Codex session.
fn codex_said(role: &str, text: &str) -> String {
    let kind = if role == "user" { "input_text" } else { "output_text" };
    json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": kind, "text": text}]}}).to_string()
}

fn past(product: Product, id: &str, title: &str, cwd: &Path, hours_ago: u64, file: Option<PathBuf>) -> Past {
    let at = crate::sessions::wall_now() - Duration::from_secs(hours_ago * 3600);
    Past { product, id: id.to_string(), title: title.to_string(), cwd: cwd.to_path_buf(), at, file, archived: false, named: false }
}

/// The sessions of a project that a window is given in place of what the agents keep: the one the pane is in (`s1` is what the window of
/// the test says it is in), two that are files, one that is only said to be there, and one of another project. Their files are kept in
/// `homes`, a folder of the agents' own and not the project's, where they would be among the files that an `@` offers.
fn earlier(dir: &Path, other: &Path, homes: &Path) -> Vec<Past> {
    let login = session_file(
        homes,
        "a1",
        &[claude_said("user", "Fix the login bug. It fails when the token is old."), claude_said("assistant", "The token was never renewed. I renew it now.")],
    );
    let tests = session_file(homes, "b1", &[codex_said("user", "Add tests for login"), codex_said("assistant", "Three tests are added.")]);
    let own = session_file(homes, "s1", &[claude_said("user", "What I am in now")]);
    let stray = session_file(homes, "x1", &[claude_said("user", "Another project's words")]);
    vec![
        past(Product::Claude, "s1", "What I am in now", dir, 0, Some(own)),
        past(Product::Claude, "a1", "Fix the login bug", dir, 2, Some(login)),
        past(Product::Cursor, "c1", "What Cursor Agent said it has", dir, 5, None),
        past(Product::Codex, "b1", "Add tests for login", dir, 30, Some(tests)),
        past(Product::Claude, "x1", "In the other project", other, 1, Some(stray)),
    ]
}

/// A window over a project of this run's own, given those sessions.
fn at_window(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, Vec::new());
    given_the_sessions(cx, &made.2, &made.3, name);
    made
}

fn given_the_sessions(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, name: &str) {
    let dir = a_project(name);
    let other = a_project(&format!("{name}-other"));
    let homes = crate::testkit::scratch::fresh(&format!("chat-{name}-homes"));
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let pasts = earlier(&dir, &other, &homes);
    view.update(cx, |view, _| view.set_threads_source(Arc::new(move |_| pasts.clone())));
}

/// What is in the field, as a hand has typed it: the whole text and the caret after it, and the offers made for it (`add_text` would put a
/// blank line between what was written and the new words, and the `@` would then be a word of its own; `set_value` is no typing and
/// makes no offer).
fn type_all(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, title: &str) {
    let at = offered(cx, view).iter().position(|row| row == title).unwrap_or_else(|| panic!("{title} is offered"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

fn block_of(cx: &mut TestAppContext, view: &Entity<ChatView>, at: usize) -> String {
    let path = cx.update(|cx| view.read(cx).files[at].path.clone());
    std::fs::read_to_string(path).unwrap()
}

#[gpui_kit::test]
fn an_at_lists_the_earlier_threads_of_the_project_under_the_files_newest_first_and_never_the_one_it_is_in(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-thread-list");
    type_all(cx, handle, &view, "see @");
    // The files first, as they were, with a row that says the Threads are there among the ways to name something (eight rows are shown, and
    // the Threads are behind the files); then the Threads of this project, the newest first: the one the pane is in (`s1`) is not among
    // them, and the one of another project is not either.
    assert_eq!(
        offered(cx, &view),
        ["@folder:", "@symbol:", "@url:", "@thread:", "README.md", "lib.rs", "Fix the login bug", "What Cursor Agent said it has", "Add tests for login"]
    );
    cx.update(|cx| {
        let rows = &view.read(cx).offering.as_ref().unwrap().rows;
        let notes: Vec<String> = rows.iter().skip(6).map(Offer::note).collect();
        assert_eq!(notes, ["Claude Code \u{b7} 2h ago", "Cursor Agent \u{b7} 5h ago", "Codex \u{b7} yesterday"]);
        assert!(rows.iter().skip(6).all(|row| row.section() == Some(chat_offer::Section::Threads)));
        assert!(rows.iter().take(6).all(|row| row.section().is_none()), "the files and the hints have no part of their own");
        assert!(chat_offer::Section::parted(rows), "the Threads have a head over them, for they are no files");
        // The list is as tall as the eight rows and the one head that are drawn: the field is told before the frame is.
        assert_eq!(view.read(cx).open_list_height(), Some(newroom::list_height(OFFERS_SHOWN, 1)));
    });
    // What is typed narrows them by their names, and the files with it.
    type_all(cx, handle, &view, "see @login");
    assert_eq!(offered(cx, &view), ["Fix the login bug", "Add tests for login"]);
    // What is for another kind of mention is not theirs.
    type_all(cx, handle, &view, "see @folder:sr");
    assert_eq!(offered(cx, &view), ["src/"]);
}

#[gpui_kit::test]
fn a_word_of_thread_colon_asks_for_the_threads_alone_and_the_row_that_says_so_is_only_where_there_are_some(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-thread-alone");
    // Only the Threads: no files, no hints; and what follows narrows them, by their names and then by their agents.
    type_all(cx, handle, &view, "see @thread:");
    assert_eq!(offered(cx, &view), ["Fix the login bug", "What Cursor Agent said it has", "Add tests for login"]);
    type_all(cx, handle, &view, "see @THREAD:cursor");
    assert_eq!(offered(cx, &view), ["What Cursor Agent said it has"]);
    type_all(cx, handle, &view, "see @thread:nothing of the kind");
    assert!(offered(cx, &view).is_empty(), "a word that fits no Thread offers nothing, and not the files");
    // The first letters of the word offer the row (and the Threads that have those letters in their names), and the row is chosen as the other
    // words that wait for their end are: it is put in the field, and the list that follows is the Threads alone.
    type_all(cx, handle, &view, "see @th");
    assert_eq!(offered(cx, &view), ["@thread:", "Fix the login bug"]);
    choose(cx, handle, &view, "@thread:");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "see @thread:"));
    assert_eq!(offered(cx, &view), ["Fix the login bug", "What Cursor Agent said it has", "Add tests for login"]);
}

#[gpui_kit::test]
fn a_project_with_no_earlier_threads_has_no_row_for_them_and_the_list_is_what_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = Some(a_project("at-thread-none")));
    view.update(cx, |view, _| view.set_threads_source(Arc::new(|_| Vec::new())));
    type_all(cx, handle, &view, "see @");
    assert_eq!(offered(cx, &view), ["@folder:", "@symbol:", "@url:", "README.md", "lib.rs"]);
    // The word that asks for them alone has none to list: it offers nothing, and not the files.
    type_all(cx, handle, &view, "see @thread:");
    assert!(offered(cx, &view).is_empty());
}

#[gpui_kit::test]
fn a_thread_that_is_chosen_is_a_chip_over_the_field_and_a_block_that_goes_along_under_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = at_window(cx, "at-thread-chip");
    cx.update(|cx| assert!(view.read(cx).tools.is_some(), "the window of a test has Cursio's tools by default"));
    type_all(cx, handle, &view, "continue what was done in @fix");
    choose(cx, handle, &view, "Fix the login bug");
    cx.update(|cx| {
        let view = view.read(cx);
        // No word of it stays in the field: the chip stands for it.
        assert_eq!(view.draft(cx), "continue what was done in ");
        assert_eq!(view.files.len(), 1);
        let pill = view.files[0].pill.clone().expect("a chip");
        assert_eq!((pill.kind, pill.label.as_str()), (context::Kind::Thread, "Thread: Fix the login bug"));
        let tip = pill.tip.expect("a chip of a Thread says what goes along");
        assert!(tip.starts_with("Fix the login bug \u{b7} Claude Code, ") && tip.ends_with("its first message, its last answer and the files it changed go along"), "{tip}");
        assert!(crate::os_paths::with_slashes(&view.files[0].path).contains("cursio-context/thread-"), "{}", view.files[0].path);
        assert!(view.mentions.reading.is_empty(), "nothing is waited for any more");
        assert!(notes(&terminal, cx).is_empty(), "nothing went wrong: {:?}", notes(&terminal, cx));
    });
    let block = block_of(cx, &view, 0);
    assert!(block.starts_with("A Thread from this project, for reference: Fix the login bug (Claude Code, "), "{block}");
    assert!(block.contains("1 turn)\n") && block.contains("The first message:\n> Fix the login bug. It fails when the token is old.\n"), "{block}");
    assert!(block.contains("The last answer:\n> The token was never renewed. I renew it now.\n") && block.contains("\nIts session id: a1\n"), "{block}");
    // The window has Cursio's tools, so the block says where to read more.
    assert!(block.trim_end().ends_with("You can read more with the tool thread_read."), "{block}");
    // The same Thread chosen again is the one chip.
    type_all(cx, handle, &view, "again @fix");
    choose(cx, handle, &view, "Fix the login bug");
    cx.update(|cx| assert_eq!(view.read(cx).files.len(), 1));
    // A message of the chip and a few words goes, and the field is empty after it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.update(|cx| assert!(view.read(cx).files.is_empty() && view.read(cx).draft(cx).trim().is_empty()));
}

#[gpui_kit::test]
fn a_thread_of_a_window_with_no_tools_does_not_name_a_tool_it_does_not_have(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) =
        super::with_test_chat_tools(crate::config::ChatTools::None, crate::config::ChatTools::None, || chat_window(cx, true, Vec::new()));
    given_the_sessions(cx, &terminal, &view, "at-thread-no-tools");
    cx.update(|cx| assert!(view.read(cx).tools.is_none()));
    type_all(cx, handle, &view, "@add");
    choose(cx, handle, &view, "Add tests for login");
    let block = block_of(cx, &view, 0);
    assert!(block.starts_with("A Thread from this project, for reference: Add tests for login (Codex, "), "{block}");
    assert!(block.contains("The last answer:\n> Three tests are added.\n"), "{block}");
    assert!(!block.contains("thread_read"), "no tool is named where there is none: {block}");
}

#[gpui_kit::test]
fn a_thread_that_only_its_name_is_known_of_goes_along_as_its_name_and_its_chip_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-thread-said");
    type_all(cx, handle, &view, "@cursor");
    assert_eq!(offered(cx, &view), ["What Cursor Agent said it has"], "the agent's own name for it is a way in");
    choose(cx, handle, &view, "What Cursor Agent said it has");
    cx.update(|cx| {
        let pill = view.read(cx).files[0].pill.clone().expect("a chip");
        assert_eq!(pill.label, "Thread: What Cursor Agent said it has");
        assert_eq!(
            pill.tip.as_deref(),
            Some("What Cursor Agent said it has \u{b7} Cursor Agent keeps this Thread where Cursio cannot read it: only its name goes along")
        );
    });
    let block = block_of(cx, &view, 0);
    assert!(block.contains("Cursor Agent keeps this Thread where Cursio cannot read it") && block.contains("Its session id: c1"), "{block}");
    assert!(!block.contains("thread_read"), "the tool would refuse it, so it is not named even where the tools are on: {block}");
}

#[gpui_kit::test]
fn a_thread_of_another_project_that_got_as_far_as_the_reading_is_refused_in_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = at_window(cx, "at-thread-refused");
    let stranger = thread_refs::Thread {
        product: Product::Cursor,
        id: "x2".to_string(),
        name: "Said of another project".to_string(),
        at: crate::sessions::wall_now(),
        cwd: PathBuf::from("/somewhere/else/entirely"),
        file: None,
    };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.read_context(context::Want::Thread(Box::new(stranger), true), cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(view.read(cx).files.is_empty(), "nothing goes along");
        let said = notes(&terminal, cx);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("@thread: Said of another project is a Thread of another project"), "{}", said[0]);
    });
}

#[gpui_kit::test]
fn backspace_at_the_start_of_the_field_takes_back_the_chip_of_a_thread_and_only_there(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-thread-backspace");
    type_all(cx, handle, &view, "@fix");
    choose(cx, handle, &view, "Fix the login bug");
    type_all(cx, handle, &view, "continue");
    let key = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.simulate_keystrokes(handle, "backspace");
        cx.run_until_parked();
    };
    let chips = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).files.iter().filter(|file| file.pill.as_ref().is_some_and(|pill| pill.kind == context::Kind::Thread)).count())
    };
    // At the end of what is written, Backspace is the field's own: it takes a letter and leaves the chip.
    key(cx);
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "continu");
    assert_eq!(chips(cx), 1);
    // At the very start it takes the chip back and leaves the words.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_cursor_position(Position::new(0, 0), window, cx)))
    })
    .unwrap();
    key(cx);
    assert_eq!(chips(cx), 0, "the chip is gone");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "continu", "and the words are not touched");
    // A file that is no Thread is not taken back by it.
    let own = a_project("at-thread-backspace-file").join("README.md");
    cx.update(|cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&own), cx)));
    key(cx);
    assert_eq!(cx.update(|cx| view.read(cx).files.len()), 1, "a file stays");
}

/// How wide the parts of the three rows of the Threads are when the pane is `width` points wide: for each row its name, the agent's word, when,
/// and the row.
fn thread_rows_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Vec<[f32; 4]> {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        (0..3)
            .map(|at| {
                let wide = |part: &str| {
                    let name = format!("offer-{at}{part}");
                    boxes.get(&name).map(|one| one.2).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", boxes.keys().filter(|key| key.starts_with("offer")).collect::<Vec<_>>()))
                };
                [wide("-name"), wide("-agent"), wide("-ago"), wide("")]
            })
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn at_a_narrow_pane_the_agents_word_of_a_thread_row_gives_way_before_the_threads_name_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-thread-narrow");
    type_all(cx, handle, &view, "see @thread:");
    assert_eq!(offered(cx, &view), ["Fix the login bug", "What Cursor Agent said it has", "Add tests for login"]);
    // Mended to the new fact (pack_composer_popups_like_cursor_1127): the list is a small popover 300 wide that is never wider than the card, so a pane of 410 and one of 360 give it the same width; the narrow
    // panes are the ones under it. Its row is 292 wide at the most, so the long name (row 1, 200 wide) leaves no room for the word of the agent even at 410: the short names are the rows that keep their word there,
    // and the long one is a row whose word has gone already (the last line of the test).
    let (wide, middle, narrow) = (thread_rows_at(cx, handle, 410.0), thread_rows_at(cx, handle, 300.0), thread_rows_at(cx, handle, 240.0));
    let (name, agent, ago, row) = (0, 1, 2, 3);
    for at in 0..3 {
        assert!(at == 1 || wide[at][agent] > 20.0, "at 410 points the word of the agent stands whole in the row {at} of a short name: {wide:?}");
        for (width, rows) in [(300.0, &middle), (240.0, &narrow)] {
            assert!((rows[at][ago] - wide[at][ago]).abs() <= 0.5, "when is the point of the row: it keeps its width at {width} (row {at}): {rows:?} against {wide:?}");
            assert!(rows[at][row] < wide[at][row] - 1.0, "the pane is narrower at {width}, and so is the row: {rows:?} against {wide:?}");
            // The name is as wide as it was at 410, up to where it is cut; and it is cut only when the word of the agent is gone.
            let cut = rows[at][name] < wide[at][name] - 0.5;
            assert!(rows[at][name] <= wide[at][name] + 0.5, "the name is never wider than its words: row {at} at {width}: {rows:?} against {wide:?}");
            assert!(!cut || rows[at][agent] <= 0.5, "the name of row {at} is cut at {width} while the word of the agent is still there: {rows:?} against {wide:?}");
        }
    }
    // A short name has all of its width at every width; the one that is long is the one that gives the word its reason to go.
    for rows in [&middle, &narrow] {
        assert!((rows[0][name] - wide[0][name]).abs() <= 0.5, "a short name keeps its box: {rows:?} against {wide:?}");
    }
    assert!(wide[1][agent] <= 0.5 && narrow[1][agent] <= 0.5, "the word of the agent of the long name is gone at 410 and stays gone at 240: {narrow:?} against {wide:?}");
}

/// Where the parts of the three rows of the Threads stand when the pane is `width` points wide: for each row how far when begins from the
/// end of the agent's word, and how far from the end of the name.
fn tail_gaps_at(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Vec<[f32; 2]> {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let part = |at: usize, part: &str| *boxes.get(&format!("offer-{at}{part}")).unwrap_or_else(|| panic!("offer-{at}{part} is drawn at {width}"));
        (0..3)
            .map(|at| {
                let (name, agent, ago) = (part(at, "-name"), part(at, "-agent"), part(at, "-ago"));
                [ago.0 - (agent.0 + agent.2), ago.0 - (name.0 + name.2)]
            })
            .collect()
    })
    .unwrap()
}

/// The two parts of a Thread's note stand against each other, as the one line `Claude Code · yesterday` that the note was: the row's gap is
/// not between them (the golden pictures of the wide list did not move), and where the word of the agent is gone the name and when have ONE
/// gap between them, the row's, and not that gap twice (a part with no width is still a part with a gap on each side of it).
#[gpui_kit::test]
fn the_two_parts_of_a_threads_note_stand_against_each_other_and_leave_one_gap_when_the_word_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-thread-tail");
    type_all(cx, handle, &view, "see @thread:");
    assert_eq!(offered(cx, &view), ["Fix the login bug", "What Cursor Agent said it has", "Add tests for login"]);
    let wide = tail_gaps_at(cx, handle, 410.0);
    for (at, [from_word, _]) in wide.iter().enumerate() {
        assert!(from_word.abs() <= 0.5, "at 410 points when begins where the word of the agent ends (its space is the word's): row {at}: {wide:?}");
    }
    let narrow = tail_gaps_at(cx, handle, 300.0);
    assert!(narrow[1][0].abs() <= 0.5, "the word of the long name is gone and has no width: when begins where it stands: {narrow:?}");
    assert!(
        (narrow[1][1] - crate::chat_ui::S3).abs() <= 1.0,
        "the name is cut and the word is gone: when is ONE gap of the row ({} points) from the name, not two: {narrow:?}",
        crate::chat_ui::S3
    );
}
