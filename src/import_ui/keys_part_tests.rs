//! The keys part of the dialog through the real input path: what the files of other terminals come to is told first, the one button writes into
//! `[keys]` only when it is pressed, a command that the person gave keys to is not touched, and a file that cannot be written says so and stays as
//! it was. The files are small ones that a test writes in a folder of its own, and so is the config: nothing of the person's is read or written.

use super::*;
use crate::config::Config;
use crate::import::keys_agent::AgentChoice;
use crate::import::{KeyFound, KeySource};
use crate::probe::lock_window;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// A tmux file of a person who moved the prefix: `c` is a key that Cursio gives New tab by itself once it has a prefix, `|` is one it does not,
/// and `source-file` is a command that Cursio has no counterpart for.
const TMUX: &str = "set -g prefix C-a\nbind c new-window\nbind | split-window -h\nbind r source-file ~/.tmux.conf\n";

/// A file of tmux in `folder`, and the place where it was found.
fn tmux_in(folder: &Path, text: &str) -> KeyFound {
    let path = folder.join("tmux.conf");
    std::fs::write(&path, text).expect("a file to read");
    KeyFound { source: KeySource::Tmux, path }
}

/// The dialog, told which files of keys there are, with a config of its own, and the window it is in.
fn open(cx: &mut TestAppContext, found: Vec<KeyFound>, config: &Path) -> (AnyWindowHandle, Entity<ImportView>) {
    let theme = Theme::new(Appearance::Dark);
    let config = config.to_path_buf();
    // The files are read on a thread of the dialog's own (as the look's are), and what it says wakes a task of the window from that thread.
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut view = ImportView::new(Vec::new(), theme, window, cx);
                view.keys.config_file = Some(config);
                view.read_keys(found, cx);
                view
            })
        })
        .expect("a window")
    })
}

/// Waits for the files to be read: they are read on a thread of their own, and what it says comes back to the window.
fn heard(cx: &mut TestAppContext, view: &Entity<ImportView>) {
    let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10));
    while std::time::Instant::now() < until {
        cx.run_until_parked();
        if !cx.update(|cx| view.read(cx).keys.reading) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the files were not read within ten seconds");
}

fn said(cx: &mut TestAppContext, view: &Entity<ImportView>) -> String {
    cx.update(|cx| view.read(cx).describe())
}

/// Draws the window twice, so that what it knows is where things are now.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Takes the body to where the control is in the middle of what is seen, so that a press on it lands on it and not on what is clipped.
fn bring_into_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ImportView>, name: &str) {
    frames(cx, handle);
    let (_, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let bounds = view.scroll.bounds();
            let middle = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
            let offset = view.scroll.offset();
            let most = f32::from(view.scroll.max_offset().y);
            let moved = (f32::from(offset.y) - (y - middle)).clamp(-most, 0.0);
            view.scroll.set_offset(gpui_kit::point(offset.x, gpui_kit::px(moved)));
            cx.notify();
        })
    })
    .expect("the window is open");
    frames(cx, handle);
}

/// A press and a let-go at the middle of the control that a script knows by `name`.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ImportView>, name: &str) {
    bring_into_view(cx, handle, view, name);
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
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
    })
    .expect("the window is open");
    heard(cx, view);
}

fn is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    frames(cx, handle);
    crate::probe::centre(name).is_some()
}

fn config_of(path: &Path) -> Config {
    let (config, trouble) = Config::load_from(path);
    assert_eq!(trouble, None, "the config that was written is read without a complaint");
    config
}

#[gpui_kit::test]
fn the_part_tells_what_each_key_comes_to_before_anything_is_written(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-tells");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    frames(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("keys: tmux ("), "{told}");
    assert!(told.contains("prefix: C-a -> ctrl-a"), "{told}");
    assert!(told.contains("key: C-a c -> new-tab [prefix c]"), "{told}");
    assert!(told.contains("key: C-a | -> split-right [prefix |]"), "{told}");
    assert!(told.contains("key-left: C-a r"), "a command that Cursio has no counterpart for is listed, with why: {told}");
    assert!(told.contains("keys-add: can be done (2)"), "{told}");
    assert!(is_drawn(cx, handle, "import-keys-add"), "the one button is there");
    assert!(!config.exists(), "reading wrote nothing");
}

#[gpui_kit::test]
fn the_button_writes_the_keys_and_the_prefix_they_follow_and_nothing_else(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-writes");
    let config = folder.join("config.toml");
    let before = "# a person's own words\ntheme = \"dark\"\n\n[keys]\nfind = [\"cmd-f\", \"ctrl-alt-q\"]\n";
    std::fs::write(&config, before).expect("a config");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    press(cx, handle, &view, "import-keys-add");
    let told = said(cx, &view);
    assert!(told.contains("keys-added: 2 keys, 1 rows ("), "{told}");
    assert!(told.contains("keys-backup:"), "the config as it was is kept beside it: {told}");
    let text = std::fs::read_to_string(&config).expect("the config");
    assert!(text.contains("# a person's own words"), "what a person wrote is kept as it was written: {text}");
    assert!(text.contains("theme = \"dark\""), "{text}");
    let read = config_of(&config);
    assert_eq!(read.keys.prefix.as_deref(), Some("ctrl-a"), "the prefix that the keys follow comes with them");
    assert_eq!(read.keys.rows.get("find").map(Vec::as_slice), Some(&["cmd-f".to_string(), "ctrl-alt-q".to_string()][..]), "a row that was there is as it was");
    let split = read.keys.rows.get("split-right").expect("a row for the command that got a key of its own");
    assert_eq!(split.last().map(String::as_str), Some("prefix |"), "{split:?}");
    assert!(split.iter().any(|word| word == "cmd-d"), "the keys the command had stay: {split:?}");
    assert!(!read.keys.rows.contains_key("new-tab"), "a key that comes with the prefix needs no row: {:?}", read.keys.rows);
    assert!(!is_drawn(cx, handle, "import-keys-add"), "the button is gone once the keys are added");
    assert!(said(cx, &view).contains("keys-add: not offered"));
}

#[gpui_kit::test]
fn a_command_the_person_gave_keys_to_keeps_them_and_the_row_says_so(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-theirs");
    let config = folder.join("config.toml");
    std::fs::write(&config, "[keys]\nsplit-right = [\"cmd-shift-x\"]\n").expect("a config");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    let told = said(cx, &view);
    assert!(told.contains("key: C-a | -> split-right [prefix |] (You chose keys for this command, and they stay)"), "{told}");
    assert!(told.contains("keys-add: can be done (1)"), "only the key that is not the person's is offered: {told}");
    press(cx, handle, &view, "import-keys-add");
    let read = config_of(&config);
    assert_eq!(read.keys.rows.get("split-right").map(Vec::as_slice), Some(&["cmd-shift-x".to_string()][..]), "the person's own row is not replaced");
    assert_eq!(read.keys.prefix.as_deref(), Some("ctrl-a"), "the prefix that New tab's key follows is written");
}

#[gpui_kit::test]
fn a_key_that_another_command_has_is_listed_with_the_command_and_not_given_again(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-taken");
    let config = folder.join("config.toml");
    let path = folder.join("kitty.conf");
    // Command-T is New tab's: Previous tab cannot have it as well.
    std::fs::write(&path, "map cmd+t previous_tab\n").expect("a file to read");
    let (handle, view) = open(cx, vec![KeyFound { source: KeySource::Kitty, path }], &config);
    heard(cx, &view);
    let told = said(cx, &view);
    assert!(told.contains("key: cmd+t -> previous-tab [cmd-t] ("), "{told}");
    assert!(told.contains("New tab"), "the row says whose the key is: {told}");
    assert!(told.contains("keys-add: not offered"), "{told}");
    assert!(!is_drawn(cx, handle, "import-keys-add"), "no button where nothing would be written");
    assert!(!config.exists(), "nothing was written");
}

#[gpui_kit::test]
fn a_file_that_is_gone_or_empty_says_so_and_offers_nothing(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-gone");
    let config = folder.join("config.toml");
    let gone = KeyFound { source: KeySource::Zellij, path: folder.join("vanished.kdl") };
    let empty = tmux_in(&folder, "");
    let (handle, view) = open(cx, vec![gone, empty], &config);
    heard(cx, &view);
    let told = said(cx, &view);
    assert!(told.contains("keys: zellij ("), "{told}");
    assert!(told.contains("problem:"), "a file that vanished says why: {told}");
    assert!(told.contains("keys: tmux ("), "{told}");
    assert!(told.contains("keys-add: not offered"), "{told}");
    assert!(!is_drawn(cx, handle, "import-keys-add"));
    assert!(!config.exists());
}

#[gpui_kit::test]
fn no_file_of_another_terminal_says_so(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-none");
    let (handle, view) = open(cx, Vec::new(), &folder.join("config.toml"));
    heard(cx, &view);
    let told = said(cx, &view);
    assert!(told.contains("keys: none found"), "{told}");
    assert!(!is_drawn(cx, handle, "import-keys-add"));
}

#[gpui_kit::test]
fn a_config_that_is_not_toml_is_not_written_over_and_the_dialog_says_why(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-broken");
    let config = folder.join("config.toml");
    let broken = "theme = \n[keys\nthis is not toml";
    std::fs::write(&config, broken).expect("a config");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    press(cx, handle, &view, "import-keys-add");
    let told = said(cx, &view);
    assert!(told.contains("keys-failed:"), "{told}");
    assert_eq!(std::fs::read_to_string(&config).expect("the config"), broken, "the file is as it was");
    assert!(!told.contains("keys-added:"), "{told}");
}

#[gpui_kit::test]
fn a_config_that_is_a_link_is_written_through_and_stays_a_link(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-link");
    let dotfiles = folder.join("dotfiles");
    std::fs::create_dir_all(&dotfiles).expect("a folder");
    let target = dotfiles.join("cursio.toml");
    std::fs::write(&target, "theme = \"dark\"\n").expect("a config");
    let config = folder.join("config.toml");
    std::os::unix::fs::symlink(&target, &config).expect("a link");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    press(cx, handle, &view, "import-keys-add");
    assert!(std::fs::symlink_metadata(&config).expect("the link").file_type().is_symlink(), "the config is still a link into the dotfiles");
    let read = config_of(&target);
    assert!(read.keys.rows.contains_key("split-right"), "the file that the link leads to has the keys: {:?}", read.keys.rows);
    assert_eq!(read.keys.prefix.as_deref(), Some("ctrl-a"));
}

#[gpui_kit::test]
fn two_dialogs_that_add_the_same_keys_leave_each_key_once(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-twice");
    let config = folder.join("config.toml");
    let found = tmux_in(&folder, TMUX);
    let (handle, view) = open(cx, vec![found.clone()], &config);
    heard(cx, &view);
    // The second dialog read the files while the config had none of them, so it too has a button.
    let (other_handle, other) = open(cx, vec![found], &config);
    heard(cx, &other);
    press(cx, handle, &view, "import-keys-add");
    let first = std::fs::read_to_string(&config).expect("the config");
    press(cx, other_handle, &other, "import-keys-add");
    let told = said(cx, &other);
    assert!(!told.contains("keys-failed:"), "{told}");
    let read = config_of(&config);
    let split = read.keys.rows.get("split-right").expect("a row");
    assert_eq!(split.iter().filter(|word| word.as_str() == "prefix |").count(), 1, "the key is not written twice: {split:?}");
    assert_eq!(std::fs::read_to_string(&config).expect("the config"), first, "the second press changed nothing");
}

#[gpui_kit::test]
fn a_folder_with_a_family_of_emoji_and_accents_in_its_name_is_shown_and_read(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-e\u{301}-\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}-\u{5E9}\u{5DC}\u{5D5}\u{5DD}");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    frames(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("key: C-a | -> split-right"), "{told}");
    assert!(!config.exists());
}

#[gpui_kit::test]
fn what_the_config_says_at_the_press_is_what_is_judged_and_not_what_it_said_when_the_files_were_read(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-changed");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    assert!(said(cx, &view).contains("key: C-a | -> split-right [prefix |]\n"), "{}", said(cx, &view));
    // While the dialog is open a hand (an agent, another window) gives Split right a key of its own.
    std::fs::write(&config, "[keys]\nsplit-right = [\"cmd-shift-x\"]\n").expect("a config");
    press(cx, handle, &view, "import-keys-add");
    let read = config_of(&config);
    assert_eq!(read.keys.rows.get("split-right").map(Vec::as_slice), Some(&["cmd-shift-x".to_string()][..]), "the row that was set meanwhile is not replaced");
    assert_eq!(read.keys.prefix.as_deref(), Some("ctrl-a"), "the key that needs the prefix still brings it");
    // And when what was to be added is there by the time of the press, nothing is written and the dialog says so.
    let folder = crate::import::tests_folder("keys-part-changed-all");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    std::fs::write(&config, "keymap_prefix = \"ctrl-a\"\n\n[keys]\nsplit-right = [\"cmd-d\", \"prefix |\"]\n").expect("a config");
    let before = std::fs::read_to_string(&config).expect("the config");
    press(cx, handle, &view, "import-keys-add");
    assert!(said(cx, &view).contains("keys-added: nothing to write"), "{}", said(cx, &view));
    assert_eq!(std::fs::read_to_string(&config).expect("the config"), before, "nothing was written");
}

// ---- the person's own agent finishes what the plan does not --------------------------------------------------------------------------

fn agents_of(titles: &[(&str, &str)]) -> Vec<AgentChoice> {
    titles.iter().map(|(title, command)| AgentChoice { title: title.to_string(), command: command.to_string() }).collect()
}

fn give_agents(cx: &mut TestAppContext, view: &Entity<ImportView>, agents: Vec<AgentChoice>) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_agents(agents, cx)));
}

/// What the dialog asked of the window, in words: nothing is started by a dialog, it only asks.
fn listen(cx: &mut TestAppContext, view: &Entity<ImportView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ImportEvent, _| {
            told.borrow_mut().push(match event {
                ImportEvent::Close => "close".to_string(),
                ImportEvent::Changed => "changed".to_string(),
                ImportEvent::AskAgent { command, brief } => format!("ask {command} [{} bytes]", brief.len()),
                ImportEvent::SetUpAgents => "set up agents".to_string(),
            });
        })
    });
    (heard, listening)
}

#[gpui_kit::test]
fn the_button_for_the_agent_opens_a_choice_and_nothing_starts_until_one_is_chosen(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-agent-choice");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    give_agents(cx, &view, agents_of(&[("Claude Code", "claude"), ("Codex", "codex")]));
    heard(cx, &view);
    let (asked, _listening) = listen(cx, &view);
    let told = said(cx, &view);
    assert!(told.contains("keys-agent: Claude Code, Codex\n"), "{told}");
    assert!(!told.contains("keys-agent-choice: open"), "{told}");
    assert!(is_drawn(cx, handle, "import-keys-agent"));
    assert!(!is_drawn(cx, handle, "import-keys-agent-0"), "the choice is not there before the button is pressed");
    press(cx, handle, &view, "import-keys-agent");
    assert!(said(cx, &view).contains("keys-agent-choice: open"), "{}", said(cx, &view));
    for name in ["import-keys-agent-0", "import-keys-agent-1", "import-keys-brief"] {
        assert!(is_drawn(cx, handle, name), "{name} is drawn");
    }
    // The same button puts it away again, and nothing was asked of the window, nor was anything written.
    press(cx, handle, &view, "import-keys-agent");
    assert!(!said(cx, &view).contains("keys-agent-choice: open"), "{}", said(cx, &view));
    assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
    assert!(!config.exists());
}

#[gpui_kit::test]
fn choosing_an_agent_asks_the_window_to_start_it_with_the_text_that_was_shown(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-agent-asks");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    give_agents(cx, &view, agents_of(&[("Claude Code", "claude"), ("Codex", "codex")]));
    heard(cx, &view);
    let (asked, _listening) = listen(cx, &view);
    press(cx, handle, &view, "import-keys-agent");
    let shown = cx.update(|cx| view.read(cx).agent_brief()).expect("a text for the agent");
    for words in [config.to_string_lossy().as_ref(), "C-a c", "prefix c", "new-tab", "C-a r", "source-file", "[keys]", "Show me the whole file"] {
        assert!(shown.contains(words), "the text that the agent is given has {words:?}: {shown}");
    }
    press(cx, handle, &view, "import-keys-agent-1");
    assert_eq!(asked.borrow().as_slice(), [format!("ask codex [{} bytes]", shown.len())], "the second agent, with the text that was shown");
    assert!(!said(cx, &view).contains("keys-agent-choice: open"), "the choice is put away once an agent is chosen");
    assert!(!config.exists(), "the dialog writes nothing: what the agent writes it writes itself, in its pane, after you have read it");
}

#[gpui_kit::test]
fn with_no_agent_installed_the_button_says_so_and_points_at_where_one_is_set_up_and_nothing_starts(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-agent-none");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, TMUX)], &config);
    heard(cx, &view);
    let (asked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("keys-agent: no agent is installed"), "{}", said(cx, &view));
    assert!(!is_drawn(cx, handle, "import-keys-setup"));
    press(cx, handle, &view, "import-keys-agent");
    assert!(is_drawn(cx, handle, "import-keys-setup"), "the way to the card that installs agents is there");
    assert!(!is_drawn(cx, handle, "import-keys-agent-0"));
    assert!(asked.borrow().is_empty(), "pressing the button started nothing: {:?}", asked.borrow());
    press(cx, handle, &view, "import-keys-setup");
    assert_eq!(asked.borrow().as_slice(), ["set up agents"]);
    assert!(!config.exists());
}

#[gpui_kit::test]
fn a_file_with_no_keys_has_nothing_to_hand_over_and_so_no_button_for_an_agent(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-agent-empty");
    let config = folder.join("config.toml");
    let (handle, view) = open(cx, vec![tmux_in(&folder, "# nothing here\n")], &config);
    give_agents(cx, &view, agents_of(&[("Claude Code", "claude")]));
    heard(cx, &view);
    assert!(!is_drawn(cx, handle, "import-keys-agent"));
    assert!(!said(cx, &view).contains("keys-agent:"), "{}", said(cx, &view));
    // Asking anyway (a key press that reaches `ask_agent`) starts nothing.
    let (asked, _listening) = listen(cx, &view);
    cx.update(|cx| view.update(cx, |view, cx| view.ask_agent(0, cx)));
    assert!(asked.borrow().is_empty());
}

#[gpui_kit::test]
fn the_text_for_the_agent_keeps_each_key_of_the_file_and_cuts_a_file_of_hundreds_to_what_a_line_can_hold(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let folder = crate::import::tests_folder("keys-part-agent-big");
    let config = folder.join("config.toml");
    // Distinct keys, so that none of them is a later word for one before it: 3 kinds of modifier times 44 keys.
    let mut text = String::from("set -g prefix C-a\n");
    for modifier in ["", "C-", "M-"] {
        for key in "abcdefghijklmnopqrstuvwxyz0123456789,./;'[]-=".chars() {
            text.push_str(&format!("bind {modifier}{key} new-window # \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\n"));
        }
    }
    let (_handle, view) = open(cx, vec![tmux_in(&folder, &text)], &config);
    give_agents(cx, &view, agents_of(&[("Claude Code", "claude")]));
    heard(cx, &view);
    let brief = cx.update(|cx| view.read(cx).agent_brief()).expect("a text for the agent");
    assert!(brief.len() < 64 * 1024, "the text is not a megabyte: {} bytes", brief.len());
    assert!(brief.contains("more keys are in the files above and are not listed here"), "what was cut is said");
}
