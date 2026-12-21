//! What a sheet that edits a colour scheme leaves behind when it is put away while another window moves the look on: a side that is picked in a window is the person's word for the look that
//! every window keeps, whatever side the colours that the sheet only tries are of, so closing the sheet leaves the look that was picked and not the one that was left; the windows that hold an
//! agent taken out say the side through the window they came from; a look that is applied elsewhere while the sheet previews is the one every window wears at the end; and what is dressed in
//! the first window's colours (the settings, the first screen, the import and the help) is put back in the look with the sheet. The colours that no editing of a look takes away (the amber of
//! a warning and of a question that waits, the red of a failure, the green of a success) are the look's own before, between and after, and a question that waits is still waiting. A theme that
//! was shared as one file (JSON with comments, with parts that a look has no place for) is looked at the same way: what a look keeps for those marks is resolved from its ground and its text
//! and from nothing else in the file, what the file loses is told in the sheet, a question and a warning that come while it is looked at end nothing, the window of the other computer is not
//! touched, and putting it away, with the system turned or not, keeps nothing and leaves each window in the look it should have. The component library has ONE theme for the whole process and
//! paints the menus, the selection and the caret of a field and the colours of a warning with it: while the sheet looks at colours it is in the colours of the window that the sheet is over, and a
//! window of another computer or of an agent that is dressed again meanwhile (the system turns, a look is picked there) paints nothing over it; it is free again when the sheet is gone. Where the window of an agent
//! that was taken out is open as well, it draws its menus, fields and warnings with that same library, so what is only looked at is kept out of it altogether (the window beside it is as it was, Esc and Discard leave
//! the library where it was) and it is Enter or Save that puts the look that is kept in it. Where that window is taken out after a look was tried, with no other window open to keep it out, the library
//! is in the colours that were tried: it goes back to the look that is kept before the new window is drawn, the window that tries goes on wearing what it tries, and Esc and Enter end it as they do
//! where the window was open first; the settings window that is opened after a look was tried, or after a theme was imported for review, is made in the look that is kept in the same way. Save (the way the sheet applies what it shows)
//! keeps what was looked at, the same on the Terminal, in the code and in the chrome of every window, for a window that follows the system and for one that has a look picked, and Esc puts
//! the look back. The picker of looks, which tries a look on the same way, keeps the library in the colours of the look it is on while another window turns with the system, and Esc and Enter end it in both
//! windows. The shell is GPUI's test platform over a session that is closed; no program is started and no real agent is asked, and what Save and Enter write goes to a folder and a settings file of the test's own.

use super::*;
use crate::chat::{AskKind, Detail, Event, Shape};
use crate::config::{Config, State, ThemeChoice};
use crate::session::{Held, Session};
use crate::testkit::look_surfaces::{library, library_of, surfaces};
use crate::theme::custom::OwnList;
use crate::theme::custom::edit::{TRYING_ID, Well};
use crate::theme::{Appearance, Theme, schemes};
use gpui_kit::test::TestWindowExt as _;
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
    opened_with(cx, look, Config::default())
}

/// The same, with the config that the test says: a window that has a look picked by hand does not follow the system.
fn opened_with(cx: &mut TestAppContext, look: &'static crate::theme::Scheme, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(look, config, session, State::default(), true, window, cx))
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

/// The Threads `HOME` and `OUT` are at work in the first window.
fn two_threads(cx: &mut TestAppContext, o: &Opened) {
    for pane in [HOME, OUT] {
        begin(cx, o, pane, &told(pane));
    }
}

/// The Thread `OUT` of the first window is taken out into a window of its own: the window, and its workspace. `HOME` stays in the first window.
fn two_threads_one_out(cx: &mut TestAppContext, o: &Opened) -> (AnyWindowHandle, Entity<Workspace>) {
    two_threads(cx, o);
    take_out_the_second(cx, o)
}

/// The Thread `OUT`, which is at work in the first window (`two_threads`), is taken out into a window of its own, for a test in which the first window does something before it: the window, and its workspace.
fn take_out_the_second(cx: &mut TestAppContext, o: &Opened) -> (AnyWindowHandle, Entity<Workspace>) {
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

/// What the first screen, the import and the help wear, in that order: all three are open.
fn the_sheets_wear(cx: &mut TestAppContext, o: &Opened) -> (&'static str, &'static str, &'static str) {
    (welcome_wears(cx, o), import_wears(cx, o), help_wears(cx, o))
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
    shared_file(dir, "dusk-harbor.jsonc", SHARED)
}

/// `shared_theme` for a file of this name and this text.
fn shared_file(dir: &std::path::Path, file: &str, text: &str) -> crate::import::vscode::Reading {
    std::fs::create_dir_all(dir).expect("the test's own folder");
    std::fs::write(dir.join("not-followed.json"), NOT_FOLLOWED).expect("a file to be named and not opened");
    let path = dir.join(file);
    std::fs::write(&path, text).expect("the shared file");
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
    // On the Terminal, in the code and in the chrome alike: the window that looks wears the file on all three, and the other wears none of it.
    let (shown, was) = (surfaces(&tried), surfaces(&before));
    assert_ne!(shown.terminal, was.terminal, "the Terminal wears the file's colours");
    assert_ne!(shown.code, was.code, "and so does the code");
    assert_ne!(shown.chrome, was.chrome, "and so does the chrome");
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&far_before), "the Terminal, the code and the chrome of the other window are as they were");
    assert_library_is_worn_by(cx, &first, "the menus, the selection of the fields and the warnings that the library paints are the colours that are looked at");
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |_, cx| cx.emit(crate::theme_editor_ui::ThemeEditorEvent::Close))).expect("the window is open");
    assert!(the_sheet(cx, &o).is_none(), "the sheet is put away");
    assert_eq!(stands(&theme_of(cx, &first)), stands(&before), "the window is in the look it wore, with the colours it kept for warnings");
    assert_eq!(stands(&theme_of(cx, &far)), stands(&far_before), "and the window of the other computer is as it was");
    assert_eq!(surfaces(&theme_of(cx, &first)), was, "the Terminal, the code and the chrome of the window are the ones it began with");
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&far_before), "and those of the other window are as they were");
    assert_library_is_worn_by(cx, &first, "put away, the library paints the look the window is back in");
    picks_look_in(cx, o.handle, &far, "dracula");
    assert_library_is_worn_by(cx, &far, "and holds nothing for the window that was looked at: the window that is dressed next paints it");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "nord", "what a save of the settings would write is the look it was");
    assert!(waits(cx, &o, STILL), "the question that came while the colours were tried still waits");
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}

// ---- the one theme of the component library, which every window of the process shares ----

/// The Threads of the tests that follow the library: panes that no other test has a session for.
const LIBRARY_TURNING: u32 = 307;
const SAVING_FOLLOWING: u32 = 308;
const SAVING_PICKED: u32 = 309;
const ESCAPING: u32 = 310;
const NO_HOLD: u32 = 311;

/// The library is in the colours of the window `workspace`: the ground of its menus, the selection and the caret of its fields and the colours of its warnings are what that window's look says. What the library
/// would paint with is said by painting the window's look, so the test names no colour of its own.
fn assert_library_is_worn_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>, why: &str) {
    let shown = library(cx);
    let theme = theme_of(cx, workspace);
    assert_eq!(shown, library_of(cx, &theme), "{why}");
}

/// The person picks the look `word` for the window `workspace` alone (`window` is its window), as the shell tells a window of the file that picks one.
fn picks_look_in(cx: &mut TestAppContext, window: AnyWindowHandle, workspace: &Entity<Workspace>, word: &str) {
    let choice = ThemeChoice::from_word(word);
    window.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_theme(choice, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Where the other window is, beside the first window that the sheet is over.
#[derive(Clone, Copy)]
enum Beside {
    /// The window of another computer.
    Computer,
    /// The window of an agent that was taken out.
    Agent,
}

/// A shared theme is looked at in the first window, a question comes and something is wrong, the system turns and the sheet is put away: at each step the library, which the windows of the process share, is in the
/// colours of the window that the sheet is over and not in those of the window beside it, and when the sheet is gone it is free to follow another window again. Where the window beside it is a window of
/// an agent that is out, which draws its menus, fields and warnings with the same library, what is only looked at is kept out of the library altogether (a window with a look of its own would wear it), so at
/// each step the library is as it was before the sheet was opened (changed to this fact from the library being in the colours of the window that looks, which the window beside it wore).
fn library_while_a_shared_theme_is_looked_at_and_the_system_turns(cx: &mut TestAppContext, beside: Beside, folder: &str) {
    let _link = crate::terminal::pretend_link_up();
    let reading = shared_theme(&crate::testkit::import::tests_folder(folder));
    let (o, first, (other_window, other), pane) = match beside {
        Beside::Computer => {
            let (o, first, far) = two_windows_one_at_work(cx, LIBRARY_TURNING);
            let window = o.handle;
            (o, first, (window, far), LIBRARY_TURNING)
        }
        Beside::Agent => {
            let o = opened(cx, nord());
            let out = two_threads_one_out(cx, &o);
            let first = local(cx, &o);
            (o, first, out, HOME)
        }
    };
    // Beside another computer, which is in the same window, the library is in the colours of the window that looks. Beside the window of an agent that is out it is where it was.
    let library_before = library(cx);
    let in_the_library = |cx: &mut TestAppContext, why: &str| match beside {
        Beside::Computer => assert_library_is_worn_by(cx, &first, why),
        Beside::Agent => assert_eq!(library(cx), library_before, "the library is as it was before the colours were looked at: {why}"),
    };
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    in_the_library(cx, "while a theme is looked at the menus, the selection of the fields and the warnings of the window are its colours");
    // The control: the window beside it wears a look of another make, so that what follows is told from an equality of two things that never differ.
    let beside_it = theme_of(cx, &other);
    let (mine, theirs) = (library_of(cx, &tried), library_of(cx, &beside_it));
    assert_ne!(mine, theirs, "the library of the window that looks and that of the window beside it are not the same");
    // An agent asks leave to run a command and something is wrong, both while the colours are only tried.
    hear(cx, &o, pane, &asks_leave());
    sync(cx, &o);
    ask(cx, &o, |shell, _, cx| shell.local().update(cx, |ws, cx| ws.say_here("The link to far-one dropped".to_string(), true, cx)));
    assert!(waits(cx, &o, pane), "the agent's question is in the queue");
    in_the_library(cx, "a question and a warning that come while the colours are tried move nothing of what the library paints with");
    // The system turns to light, and the window beside it turns with it.
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Light, window, cx));
    assert_eq!(theme_of(cx, &other).appearance, Appearance::Light, "the window beside it turns with the system");
    assert_eq!(protected(&theme_of(cx, &first)), protected(&tried), "and the window that looks does not: what a look keeps for warnings is what it was");
    in_the_library(
        cx,
        "the system turning while the colours are looked at leaves the library in the colours of the window the sheet is over: its menus, the selection of its fields and its warnings are not those of the window that turned",
    );
    close_the_sheet(cx, &o);
    let (back, away) = (theme_of(cx, &first), theme_of(cx, &other));
    assert_eq!((back.appearance, away.appearance), (Appearance::Light, Appearance::Light), "put away, the window takes up the side that the system turned to, as the other one did");
    assert_library_is_worn_by(cx, &first, "put away, the library paints the look the window is in");
    assert_eq!(library_of(cx, &back), library_of(cx, &away), "and the window that turned wears the same look, so it is the same for both");
    picks_look_in(cx, other_window, &other, "dracula");
    assert_library_is_worn_by(cx, &other, "the sheet holds the library for no window once it is gone: the window that is dressed next paints it");
    assert!(waits(cx, &o, pane), "the question that came while the colours were tried still waits");
}

/// The system turns over a window that looks at a shared theme, and the window beside it is the window of another computer.
#[gpui_kit::test]
fn the_library_stays_in_the_colours_of_the_window_a_shared_theme_is_looked_at_in_when_the_system_turns_and_the_other_window_is_another_computer(cx: &mut TestAppContext) {
    library_while_a_shared_theme_is_looked_at_and_the_system_turns(cx, Beside::Computer, "library-turning-computer");
}

/// The same, and the window beside it is the window of an agent that was taken out: a window of the app that is no part of the list of computers, and turns with the system as it does.
#[gpui_kit::test]
fn the_library_stays_in_the_colours_of_the_window_a_shared_theme_is_looked_at_in_when_the_system_turns_and_the_other_window_is_an_agent_that_is_out(cx: &mut TestAppContext) {
    library_while_a_shared_theme_is_looked_at_and_the_system_turns(cx, Beside::Agent, "library-turning-agent");
}

/// The hold itself, with no window: while one window holds the library no other paints it, the window that holds it paints it as it did, and a hold that is dropped lets every window paint it again.
#[gpui_kit::test]
fn the_library_is_painted_by_the_window_that_holds_it_alone_until_the_hold_is_dropped(cx: &mut TestAppContext) {
    let (one, other) = cx.update(|cx| (cx.new(|_| ()), cx.new(|_| ())));
    cx.update(|cx| {
        assert!(crate::theme::library_is_open_to(one.entity_id(), cx), "nobody holds it: every window paints it");
        assert!(crate::theme::library_is_open_to(other.entity_id(), cx), "nobody holds it: every window paints it");
    });
    let hold = cx.update(|cx| crate::theme::hold_library(one.entity_id(), cx));
    cx.update(|cx| {
        assert!(crate::theme::library_is_open_to(one.entity_id(), cx), "the window that holds it paints it");
        assert!(!crate::theme::library_is_open_to(other.entity_id(), cx), "and no other window does");
    });
    // The other window holds it next, as the picker does when it moves on: the first has no say, and its hold being dropped later lets nothing go that is the other's.
    let second = cx.update(|cx| crate::theme::hold_library(other.entity_id(), cx));
    drop(hold);
    cx.update(|cx| {
        assert!(crate::theme::library_is_open_to(other.entity_id(), cx), "the window that holds it now paints it");
        assert!(!crate::theme::library_is_open_to(one.entity_id(), cx), "and the one whose hold was let go of does not, for the other's hold stands");
    });
    drop(second);
    cx.update(|cx| {
        assert!(crate::theme::library_is_open_to(one.entity_id(), cx), "let go of, every window paints it again");
        assert!(crate::theme::library_is_open_to(other.entity_id(), cx), "let go of, every window paints it again");
    });
}

/// Several windows hold the library at once, the newest of them having it: when the newest lets go, the library goes back to the colours that the window under it wears by then (not those it began in), and a window
/// that lets go while another took the library up after it, or that held nothing, gives nothing back.
#[gpui_kit::test]
fn the_library_goes_back_to_the_window_that_still_holds_it_when_the_newest_lets_go(cx: &mut TestAppContext) {
    use crate::theme::{hold_library, library_is_open_to, library_released, library_wears};
    let (a, b, c, idle) = cx.update(|cx| (cx.new(|_| ()), cx.new(|_| ()), cx.new(|_| ()), cx.new(|_| ())));
    let (began, moved) = (Theme::from_scheme(schemes::default_for(Appearance::Dark)), Theme::from_scheme(schemes::default_for(Appearance::Light)));
    let (other, third) = (Theme::from_scheme(nord()), Theme::from_scheme(schemes::find("dracula").expect("Dracula is built in")));
    let take = |cx: &mut TestAppContext, window: &Entity<()>, worn: &Theme| {
        cx.update(|cx| {
            let hold = hold_library(window.entity_id(), cx);
            library_wears(window.entity_id(), worn, cx);
            hold
        })
    };
    let hold_a = take(cx, &a, &began);
    let hold_b = take(cx, &b, &other);
    // The window under is dressed again while the one above has the library: it keeps what it wears now, painted or not.
    cx.update(|cx| library_wears(a.entity_id(), &moved, cx));
    cx.update(|cx| {
        assert!(library_is_open_to(b.entity_id(), cx) && !library_is_open_to(a.entity_id(), cx), "the one that took it up last has it");
        assert_eq!(library_released(idle.entity_id(), cx), None, "a window that held nothing gives nothing back");
        assert!(library_is_open_to(b.entity_id(), cx), "and takes nothing from the one that has it");
    });
    // The newest lets go: the library goes back to the colours the window under it wears now.
    drop(hold_b);
    cx.update(|cx| {
        assert_eq!(library_released(b.entity_id(), cx), Some(moved), "the colours of the window that still holds it, as it wears them now");
        assert!(library_is_open_to(a.entity_id(), cx) && !library_is_open_to(b.entity_id(), cx), "and that window has the library");
    });
    // Three windows: the one in the middle lets go first and the library stays with the one above it; when that one lets go, it goes to the oldest.
    let hold_b = take(cx, &b, &other);
    let hold_c = take(cx, &c, &third);
    drop(hold_b);
    cx.update(|cx| {
        assert_eq!(library_released(b.entity_id(), cx), None, "the window that took it up before the newest does not give the library back: the newest has it");
        assert!(library_is_open_to(c.entity_id(), cx), "which stays with the newest");
    });
    drop(hold_c);
    cx.update(|cx| {
        assert_eq!(library_released(c.entity_id(), cx), Some(moved), "the newest lets go and the one in the middle is gone: the oldest that still holds it has it back");
    });
    // The last lets go: nothing is left to give back, and every window paints the library again.
    drop(hold_a);
    cx.update(|cx| {
        assert_eq!(library_released(a.entity_id(), cx), None, "no window is left that tries colours on");
        assert!(library_is_open_to(a.entity_id(), cx) && library_is_open_to(c.entity_id(), cx), "every window paints it again");
    });
}

/// Two windows have the picker on a look at the same time, and the one whose picker moved last puts its look back (Esc): the library goes back to the colours of the look the other picker is still on, and is not left
/// in those of the look that was put back, which the window of that picker would be drawn in. Put away too, that picker leaves the library in the look its window is back in.
#[gpui_kit::test]
fn the_library_goes_back_to_the_look_the_picker_of_the_other_window_is_still_on_when_one_picker_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let _settings = ConfigHere::held("picker-both-windows", "");
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    picks_look_in(cx, o.handle, &first, "nord");
    picks_look_in(cx, o.handle, &far, "nord");
    let (before, far_before) = (theme_of(cx, &first), theme_of(cx, &far));
    tries_look_in(cx, &o, &first, Some("dracula"));
    assert_library_is_worn_by(cx, &first, "the picker of the first window is on a look: the library is in its colours");
    tries_look_in(cx, &o, &far, Some("solarized-light"));
    assert_eq!(theme_of(cx, &far).scheme, "solarized-light", "the picker of the other window is on a look of its own");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "and the first is still on its look");
    assert_library_is_worn_by(cx, &far, "the window whose picker moved last has the library");
    tries_look_in(cx, &o, &far, None);
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&far_before), "Esc puts the other window back in the look it was in");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "and the first window's picker is still on its look");
    assert_library_is_worn_by(cx, &first, "the library goes back to the look that picker is on, and does not stay in the colours of the look that was put back");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "the first window is back in the look it was in");
    assert_library_is_worn_by(cx, &first, "and the library paints the look that window is back in");
}

/// The window of an agent that is out is closed (its red button) while its picker is on a look: what was only tried goes with the window, and the library, which every window shares, is left in the colours of the
/// look that the window which stays wears, and not in those of the look that was tried. While the picker is on the look the library is not in its colours either (changed to this fact from the
/// library being in them): the window the agent came from draws its menus, fields and warnings with the same library and is to wear none of what is only tried.
#[gpui_kit::test]
fn closing_the_window_of_an_agent_while_its_picker_is_on_a_look_leaves_the_library_in_the_colours_of_the_window_that_stays(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let _settings = ConfigHere::held("picker-closed-agent-window", "");
    let (agent_window, agent) = two_threads_one_out(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    let library_before = library(cx);
    agent_window
        .update(cx, |_, window, cx| agent.update(cx, |ws, cx| ws.try_choice(ThemeChoice::from_word("solarized-light"), window, cx)))
        .expect("the window is open");
    cx.run_until_parked();
    let tried = theme_of(cx, &agent);
    assert_eq!(tried.scheme, "solarized-light", "the picker of the window of the agent is on a look");
    assert_eq!(library(cx), library_before, "and the library is as it was: the window the agent came from is not to wear what is only tried");
    assert_ne!(library(cx), library_of(cx, &tried), "so it is not in the colours of that look");
    assert_eq!(theme_of(cx, &first).scheme, before.scheme, "while the window the agent came from stays in the look it was in");
    assert!(cx.update(crate::workspace::agent_window::give_back_newest), "the window is closed with its picker on the look");
    cx.run_until_parked();
    assert_eq!(theme_of(cx, &first).scheme, before.scheme, "the window that stays is where it was");
    assert_library_is_worn_by(cx, &first, "and the library is in its colours, not left in those of the look that the closed window tried");
}

/// The picker is on a look in the first window while the window of an agent that was taken out is open. The two windows draw their menus, the selection of their fields and their warnings with the one
/// library, so a look that is only tried, on the other side of light and dark as well, is kept out of it: the window beside it is as it was at each step, Esc leaves the library where it was, and only
/// Enter, which keeps the look, puts the look in it.
#[gpui_kit::test]
fn a_look_that_the_picker_tries_is_kept_out_of_the_library_while_an_agent_window_is_open_and_only_enter_puts_it_in(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let _settings = ConfigHere::held("picker-with-an-agent-window", "");
    let (_agent_window, agent) = two_threads_one_out(cx, &o);
    let first = local(cx, &o);
    let (before, agent_before) = (theme_of(cx, &first), theme_of(cx, &agent));
    // The library as a window that is dressed in the look leaves it: what each step is compared with.
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    // The picker moves onto a look, onto one of the other side and back.
    for word in ["dracula", "solarized-light", "dracula"] {
        tries_look_in(cx, &o, &first, Some(word));
        assert_eq!(theme_of(cx, &first).scheme, word, "the window wears the look that the picker is on");
        assert_eq!(library(cx), library_before, "{word}: what is only tried is not in the library, so the window beside it draws its menus, fields and warnings as it did");
    }
    assert_ne!(surfaces(&theme_of(cx, &first)), surfaces(&before), "the window itself wears it, on the Terminal, in the code and in the chrome");
    assert_eq!(surfaces(&theme_of(cx, &agent)), surfaces(&agent_before), "and the window beside it wears none of it");
    // Esc.
    tries_look_in(cx, &o, &first, None);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "Esc puts the window back in the look it was in: the Terminal, the code and the chrome");
    assert_eq!(library(cx), library_before, "and the library is as it was");
    // The picker is on the look again, and Enter: the look is kept first, and the picker going away puts nothing back over it, as the palette does it.
    tries_look_in(cx, &o, &first, Some("dracula"));
    assert_eq!(library(cx), library_before, "the picker is on the look again and the library is still as it was");
    ask(cx, &o, |shell, window, cx| {
        shell.local().update(cx, |ws, cx| {
            ws.keep_scheme("dracula", window, cx);
            ws.untry_choice(window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "Enter keeps the look");
    assert_library_is_worn_by(cx, &first, "and the library is in the colours of the look that was kept, which the window wears as the picker showed it");
    assert_ne!(library(cx), library_before, "the first time the library moves");
}

/// A shared theme is looked at in the first window while the window of an agent that was taken out is open, and the sheet is put away with Discard: nothing of the file was in the library, and the library, the
/// look of the first window and the look of the window beside it are as they were. The look is not kept.
#[gpui_kit::test]
fn discarding_a_shared_theme_while_an_agent_window_is_open_leaves_the_library_and_both_windows_as_they_were(cx: &mut TestAppContext) {
    let reading = shared_theme(&crate::testkit::import::tests_folder("discard-with-an-agent-window"));
    let o = opened(cx, nord());
    let (_agent_window, agent) = two_threads_one_out(cx, &o);
    let first = local(cx, &o);
    let (before, agent_before) = (theme_of(cx, &first), theme_of(cx, &agent));
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    assert_ne!(surfaces(&theme_of(cx, &first)), surfaces(&before), "on the Terminal, in the code and in the chrome");
    assert_eq!(surfaces(&theme_of(cx, &agent)), surfaces(&agent_before), "and the window beside it wears none of it");
    assert_eq!(library(cx), library_before, "the library, which that window draws its menus, fields and warnings with, is as it was");
    close_the_sheet(cx, &o);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "put away, the window is in the look it began with: the Terminal, the code and the chrome");
    assert_eq!(surfaces(&theme_of(cx, &agent)), surfaces(&agent_before), "and the window beside it never moved");
    assert_eq!(library(cx), library_before, "the library is as it was");
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}

/// Save over a shared theme that is looked at while the window of an agent that was taken out is open: the library is as it was while the file is only looked at, and it is Save that puts the look that was kept in
/// it, which the window wears as it was looked at.
#[gpui_kit::test]
fn saving_a_shared_theme_while_an_agent_window_is_open_puts_the_look_that_was_kept_in_the_library(cx: &mut TestAppContext) {
    let files = crate::testkit::import::tests_folder("saving-with-an-agent-window-files");
    let looks = crate::testkit::import::tests_folder("saving-with-an-agent-window-looks");
    let reading = shared_file(&files, "dusk-harbor.jsonc", SHARED);
    let config = Config { theme: ThemeChoice::from_word("nord"), ..Config::default() };
    let o = opened_with(cx, nord(), config);
    let _settings = ConfigHere::held("saving-with-an-agent-window", "theme = \"nord\"\n");
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    let (_agent_window, agent) = two_threads_one_out(cx, &o);
    let first = local(cx, &o);
    let (before, agent_before) = (theme_of(cx, &first), theme_of(cx, &agent));
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    assert_ne!(surfaces(&tried), surfaces(&before), "on the Terminal, in the code and in the chrome");
    assert_eq!(surfaces(&theme_of(cx, &agent)), surfaces(&agent_before), "and the window beside it wears none of it");
    assert_eq!(library(cx), library_before, "the library, which that window draws its menus, fields and warnings with, is as it was");
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |sheet, cx| sheet.press_save(cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(the_sheet(cx, &o).is_none(), "saving puts the sheet away");
    let written: Vec<String> = std::fs::read_dir(&looks).expect("the folder of looks").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(written.len(), 1, "the look is one file of the folder of looks: {written:?}");
    let id = written[0].strip_suffix(".toml").unwrap_or_else(|| panic!("a file of a look: {written:?}")).to_string();
    let saved = schemes::find(&id).expect("the look is in the list now");
    let kept = theme_of(cx, &first);
    assert_eq!(kept.scheme, saved.id, "the window wears what was kept");
    assert_eq!(surfaces(&kept), surfaces(&tried), "as it was looked at: the Terminal, the code and the chrome");
    assert_library_is_worn_by(cx, &first, "and the library is in its colours now that they are kept");
    assert_ne!(library(cx), library_before, "which is the first time the library moves");
}

/// The settings point at a look in the first window and the look is then picked there (`choose_theme`, where Enter in the picker is `keep_scheme`), while the window of an agent that was taken out is open: the
/// window wears the look already, and the library, which was kept out of it while the look was only tried, is put in the look by the pick.
#[gpui_kit::test]
fn a_look_that_the_settings_point_at_and_then_pick_is_put_in_the_library_while_an_agent_window_is_open(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let (_agent_window, _agent) = two_threads_one_out(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    tries_look_in(cx, &o, &first, Some("dracula"));
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the window wears the look that the settings point at");
    assert_eq!(library(cx), library_before, "and the library is as it was");
    ask(cx, &o, |shell, window, cx| shell.local().update(cx, |ws, cx| ws.choose_theme(ThemeChoice::from_word("dracula"), window, cx)));
    cx.run_until_parked();
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the pick keeps the look the window wears");
    assert_library_is_worn_by(cx, &first, "and the library is in the colours of that look, which is the first time it moves");
    assert_ne!(library(cx), library_before, "so it is no longer as it was");
}

/// The settings window is open beside the first window, whose sheet tries colours on: the settings window is dressed in the look the first window keeps and not in what the sheet tries, and draws its
/// menus, fields and warnings with the library, so the library is as it was while the colours are tried and when the sheet is put away.
#[gpui_kit::test]
fn colours_that_the_sheet_tries_are_kept_out_of_the_library_while_the_settings_window_is_open(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#fdf6e3");
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID, "the first window wears the colours that are typed");
    assert_eq!(settings_wear(cx, &o), before.scheme, "while the settings window stays in the look the first window keeps");
    assert_eq!(library(cx), library_before, "and the library, which that window draws its menus, fields and warnings with, is as it was");
    close_the_sheet(cx, &o);
    assert_eq!(theme_of(cx, &first).scheme, before.scheme, "put away, the first window is back in its look");
    assert_eq!(settings_wear(cx, &o), before.scheme, "and the settings window never left it");
    assert_eq!(library(cx), library_before, "and the library is as it was");
}

/// The settings point at a look while the settings window is open: it wears the look beside the first window, so the library, which both draw their menus, fields and warnings with, is in its colours, and
/// it is as it was when the pointer leaves.
#[gpui_kit::test]
fn a_look_that_the_settings_point_at_is_in_the_library_for_the_first_window_and_the_settings_window_alike(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    ask(cx, &o, |shell, window, cx| shell.try_looks(Some(ThemeChoice::from_word("dracula")), window, cx));
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the first window wears the look that the settings point at");
    assert_eq!(settings_wear(cx, &o), "dracula", "and the settings window wears it beside it");
    assert_library_is_worn_by(cx, &first, "so the library is in the colours of that look for both");
    assert_ne!(library(cx), library_before, "which is not what it was");
    ask(cx, &o, |shell, window, cx| shell.try_looks(None, window, cx));
    assert_eq!(settings_wear(cx, &o), before.scheme, "the pointer leaves and the settings window is back in its look");
    assert_eq!(library(cx), library_before, "and so is the library");
}

// ---- the window of an agent is taken out after a look was tried, in the first window alone ----

/// A window is made while windows try colours on: each window that still holds the library is told the colours the library goes back to, which are the look that is kept and not what it tried, so that
/// when the newest lets go the library is painted with them. Where no window holds the library there is nothing to tell.
#[gpui_kit::test]
fn a_new_window_tells_the_windows_that_hold_the_library_the_colours_it_goes_back_to(cx: &mut TestAppContext) {
    use crate::theme::{hold_library, library_falls_back_to, library_released, library_wears};
    let (a, b) = cx.update(|cx| (cx.new(|_| ()), cx.new(|_| ())));
    let (saved, tried) = (Theme::from_scheme(nord()), Theme::from_scheme(schemes::find("dracula").expect("Dracula is built in")));
    assert!(!cx.update(|cx| library_falls_back_to(&saved, cx)), "no window holds the library: there is nothing to tell");
    let take = |cx: &mut TestAppContext, window: &Entity<()>| {
        cx.update(|cx| {
            let hold = hold_library(window.entity_id(), cx);
            library_wears(window.entity_id(), &tried, cx);
            hold
        })
    };
    let hold_a = take(cx, &a);
    let hold_b = take(cx, &b);
    assert!(cx.update(|cx| library_falls_back_to(&saved, cx)), "windows hold the library: they are told the colours it goes back to");
    drop(hold_b);
    cx.update(|cx| {
        assert_eq!(library_released(b.entity_id(), cx), Some(saved), "the newest lets go: the library goes back to the look that is kept, not to what the window under it tried");
    });
    drop(hold_a);
    assert!(!cx.update(|cx| library_falls_back_to(&saved, cx)), "every hold is let go of: there is nothing to tell");
}

/// The picker is on a look in the first window with no other window open, so what it tries is in the library, and only then the window of an agent is taken out. The library goes back to the look that is
/// kept before the new window is drawn, and that window wears the look too; the first window goes on wearing what the picker shows, what the picker moves on to afterwards stays out of the library, and Esc puts the first
/// window back in the look it was in with the library as it is.
#[gpui_kit::test]
fn an_agent_window_taken_out_while_the_picker_is_on_a_look_is_drawn_in_the_kept_look_and_esc_leaves_the_library_in_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    two_threads(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    tries_look_in(cx, &o, &first, Some("dracula"));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, "dracula", "the window wears the look that the picker is on");
    assert_library_is_worn_by(cx, &first, "with no other window open the library is in the colours of that look");
    assert_ne!(library(cx), library_before, "which are not those of the look that is kept");
    // The window of the agent is taken out now.
    let (_agent_window, agent) = take_out_the_second(cx, &o);
    let drawn = theme_of(cx, &agent);
    assert_eq!(drawn.scheme, before.scheme, "the new window wears the look that is kept and not the one that is tried");
    assert_ne!(surfaces(&drawn), surfaces(&tried), "on the Terminal, in the code and in the chrome");
    assert_library_is_worn_by(cx, &agent, "and the library, which it draws its menus, fields and warnings with, is in its colours, which are those of the look that is kept");
    assert_ne!(library(cx), library_of(cx, &tried), "and not in the colours of the look that is tried");
    let restored = library(cx);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&tried), "the first window goes on wearing what the picker shows");
    // The picker moves on, to the other side as well: what is only tried stays out of the library now that the new window is open.
    for word in ["solarized-light", "dracula"] {
        tries_look_in(cx, &o, &first, Some(word));
        assert_eq!(theme_of(cx, &first).scheme, word, "the window wears the look that the picker is on");
        assert_eq!(library(cx), restored, "{word}: what is only tried is not in the library, so the new window draws its menus, fields and warnings as it did");
    }
    assert_eq!(surfaces(&theme_of(cx, &agent)), surfaces(&drawn), "and the new window wears none of it");
    // Esc.
    tries_look_in(cx, &o, &first, None);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "Esc puts the first window back in the look it was in: the Terminal, the code and the chrome");
    assert_eq!(surfaces(&theme_of(cx, &agent)), surfaces(&drawn), "the new window never moved");
    assert_eq!(library(cx), library_before, "and the library is as it was");
}

/// The same, and the picker is put away with Enter: the look is kept, the first window wears it as the picker showed it, the window of the agent follows it, and the library is in its colours for both. The look
/// was not in the library when the new window came up, and the library moves for the first time when the look is kept.
#[gpui_kit::test]
fn an_agent_window_taken_out_while_the_picker_is_on_a_look_is_drawn_in_the_kept_look_and_enter_puts_the_look_in_both_windows(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let _settings = ConfigHere::held("picker-before-an-agent-window-enter", "");
    two_threads(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    tries_look_in(cx, &o, &first, Some("dracula"));
    assert_ne!(library(cx), library_before, "with no other window open the library is in the colours of the look that is tried");
    let (_agent_window, agent) = take_out_the_second(cx, &o);
    assert_eq!(theme_of(cx, &agent).scheme, before.scheme, "the new window wears the look that is kept and not the one that is tried");
    assert_library_is_worn_by(cx, &agent, "and the library is back in its colours when it comes up");
    let restored = library(cx);
    // The picker moves on to a look of the other side and back to the one it began on: nothing of it is in the library now that the new window is open.
    for word in ["solarized-light", "dracula"] {
        tries_look_in(cx, &o, &first, Some(word));
        assert_eq!(theme_of(cx, &first).scheme, word, "the window wears the look that the picker is on");
        assert_eq!(library(cx), restored, "{word}: what is only tried is not in the library, so the new window draws its menus, fields and warnings as it did");
    }
    // Enter: the look is kept first, and the picker going away puts nothing back over it, as the palette does it.
    ask(cx, &o, |shell, window, cx| {
        shell.local().update(cx, |ws, cx| {
            ws.keep_scheme("dracula", window, cx);
            ws.untry_choice(window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "Enter keeps the look");
    assert_eq!(theme_of(cx, &agent).scheme, "dracula", "and the window of the agent wears it as the first window does");
    assert_library_is_worn_by(cx, &first, "the library is in the colours of the look that was kept, which the first window wears as the picker showed it");
    assert_library_is_worn_by(cx, &agent, "and the window of the agent draws its menus, fields and warnings with it");
    assert_ne!(library(cx), restored, "the first time the library moves since the new window came up");
}

/// A shared theme is looked at in the first window alone, so that it is in the library, and only then the window of an agent is taken out: that window wears the look that is kept, the library is back in its
/// colours, and Discard, which puts the sheet away, leaves the first window, the new window and the library in the look that is kept. Nothing of the file is kept.
#[gpui_kit::test]
fn a_shared_theme_looked_at_before_an_agent_window_is_taken_out_is_not_worn_by_it_and_discard_leaves_the_library_as_it_was(cx: &mut TestAppContext) {
    let reading = shared_theme(&crate::testkit::import::tests_folder("discard-before-an-agent-window"));
    let o = opened(cx, nord());
    two_threads(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    assert_library_is_worn_by(cx, &first, "with no other window open the library is in its colours");
    assert_ne!(library(cx), library_before, "which are not those of the look that is kept");
    let (_agent_window, agent) = take_out_the_second(cx, &o);
    let drawn = theme_of(cx, &agent);
    assert_eq!(drawn.scheme, before.scheme, "the new window wears the look that is kept and not the shared theme");
    assert_ne!(surfaces(&drawn), surfaces(&tried), "on the Terminal, in the code and in the chrome");
    assert_library_is_worn_by(cx, &agent, "and the library, which it draws its menus, fields and warnings with, is back in its colours, which are those of the look that is kept");
    assert_ne!(library(cx), library_of(cx, &tried), "and not in the colours of the shared theme");
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&tried), "while the first window goes on wearing the shared theme that it looks at");
    close_the_sheet(cx, &o);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "put away, the first window is in the look it began with: the Terminal, the code and the chrome");
    assert_eq!(surfaces(&theme_of(cx, &agent)), surfaces(&drawn), "and the new window never moved");
    assert_eq!(library(cx), library_before, "the library is as it was");
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}

/// Save over a shared theme that is looked at in the first window alone, with the window of an agent taken out only after: that window wears the look that is kept and the library is back in its colours while the
/// file is only looked at, and it is Save that puts the look that was kept in the library, which the first window wears as it was looked at.
#[gpui_kit::test]
fn saving_a_shared_theme_looked_at_before_an_agent_window_is_taken_out_puts_the_look_that_was_kept_in_the_library(cx: &mut TestAppContext) {
    let files = crate::testkit::import::tests_folder("saving-before-an-agent-window-files");
    let looks = crate::testkit::import::tests_folder("saving-before-an-agent-window-looks");
    let reading = shared_file(&files, "dusk-harbor.jsonc", SHARED);
    let config = Config { theme: ThemeChoice::from_word("nord"), ..Config::default() };
    let o = opened_with(cx, nord(), config);
    let _settings = ConfigHere::held("saving-before-an-agent-window", "theme = \"nord\"\n");
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    two_threads(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    assert_ne!(library(cx), library_before, "with no other window open the library is in its colours");
    let (_agent_window, agent) = take_out_the_second(cx, &o);
    assert_eq!(theme_of(cx, &agent).scheme, before.scheme, "the new window wears the look that is kept and not the shared theme");
    assert_library_is_worn_by(cx, &agent, "and the library is back in its colours when it comes up");
    assert_ne!(library(cx), library_of(cx, &tried), "and not in the colours of the shared theme");
    let restored = library(cx);
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |sheet, cx| sheet.press_save(cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(the_sheet(cx, &o).is_none(), "saving puts the sheet away");
    let written: Vec<String> = std::fs::read_dir(&looks).expect("the folder of looks").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(written.len(), 1, "the look is one file of the folder of looks: {written:?}");
    let id = written[0].strip_suffix(".toml").unwrap_or_else(|| panic!("a file of a look: {written:?}")).to_string();
    let saved = schemes::find(&id).expect("the look is in the list now");
    let kept = theme_of(cx, &first);
    assert_eq!(kept.scheme, saved.id, "the window wears what was kept");
    assert_eq!(surfaces(&kept), surfaces(&tried), "as it was looked at: the Terminal, the code and the chrome");
    assert_library_is_worn_by(cx, &first, "and the library is in its colours now that they are kept");
    assert_ne!(library(cx), restored, "which is the first time the library moves since the new window came up");
}

// ---- the settings window is opened after a look was tried, in the first window alone ----

/// The picker of looks moves onto the look `word` in the window `workspace`, as the palette does at each row it reaches (`tries_look_in` is the settings pointing at a row, which the settings window wears as well).
fn picker_on(cx: &mut TestAppContext, o: &Opened, workspace: &Entity<Workspace>, word: &'static str) {
    o.handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.preview_for_test(word, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The settings are opened, as the key or the menu does it.
fn open_the_settings_window(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| shell.open_settings(window, cx));
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_some()), "the settings window is open");
}

/// The picker is on a look in the first window with no other window open, so what it tries is in the library, and only then the settings are opened. The settings window is made in the look that is kept and the library
/// goes back to that look before the window draws; the first window goes on wearing what the picker shows, what the picker moves on to afterwards stays out of the library and out of the settings window, and Esc puts the
/// first window back in the look it was in with the settings window and the library as they were.
#[gpui_kit::test]
fn the_settings_opened_while_the_picker_is_on_a_look_are_made_in_the_kept_look_and_esc_leaves_them_and_the_library_in_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    picker_on(cx, &o, &first, "dracula");
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, "dracula", "the window wears the look that the picker is on");
    assert_library_is_worn_by(cx, &first, "with no other window open the library is in the colours of that look");
    assert_ne!(library(cx), library_before, "which are not those of the look that is kept");
    assert_eq!(first.read_with(cx, |ws, _| ws.kept_theme()), before, "what the window keeps while it tries is the theme it had before it tried");
    // The settings are opened now.
    open_the_settings_window(cx, &o);
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window is made in the look that is kept and not in the one that is tried");
    assert_eq!(library(cx), library_before, "and the library, which it draws its menus, fields and warnings with, is back in the colours of that look");
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&tried), "the first window goes on wearing what the picker shows");
    // The picker moves on, to the other side as well: what is only tried stays out of the library and out of the settings window now that it is open.
    for word in ["solarized-light", "dracula"] {
        picker_on(cx, &o, &first, word);
        assert_eq!(theme_of(cx, &first).scheme, word, "the window wears the look that the picker is on");
        assert_eq!(settings_wear(cx, &o), before.scheme, "{word}: the settings window wears none of it");
        assert_eq!(library(cx), library_before, "{word}: what is only tried is not in the library");
    }
    // Esc.
    tries_look_in(cx, &o, &first, None);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "Esc puts the first window back in the look it was in: the Terminal, the code and the chrome");
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window never moved");
    assert_eq!(library(cx), library_before, "and the library is as it was");
}

/// The same, and the picker is put away with Enter: the look is kept, the first window wears it as the picker showed it, the settings window, which was in the look that was kept, takes it up, and the library is in
/// its colours for both. The look was not in the library when the settings window came up, and the library moves for the first time when the look is kept.
#[gpui_kit::test]
fn the_settings_opened_while_the_picker_is_on_a_look_are_made_in_the_kept_look_and_enter_puts_the_look_in_both_windows(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let _settings = ConfigHere::held("settings-after-the-picker-enter", "");
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    picker_on(cx, &o, &first, "dracula");
    assert_ne!(library(cx), library_before, "with no other window open the library is in the colours of the look that is tried");
    open_the_settings_window(cx, &o);
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window is made in the look that is kept and not in the one that is tried");
    assert_eq!(library(cx), library_before, "and the library is back in the colours of that look when it comes up");
    // The picker moves on to a look of the other side and back to the one it began on: nothing of it is in the library now that the settings window is open.
    for word in ["solarized-light", "dracula"] {
        picker_on(cx, &o, &first, word);
        assert_eq!(theme_of(cx, &first).scheme, word, "the window wears the look that the picker is on");
        assert_eq!(library(cx), library_before, "{word}: what is only tried is not in the library, so the settings window draws its menus, fields and warnings as it did");
    }
    // Enter: the look is kept first, and the picker going away puts nothing back over it, as the palette does it.
    ask(cx, &o, |shell, window, cx| {
        shell.local().update(cx, |ws, cx| {
            ws.keep_scheme("dracula", window, cx);
            ws.untry_choice(window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "Enter keeps the look");
    assert_eq!(settings_wear(cx, &o), "dracula", "and the settings window wears it as the first window does");
    assert_library_is_worn_by(cx, &first, "the library is in the colours of the look that was kept, which both windows wear");
    assert_ne!(library(cx), library_before, "the first time the library moves since the settings window came up");
}

/// The same with a theme that was imported and is under review in the first window: the settings opened after the review began are made in the look that is kept, with the library back in it, the first window
/// goes on wearing the imported theme, and Discard, which puts the sheet away, leaves the first window, the settings window and the library in the look that is kept. Nothing of the file is kept.
#[gpui_kit::test]
fn the_settings_opened_while_an_imported_theme_is_under_review_are_made_in_the_kept_look_and_discard_leaves_them_and_the_library_in_it(cx: &mut TestAppContext) {
    let reading = shared_theme(&crate::testkit::import::tests_folder("settings-after-the-review-discard"));
    let o = opened(cx, nord());
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the imported theme while it is looked at");
    assert_library_is_worn_by(cx, &first, "with no other window open the library is in its colours");
    assert_ne!(library(cx), library_before, "which are not those of the look that is kept");
    open_the_settings_window(cx, &o);
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window is made in the look that is kept and not in the imported theme");
    assert_eq!(library(cx), library_before, "and the library is back in the colours of that look");
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&tried), "while the first window goes on wearing the imported theme that it looks at");
    close_the_sheet(cx, &o);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "put away, the first window is in the look it began with: the Terminal, the code and the chrome");
    assert_eq!(settings_wear(cx, &o), before.scheme, "and the settings window never moved");
    assert_eq!(library(cx), library_before, "the library is as it was");
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}

/// Save over an imported theme that is under review in the first window, with the settings opened only after: the settings window is made in the look that is kept and the library is back in it while the file is only
/// looked at, and it is Save that puts the look that was kept in the library, in the settings window and in the first window.
#[gpui_kit::test]
fn saving_an_imported_theme_under_review_when_the_settings_were_opened_after_puts_the_look_that_was_kept_in_both_windows(cx: &mut TestAppContext) {
    let files = crate::testkit::import::tests_folder("settings-after-the-review-files");
    let looks = crate::testkit::import::tests_folder("settings-after-the-review-looks");
    let reading = shared_file(&files, "dusk-harbor.jsonc", SHARED);
    let config = Config { theme: ThemeChoice::from_word("nord"), ..Config::default() };
    let o = opened_with(cx, nord(), config);
    let _settings = ConfigHere::held("settings-after-the-review-save", "theme = \"nord\"\n");
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the imported theme while it is looked at");
    assert_ne!(library(cx), library_before, "with no other window open the library is in its colours");
    open_the_settings_window(cx, &o);
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window is made in the look that is kept and not in the imported theme");
    assert_eq!(library(cx), library_before, "and the library is back in the colours of that look");
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |sheet, cx| sheet.press_save(cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(the_sheet(cx, &o).is_none(), "saving puts the sheet away");
    let written: Vec<String> = std::fs::read_dir(&looks).expect("the folder of looks").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(written.len(), 1, "the look is one file of the folder of looks: {written:?}");
    let id = written[0].strip_suffix(".toml").unwrap_or_else(|| panic!("a file of a look: {written:?}")).to_string();
    let saved = schemes::find(&id).expect("the look is in the list now");
    let kept = theme_of(cx, &first);
    assert_eq!(kept.scheme, saved.id, "the first window wears what was kept");
    assert_eq!(surfaces(&kept), surfaces(&tried), "as it was looked at: the Terminal, the code and the chrome");
    assert_eq!(settings_wear(cx, &o), saved.id, "and the settings window wears it too");
    assert_library_is_worn_by(cx, &first, "and the library is in its colours now that they are kept");
    assert_ne!(library(cx), library_before, "which is the first time the library moves since the settings window came up");
}

// ---- the settings are open already, the first window tries a look, and a setting changes or the system turns ----

/// The whole theme that the settings window is drawn in.
fn settings_theme(cx: &mut TestAppContext, o: &Opened) -> Theme {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().expect("the settings are open").read(cx).theme_for_test())
}

/// The settings window is open and the picker of looks is on a look in the first window, which keeps another: a setting is changed and the file is taken up. The settings window is dressed again in the
/// look that is kept with the change in it, and not in what the picker only tries; the library is as it was; and Esc puts the first window back in that same look, which both windows wear with the change.
#[gpui_kit::test]
fn a_setting_changed_while_the_picker_is_on_a_look_dresses_the_open_settings_in_the_kept_look_with_the_change_and_esc_puts_the_window_back_in_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    open_the_settings_window(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    picker_on(cx, &o, &first, "dracula");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the window wears the look that the picker is on");
    assert_eq!(library(cx), library_before, "and the library is kept out of it while the settings window is open");
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the picker is still on its look: the file taken up does not end it");
    let kept = first.read_with(cx, |ws, _| ws.kept_theme());
    assert_eq!(kept.scheme, before.scheme, "the look that the window keeps is the one it began with");
    assert_ne!(surfaces(&kept), surfaces(&before), "and the setting is in it");
    assert_eq!(settings_theme(cx, &o), kept, "the settings window is dressed in it, and not in the look that is only tried");
    assert_eq!(library(cx), library_before, "the library is as it was");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first), kept, "Esc puts the first window back in the look it keeps, with the setting in it");
    assert_eq!(settings_theme(cx, &o), kept, "which the settings window wears already");
    assert_library_is_worn_by(cx, &first, "and the library is in its colours, which are the ones it was given by the change");
}

/// The same with the sheet that edits a look instead of the picker: the colours it tries are the first window's alone while a setting is changed, and closing it leaves both windows in the look that is kept.
#[gpui_kit::test]
fn a_setting_changed_while_the_sheet_tries_colours_dresses_the_open_settings_in_the_kept_look_with_the_change_and_closing_puts_the_window_back_in_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    open_the_settings_window(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#fdf6e3");
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID, "the first window wears the colours that are typed");
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID, "the colours are the sheet's: the file taken up does not put Cursio's own look in their place");
    let kept = first.read_with(cx, |ws, _| ws.kept_theme());
    assert_eq!(kept.scheme, before.scheme, "the look that the window keeps is the one it began with");
    assert_ne!(surfaces(&kept), surfaces(&before), "and the setting is in it");
    assert_eq!(settings_theme(cx, &o), kept, "the settings window is dressed in it, and not in the colours of the sheet");
    assert_eq!(library(cx), library_before, "the library is as it was");
    close_the_sheet(cx, &o);
    assert_eq!(theme_of(cx, &first), kept, "put away, the first window is in the look it keeps, with the setting in it");
    assert_eq!(settings_theme(cx, &o), kept, "which the settings window wears already");
    assert_library_is_worn_by(cx, &first, "and the library is in its colours");
}

/// What a change is that is kept: a look that the file names while the picker is on another is worn by the window and by the open settings, the library is in its colours, and the picker's Esc leaves it there:
/// what was tried is in none of them at any step.
#[gpui_kit::test]
fn a_look_that_the_file_names_while_the_picker_is_on_another_is_worn_by_the_window_and_the_open_settings_and_esc_leaves_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    open_the_settings_window(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    picker_on(cx, &o, &first, "dracula");
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window wears none of what the picker tries");
    let config = Config { theme: ThemeChoice::from_word("solarized-light"), ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, "solarized-light", "the window wears the look that the file names, and the picker's look is gone from it");
    assert_eq!(settings_wear(cx, &o), "solarized-light", "and so does the settings window");
    assert_library_is_worn_by(cx, &first, "the library is in the colours of that look");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, "solarized-light", "Esc has nothing to put back over the look that was applied");
    assert_eq!(settings_wear(cx, &o), "solarized-light", "the settings window is where it was");
    assert_library_is_worn_by(cx, &first, "and so is the library");
}

/// The system turns while the settings are open and the picker is on a look in the first window, which follows the system: the window is in the look of the side that the system is on, the settings
/// and the library with it, and the picker's Esc leaves them there. What the picker tried is in neither at any step.
#[gpui_kit::test]
fn the_system_turning_while_the_picker_is_on_a_look_puts_the_side_in_the_window_and_the_open_settings_and_esc_leaves_it(cx: &mut TestAppContext) {
    let o = opened_with(cx, nord(), Config { theme: ThemeChoice::Auto, ..Config::default() });
    open_the_settings_window(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    picker_on(cx, &o, &first, "solarized-light");
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window wears none of what the picker tries");
    assert_eq!(library(cx), library_before, "and the library is as it was");
    let dark = schemes::default_for(Appearance::Dark);
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Dark, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, dark.id, "the window is in the look of the side that the system turned to");
    assert_eq!(settings_wear(cx, &o), dark.id, "and so is the settings window");
    assert_library_is_worn_by(cx, &first, "the library is in the colours of that look");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, dark.id, "Esc has nothing old to put back");
    assert_eq!(settings_wear(cx, &o), dark.id, "the settings window is where it was");
    assert_library_is_worn_by(cx, &first, "and so is the library");
}

/// The system turns to the side whose look is the very one that the picker is on: that look is the one that is kept now, so the window, the open settings and the library follow the system, and Esc does not
/// put back the look of the side that was left.
#[gpui_kit::test]
fn the_system_turning_to_the_side_of_the_look_the_picker_is_on_keeps_that_look_and_esc_does_not_put_back_the_side_that_was_left(cx: &mut TestAppContext) {
    let o = opened_with(cx, nord(), Config { theme: ThemeChoice::Auto, ..Config::default() });
    open_the_settings_window(cx, &o);
    let first = local(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Light, window, cx));
    let light = theme_of(cx, &first);
    assert_eq!(settings_wear(cx, &o), light.scheme, "the window follows the system to the light side, and so does the settings window");
    crate::testkit::look_surfaces::paint_library(cx, &light);
    let library_before = library(cx);
    let dark = schemes::default_for(Appearance::Dark);
    picker_on(cx, &o, &first, dark.id);
    assert_eq!(theme_of(cx, &first).scheme, dark.id, "the picker is on the look of the dark side while the system is light");
    assert_eq!(settings_wear(cx, &o), light.scheme, "the settings window wears none of it");
    assert_eq!(library(cx), library_before, "and the library is as it was");
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Dark, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, dark.id, "the system turned dark and the window is in the look of that side");
    assert_eq!(settings_wear(cx, &o), dark.id, "the settings window follows the system as the window does");
    assert_library_is_worn_by(cx, &first, "and the library is in the colours of that look");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, dark.id, "Esc does not put back the look of the side that was left");
    assert_eq!(settings_wear(cx, &o), dark.id, "the settings window is where it was");
    assert_library_is_worn_by(cx, &first, "and so is the library");
}

/// The system turns while the settings are open and the sheet tries colours in the first window, which follows the system: the colours of the sheet stay on the window and out of the settings and the library,
/// and when the sheet is put away the window takes up the side that the system turned to, with the settings and the library in its look.
#[gpui_kit::test]
fn the_system_turning_while_the_sheet_tries_colours_is_taken_up_by_the_window_and_the_open_settings_when_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened_with(cx, nord(), Config { theme: ThemeChoice::Auto, ..Config::default() });
    open_the_settings_window(cx, &o);
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    crate::testkit::look_surfaces::paint_library(cx, &before);
    let library_before = library(cx);
    open_the_sheet(cx, &o);
    typed(cx, &o, Well::Background, "#fdf6e3");
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Dark, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, TRYING_ID, "the system turning does not take the colours from under the sheet");
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window wears none of them");
    assert_eq!(library(cx), library_before, "and the library is as it was");
    close_the_sheet(cx, &o);
    let dark = schemes::default_for(Appearance::Dark);
    assert_eq!(theme_of(cx, &first).scheme, dark.id, "put away, the window takes up the side that the system turned to");
    assert_eq!(settings_wear(cx, &o), dark.id, "and so does the settings window");
    assert_library_is_worn_by(cx, &first, "the library is in the colours of that look");
}

/// The system turns while the settings are open and the picker is on a look in the first window, which has a look picked by hand: only the window of another computer follows the system. That window
/// turns, the picker's look stays on the first window alone, the settings window is not dressed in it, and Esc leaves the settings in the look that is kept.
#[gpui_kit::test]
fn the_system_turning_a_window_of_another_computer_while_the_picker_is_on_a_look_leaves_the_open_settings_in_the_kept_look(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened_with(cx, nord(), Config { theme: ThemeChoice::Auto, ..Config::default() });
    reach(cx, &o, "far-one");
    open_the_settings_window(cx, &o);
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    ask(cx, &o, |shell, window, cx| shell.local().update(cx, |ws, cx| ws.choose_theme(ThemeChoice::from_word("nord"), window, cx)));
    let before = theme_of(cx, &first);
    assert_eq!(before.scheme, "nord", "the first window has a look picked by hand and does not follow the system");
    crate::testkit::look_surfaces::paint_library(cx, &before);
    picker_on(cx, &o, &first, "dracula");
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window wears none of what the picker tries");
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Light, window, cx));
    let light = schemes::default_for(Appearance::Light);
    assert_eq!(theme_of(cx, &far).scheme, light.id, "the window of the other computer turns with the system");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the picker's look stays on the first window");
    assert_eq!(settings_wear(cx, &o), before.scheme, "and the settings window, dressed again because a window turned, is not dressed in it");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, "nord", "Esc puts the first window back in the look it keeps");
    assert_eq!(settings_wear(cx, &o), before.scheme, "which the settings window wears");
}

/// The settings, the first screen, the import and the help are open, and the picker is on a look of the light side in the first window, which keeps a dark look. The person picks dark in the window of
/// another computer, the side that the first window keeps: its picker goes on, so the windows that are dressed again for the side wear the look that is kept and not what the picker only tries, and Esc leaves
/// every one of them in it.
#[gpui_kit::test]
fn a_side_that_the_first_window_keeps_picked_in_another_window_while_its_picker_is_on_a_look_leaves_the_settings_and_the_sheets_in_the_kept_look_and_esc_leaves_them_there(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, nord());
    reach(cx, &o, "far-one");
    open_the_settings_window(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_import(None, window, cx));
    ask(cx, &o, |shell, window, cx| {
        let source = shell.local();
        shell.open_connection_help(&source, None, window, cx);
    });
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    let before = theme_of(cx, &first);
    assert_eq!((before.scheme, before.appearance), ("nord", Appearance::Dark), "the first window keeps a dark look");
    let light = schemes::default_for(Appearance::Light);
    picker_on(cx, &o, &first, light.id);
    assert_eq!(theme_of(cx, &first).scheme, light.id, "the picker is on a look of the light side");
    picks_side(cx, o.handle, &far, Appearance::Dark);
    assert_eq!(theme_of(cx, &first).scheme, light.id, "the side that the window keeps was picked: its picker goes on");
    let kept = (before.scheme, before.scheme, before.scheme);
    assert_eq!(settings_wear(cx, &o), before.scheme, "the settings window wears none of what is only tried");
    assert_eq!(the_sheets_wear(cx, &o), kept, "and neither do the sheets over the first window");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, before.scheme, "Esc puts the first window back in the look it keeps");
    assert_eq!(settings_wear(cx, &o), before.scheme, "which the settings window wears already");
    assert_eq!(the_sheets_wear(cx, &o), kept, "and so do the sheets");
}

/// The first screen, the import and the help are open and the picker is on a look in the first window: a setting is changed and the file is taken up. They are dressed again in the look that is kept and
/// not in what the picker only tries, and Esc puts the first window back in that look.
#[gpui_kit::test]
fn a_setting_changed_while_the_picker_is_on_a_look_dresses_the_open_sheets_in_the_kept_look_and_esc_leaves_them_in_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_import(None, window, cx));
    ask(cx, &o, |shell, window, cx| {
        let source = shell.local();
        shell.open_connection_help(&source, None, window, cx);
    });
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    picker_on(cx, &o, &first, "dracula");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the window wears the look that the picker is on");
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the picker is still on its look: the file taken up does not end it");
    let kept = (before.scheme, before.scheme, before.scheme);
    assert_eq!(the_sheets_wear(cx, &o), kept, "the sheets wear none of what is only tried");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, before.scheme, "Esc puts the first window back in the look it keeps");
    assert_eq!(the_sheets_wear(cx, &o), kept, "and they are in it already");
}

/// The system turns while the first screen and the import are open and the picker is on a look in the first window, which has a look picked by hand: only the window of another computer turns. The sheets over
/// the first window, dressed again because a window turned, wear the look that is kept and not what the picker only tries, and Esc leaves them in it.
#[gpui_kit::test]
fn the_system_turning_a_window_of_another_computer_while_the_picker_is_on_a_look_leaves_the_open_sheets_in_the_kept_look(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened_with(cx, nord(), Config { theme: ThemeChoice::Auto, ..Config::default() });
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    ask(cx, &o, |shell, window, cx| shell.local().update(cx, |ws, cx| ws.choose_theme(ThemeChoice::from_word("nord"), window, cx)));
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_import(None, window, cx));
    let before = theme_of(cx, &first);
    assert_eq!(before.scheme, "nord", "the first window has a look picked by hand and does not follow the system");
    picker_on(cx, &o, &first, "dracula");
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Light, window, cx));
    assert_eq!(theme_of(cx, &far).scheme, schemes::default_for(Appearance::Light).id, "the window of the other computer turns with the system");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the picker's look stays on the first window");
    assert_eq!((welcome_wears(cx, &o), import_wears(cx, &o)), (before.scheme, before.scheme), "the sheets, dressed again because a window turned, wear none of what is only tried");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, before.scheme, "Esc puts the first window back in the look it keeps");
    assert_eq!((welcome_wears(cx, &o), import_wears(cx, &o)), (before.scheme, before.scheme), "and they are in it already");
}

/// The first screen, the import and the help are opened while the picker is on a look in the first window: they are made in the look that is kept, as the settings window is, and Esc leaves them in it.
#[gpui_kit::test]
fn the_first_screen_the_import_and_the_help_opened_while_the_picker_is_on_a_look_are_made_in_the_kept_look_and_esc_leaves_them_in_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let first = local(cx, &o);
    let before = theme_of(cx, &first);
    picker_on(cx, &o, &first, "dracula");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "the window wears the look that the picker is on");
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_import(None, window, cx));
    ask(cx, &o, |shell, window, cx| {
        let source = shell.local();
        shell.open_connection_help(&source, None, window, cx);
    });
    let kept = (before.scheme, before.scheme, before.scheme);
    assert_eq!(the_sheets_wear(cx, &o), kept, "they are made in the look that is kept and not in what is only tried");
    tries_look_in(cx, &o, &first, None);
    assert_eq!(theme_of(cx, &first).scheme, before.scheme, "Esc puts the first window back in the look it keeps");
    assert_eq!(the_sheets_wear(cx, &o), kept, "and they are in it already");
}

/// What the hold is for: a window that looks at colours and has let go of the library, as every window did before there was a hold, loses the menus, the fields and the warnings of its look to the window beside it
/// that turns with the system, which paints the library over them.
#[gpui_kit::test]
fn without_the_hold_the_window_that_turns_with_the_system_paints_the_library_over_the_one_that_looks(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let reading = shared_theme(&crate::testkit::import::tests_folder("library-without-hold"));
    let (o, first, far) = two_windows_one_at_work(cx, NO_HOLD);
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    assert_library_is_worn_by(cx, &first, "while it holds the library the window that looks has its menus, fields and warnings in its colours");
    ask(cx, &o, |shell, _, cx| shell.local().update(cx, |ws, _| ws.let_go_of_library()));
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Light, window, cx));
    let (looked, turned) = (theme_of(cx, &first), theme_of(cx, &far));
    assert_eq!(turned.appearance, Appearance::Light, "the window beside it turns with the system");
    assert_ne!(surfaces(&looked), surfaces(&turned), "and wears another look than the one that is looked at");
    assert_library_is_worn_by(cx, &far, "with no hold the window that turned paints the library");
    assert_ne!(library(cx), library_of(cx, &looked), "and the library is no longer in the colours of the window that looks");
}

/// A light theme shared as one file, for the window that follows the system (the test platform is always light, so the look that is kept for light is the one that such a window wears once it is kept). It says its own reds,
/// yellows and errors in colours that are no failure and no warning, and names a file to build on, as `SHARED` does.
const SHARED_LIGHT: &str = r##"
// Paper Harbor, shared as one file.
{
    "name": "Paper Harbor",
    "type": "light",
    "include": "./not-followed.json",
    "colors": {
        "editor.background": "#f6f1e4",
        "editor.foreground": "#2b2f38",
        "editorCursor.foreground": "#b3541e",
        "editor.selectionBackground": "#9fb4d966",
        "terminal.ansiRed": "#ff00ff",
        "terminal.ansiYellow": "#00ffff",
        "editorError.foreground": "#ff00ff",
        "editorWarning.foreground": "#00ffff",
    },
}
"##;

/// The settings file of a test's own, named by `CURSIO_CONFIG` for as long as this is held, so that the Save of the sheet, which picks the look in the file, writes nothing of a person's. It is taken after the window
/// lock and given back before it.
struct ConfigHere {
    _folder: crate::testkit::scratch::Scratch,
    before: Option<std::ffi::OsString>,
}

impl ConfigHere {
    fn held(label: &str, settings: &str) -> ConfigHere {
        let folder = crate::testkit::scratch::Scratch::new(label);
        folder.create();
        std::fs::write(folder.path().join("config.toml"), settings).expect("the settings file of the test");
        let before = std::env::var_os("CURSIO_CONFIG");
        // SAFETY: it is given back when this is dropped, before the window lock is, and the only readers of the name in a window test are the window's own, which ask under the lock.
        unsafe { std::env::set_var("CURSIO_CONFIG", folder.path().join("config.toml")) };
        ConfigHere { _folder: folder, before }
    }
}

impl Drop for ConfigHere {
    fn drop(&mut self) {
        match self.before.take() {
            // SAFETY: as in `held`.
            Some(path) => unsafe { std::env::set_var("CURSIO_CONFIG", path) },
            // SAFETY: as in `held`.
            None => unsafe { std::env::remove_var("CURSIO_CONFIG") },
        }
    }
}

/// Save, the sheet's way to apply what it shows, is pressed over a shared theme that is looked at in the first window while a question waits and another computer is reached: the sheet is put away, the look is a
/// file of the folder of looks, and both windows come to wear what was looked at, on the Terminal, in the code and in the chrome, as the person saw it. The library paints with it, the question still waits, and the
/// sheet holds the library for no window any more.
fn save_a_shared_theme_over_two_windows(cx: &mut TestAppContext, config: Config, settings: &str, file: (&str, &str), pane: u32, folder: &str) {
    let _link = crate::terminal::pretend_link_up();
    let files = crate::testkit::import::tests_folder(&format!("{folder}-files"));
    let looks = crate::testkit::import::tests_folder(&format!("{folder}-looks"));
    let reading = shared_file(&files, file.0, file.1);
    let o = opened_with(cx, nord(), config);
    let _settings = ConfigHere::held(folder, settings);
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    begin(cx, &o, pane, &told(pane));
    let (before, far_before) = (theme_of(cx, &first), theme_of(cx, &far));
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    hear(cx, &o, pane, &asks_leave());
    sync(cx, &o);
    assert!(waits(cx, &o, pane), "the agent's question is in the queue");
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, TRYING_ID, "the window wears the shared theme while it is looked at");
    let (looked_at, was) = (surfaces(&tried), surfaces(&before));
    assert_ne!(looked_at.terminal, was.terminal, "the Terminal wears the file's colours");
    assert_ne!(looked_at.code, was.code, "and so does the code");
    assert_ne!(looked_at.chrome, was.chrome, "and so does the chrome");
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&far_before), "the other window wears none of it until it is kept");
    assert_library_is_worn_by(cx, &first, "and the library paints with the colours that are looked at");
    // The sheet's Save.
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |sheet, cx| sheet.press_save(cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(the_sheet(cx, &o).is_none(), "saving puts the sheet away");
    let written: Vec<String> = std::fs::read_dir(&looks).expect("the folder of looks").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(written.len(), 1, "the look is one file of the folder of looks: {written:?}");
    let id = written[0].strip_suffix(".toml").unwrap_or_else(|| panic!("a file of a look: {written:?}")).to_string();
    let saved = schemes::find(&id).expect("the look is in the list now");
    let (entered, away) = (theme_of(cx, &first), theme_of(cx, &far));
    assert_eq!((entered.scheme, away.scheme), (saved.id, saved.id), "both windows wear what was kept, now that it is kept");
    assert_eq!(surfaces(&entered), surfaces(&away), "and they wear it alike: the Terminal, the code and the chrome");
    assert_eq!(
        (keeps(&entered), keeps(&away)),
        (keeps(&tried), keeps(&tried)),
        "what a look keeps for warnings, questions, failures and successes is what it was when it was looked at, in both windows"
    );
    assert_library_is_worn_by(cx, &first, "the library paints with the look that was kept");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, saved.id, "which is the look that a save of the settings would write");
    assert!(waits(cx, &o, pane), "the question that waited while the colours were looked at still waits");
    picks_look_in(cx, o.handle, &far, "dracula");
    assert_library_is_worn_by(cx, &far, "kept, the sheet holds the library for no window: the window that is dressed next paints it");
    // What was kept is what was looked at: the last thing said, since it is the one that a difference between the sheet's own colours and a look made from the saved file would show.
    assert_eq!(surfaces(&entered), looked_at, "what Save keeps is what was looked at, on the Terminal, in the code and in the chrome");
}

/// Save in a window that follows the system, which is the window of a person who has never picked a look: the look is kept for the side of the file (light, which is what the test platform is in) and both windows go to it.
#[gpui_kit::test]
fn saving_a_shared_theme_in_windows_that_follow_the_system_keeps_what_was_looked_at_in_both(cx: &mut TestAppContext) {
    save_a_shared_theme_over_two_windows(cx, Config::default(), "", ("paper-harbor.jsonc", SHARED_LIGHT), SAVING_FOLLOWING, "saving-following");
}

/// Save in a window that has a look picked by hand: the look is kept as the window's own and the other window takes it up from the file.
#[gpui_kit::test]
fn saving_a_shared_theme_in_windows_that_have_a_look_picked_keeps_what_was_looked_at_in_both(cx: &mut TestAppContext) {
    let config = Config { theme: ThemeChoice::from_word("nord"), ..Config::default() };
    save_a_shared_theme_over_two_windows(cx, config, "theme = \"nord\"\n", ("dusk-harbor.jsonc", SHARED), SAVING_PICKED, "saving-picked");
}

/// A frame is drawn, so that the window has the handlers of what is on it, and the key `name` is pressed in the window as a person presses it.
fn press_key(cx: &mut TestAppContext, o: &Opened, name: &'static str) {
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.update_window(o.handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
}

/// Whether the sheet asks before it goes, as it says of itself.
fn sheet_asks(cx: &mut TestAppContext, o: &Opened) -> bool {
    sheet_says(cx, o).lines().any(|line| line.trim_start().starts_with("asking:"))
}

/// Esc, pressed over a shared theme that is looked at while another computer is open and an agent's question waits: the first asks and leaves every colour where it was (the Terminal, the code and the chrome of
/// the window, and what the library paints with), the second is Keep editing and leaves them too, and only Discard puts the look back in the window, with the other window never moved.
#[gpui_kit::test]
fn escape_over_a_shared_theme_asks_first_and_only_discarding_puts_the_look_back_in_that_window(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let reading = shared_theme(&crate::testkit::import::tests_folder("shared-theme-escape"));
    let (o, first, far) = two_windows_one_at_work(cx, ESCAPING);
    let (before, far_before) = (theme_of(cx, &first), theme_of(cx, &far));
    ask(cx, &o, move |shell, window, cx| shell.open_theme_review(reading, window, cx));
    hear(cx, &o, ESCAPING, &asks_leave());
    sync(cx, &o);
    let looked_at = surfaces(&theme_of(cx, &first));
    assert_ne!(looked_at, surfaces(&before), "the window wears the file's colours while it is looked at");
    press_key(cx, &o, "escape");
    assert!(the_sheet(cx, &o).is_some(), "the sheet is still open after the first Esc");
    assert!(sheet_asks(cx, &o), "Esc over colours that were not kept asks first: {}", sheet_says(cx, &o));
    assert_eq!(surfaces(&theme_of(cx, &first)), looked_at, "and while it asks the window still wears what is looked at");
    assert_library_is_worn_by(cx, &first, "and the library paints with it");
    press_key(cx, &o, "escape");
    assert!(the_sheet(cx, &o).is_some(), "the sheet is still open after Esc on the question");
    assert!(!sheet_asks(cx, &o), "Esc on the question is Keep editing: it asks nothing now");
    assert_eq!(surfaces(&theme_of(cx, &first)), looked_at, "and the colours are where they were");
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&far_before), "the other window has been as it was all along");
    assert!(waits(cx, &o, ESCAPING), "and the agent's question still waits");
    press_key(cx, &o, "escape");
    assert!(sheet_asks(cx, &o), "Esc asks again");
    // Discard, as the sheet says it.
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |_, cx| cx.emit(crate::theme_editor_ui::ThemeEditorEvent::Close))).expect("the window is open");
    assert!(the_sheet(cx, &o).is_none(), "the sheet is put away");
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "the Terminal, the code and the chrome of the window are the ones it began with");
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&far_before), "and the other window never moved");
    assert_library_is_worn_by(cx, &first, "put away, the library paints the look the window is back in");
    assert!(waits(cx, &o, ESCAPING), "the question that came while the colours were tried still waits");
    assert!(schemes::all().iter().all(|scheme| scheme.name != "Dusk Harbor"), "nothing of the file is kept");
}

// ---- the picker of looks, which tries a look on the same way, over two windows ----

/// The picker (or the settings pointing at a row) moves onto the look `word` in the window `workspace`, as it does at each row it reaches, or is put away without a choice (`None`), as Esc puts it away.
fn tries_look_in(cx: &mut TestAppContext, o: &Opened, workspace: &Entity<Workspace>, word: Option<&str>) {
    o.handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| match word {
                Some(word) => ws.try_choice(ThemeChoice::from_word(word), window, cx),
                None => ws.untry_choice(window, cx),
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The picker is on a look in the first window, which has a look picked by hand, while the window of another computer, which follows the system, turns with it. The library, which both windows share, stays in the
/// colours of the look the picker is on: Esc puts the window back in the look it was in and the library with it, and Enter keeps the look, in both windows, with the library in its colours and held for no window.
#[gpui_kit::test]
fn the_library_stays_in_the_colours_of_the_look_the_picker_is_on_when_another_window_turns_with_the_system_and_esc_and_enter_end_it_in_both_windows(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let _settings = ConfigHere::held("picker-two-windows", "");
    reach(cx, &o, "far-one");
    let (first, far) = (local(cx, &o), computer(cx, &o, 1));
    // The system does not move the first window now: a look that is picked is the person's word. The other window has none and follows.
    picks_look_in(cx, o.handle, &first, "nord");
    let (before, far_before) = (theme_of(cx, &first), theme_of(cx, &far));
    // The picker moves onto a look, and onto another, and back.
    tries_look_in(cx, &o, &first, Some("dracula"));
    tries_look_in(cx, &o, &first, Some("solarized-light"));
    tries_look_in(cx, &o, &first, Some("dracula"));
    let tried = theme_of(cx, &first);
    assert_eq!(tried.scheme, "dracula", "the window wears the look that the picker is on");
    assert_ne!(surfaces(&tried), surfaces(&before), "on the Terminal, in the code and in the chrome");
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&far_before), "and the window of the other computer wears none of it");
    assert_library_is_worn_by(cx, &first, "the menus, the selection of the fields and the warnings that the library paints are those of the look the picker is on");
    // The system turns to light: the window that follows it turns, and the window of the picker does not.
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Light, window, cx));
    let turned = theme_of(cx, &far);
    assert_eq!(turned.appearance, Appearance::Light, "the window of the other computer turns with the system");
    assert_eq!(theme_of(cx, &first).scheme, "dracula", "and the window that has a look picked stays on the look that the picker is on");
    assert_ne!(library(cx), library_of(cx, &turned), "the library is not in the colours of the window that turned");
    assert_library_is_worn_by(cx, &first, "it stays in the colours of the look the picker is on");
    // Esc.
    tries_look_in(cx, &o, &first, None);
    assert_eq!(surfaces(&theme_of(cx, &first)), surfaces(&before), "Esc puts the window back in the look it was in: the Terminal, the code and the chrome");
    assert_eq!(surfaces(&theme_of(cx, &far)), surfaces(&turned), "and the other window is where the system left it");
    assert_library_is_worn_by(cx, &first, "and the library paints the look the window is back in");
    // The picker is on the look again, and Enter: the look is kept first, and the picker going away puts nothing back over it, as the palette does it.
    tries_look_in(cx, &o, &first, Some("dracula"));
    assert_library_is_worn_by(cx, &first, "the library is in the colours of the look the picker is on again");
    ask(cx, &o, |shell, window, cx| {
        shell.local().update(cx, |ws, cx| {
            ws.keep_scheme("dracula", window, cx);
            ws.untry_choice(window, cx);
        })
    });
    cx.run_until_parked();
    let (entered, away) = (theme_of(cx, &first), theme_of(cx, &far));
    assert_eq!((entered.scheme, away.scheme), ("dracula", "dracula"), "Enter keeps the look, and the other window takes it up");
    assert_eq!(surfaces(&entered), surfaces(&away), "alike on the Terminal, in the code and in the chrome");
    assert_library_is_worn_by(cx, &first, "the library paints the look that was kept");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "dracula", "which is the look that is kept for the window");
    picks_look_in(cx, o.handle, &far, "nord");
    assert_library_is_worn_by(cx, &far, "kept, the picker holds the library for no window: the window that is dressed next paints it");
}
