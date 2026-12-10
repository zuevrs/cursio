//! The rows Model, Effort and Mode in the page of one agent in Settings (`agent_page`, behind its hidden key; `agent_page::starts`): where they stand in the frame of how it starts,
//! what each says of where its value comes from, what a press writes (a word of the person's table for an agent's start; for Codex's keys its own file, through the one writer of
//! the settings sheet, with an Undo), the sentence under the rows, what an open Thread uses, and omp's door in place of rows. Each window has the files of the agents in a home of the
//! test's own: nothing of this computer's agents is read, written or run.

use super::agent_page::{pick, set_config, the_page, the_page_with};
use super::keyboard_page::touch;
use super::*;
use crate::chat::{Choose, Setting as ThreadOption};
use crate::config::StartWord;
use crate::vendors::VendorId;
use std::path::Path;

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

/// The line of the dump that begins with these words, without its indent.
fn line_of(seen: &str, start: &str) -> String {
    seen.lines().map(str::trim).find(|line| line.starts_with(start)).unwrap_or_default().to_string()
}

fn write_in(home: &Path, file: &str, text: &str) {
    let path = home.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read_in(home: &Path, file: &str) -> String {
    std::fs::read_to_string(home.join(file)).unwrap_or_default()
}

/// A press on a chip of a menu, and on the entry of its list that has this word.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, menu: &str, entry: &str) -> Drawn {
    touch(cx, handle, view, &format!("select-{menu}"));
    click(cx, handle, &format!("{menu}-{entry}"));
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_three_rows_stand_in_the_frame_of_how_it_starts_one_under_another(cx: &mut TestAppContext) {
    // Mended to the new fact: the line of the agent's settings file is behind the fold of the page (More), so the three rows are the first lines of the frame and no file line stands above them.
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-starts-where", &[]);
    let boxes = pick(cx, handle, "claude");
    let seen = said(cx, &view);
    let (frame, column) = (boxes.at("agent-page-frame-starts"), boxes.at("agent-page-column"));
    assert!(!boxes.has("agent-page-file"), "the settings file is in the fold: {:?}", names(&boxes));
    let mut above = frame.y;
    for row in ["model", "effort", "mode"] {
        let spot = boxes.at(&format!("agent-page-{row}-row"));
        assert!(spot.y >= above - 0.5 && spot.x >= frame.x - 0.5 && spot.right() <= frame.right() + 0.5, "{row}: {spot:?} under {above} in {frame:?}");
        assert!(boxes.has(&format!("select-agent-page-{row}")), "{row} has its menu: {:?}", names(&boxes));
        above = spot.bottom();
    }
    assert!(same(frame.w, column.w) && same(frame.x, column.x), "{frame:?} {column:?}");
    // Claude Code writes none of its own file: the one sentence says that a value is given to it when a Thread starts.
    assert!(boxes.has("agent-page-starts-note"), "{:?}", names(&boxes));
    let note = boxes.at("agent-page-starts-note");
    assert!(note.y >= above - 0.5, "the note stands under the rows: {note:?} under {above}, the frame {frame:?}");
    assert!(seen.contains("    start note: Claude Code gets it when a Thread starts; its files are not touched.\n"), "{seen}");
}

#[gpui_kit::test]
fn with_nothing_said_each_row_is_the_agents_own_default_and_with_a_file_that_says_it_the_row_says_from_where(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-starts-sources", &[]);
    pick(cx, handle, "claude");
    let seen = said(cx, &view);
    assert!(line_of(&seen, "start model:").starts_with("start model: Default | Claude Code\u{2019}s own default | table model | menu |"), "{seen}");
    assert!(line_of(&seen, "start mode:").starts_with("start mode: Default | Claude Code\u{2019}s own default | table mode | menu | Default, Ask, Accept edits, Plan"), "{seen}");
    // Its own file says a model and a mode: the rows say so, and the label is the place of the file as a person writes it.
    write_in(&home, ".claude/settings.json", "{\"model\": \"opus-x\", \"permissions\": {\"defaultMode\": \"plan\"}}\n");
    pick(cx, handle, "codex");
    pick(cx, handle, "claude");
    let seen = said(cx, &view);
    assert!(line_of(&seen, "start model:").starts_with("start model: opus-x | from ~/.claude/settings.json | table model | menu |"), "{seen}");
    assert!(line_of(&seen, "start mode:").starts_with("start mode: Plan | from ~/.claude/settings.json | table mode | menu |"), "{seen}");
}

#[gpui_kit::test]
fn a_press_on_a_row_that_is_not_one_of_codexs_four_keys_goes_to_the_table_and_writes_no_file_of_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-starts-table", &[]);
    let (picked, _listening) = listen(cx, &view);
    pick(cx, handle, "claude");
    choose(cx, handle, &view, "agent-page-mode", "accept-edits");
    assert_eq!(*picked.borrow(), [Pick::AgentStart("claude", StartWord::Mode, Some("acceptEdits".to_string()))]);
    let effort = pick_effort(cx, handle, &view);
    assert_eq!(picked.borrow().last(), Some(&Pick::AgentStart("claude", StartWord::Effort, Some(effort))));
    // The agent's own file was not made, and nothing was written to Cursio's own: a press is only heard from the window.
    assert!(!home.join(".claude/settings.json").exists(), "Claude Code's file is not touched");
    // Default takes the word out again, where the table has one.
    set_config(cx, handle, &view, Config::parse("[agent_start.claude]\nmode = \"acceptEdits\"\n").unwrap());
    drawn(cx, handle);
    assert!(line_of(&said(cx, &view), "start mode:").starts_with("start mode: Accept edits | saved in Cursio\u{2019}s settings | table mode"), "{}", said(cx, &view));
    choose(cx, handle, &view, "agent-page-mode", "default");
    assert_eq!(picked.borrow().last(), Some(&Pick::AgentStart("claude", StartWord::Mode, None)));
}

/// The first level that the effort menu of the page has after the agent's own default, taken from the menu.
fn pick_effort(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> String {
    let levels = VendorId::Claude.spec().terminal_picks.effort.as_ref().map_or(&[][..], |flag| flag.levels);
    let first = levels.first().expect("the card of Claude Code names its levels of effort");
    choose(cx, handle, view, "agent-page-effort", &first.to_lowercase());
    (*first).to_string()
}

#[gpui_kit::test]
fn the_models_are_those_the_agent_listed_and_a_word_of_the_table_that_it_does_not_list_stays_in_the_menu_lit(cx: &mut TestAppContext) {
    let config = Config::parse("[agent_start.gemini]\nmodel = \"old-one\"\n").unwrap();
    let (_guard, handle, view, _home) = the_page_with(cx, "agent-page-starts-models", &[], config);
    // What agents listed is kept by the process, and the window's lock gives it back as it found it when the test ends: the list is said inside the lock, never before it
    // (a window test that ends while this one waits for the lock gives the store back as it found it, and the list said before would be gone).
    crate::testkit::small_jobs::forget("gemini");
    crate::small_jobs::read("gemini", vec![("flash".to_string(), "Flash".to_string()), ("pro".to_string(), "Pro".to_string())]);
    pick(cx, handle, "gemini");
    let seen = said(cx, &view);
    assert!(line_of(&seen, "start model:").starts_with("start model: old-one | saved in Cursio\u{2019}s settings | table model | menu | Default, Flash, Pro, old-one"), "{seen}");
}

#[gpui_kit::test]
fn an_agent_that_listed_no_model_says_how_to_have_it_list_them(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-starts-no-models", &[]);
    crate::testkit::small_jobs::forget("pi");
    let boxes = pick(cx, handle, "pi");
    assert!(boxes.has("agent-page-model-hint"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_examples_of_the_two_fields_are_the_picked_agents_own_and_none_where_the_agent_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-examples", &[]);
    crate::testkit::small_jobs::forget("gemini");
    crate::testkit::small_jobs::forget("pi");
    crate::small_jobs::read("gemini", vec![("auto".to_string(), "Auto".to_string()), ("gemini-2.5-pro".to_string(), "Pro".to_string())]);
    // An agent that listed a model with a version has it for the example of the field, and the line of its own card is the example of the program: the page of Gemini CLI says nothing of Claude's or of Pi's.
    pick(cx, handle, "gemini");
    let line = crate::agent_page::examples::program_example(crate::vendors::VendorId::Gemini.spec()).unwrap_or("none");
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("    examples: model gemini-2.5-pro | program {line}\n")), "{seen}");
    // An agent that listed nothing has no model for an example (no id is made up), and its program is the one its card has, or none.
    pick(cx, handle, "pi");
    let line = crate::agent_page::examples::program_example(crate::vendors::VendorId::Pi.spec()).unwrap_or("none");
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("    examples: model none | program {line}\n")) && !seen.contains("gemini-2.5-pro"), "{seen}");
}

#[gpui_kit::test]
fn codex_has_two_menus_in_its_mode_and_writes_its_own_file_with_an_undo_and_nothing_else_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-starts-codex", &[]);
    let before = "# mine\nmodel = \"a-model\"\napproval_policy = \"never\"\nsandbox_mode = \"workspace-write\" # keep\n[projects.\"/x\"]\ntrust_level = \"trusted\"\n";
    write_in(&home, ".codex/config.toml", before);
    let boxes = pick(cx, handle, "codex");
    let seen = said(cx, &view);
    // Mode is two menus, Approval and Sandbox, and each says that its value is saved in the file; Effort is a key of the file too.
    for menu in ["agent-page-model", "agent-page-effort", "agent-page-approval", "agent-page-sandbox"] {
        assert!(boxes.has(&format!("select-{menu}")), "{menu}: {:?}", names(&boxes));
    }
    assert!(!boxes.has("select-agent-page-mode"), "Mode is the two menus and no third");
    assert!(line_of(&seen, "start approval:").starts_with("start approval: Never | saved in ~/.codex/config.toml | file approval | menu |"), "{seen}");
    assert!(line_of(&seen, "start sandbox:").starts_with("start sandbox: Project | saved in ~/.codex/config.toml | file sandbox | menu |"), "{seen}");
    assert!(line_of(&seen, "start model:").starts_with("start model: a-model | from ~/.codex/config.toml | table model | menu |"), "{seen}");
    assert!(line_of(&seen, "start effort:").starts_with("start effort: Default | Codex\u{2019}s own default | file effort | menu |"), "{seen}");
    assert!(seen.contains("    start note: A model you pick is given to Codex when a Thread starts, not saved in its file. A Thread that runs keeps what it began with.\n"), "{seen}");
    // A press on Approval writes that one key, keeps everything else of the file as it was written, and says so with an Undo.
    let after = choose(cx, handle, &view, "agent-page-approval", "on-request");
    let text = read_in(&home, ".codex/config.toml");
    assert_eq!(text, before.replace("approval_policy = \"never\"", "approval_policy = \"on-request\""), "one value changed, the rest as it was");
    assert!(after.has("agent-page-approval-done") && after.has("agent-page-approval-undo"), "{:?}", names(&after));
    assert!(line_of(&said(cx, &view), "start approval:").starts_with("start approval: On request | saved in ~/.codex/config.toml"), "{}", said(cx, &view));
    // Undo puts it back as it was spelled. The line that holds it stands under the rows of the page, which is now taller than the body: the Undo is below its foot, and a press on the
    // middle of a box that the body clips lands on nothing (a hitbox is cut to the body), so `touch` takes the page to the Undo first, as it does for the chip of a menu.
    touch(cx, handle, &view, "agent-page-approval-undo");
    assert_eq!(read_in(&home, ".codex/config.toml"), before, "the file is as it was before the press");
    let back = drawn(cx, handle);
    assert!(back.has("agent-page-approval-done") && !back.has("agent-page-approval-undo"), "the line says it was put back and has no second Undo: {:?}", names(&back));
    // Default takes the key out and leaves the comment of the line beside it.
    choose(cx, handle, &view, "agent-page-sandbox", "default");
    let text = read_in(&home, ".codex/config.toml");
    assert!(!text.contains("sandbox_mode") && text.contains("# keep") && text.contains("[projects.\"/x\"]"), "{text}");
}

#[gpui_kit::test]
fn a_file_that_cannot_be_written_is_left_as_it_is_and_the_row_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-starts-refused", &[]);
    // The file is whole when the page reads it and is not when the person presses (another program wrote it in between): the writer refuses, and says why.
    write_in(&home, ".codex/config.toml", "approval_policy = \"never\"\n");
    let boxes = pick(cx, handle, "codex");
    assert!(boxes.has("select-agent-page-approval"), "{:?}", names(&boxes));
    let broken = "approval_policy = [\n";
    write_in(&home, ".codex/config.toml", broken);
    let boxes = choose(cx, handle, &view, "agent-page-approval", "on-request");
    assert_eq!(read_in(&home, ".codex/config.toml"), broken, "a file that is not valid is not touched");
    assert!(boxes.has("agent-page-approval-refused") && !boxes.has("agent-page-approval-undo"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn a_file_that_is_not_valid_when_the_page_reads_it_is_shown_and_offers_no_menu_for_its_keys(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-starts-unreadable", &[]);
    let broken = "approval_policy = [\n";
    write_in(&home, ".codex/config.toml", broken);
    let boxes = pick(cx, handle, "codex");
    // Nothing is offered that could not be written, the file is as it was, and the rows that give a word to a start stay a menu.
    assert!(!boxes.has("select-agent-page-approval") && !boxes.has("select-agent-page-sandbox"), "{:?}", names(&boxes));
    assert!(boxes.has("agent-page-approval-value") && boxes.has("select-agent-page-model"), "{:?}", names(&boxes));
    assert_eq!(read_in(&home, ".codex/config.toml"), broken);
    assert!(line_of(&said(cx, &view), "start approval:").starts_with("start approval: Unknown | "), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_codex_with_no_folder_here_shows_its_values_and_offers_no_menu_for_the_keys_of_its_file(cx: &mut TestAppContext) {
    let (_guard, handle, _view, home) = the_page(cx, "agent-page-starts-no-folder", &[]);
    assert!(!home.join(".codex").exists());
    let boxes = pick(cx, handle, "codex");
    // The model and the effort stay a menu of what a start is given where the file cannot be written; the two keys of the file are only said.
    assert!(boxes.has("select-agent-page-model"), "{:?}", names(&boxes));
    assert!(!boxes.has("select-agent-page-approval") && !boxes.has("select-agent-page-sandbox") && !boxes.has("select-agent-page-effort"), "{:?}", names(&boxes));
    assert!(boxes.has("agent-page-approval-value") && boxes.has("agent-page-sandbox-value"), "{:?}", names(&boxes));
}

fn choose_of(value: &str, name: &str) -> Choose {
    Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() }
}

fn option(id: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> ThreadOption {
    ThreadOption {
        id: id.to_string(),
        name: id.to_string(),
        category: category.to_string(),
        current: current.to_string(),
        choices: choices.iter().map(|(value, name)| choose_of(value, name)).collect(),
        note: String::new(),
    }
}

#[gpui_kit::test]
fn opened_from_a_thread_the_rows_say_what_the_thread_uses_and_the_page_is_of_its_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-starts-thread", &[]);
    write_in(&home, ".codex/config.toml", "approval_policy = \"never\"\nsandbox_mode = \"read-only\"\nmodel_reasoning_effort = \"low\"\n");
    let options = vec![
        option("mode", "mode", "auto", &[("read-only", "Read Only"), ("auto", "Auto"), ("full-access", "Full Access")]),
        option("reasoning_effort", "thought_level", "high", &[("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra High")]),
    ];
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.agent_page_thread(Some((VendorId::Codex, options)), cx))).expect("the window is open");
    pick(cx, handle, "codex");
    let boxes = drawn(cx, handle);
    // The file's value stays what it says, and the Thread's is said beside it: once for Mode, whether it is one menu or two.
    assert!(line_of(&said(cx, &view), "start approval:").starts_with("start approval: Never | saved in ~/.codex/config.toml"), "{}", said(cx, &view));
    assert!(boxes.has("agent-page-mode-thread") && boxes.has("agent-page-effort-thread"), "{:?}", names(&boxes));
    assert!(!boxes.has("agent-page-model-thread"), "the model has no chip against it in a Thread");
}

#[gpui_kit::test]
fn the_agents_own_default_is_not_told_under_its_menu_and_two_menus_of_one_file_say_it_once(cx: &mut TestAppContext) {
    let (_guard, handle, _view, home) = the_page(cx, "agent-page-starts-told-once", &[]);
    // Nothing is said by the agent's file: every menu says `Default`, and no line says it again.
    let boxes = pick(cx, handle, "codex");
    for line in ["agent-page-model-says", "agent-page-effort-says", "agent-page-approval-says", "agent-page-sandbox-says"] {
        assert!(!boxes.has(line), "{line}: {:?}", names(&boxes));
    }
    // Both keys of Mode are in the one file: one line stands under the two menus, not one for each.
    write_in(&home, ".codex/config.toml", "approval_policy = \"never\"\nsandbox_mode = \"workspace-write\"\n");
    pick(cx, handle, "claude");
    let boxes = pick(cx, handle, "codex");
    assert!(boxes.has("agent-page-approval-says") && !boxes.has("agent-page-sandbox-says"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn what_an_open_thread_uses_is_said_only_where_it_is_other_than_what_the_menu_shows(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-starts-thread-same", &[]);
    let options = vec![option("reasoning_effort", "thought_level", "high", &[("low", "Low"), ("high", "High")])];
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.agent_page_thread(Some((VendorId::Codex, options)), cx))).expect("the window is open");
    // The file says High and the Thread uses High: the menu says it, and no line does.
    write_in(&home, ".codex/config.toml", "model_reasoning_effort = \"high\"\n");
    let boxes = pick(cx, handle, "codex");
    assert!(!boxes.has("agent-page-effort-thread"), "{:?}", names(&boxes));
    // The file says another word than the one the Thread keeps: the line is there.
    write_in(&home, ".codex/config.toml", "model_reasoning_effort = \"low\"\n");
    pick(cx, handle, "claude");
    let boxes = pick(cx, handle, "codex");
    assert!(boxes.has("agent-page-effort-thread"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn omp_has_no_rows_and_a_door_that_asks_the_window_for_its_own_sheet(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-starts-omp", &[]);
    let opened = Rc::new(RefCell::new(Vec::<(VendorId, String)>::new()));
    let heard = opened.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::OpenAgentSheet(vendor, line) = event {
                heard.borrow_mut().push((*vendor, line.clone()));
            }
        })
    });
    let boxes = pick(cx, handle, "omp");
    assert!(boxes.has("agent-page-omp-settings") && boxes.has("agent-page-omp-says"), "{:?}", names(&boxes));
    // No menu of the rows of how it starts (the menus of Cursio's own part, its tools and the account, are the frame's and stay).
    for row in ["model", "effort", "mode", "approval", "sandbox"] {
        assert!(!boxes.has(&format!("select-agent-page-{row}")), "{row} has no menu in omp's page: {:?}", names(&boxes));
    }
    assert!(said(cx, &view).contains("    start: none (omp has its own sheet)\n"));
    click(cx, handle, "agent-page-omp-settings");
    let opened = opened.borrow();
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert_eq!(opened[0].0, VendorId::Omp);
    // Where no Thread of omp is in front the window starts one with this line, whose own settings are the sheet.
    assert_eq!(crate::config::card_of_line(&opened[0].1), Some(VendorId::Omp), "{}", opened[0].1);
}

/// The number of characters that a model's name is cut at in a menu is the width of a chip of the row of small jobs. `agent_page::starts` says it as a number of its own, because the
/// module that holds the other (`small_jobs`) is the window's and a build with no window has no such path.
#[test]
fn the_cut_of_a_model_name_in_a_menu_is_the_width_of_a_chip_of_small_jobs() {
    assert_eq!(crate::agent_page::starts::MOST_NAME, crate::small_jobs::CHIP_CHARS);
}
