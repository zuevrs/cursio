//! The settings sheet of the agents other than omp over a Thread (`chat_ui::agent_sheet`): what it says when the agent's file is there,
//! when it is not and when it cannot be read; how it sits in a wide window and in a narrow one, in Dark and in Light; its two buttons for
//! the files; and its foot. The files are a throwaway home's (`agent_sheet::test_home`): no test reads the home of the person who runs it,
//! and no agent runs.

use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use serde_json::json;

/// A Thread of the agent `who`, working in the project folder of `home`. The sheet is opened by hand (`open`): the doors are tested in
/// `agent_sheet_doors` and in `workspace::agent_door_tests`.
pub(super) fn thread_of(cx: &mut TestAppContext, who: &str, home: &TestHome) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let project = home.project();
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(project.clone());
            terminal.hears(&[Event::Hello { who: who.into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some("s-agent".into()) }], cx);
        });
    })
    .unwrap();
    (guard, handle, terminal, view)
}

/// The sheet is opened over the Thread and drawn. The doors no longer open it (they ask for the agent's page in Settings), so this asks for it itself.
pub(super) fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_agent_sheet(window, cx));
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    // The sheet fades in and rises a few points over `controls::FADE_SHEET` of the motion clock, and each read of a box is a new frame: a test
    // that compares two boxes read a frame apart meets them a fraction of a point apart while the clock is inside that moment, and under load
    // the frames are far enough apart for it to be more than the test allows. The first frame began the arrival; the clock runs past it
    // (`widgets::arrive` is settled the same way in `settings_window`) and every later frame is the sheet at rest.
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
}

/// What the sheet says of itself (`ChatView::agent_sheet_report`); the test fails when the sheet is shut.
pub(super) fn said(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).agent_sheet_report(cx).expect("the sheet is open")).unwrap()
}

pub(super) fn is_open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, _, cx| view.read(cx).agent_sheet_report(cx).is_some()).unwrap()
}

/// The window is this wide and this high, and drawn again.
pub(super) fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The last drawn box `(x, y, width, height)` of a control, in points.
pub(super) fn boxed(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32, f32, f32) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn in:\n{}", crate::probe::all()));
        (x, y, w, h)
    })
    .unwrap()
}

/// The names that the sheet drew, in the order of the probe's table.
pub(super) fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::all().lines().filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string())).filter(|name| name.starts_with("agent-")).collect()
    })
    .unwrap()
}

/// What `open` was asked to do with a path of this test's home, a line each, as `files::opened` keeps them (a list of the whole run: a
/// test's home has a name of its own, and only its lines are these).
pub(super) fn asked_of_the_mac(home: &TestHome) -> Vec<String> {
    let home = home.home().to_string_lossy().into_owned();
    crate::files::opened().into_iter().filter(|line| line.contains(&home)).collect()
}

/// A home with Codex's file, its servers and a rule file in the project, as a person who has used Codex has.
fn a_home_of_codex(name: &str) -> TestHome {
    let home = TestHome::new(name);
    home.write(
        ".codex/config.toml",
        "# the model\nmodel = \"gpt-5\"\nmodel_reasoning_effort = \"high\"\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\n\n[sandbox_workspace_write]\nnetwork_access = true\n\n[mcp_servers.cursio]\ncommand = \"/opt/cursio\"\nargs = [\"mcp\"]\n\n[mcp_servers.files]\ncommand = \"npx\"\nargs = [\"-y\", \"@modelcontextprotocol/server-filesystem\"]\n",
    );
    home.write("project/AGENTS.md", "Use tabs.\nRun the tests.\n");
    home
}

// ---- the file is there ----------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_codex_thread_has_a_sheet_that_says_what_its_file_sets_and_the_servers_and_the_rules(cx: &mut TestAppContext) {
    let home = a_home_of_codex("sheet-found");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 700.0);
    assert!(!is_open(cx, handle, &view), "the sheet is shut until a door opens it");

    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.starts_with("agent sheet Codex: file ~/.codex/config.toml found "), "the file, as a person writes its place:\n{report}");
    assert!(report.contains(" lines | settings ["), "{report}");
    for says in ["approval=On request", "sandbox=Project", "network=On", "effort=High", "model=gpt-5"] {
        assert!(report.contains(says), "the sheet says {says}:\n{report}");
    }
    assert!(report.contains("servers [cursio:cursio, files:npx @modelcontextprotocol/server-filesystem]"), "the servers, each by what it starts:\n{report}");
    assert!(report.contains("rules [AGENTS.md (2 lines)]"), "the rule file of the project, and not the ones that are not there:\n{report}");
    // MENDED to the new fact (Codex's settings are written from the window): the page of Codex writes its keys, so its foot says that a change is
    // saved and that a Thread that runs keeps what it began with. The six that only read keep the old foot (`agent_sheet_never`).
    assert!(
        report.ends_with("foot: Changes here are saved in the file. A Thread that is running keeps what it began with; the next Thread has them."),
        "{report}"
    );

    // The page: the file with its two buttons, the keys, the servers (Cursio's own marked), the rules, and the foot.
    let drawn_names = names(cx, handle);
    for name in [
        "agent-sheet",
        "agent-title",
        "agent-close",
        "agent-head-file",
        "agent-file",
        "agent-open-file",
        "agent-open-folder",
        "agent-head-settings",
        "agent-row-approval",
        // The keys that Codex's page writes are controls, one for each (`agent_sheet_codex`); the one it only shows is a line of text.
        "agent-sheet-codex-approval",
        "agent-sheet-codex-network",
        "agent-value-model",
        "agent-head-servers",
        "agent-server-cursio",
        "agent-server-files",
        "agent-head-rules",
        "agent-rule-0",
        "agent-foot",
    ] {
        assert!(drawn_names.iter().any(|drawn| drawn == name), "{name} is drawn: {drawn_names:?}");
    }
    for name in ["agent-no-rules", "agent-no-servers", "agent-unreadable"] {
        assert!(!drawn_names.iter().any(|drawn| drawn == name), "{name} has nothing to say here: {drawn_names:?}");
    }
    // MENDED to the new fact (Codex's page writes): the page that writes has ONE line under its rows that names the keys it has no control for and the
    // file does not have, with a button to the file (`agent_sheet_codex_keys`); `agent-unset` was the line of an agent that only reads, and was not here.
    for name in ["agent-unset", "agent-sheet-codex-file"] {
        assert!(drawn_names.iter().any(|drawn| drawn == name), "{name} is the line to the file: {drawn_names:?}");
    }
    assert!(report.contains("keys line: Not in the file: Reasoning summary, Verbosity. Codex uses its own default for each. | foot:"), "{report}");
}

// MENDED to the new fact (Codex's page writes): this was said of Codex, and Codex's page now offers a control for each key that it writes, set in the file or not
// (`agent_sheet_codex`), so it is said of an agent that only reads: Claude Code.
#[gpui_kit::test]
fn a_key_that_the_file_does_not_set_is_not_a_row_and_is_named_in_one_quiet_line(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-unset");
    home.write(".claude/settings.json", "{\"model\": \"opus\"}");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude Code", &home);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.contains("model=opus") && report.contains("mode=Not set") && report.contains("think=Not set"), "{report}");
    let drawn_names = names(cx, handle);
    assert!(drawn_names.iter().any(|name| name == "agent-row-model"), "{drawn_names:?}");
    assert!(!drawn_names.iter().any(|name| name == "agent-row-mode" || name == "agent-row-think"), "a key that is not set is no row: {drawn_names:?}");
    assert!(drawn_names.iter().any(|name| name == "agent-unset"), "and one line names them: {drawn_names:?}");
    // Claude Code has no servers in this home: the part says so, and the rules part says what it would read.
    assert!(drawn_names.iter().any(|name| name == "agent-no-servers") && drawn_names.iter().any(|name| name == "agent-no-rules"), "{drawn_names:?}");
}

// ---- no file, a file that cannot be read ----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn with_no_file_the_sheet_says_so_calmly_and_its_button_for_the_file_does_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-missing");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude Code", &home);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);

    let report = said(cx, handle, &view);
    assert!(report.starts_with("agent sheet Claude Code: file ~/.claude/settings.json missing | settings ["), "no file is not an error:\n{report}");
    let drawn_names = names(cx, handle);
    assert!(drawn_names.iter().any(|name| name == "agent-open-file") && drawn_names.iter().any(|name| name == "agent-open-folder"), "the buttons are there: {drawn_names:?}");
    assert!(!drawn_names.iter().any(|name| name == "agent-head-settings" || name == "agent-row-mode"), "there is nothing that a new Thread starts with: {drawn_names:?}");

    // Nothing is there to open, and the folder of Claude Code is not either: the buttons are put by, and a press is not a thing that happens.
    click(cx, handle, "agent-open-file");
    click(cx, handle, "agent-open-folder");
    assert!(is_open(cx, handle, &view), "a press on a button that is put by leaves the sheet where it is");
    assert_eq!(asked_of_the_mac(&home), Vec::<String>::new(), "the Mac was asked to open nothing");
}

#[gpui_kit::test]
fn a_file_that_is_not_valid_says_its_line_in_red_and_is_still_opened_to_be_mended(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-invalid");
    let broken = home.write(".claude/settings.json", "{\n  \"permissions\": {\n    \"defaultMode\": \"plan\"\n  }\n  \"model\": \"opus\"\n}\n");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude Code", &home);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);

    let report = said(cx, handle, &view);
    assert!(report.contains("file ~/.claude/settings.json unreadable: Not valid JSON at line 5."), "the line, and not a word of the file:\n{report}");
    assert!(report.contains("settings []"), "nothing is said of what the file would set:\n{report}");
    let drawn_names = names(cx, handle);
    assert!(drawn_names.iter().any(|name| name == "agent-unreadable"), "the page says that it does not show them: {drawn_names:?}");
    assert!(!drawn_names.iter().any(|name| name.starts_with("agent-row-")), "{drawn_names:?}");

    // The line that says it is drawn in the red that errors have, and no other state of the file is.
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let facts = crate::agent_sheet::Facts::read(crate::vendors::VendorId::Claude, &home.project()).unwrap();
        let state = &facts.file.as_ref().unwrap().state;
        let (words, ink) = crate::chat_ui::agent_sheet::state_words(state, "Claude Code", &theme);
        assert_eq!((words.as_str(), ink), ("Not valid JSON at line 5.", theme.danger));
        for quiet in [crate::agent_sheet::FileState::Missing, crate::agent_sheet::FileState::Found { bytes: 10, lines: 2 }] {
            assert_eq!(crate::chat_ui::agent_sheet::state_words(&quiet, "Claude Code", &theme).1, theme.text_dim, "{quiet:?} is in the quiet ink");
        }
        assert_ne!(theme.danger, theme.text_dim, "and the red is not the quiet ink");
    }

    // A file that is not valid is the one to mend, so the button for it works: the Mac opens it in the editor it has for text, and the
    // sheet goes (it says what a file said when it was opened, so it is opened again to read the file as it is after the mend).
    click(cx, handle, "agent-open-file");
    assert_eq!(asked_of_the_mac(&home), [format!("-t {}", broken.display())], "the file was asked for, in the editor for text");
    assert!(!is_open(cx, handle, &view), "and the sheet is put away");
}

// ---- the buttons for the files, the ways out ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_buttons_open_the_file_in_the_editor_and_the_folder_in_the_finder_and_esc_the_close_button_and_the_scrim_put_the_sheet_away(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let home = a_home_of_codex("sheet-buttons");
    let file = home.path(".codex/config.toml");
    let folder = home.path(".codex").to_string_lossy().into_owned();
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);

    // The folder is shown in the Finder, and the sheet stays: it is a thing that happens outside the window.
    click(cx, handle, "agent-open-folder");
    assert_eq!(asked_of_the_mac(&home), std::slice::from_ref(&folder), "the folder was opened");
    assert!(is_open(cx, handle, &view), "the sheet stays while the Finder shows the folder");

    // The file is opened in the editor that the Mac has for text, as the settings' own `Open config file` does, and the sheet goes: it is
    // opened again after the edit, and reads the file as it then is. (The viewer of the window is for the files of the project: the
    // agent's file is in the person's home, outside it.)
    click(cx, handle, "agent-open-file");
    assert_eq!(asked_of_the_mac(&home), [folder, format!("-t {}", file.display())], "then the file, in the editor for text");
    assert!(!is_open(cx, handle, &view));

    // Esc, the close button and a press on the scrim each put the sheet away.
    open(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!is_open(cx, handle, &view), "Esc puts it away");
    cx.update_window(handle, |_, window, cx| assert!(view.read(cx).focus.is_focused(window), "the keyboard is in the field again")).unwrap();

    open(cx, handle, &view);
    click(cx, handle, "agent-close");
    assert!(!is_open(cx, handle, &view), "the close button puts it away");

    open(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(6.0), px(6.0));
        let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!is_open(cx, handle, &view), "a press on the scrim, outside the card, puts it away");
}

#[gpui_kit::test]
fn dsh_has_no_settings_file_and_its_sheet_offers_its_folder_only(cx: &mut TestAppContext) {
    let home = TestHome::new("sheet-dsh");
    std::fs::create_dir_all(home.path(".dsh")).unwrap();
    let (_guard, handle, _terminal, view) = thread_of(cx, "dsh", &home);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.starts_with("agent sheet dsh: file none | settings [] | servers [] | rules []"), "{report}");
    let drawn_names = names(cx, handle);
    assert!(drawn_names.iter().any(|name| name == "agent-open-folder"), "{drawn_names:?}");
    assert!(!drawn_names.iter().any(|name| name == "agent-open-file"), "no button for a file that there is none of: {drawn_names:?}");
    assert!(!drawn_names.iter().any(|name| name == "agent-head-servers"), "dsh has no servers to list: {drawn_names:?}");
    // The folder is there, so the button is: a press shows it in the Finder.
    click(cx, handle, "agent-open-folder");
    assert_eq!(asked_of_the_mac(&home), [home.path(".dsh").to_string_lossy().into_owned()]);
}

// ---- Dark and Light, a wide window and a narrow one -----------------------------------------------------------------------------------

/// The controls of the sheet that are not pressed with the pointer, or are pressed by the box round them: each with the reason. They are
/// lines to read; the two buttons, the close button and the sheet's scroll are the sheet's controls, and each is 24 points each way or more.
/// A name that ends in `*` stands for all that begin so. Every row is the box of a line that is under 24 points in some state of the sheet
/// (`every_control_of_the_sheet_in_every_state_is_24_points_or_is_a_line_to_read` fails for one that is not).
const NOT_PRESSED: &[(&str, &str)] = &[
    ("agent-head-*", "the label over a part of the page: words to read"),
    ("agent-no-*", "what a part has none of: a quiet line of the page's words"),
    ("agent-unset", "the keys that the file does not set: a quiet line of the page's words"),
    ("agent-unreadable", "that the file cannot be read: a quiet line of the page's words"),
    ("agent-servers-note", "a server that was not read: a quiet line of the page's words"),
    ("agent-file-state", "what is known of the file: text to read"),
    ("agent-file-note", "a line under the file's state: text to read"),
    ("agent-value-*", "what the file says of a key, inside its row (agent-row-*), which is the box of the line"),
];

#[gpui_kit::test]
fn the_sheet_sits_inside_the_window_in_dark_and_light_at_990_and_520(cx: &mut TestAppContext) {
    let home = a_home_of_codex("sheet-sizes");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    for (appearance, light) in [(Appearance::Dark, false), (Appearance::Light, true)] {
        for width in [990.0_f32, 520.0] {
            let state = format!("{} at {width}", if light { "Light" } else { "Dark" });
            resize(cx, handle, width, 700.0);
            cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx))).unwrap();
            if is_open(cx, handle, &view) {
                cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
            }
            open(cx, handle, &view);
            let (sx, sy, sw, sh) = boxed(cx, handle, "agent-sheet");
            assert!(sx.abs() < 1.0 && sy.abs() < 1.0 && (sw - width).abs() < 1.0 && sh > 600.0, "{state}: the layer covers the window: {sx} {sy} {sw} {sh}");
            // The card: at most 600 wide and centred; with 16 points clear of the window's edge when the window is narrow.
            let (fx, fy, fw, fh) = boxed(cx, handle, "agent-foot");
            let (card_x, card_w) = (fx, fw);
            assert!((280.0..=600.5).contains(&card_w), "{state}: the card is 600 wide at most: {card_w}");
            assert!((card_x + card_w / 2.0 - width / 2.0).abs() < 1.5, "{state}: and in the middle of the window: {card_x} {card_w}");
            assert!(card_x >= 15.0 && card_x + card_w <= width - 15.0, "{state}: and clear of the edges: {card_x} {card_w}");
            assert!(fy + fh <= 700.0 - 15.0, "{state}: the foot is inside the window: {fy} {fh}");
            // What the page has is inside the card, to its right edge. The buttons are in the first screenful; the rows below them are in
            // the page's scroll, and a row far down is not in the window until the page is scrolled to it.
            for name in ["agent-open-file", "agent-open-folder", "agent-close", "agent-row-approval", "agent-server-cursio", "agent-rule-0"] {
                let (x, y, w, h) = boxed(cx, handle, name);
                assert!(x >= card_x - 0.5 && x + w <= card_x + card_w + 0.5, "{state}: {name} is inside the card: {x} {w} (card {card_x} {card_w})");
                if ["agent-open-file", "agent-open-folder", "agent-close"].contains(&name) {
                    assert!(y >= 0.0 && y + h <= 700.0, "{state}: {name} is inside the window: {y} {h}");
                }
            }
        }
    }
}

/// What a state of the sheet is: the agent, and the files of its home (a path from the home, and what is in it).
struct State {
    name: &'static str,
    who: &'static str,
    files: Vec<(&'static str, String)>,
}

/// The home is made as the state says: what an earlier state laid there is taken away first.
fn lay(home: &TestHome, files: &[(&str, String)]) {
    for entry in std::fs::read_dir(home.home()).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            std::fs::remove_dir_all(&path).unwrap();
        } else {
            std::fs::remove_file(&path).unwrap();
        }
    }
    std::fs::create_dir_all(home.project()).unwrap();
    for (rel, text) in files {
        home.write(rel, text);
    }
}

#[gpui_kit::test]
fn every_control_of_the_sheet_in_every_state_is_24_points_or_is_a_line_to_read(cx: &mut TestAppContext) {
    let codex = a_home_of_codex("sheet-hit");
    let states = vec![
        State {
            name: "a file that sets everything",
            who: "Codex",
            files: vec![
                (".codex/config.toml", "model = \"gpt-5\"\napproval_policy = \"never\"\nsandbox_mode = \"read-only\"\nmodel_reasoning_effort = \"low\"\n[sandbox_workspace_write]\nnetwork_access = false\n[mcp_servers.cursio]\ncommand = \"/opt/cursio\"\n".into()),
                ("project/AGENTS.md", "x\n".into()),
            ],
        },
        State { name: "a file that sets one key", who: "Codex", files: vec![(".codex/config.toml", "model = \"gpt-5\"\n".into())] },
        State { name: "no file", who: "Claude Code", files: Vec::new() },
        State { name: "a file that is not valid", who: "Claude Code", files: vec![(".claude/settings.json", "{\n \"model\": \"opus\"\n \"env\": {}\n}\n".into())] },
        State {
            name: "an environment, servers that are not valid and a rule that is skipped",
            who: "Claude Code",
            files: vec![
                (".claude/settings.json", "{ \"model\": \"opus\", \"env\": { \"A\": \"1\", \"B\": \"2\" }, \"permissions\": { \"allow\": [\"Bash(ls:*)\"], \"deny\": [] } }".into()),
                (".claude.json", "{ \"mcpServers\": ".into()),
                ("project/CLAUDE.md", "one\n".into()),
                ("project/AGENTS.md", "two\n".into()),
            ],
        },
        State { name: "an agent with a sentence of its own", who: "pi", files: vec![(".pi/agent/settings.json", "{ \"defaultThinkingLevel\": \"high\" }".into())] },
        State { name: "an agent with no file", who: "dsh", files: Vec::new() },
    ];
    let (_guard, handle, terminal, view) = thread_of(cx, "Codex", &codex);
    let (mut misses, mut used) = (String::new(), std::collections::BTreeSet::new());
    for state in &states {
        lay(&codex, &state.files);
        let project = codex.project();
        cx.update_window(handle, |_, _, cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Reset, Event::Hello { who: state.who.into(), cwd: project.to_string_lossy().into_owned(), ready: true, session: Some("s-state".into()) }], cx);
            });
        })
        .unwrap();
        for width in [990.0_f32, 520.0] {
            resize(cx, handle, width, 700.0);
            if is_open(cx, handle, &view) {
                cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
            }
            open(cx, handle, &view);
            let drawn_names = names(cx, handle);
            assert!(drawn_names.iter().any(|name| name == "agent-sheet"), "{}: the sheet is drawn: {drawn_names:?}", state.name);
            for line in cx.update_window(handle, |_, _, _| crate::controls::under_hit(&[])).unwrap() {
                let name = line.split(": ").next().unwrap_or_default();
                if !name.starts_with("agent-") {
                    continue;
                }
                match NOT_PRESSED.iter().find(|(pattern, _)| pattern.strip_suffix('*').map_or(*pattern == name, |prefix| name.starts_with(prefix))) {
                    Some((pattern, _)) => {
                        used.insert(*pattern);
                    }
                    None => misses.push_str(&format!("{} at {width}: {line}\n", state.name)),
                }
            }
        }
    }
    assert!(misses.is_empty(), "controls of the sheet under {} points a side, in the box that the pointer finds them in:\n{misses}", crate::controls::HIT);
    for (pattern, _) in NOT_PRESSED {
        assert!(used.contains(pattern), "{pattern} is excused and no state of the sheet has a control under {} points that it excuses", crate::controls::HIT);
    }
}

#[gpui_kit::test]
fn a_row_puts_its_words_under_its_label_in_a_wide_sheet_as_in_a_narrow_one(cx: &mut TestAppContext) {
    // Before the sheet took the anatomy of a card a wide sheet put the value of a row at the right of its words, and a narrow one under
    // them. A fact of the anatomy is its label over its words, so there is no column to give up and the two widths are one.
    let home = a_home_of_codex("sheet-stack");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    for width in [990.0_f32, 520.0] {
        resize(cx, handle, width, 700.0);
        open(cx, handle, &view);
        // The row that only shows (the model), and the row that writes (the approval: its control stands where the words of a fact do).
        for (row, words) in [("agent-row-model", "agent-value-model"), ("agent-row-approval", "agent-sheet-codex-approval")] {
            let (row_x, row_y, row_w, row_h) = boxed(cx, handle, row);
            let (value_x, value_y, value_w, _) = boxed(cx, handle, words);
            assert!(value_x < row_x + 1.0, "{width}: {words} is under its label, at the left: {value_x} in {row_x} {row_w}");
            assert!(value_y > row_y + 12.0 && value_y < row_y + row_h, "{width}: below the label and inside its row: {value_y} in {row_y} {row_h}");
            assert!(value_x + value_w <= row_x + row_w + 0.5, "{width}: and does not run out of the row");
        }
    }
}

// ---- no value of a secret is on the sheet ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn no_value_of_a_secret_reaches_what_the_sheet_says_or_draws(cx: &mut TestAppContext) {
    let secrets = ["FAKE-SECRET-VALUE-0001", "FAKE-SECRET-VALUE-0002", "FAKE-SECRET-VALUE-0003", "FAKE-SECRET-VALUE-0004"];
    let home = TestHome::new("sheet-secrets");
    home.json(
        ".claude/settings.json",
        &json!({
            "permissions": { "defaultMode": "plan", "allow": [format!("Bash(curl {}:*)", secrets[0])] },
            "env": { "ANTHROPIC_API_KEY": secrets[1], "TOKEN": secrets[2] },
            "model": "opus",
        }),
    );
    home.json(
        ".claude.json",
        &json!({ "mcpServers": { "remote": { "type": "http", "url": format!("https://user:{}@mcp.example.com/path?key={}", secrets[3], secrets[0]), "headers": { "Authorization": secrets[1] } } } }),
    );
    let (_guard, handle, _terminal, view) = thread_of(cx, "Claude Code", &home);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    let drawn_names = names(cx, handle).join("\n");
    for secret in secrets {
        assert!(!report.contains(secret), "{secret} is in what the sheet says:\n{report}");
        assert!(!drawn_names.contains(secret), "{secret} is in what the sheet draws");
    }
    // What is said is the counts and the host: the person sees that there is a variable set and that there is a server.
    assert!(report.contains("remote:mcp.example.com"), "a server is told by the host of its address:\n{report}");
    assert!(!report.contains("curl"), "the text of a rule is not said, only how many there are:\n{report}");
}
