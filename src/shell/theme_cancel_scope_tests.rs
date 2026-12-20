//! What a sheet that edits a colour scheme leaves behind when it is put away while another window moves the look on: a side that is picked in a window is the person's word for the look that
//! every window keeps, whatever side the colours that the sheet only tries are of, so closing the sheet leaves the look that was picked and not the one that was left; the windows that hold an
//! agent taken out say the side through the window they came from; a look that is applied elsewhere while the sheet previews is the one every window wears at the end; and what is dressed in
//! the first window's colours (the settings, the first screen, the import and the help) is put back in the look with the sheet. The colours that no editing of a look takes away (the amber of
//! a warning and of a question that waits, the red of a failure, the green of a success) are the look's own before, between and after, and a question that waits is still waiting. A theme that
//! was shared as one file (JSON with comments, with parts that a look has no place for) is looked at the same way: what a look keeps for those marks is resolved from its ground and its text
//! and from nothing else in the file, what the file loses is told in the sheet, a question and a warning that come while it is looked at end nothing, the window of the other computer is not
//! touched, and putting it away, with the system turned or not, keeps nothing and leaves each window in the look it should have. The shell is GPUI's test platform over a session that is
//! closed; no program is started and no real agent is asked.

use super::*;
use crate::chat::{AskKind, Detail, Event, Shape};
use crate::config::{Config, State, ThemeChoice};
use crate::session::{Held, Session};
use crate::theme::custom::edit::{TRYING_ID, Well};
use crate::theme::{Appearance, Theme, schemes};
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The Thread that has a question waiting, and the two Threads of which one is taken out into a window of its own: panes that no other test of the shell has a session for.
const ASKING: u32 = 95;
const HOME: u32 = 87;
const OUT: u32 = 88;

/// The window's shell, which starts in this look.
fn opened(cx: &mut TestAppContext, look: &'static crate::theme::Scheme) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(look, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

fn nord() -> &'static crate::theme::Scheme {
    schemes::find("nord").expect("Nord is built in")
}

fn ask(cx: &mut TestAppContext, o: &Opened, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
}

/// The window of this computer, which the sheet is over.
fn local(cx: &mut TestAppContext, o: &Opened) -> Entity<Workspace> {
    o.shell.read_with(cx, |shell, _| shell.local())
}

/// The window of the computer at `ix` of the list.
fn computer(cx: &mut TestAppContext, o: &Opened, ix: usize) -> Entity<Workspace> {
    o.shell.read_with(cx, |shell, _| match &shell.list[ix].slot {
        Slot::Ready { workspace, .. } => workspace.clone(),
        _ => panic!("computer {ix} is not open"),
    })
}

fn theme_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Theme {
    workspace.read_with(cx, |ws, _| ws.theme)
}

/// The colours that no editing of a look takes away: the amber of a warning and of a question that waits, the failure's red, the success' green, and the dots, with the look they are of.
fn protected(theme: &Theme) -> String {
    format!("{:?}", (theme.scheme, theme.warn, theme.danger, theme.ok, theme.waiting, theme.done))
}

/// The person picks light or dark in the window of `workspace` (`window` is its window), as the key that switches them does.
fn picks_side(cx: &mut TestAppContext, window: AnyWindowHandle, workspace: &Entity<Workspace>, side: Appearance) {
    window.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.pick_side_for_test(side, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn the_sheet(cx: &mut TestAppContext, o: &Opened) -> Option<Entity<crate::theme_editor_ui::ThemeEditorView>> {
    o.shell.read_with(cx, |shell, _| shell.theme_editor.as_ref().map(|open| open.view.clone()))
}

fn typed(cx: &mut TestAppContext, o: &Opened, well: Well, text: &str) {
    let sheet = the_sheet(cx, o).expect("the sheet is open");
    o.handle.update(cx, |_, window, cx| sheet.update(cx, |sheet, cx| sheet.type_in(well, text, window, cx))).expect("the window is open");
}

fn open_the_sheet(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    assert!(the_sheet(cx, o).is_some(), "the sheet is open");
}

fn close_the_sheet(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert!(the_sheet(cx, o).is_none(), "the sheet is put away");
}

/// A computer is reached as the shell does it (`far_tabs_tests`): its chip and its slot stand as they do while ssh is asked, and its connection, a session that is closed, comes in as
/// it does when ssh answers.
fn reach(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let session = Session::connect(false).expect("test session");
    session.close();
    let held = Held::new(session);
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: name.to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
                shell.connected(name, Ok(held), window, cx);
            });
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the program of a Thread tells when it is up and at work. What a Thread has written is kept under its session, its pane and its folder (and by the whole test process), so these have a
/// folder and a session of their own.
fn told(pane: u32) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/cancel-scope/{pane}"), ready: true, session: Some(format!("cancel-scope-test-{pane}")) },
        Event::User { text: "fix login".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// The agent asks leave to run a command, and offers three answers.
fn asks_leave() -> Vec<Event> {
    vec![Event::Ask {
        id: 1,
        what: AskKind::Permission,
        title: "cargo".into(),
        details: vec![Detail::Output("$ cargo test".into())],
        offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        shape: Shape::default(),
    }]
}

/// The Thread `pane` is made in a tab of the first window, and its program tells `events`.
fn begin(cx: &mut TestAppContext, o: &Opened, pane: u32, events: &[Event]) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_for_test(pane, events, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The program of the Thread `pane` tells more, and the pane says that it changed.
fn hear(cx: &mut TestAppContext, o: &Opened, pane: u32, events: &[Event]) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The queue of asks is put in order, which is when the shell comes to know what is asked.
fn sync(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Whether the queue holds a question of the Thread `pane` of the first window.
fn waits(cx: &mut TestAppContext, o: &Opened, pane: u32) -> bool {
    o.shell.read_with(cx, |shell, _| shell.asks.of_pane(&(None, pane)).is_some())
}

/// The Thread `OUT` of the first window is taken out into a window of its own: the window, and its workspace. `HOME` stays in the first window.
fn two_threads_one_out(cx: &mut TestAppContext, o: &Opened) -> (AnyWindowHandle, Entity<Workspace>) {
    for pane in [HOME, OUT] {
        begin(cx, o, pane, &told(pane));
    }
    let window = o
        .handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.take_out_for_test(OUT, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
    let agent = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).agent_window_workspaces().into_iter().next()).expect("a window of an agent");
    (window.expect("the agent is out in a window of its own"), agent)
}

fn settings_wear(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().expect("the settings are open").read(cx).wears())
}

fn welcome_wears(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.welcome.as_ref().expect("the first screen is open").read(cx).wears())
}

fn import_wears(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.import.as_ref().expect("the import is open").read(cx).wears())
}

fn help_wears(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.help.as_ref().expect("the help is open").view.read(cx).wears())
}

/// The window keeps `kept` and the sheet previews colours with `background`, which are of the side `side`: the person picks that side in the window of another computer, and the sheet is put
/// away. Says what each window wore at each step, and what the sheet had of the colours meanwhile.
fn side_picked_elsewhere_while_the_sheet_previews(cx: &mut TestAppContext, kept: &'static crate::theme::Scheme, background: &str, side: Appearance) {
    let o = opened(cx, kept);
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, background);
    let tried = theme_of(cx, &first);
    assert_eq!((tried.scheme, tried.appearance), (TRYING_ID, side), "the window wears the colours that are typed, and they are of the side that is about to be picked");
    picks_side(cx, o.handle, &far, side);
    let picked = theme_of(cx, &far);
    assert_eq!(picked.appearance, side, "the window of the other computer is on the side that was picked");
    // The side that was picked is the person's word for the look that this window keeps: it is the look the window wears now, and the sheet that is still open has nothing to put back over it.
    let now = theme_of(cx, &first);
    assert_eq!((now.scheme, now.appearance), (picked.scheme, side), "the window that was only trying colours of that side takes up the look that was picked");
    assert!(the_sheet(cx, &o).is_some(), "the sheet is still open: the side was picked in another window");
    close_the_sheet(cx, &o);
    let back = theme_of(cx, &first);
    assert_eq!((back.scheme, back.appearance), (picked.scheme, side), "closing the sheet leaves the look that was picked, not the one that was left");
    assert_eq!(protected(&back), protected(&picked), "and the colours that a look keeps for warnings and questions are that look's own");
}

#[gpui_kit::test]
fn a_light_side_picked_in_another_window_while_the_sheet_previews_light_colours_over_a_dark_look_is_the_look_when_it_is_put_away(cx: &mut TestAppContext) {
    side_picked_elsewhere_while_the_sheet_previews(cx, nord(), "#fdf6e3", Appearance::Light);
}

#[gpui_kit::test]
fn a_dark_side_picked_in_another_window_while_the_sheet_previews_dark_colours_over_a_light_look_is_the_look_when_it_is_put_away(cx: &mut TestAppContext) {
    side_picked_elsewhere_while_the_sheet_previews(cx, schemes::default_for(Appearance::Light), "#102030", Appearance::Dark);
}

/// The control of the two above: the side that is picked is the one the window keeps, so the colours of the sheet stay on it as they ever did, and closing the sheet puts the look back.
#[gpui_kit::test]
fn the_side_that_the_window_keeps_picked_in_another_window_leaves_the_colours_of_the_sheet_on_it_and_closing_puts_the_look_back(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#fdf6e3");
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID);
    // The sheet tries light colours over a dark look, and dark is what is picked: the window keeps a dark look, so the word changes nothing for it.
    picks_side(cx, o.handle, &far, Appearance::Dark);
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID, "the colours are the sheet's while it is open");
    close_the_sheet(cx, &o);
    assert_eq!(theme_of(cx, &first).scheme, "nord", "the look that was kept is back");
    assert_eq!(theme_of(cx, &far).scheme, "nord", "and it is the look that the window of the other computer wears");
    assert_eq!(protected(&theme_of(cx, &first)), protected(&theme_of(cx, &far)));
}

#[gpui_kit::test]
fn a_side_picked_in_the_window_of_an_agent_that_is_out_is_worn_by_the_window_it_came_from_and_by_the_other_computers(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    reach(cx, &o, "far-one");
    let (agent_window, agent) = two_threads_one_out(cx, &o);
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    assert_eq!(theme_of(cx, &first).appearance, Appearance::Dark);
    picks_side(cx, agent_window, &agent, Appearance::Light);
    assert_eq!(theme_of(cx, &agent).appearance, Appearance::Light, "the window of the agent is on the side that was picked in it");
    assert_eq!(theme_of(cx, &first).appearance, Appearance::Light, "the window the agent came from is on it too: the agent's window says it through that window");
    assert_eq!(theme_of(cx, &far).appearance, Appearance::Light, "and so is the window of the other computer");
    assert_eq!(protected(&theme_of(cx, &first)), protected(&theme_of(cx, &agent)));
}

#[gpui_kit::test]
fn a_side_picked_in_the_window_of_an_agent_while_the_sheet_previews_the_other_side_is_the_look_the_window_is_in_when_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let (agent_window, agent) = two_threads_one_out(cx, &o);
    let first = local(cx, &o);
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#fdf6e3");
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID);
    picks_side(cx, agent_window, &agent, Appearance::Light);
    close_the_sheet(cx, &o);
    let (back, out) = (theme_of(cx, &first), theme_of(cx, &agent));
    assert_eq!((back.scheme, back.appearance), (out.scheme, Appearance::Light), "the window that previewed is in the look of the side that was picked in the window of the agent");
    assert_eq!(protected(&back), protected(&out));
}

/// A look is applied in another window (the file is taken up with a word of its own) while the sheet previews colours in this one, a question waits in a Thread, and the sheet is put away:
/// the newer choice is the look of every window, the colours of the warnings are that look's, and the question is still waiting.
#[gpui_kit::test]
fn a_look_applied_in_another_window_while_the_sheet_previews_is_worn_by_every_window_and_a_question_that_waits_still_waits(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, nord());
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    begin(cx, &o, ASKING, &told(ASKING));
    hear(cx, &o, ASKING, &asks_leave());
    sync(cx, &o);
    assert!(waits(cx, &o, ASKING), "the agent's question is in the queue");
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#fdf6e3");
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID);
    assert!(waits(cx, &o, ASKING), "the preview does not answer the question");
    // Another window applies a look: the file says it, and the shell takes it up.
    let config = Config { theme: ThemeChoice::from_word("dracula"), ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(theme_of(cx, &far).scheme, "dracula", "the window of the other computer wears the look that was applied");
    close_the_sheet(cx, &o);
    let (back, away) = (theme_of(cx, &first), theme_of(cx, &far));
    assert_eq!(back.scheme, "dracula", "the newer choice is what the window wears when the sheet is put away: nothing of the older look is put back over it");
    assert_eq!(protected(&back), protected(&away), "every window has the colours of that look for its warnings and its questions");
    assert_eq!(settings_wear(cx, &o), "dracula", "and the settings beside the sheet are in it");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "dracula", "which a save of the settings would write");
    assert!(waits(cx, &o, ASKING), "the question that waited still waits");
}

/// The side is picked in a window with the settings and the first screen open: what is dressed in the first window's colours turns with it, as it does when the system turns.
#[gpui_kit::test]
fn a_side_picked_dresses_the_settings_and_the_first_screen_in_the_look_of_that_side(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    assert_eq!((settings_wear(cx, &o), welcome_wears(cx, &o)), ("nord", "nord"));
    let first = local(cx, &o);
    picks_side(cx, o.handle, &first, Appearance::Light);
    let side = theme_of(cx, &first);
    assert_eq!(side.appearance, Appearance::Light);
    assert_eq!(settings_wear(cx, &o), side.scheme, "the settings are in the look of the side that was picked");
    assert_eq!(welcome_wears(cx, &o), side.scheme, "and so is the first screen");
}

/// The first screen and the import are opened while the sheet is open, so that they are made in the colours it is trying; the sheet is put away without a save. What something else
/// dressed in another look is left as it is.
#[gpui_kit::test]
fn the_first_screen_and_the_import_opened_over_the_sheet_are_put_back_in_the_look_when_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let first = local(cx, &o);
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#102030");
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_import(None, window, cx));
    assert_eq!((welcome_wears(cx, &o), import_wears(cx, &o)), (TRYING_ID, TRYING_ID), "they were made in the colours that the window wears");
    // The import is dressed in another look by something else, which the sheet does not know about.
    let another = Theme { scheme: "dracula", ..theme_of(cx, &first) };
    let import = o.shell.read_with(cx, |shell, _| shell.import.clone()).expect("the import is open");
    cx.update(|cx| import.update(cx, |import, cx| import.set_theme(another, cx)));
    close_the_sheet(cx, &o);
    assert_eq!(theme_of(cx, &first).scheme, "nord", "the window is back in the look it wore");
    assert_eq!(welcome_wears(cx, &o), "nord", "the first screen is not left in colours that were only tried");
    assert_eq!(import_wears(cx, &o), "dracula", "an import that wears another look is left as it is");
}

#[gpui_kit::test]
fn the_help_opened_over_the_sheet_is_put_back_in_the_look_when_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let first = local(cx, &o);
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#102030");
    ask(cx, &o, |shell, window, cx| {
        let source = shell.local();
        shell.open_connection_help(&source, None, window, cx);
    });
    assert_eq!(help_wears(cx, &o), TRYING_ID, "the help was made in the colours that the window wears");
    close_the_sheet(cx, &o);
    assert_eq!(theme_of(cx, &first).scheme, "nord");
    assert_eq!(help_wears(cx, &o), "nord", "the help is not left in colours that were only tried");
}

// ---- a theme that was shared as one file, looked at while the system turns and something asks ----

/// The Threads of the two tests that look at a shared theme, the one in which the system turns meanwhile and the one in which nothing does: panes that no other test has a session for.
const TURNING: u32 = 305;
const STILL: u32 = 306;

/// A dark theme as a friend shares it as ONE file: written as the marketplace writes them (a comment, a comma left before a bracket) and incomplete as a shared one is. It says its ground, its text, a
/// cursor and a see-through selection, two of the sixteen colours of the terminal and a third that is no colour; it keeps its own errors and warnings under keys that a look has no place for, names a
/// file to build on and has rules that colour code. Its red and its yellow are a magenta and a cyan, which are not what a look keeps for a failure and a warning, so that one of them that got into
/// those would be seen.
const SHARED: &str = r##"
// Dusk Harbor, shared as one file.
{
    "name": "Dusk Harbor",
    "type": "dark",
    "include": "./not-followed.json",
    "colors": {
        "editor.background": "#14161f",
        "editor.foreground": "#c8cad3",
        "editorCursor.foreground": "#ffcc66",
        "editor.selectionBackground": "#3a4a7a99",
        // The theme's own reds and yellows.
        "terminal.ansiRed": "#ff00ff",
        "terminal.ansiYellow": "#00ffff",
        "terminal.ansiGreen": "green",
        "editorError.foreground": "#ff00ff",
        "editorWarning.foreground": "#00ffff",
        "list.errorForeground": "#ff00ff",
    },
    "tokenColors": [{ "scope": "comment", "settings": { "foreground": "#667788" } },],
}
"##;

/// The file that `SHARED` names to build on: a light theme, so that a reading that followed the name would show.
const NOT_FOLLOWED: &str = r##"{ "type": "light", "colors": { "editor.background": "#ffffff", "editor.foreground": "#000000", "terminal.ansiRed": "#00ff00" } }"##;

/// The shared theme chosen as a file, as the settings and the palette choose one: read, and nothing written. The file that it names is there beside it and is not opened.
fn shared_theme(dir: &std::path::Path) -> crate::import::vscode::Reading {
    std::fs::create_dir_all(dir).expect("the test's own folder");
    std::fs::write(dir.join("not-followed.json"), NOT_FOLLOWED).expect("a file to be named and not opened");
    let path = dir.join("dusk-harbor.jsonc");
    std::fs::write(&path, SHARED).expect("the shared file");
    let reading = match crate::import::theme_file::choose(&path) {
        Ok(crate::import::theme_file::Chosen::Review(reading)) => reading,
        other => panic!("JSON with comments is a theme of VS Code, to be looked at before anything is kept: {other:?}"),
    };
    let there = std::fs::read_dir(dir).expect("the folder is there").count();
    assert_eq!(there, 2, "choosing the file writes nothing beside the two that were put there");
    reading
}

/// What the sheet over the first window says of itself, as a script reads it.
fn sheet_says(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.describe_theme_editor(cx))
}

/// What the sheet says of the file it is over, line by line: what was taken, what was filled in and what was lost.
fn review_lines(said: &str) -> Vec<String> {
    said.lines().filter_map(|line| line.trim_start().strip_prefix("review:")).map(|rest| rest.trim().to_string()).collect()
}

/// What a look keeps for warnings, questions, failures and successes, whichever look it is.
fn keeps(theme: &Theme) -> String {
    format!("{:?}", (theme.warn, theme.danger, theme.ok, theme.waiting, theme.done))
}

/// The look a window wears as far as these tests care: which it is, what its terminals stand on and what it keeps for warnings.
fn stands(theme: &Theme) -> String {
    format!("{} on {:?} keeping {}", theme.scheme, theme.term.bg, keeps(theme))
}

/// The first window with a Thread at work in it, and the window of another computer: the two between which a look that is only tried must not leak.
fn two_windows_one_at_work(cx: &mut TestAppContext, pane: u32) -> (Opened, Entity<Workspace>, Entity<Workspace>) {
    let o = opened(cx, nord());
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    begin(cx, &o, pane, &told(pane));
    (o, first, far)
}

/// The colours that a look keeps for warnings, questions, failures and successes are resolved for the ground and the text of the look and from nothing else of a shared file: its own reds, yellows and
/// error colours change none of them, which the same ground and text typed in by hand over another palette show. What the file loses is told in the sheet by name, and nothing of it is kept.
#[gpui_kit::test]
fn the_colours_kept_for_warnings_follow_the_ground_and_text_of_a_shared_theme_and_what_it_loses_is_told(cx: &mut TestAppContext) {
    let dir = crate::testkit::import::tests_folder("shared-theme-kept");
    let reading = shared_theme(&dir);
    // The file loses something of every kind that a theme can lose, or what follows says nothing of it.
    let report = reading.report.clone();
    assert!(
        !report.filled.is_empty() && report.left_keys > 0 && !report.unreadable.is_empty() && report.syntax_rules > 0 && !report.not_followed.is_empty(),
        "{report:?}"
    );
    assert_eq!(reading.look.bg, [0x14, 0x16, 0x1f], "the ground is the file's own and not that of the file that it names");
    let o = opened(cx, nord());
    let first = local(cx, &o);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let shared = theme_of(cx, &first);
    assert_eq!(shared.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    let losses = review_lines(&sheet_says(cx, &o));
    for lost in ["./not-followed.json", "editorError", "editorWarning", "terminal.ansiGreen"] {
        assert!(losses.iter().any(|line| line.contains(lost)), "the sheet does not say that {lost} was lost: {losses:?}");
    }
    close_the_sheet(cx, &o);
    // The same ground and text typed in by hand, over the palette, the accent, the cursor and the selection of the look that was kept: what is kept for warnings is the same.
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#14161f");
    typed(cx, &o, Well::Text, "#c8cad3");
    let typed_in = theme_of(cx, &first);
    assert_eq!(typed_in.scheme, TRYING_ID);
    assert_eq!(keeps(&shared), keeps(&typed_in), "the theme's own reds, yellows and error colours are not what is kept for a failure, a warning and a question");
    // The control: those colours are resolved for the ground, so a ground of the other side has others, and the line above is not an equality of two things that never move.
    typed(cx, &o, Well::Background, "#fdf6e3");
    assert_ne!(keeps(&theme_of(cx, &first)), keeps(&typed_in), "a ground of the other side has the colours that are kept for its own side");
    close_the_sheet(cx, &o);
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}

/// The system turns while the sheet is over a shared theme and the first window wears its colours, and an agent asks leave and something is wrong while it is looked at: the colours are still the
/// sheet's and what a look keeps for those marks is what it was, the window of the other computer turns with the system, what the file loses is still told, and putting the sheet away leaves the
/// side that the system turned to in every window, keeps nothing and leaves the question waiting.
#[gpui_kit::test]
fn a_shared_theme_looked_at_while_the_system_turns_and_something_asks_is_put_away_with_the_other_window_where_the_system_left_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = crate::testkit::import::tests_folder("shared-theme-turning");
    let reading = shared_theme(&dir);
    let (o, first, far) = two_windows_one_at_work(cx, TURNING);
    let far_before = theme_of(cx, &far);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    assert_eq!(stands(&theme_of(cx, &far)), stands(&far_before), "the window of the other computer is as it was: the theme is looked at in this window only");
    let losses = review_lines(&sheet_says(cx, &o));
    assert!(losses.len() > 1, "the sheet says what the file lost: {losses:?}");
    // An agent asks leave to run a command and something is wrong, both while the colours are only tried.
    hear(cx, &o, TURNING, &asks_leave());
    sync(cx, &o);
    ask(cx, &o, |shell, _, cx| shell.local().update(cx, |ws, cx| ws.say_here("The link to far-one dropped".to_string(), true, cx)));
    assert!(waits(cx, &o, TURNING), "the agent's question is in the queue");
    assert!(the_sheet(cx, &o).is_some(), "a question and a warning that come while the colours are tried do not put the sheet away");
    assert_eq!(protected(&theme_of(cx, &first)), protected(&tried), "the window still wears the colours of the sheet, and what a look keeps for those marks is what it was");
    // The system turns to light.
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Light, window, cx));
    let light = schemes::default_for(Appearance::Light);
    let (turned, away) = (theme_of(cx, &first), theme_of(cx, &far));
    assert_eq!(protected(&turned), protected(&tried), "the system turning does not take the colours from under the sheet");
    assert_eq!((away.scheme, away.appearance), (light.id, Appearance::Light), "the window of the other computer turns with the system");
    assert_eq!(review_lines(&sheet_says(cx, &o)), losses, "what the file loses is still told after the system turned");
    assert!(waits(cx, &o, TURNING), "and the question still waits");
    close_the_sheet(cx, &o);
    let (back, away) = (theme_of(cx, &first), theme_of(cx, &far));
    assert_eq!((back.scheme, back.appearance), (light.id, Appearance::Light), "put away, the window takes up the side that the system turned to and not the look it began in");
    assert_eq!(protected(&back), protected(&away), "and every window has the colours of that look for its warnings and its questions");
    assert!(waits(cx, &o, TURNING), "the question that came while the colours were tried still waits");
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}

/// The control of the one above: the system does not turn. The shared theme is looked at over a window that has a question coming in, the window of the other computer is not touched, and the sheet is
/// put away as its Discard puts it away (by the close it sends): the first window is in the look it wore, with what it kept for warnings, the other is where it was, and the question still waits.
#[gpui_kit::test]
fn a_shared_theme_looked_at_leaves_the_other_window_alone_and_putting_it_away_puts_the_look_back(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = crate::testkit::import::tests_folder("shared-theme-still");
    let reading = shared_theme(&dir);
    let (o, first, far) = two_windows_one_at_work(cx, STILL);
    let (before, far_before) = (theme_of(cx, &first), theme_of(cx, &far));
    assert_eq!(before.scheme, "nord");
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    hear(cx, &o, STILL, &asks_leave());
    sync(cx, &o);
    assert!(waits(cx, &o, STILL), "the agent's question is in the queue");
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    assert_ne!(tried.term.bg, before.term.bg, "and its ground is the file's");
    assert_eq!(stands(&theme_of(cx, &far)), stands(&far_before), "the window of the other computer is as it was while the theme is looked at");
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |_, cx| cx.emit(crate::theme_editor_ui::ThemeEditorEvent::Close))).expect("the window is open");
    assert!(the_sheet(cx, &o).is_none(), "the sheet is put away");
    assert_eq!(stands(&theme_of(cx, &first)), stands(&before), "the window is in the look it wore, with the colours it kept for warnings");
    assert_eq!(stands(&theme_of(cx, &far)), stands(&far_before), "and the window of the other computer is as it was");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "nord", "what a save of the settings would write is the look it was");
    assert!(waits(cx, &o, STILL), "the question that came while the colours were tried still waits");
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}
