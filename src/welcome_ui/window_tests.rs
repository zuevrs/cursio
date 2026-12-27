//! The welcome in GPUI's test context, over facts of its own: nothing of this Mac is looked at and no program is asked (a program of an
//! agent is never started), and every file that Continue writes is in a home of the test's own. What a click on the card or a key is, is
//! only heard from the window.

use super::*;
use crate::firstrun::Probe;
use crate::theme::Appearance;
use crate::welcome::Standing;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, InputEvent as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The controls of a window are known to one registry for the whole process: one window at a time reads it.
use crate::probe::{WindowGuard, lock_window};

/// An agent as the first run found it: here or not, and what it said of being signed in (`None`: it cannot say).
fn row(agent: Agent, here: bool, signed_in: Option<bool>) -> Row {
    Row {
        agent,
        here,
        program: here.then(|| PathBuf::from("/stand-in")),
        probe: Probe::Answered { version: Some("1.0".into()), signed_in },
        hooks: if here { Standing::Open } else { Standing::Absent },
    }
}

/// An agent that is here and signed in.
fn ready(agent: Agent) -> Row {
    row(agent, true, Some(true))
}

/// An agent that is not on this Mac.
fn away(agent: Agent) -> Row {
    row(agent, false, None)
}

/// An agent that is here and says that it is signed out.
fn signed_out(agent: Agent) -> Row {
    row(agent, true, Some(false))
}

/// A home of the test's own, empty, with the library's own skill in it: where everything that Continue writes goes.
fn home_of(name: &str) -> (PathBuf, Places) {
    let home = std::env::temp_dir().join(format!("cursio-welcome-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    (home, places)
}

/// The folder of an agent that is here, made (a program that was never run has none).
fn folder_of(home: &Path, agent: Agent) -> PathBuf {
    let folder = agent.spec().default_home_in(home);
    std::fs::create_dir_all(&folder).unwrap();
    // Mended to the new fact (the real look of Devin's card): Cursio puts its hooks into the file that Devin makes for itself (`config.json`) and never makes that file, so the folder of
    // a Devin that has run has it, with a key of its own in it as a person's has.
    if agent.id() == crate::vendors::VendorId::Devin {
        std::fs::write(folder.join("config.json"), "{\"version\": 1}\n").unwrap();
    }
    // Mended to the new fact (the hooks of Hermes Agent, 2026-11-22): Cursio puts its `hooks:` block into the `config.yaml` that Hermes makes for itself and never makes that file, so the folder of a
    // Hermes that has run has it, with keys of its own in it as a person's has.
    if agent.id() == crate::vendors::VendorId::Hermes {
        std::fs::write(folder.join("config.yaml"), "model:\n  default: glm-5.3-flash\n").unwrap();
    }
    folder
}

/// What a test leaves behind is taken away, a folder that was made unwritable included.
#[cfg(unix)]
fn finish(home: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    for entry in std::fs::read_dir(home).into_iter().flatten().flatten() {
        let _ = std::fs::set_permissions(entry.path(), std::fs::Permissions::from_mode(0o755));
    }
    let _ = std::fs::remove_dir_all(home);
}

/// On Windows no folder is made unwritable by a mode (the tests that do it are `cfg(unix)`): what a test leaves behind is taken away.
#[cfg(windows)]
fn finish(home: &Path) {
    let _ = std::fs::remove_dir_all(home);
}

/// The welcome over these agents, whose files are in `places` when there are any, in a window of this size, with its card at rest.
///
/// MENDED to the new fact that the card comes in as every sheet does (`controls::arrive`, `first_moments`): a card that is drawn the moment it opens is
/// clear and four points high, and a test that reads where a control stands, or presses it, reads the place of a card that is still on its way. The
/// window is drawn once, the motion clock is moved past the arrival and it is drawn again, so that every test that is not about the arrival finds the
/// card where it ends, as it did before.
fn open_welcome_window(cx: &mut TestAppContext, rows: Vec<Row>, places: Option<Places>, size: (f32, f32)) -> (AnyWindowHandle, Entity<WelcomeView>) {
    let (handle, view) = open_welcome_window_coming_in(cx, rows, places, size);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(300));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (handle, view)
}

/// The same window, not yet drawn: the card is where it begins to arrive. Only the tests of the arrival ask for it.
fn open_welcome_window_coming_in(
    cx: &mut TestAppContext,
    rows: Vec<Row>,
    places: Option<Places>,
    size: (f32, f32),
) -> (AnyWindowHandle, Entity<WelcomeView>) {
    let theme = Theme::new(Appearance::Dark);
    let facts = Facts { rows, places };
    // The window is made this size, as the test platform gives one 1536 by 1080 when it is not asked.
    let options = WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| WelcomeView::with(theme, facts, window, cx))).expect("a window")
    });
    let seen = cx.update_window(handle, |_, window, _| crate::scale::viewport(window)).expect("the window is open");
    assert!(
        (f32::from(seen.width) - size.0).abs() < 1.0 && (f32::from(seen.height) - size.1).abs() < 1.0,
        "the window is {seen:?} and was asked to be {size:?}"
    );
    (handle, view)
}

fn welcome_window(
    cx: &mut TestAppContext,
    rows: Vec<Row>,
    places: Option<Places>,
    size: (f32, f32),
) -> (WindowGuard, AnyWindowHandle, Entity<WelcomeView>) {
    let guard = lock_window();
    let (handle, view) = open_welcome_window(cx, rows, places, size);
    (guard, handle, view)
}

const WIDE: (f32, f32) = (900.0, 600.0);
const LOW: (f32, f32) = (560.0, 360.0);

mod chosen_only;
mod keys;
mod first_view;
mod editors;
mod folders;
mod first_thread;
mod language;
mod left_alone;
mod first_moments;
mod skip_fetch;
mod continue_asking;
mod legend;
mod agents_link;
mod look_again;
mod press_before_look;
mod three_steps;
mod windows_folders;
mod mac_folders;
mod folder_kept;
mod sign_in_resume;
mod review_session;
mod program_changed;
// The lines of the programs that the person said (`[agent_program]`): the card follows them as Settings changes them and as the files come and go.
mod program_said;

/// What the window was asked for, in the order it was asked.
#[derive(Debug, PartialEq)]
enum Heard {
    Done,
    Continued { told: Option<String>, note: bool },
    Started { folder: PathBuf, agent: Option<Agent>, told: Option<String>, note: bool },
    Agents,
}

fn listen(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> (Rc<RefCell<Vec<Heard>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WelcomeEvent, _| {
            told.borrow_mut().push(match event {
                WelcomeEvent::Done => Heard::Done,
                WelcomeEvent::Continued { told, note } => Heard::Continued { told: told.clone(), note: *note },
                WelcomeEvent::Started { folder, agent, told, note } => Heard::Started { folder: folder.clone(), agent: *agent, told: told.clone(), note: *note },
                WelcomeEvent::Agents => Heard::Agents,
            });
        })
    });
    (heard, listening)
}

/// A key as a hand presses it: down and up, through the window's own dispatch. Enter and Space on the one that has the keyboard are a click when the key comes up, so a key that only went down
/// (`Window::dispatch_keystroke`, `simulate_keystrokes`) is not a press, and a handler that also turns something on the key going down turns it twice for a person.
fn tap(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The key coming up after `key_down`s.
#[cfg(unix)]
fn key_up(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn describe(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> String {
    cx.update(|cx| view.read(cx).describe())
}

/// A frame is drawn twice (a scrolled body knows its length one frame late), and the controls it drew are read: where each is, as its
/// left and top edge, its width and its height.
fn spots(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    for _ in 0..4 {
        let map = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                crate::probe::all()
                    .lines()
                    .filter_map(|line| {
                        let (name, rest) = line.split_once(": ")?;
                        let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                        Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
                    })
                    .collect::<BTreeMap<String, [f32; 4]>>()
            })
            .expect("the window is open");
        if !map.is_empty() {
            return map;
        }
    }
    BTreeMap::new()
}

/// The names of the controls a frame drew.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle).into_keys().collect()
}

fn is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    drawn(cx, handle).iter().any(|drawn| drawn == name)
}

fn centre_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    for _ in 0..4 {
        if let Some(pos) = crate::probe::centre(name) {
            return pos;
        }
        spots(cx, handle);
    }
    crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"))
}

/// Takes the body to `offset` points up (0 is the top; a number above what it can go is its end).
fn scroll_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, offset: f32) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let most = f32::from(view.scroll.max_offset().y);
            view.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-offset.min(most))));
            cx.notify();
        })
    })
    .expect("the window is open");
    spots(cx, handle);
}

/// Takes the body to where the control is in the middle of what is seen, so that a click on it lands on it and not on the footer or
/// on what is clipped (the scripts of the e2e suite do the same with `scroll`).
fn bring_into_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &str) {
    drawn(cx, handle);
    let (_, y) = centre_of(cx, handle, name);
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
    drawn(cx, handle);
}

/// A press and a release on the middle of a control, where the control is now, with `clicks` as the place of the click in its gesture.
fn press_where_it_is(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, clicks: usize) {
    let (x, y) = centre_of(cx, handle, name);
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: clicks,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: clicks }
                .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &'static str) {
    bring_into_view(cx, handle, view, name);
    press_where_it_is(cx, handle, name, 1);
}

/// The failure that a Continue put in front of the person has been in front of them for a while: the next Continue is an answer to it.
fn let_the_failure_be_read(cx: &mut TestAppContext, view: &Entity<WelcomeView>) {
    cx.update(|cx| view.update(cx, |view, _| view.settling = Settling(Some(Instant::now() - Duration::from_secs(5)))));
}

/// What a click on Continue tells the window, when every agent in `rows` is ready and their files are in `home`.
#[cfg(unix)]
fn told_after_continue(cx: &mut TestAppContext, rows: Vec<Row>, home: &str) -> (PathBuf, Places, Vec<Heard>) {
    let (home, places) = home_of(home);
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places.clone()), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let heard = std::mem::take(&mut *heard.borrow_mut());
    (home, places, heard)
}

// ---- what the screen is ----------------------------------------------------------------------------------------------------

/// The one narrow window that the screen is looked at in besides the wide one and the low one.
const NARROW: (f32, f32) = (480.0, 700.0);

#[gpui_kit::test]
fn the_welcome_is_one_screen_with_a_mark_for_each_agent_one_sentence_with_its_switch_and_one_button(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    let names = drawn(cx, handle);
    // A mark for each agent, whether it is here or not; one switch and its words; the one button, which is how a person goes on. Esc is the way out of the card.
    for name in ["welcome-mark-claude-code", "welcome-mark-codex", "welcome-mark-cursor-agent", "welcome-switch", "welcome-switch-words", "welcome-title", "welcome-next"] {
        assert!(names.iter().any(|drawn| drawn == name), "{name} is not drawn; what is: {names:?}");
    }
    // Nothing is a link, a step or a second button: no sign-in, no install, no table, no line about updates or about what the system may ask, no Skip.
    for name in &names {
        assert!(
            !["sign-in", "first-tab-install", "welcome-exactly", "welcome-table", "welcome-install", "welcome-permissions", "welcome-update", "welcome-close", "welcome-row", "welcome-back"]
                .iter()
                .any(|gone| name.starts_with(gone)),
            "{name} is a control of a screen that is gone: {names:?}"
        );
    }
    let said = describe(cx, &view);
    assert!(said.contains("  Claude Code: ready\n") && said.contains("  Codex: ready\n") && said.contains("  Cursor Agent: not installed\n"), "{said}");
    assert!(said.contains("  switch: on (Set up my agents so Cursio can tell me when one needs me)\n"), "{said}");
    // One sentence and one switch, and no other line of words under the marks.
    assert!(!said.contains("  line:") && !said.contains("  sentence:") && !said.contains("  exactly:") && !said.contains("  also:") && !said.contains("  update line:"), "{said}");
}

/// An agent that has to sign in has its dot and nothing to press: the person signs in where the agent is used. Beside one that is ready the switch is for the ready one; alone, there is no
/// switch to turn and the one line says who has to sign in.
#[gpui_kit::test]
fn an_agent_that_has_to_sign_in_has_an_amber_dot_and_no_button_and_the_one_line_names_it_only_when_it_stands_alone(cx: &mut TestAppContext) {
    let rows = vec![signed_out(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    let said = describe(cx, &view);
    assert!(said.contains("  Claude Code: needs sign-in\n") && said.contains("  Codex: ready\n"), "{said}");
    assert!(said.contains("  switch: on") && !said.contains("  line:"), "the switch is for the one that is ready, and the dots say the rest: {said}");
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|name| name.starts_with("sign-in")), "{names:?}");
    assert!(names.iter().any(|name| name == "welcome-mark-claude-code"));

    // With nothing else here the line under the marks is the sign-in line, and there is no switch to turn: Continue goes on to the first tab all the same.
    drop(view);
    let (handle, view) = open_welcome_window(cx, vec![signed_out(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let said = describe(cx, &view);
    // Mended to the new fact: the line goes on after its first sentence to say where to go next, so the old words are its start and not the whole of it.
    assert!(said.contains("  line: Claude Code needs sign-in.") && !said.contains("  switch:"), "{said}");
    assert!(!is_drawn(cx, handle, "welcome-switch") && is_drawn(cx, handle, "welcome-next"));
}

#[gpui_kit::test]
fn nothing_is_said_of_how_an_agent_stands_while_the_programs_are_still_being_asked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], None, WIDE);
    cx.update(|cx| view.update(cx, |view, cx| {
        view.asking = true;
        cx.notify();
    }));
    let said = describe(cx, &view);
    assert!(said.contains("  line: Looking for your agents\n") && said.contains("  Claude Code: looking\n"), "{said}");
    assert!(!said.contains(": ready") && !said.contains("needs sign-in") && !said.contains("No agent found") && !said.contains("  switch:"), "{said}");
    let names = drawn(cx, handle);
    assert!(!names.iter().any(|drawn| drawn == "welcome-switch"), "welcome-switch is drawn before the programs have answered: {names:?}");
    // Continue is there at once, and writes nothing until they have answered.
    assert!(names.iter().any(|name| name == "welcome-next"));
    cx.update(|cx| view.update(cx, |view, cx| {
        view.heard(Found::Done, cx);
    }));
    let said = describe(cx, &view);
    assert!(said.contains("  Claude Code: ready\n") && said.contains("  Codex: needs sign-in\n") && said.contains("  switch: on"), "{said}");
}

// ---- the switch ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_switch_is_on_to_begin_with_and_a_press_on_it_or_on_its_words_turns_it_off_and_on_and_so_does_space(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, WIDE);
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-switch");
    assert!(describe(cx, &view).contains("  switch: off"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-switch");
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
    // The words are a part of it. A press on the row is one flip, and not two (the switch's own press is not heard again by the row).
    click(cx, handle, &view, "welcome-switch-words");
    assert!(describe(cx, &view).contains("  switch: off"), "{}", describe(cx, &view));
    // The keyboard: the switch is a stop of the Tab key, and Space flips it while it has the keyboard.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.switch_focus, cx))).expect("the window is open");
    tap(cx, handle, "space");
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
}

#[cfg(unix)]
#[gpui_kit::test]
fn continue_gives_each_agent_that_is_ready_what_the_set_up_switch_gives_it_and_says_so_once(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (home, places, heard) = told_after_continue(cx, rows, "continue");
    // Said once, as one quiet line that names the agents and where it is undone; the note at the start of a session is to be turned on. The words of this line and of the ones that follow
    // are mended to the new fact: `Undo it in Settings, Agents.` and `try again in Settings, Agents.` (they said `You can undo it` and `you can try again` before the notices were put in plainer words).
    assert_eq!(
        heard,
        [Heard::Continued { told: Some("Cursio is set up for Claude Code and Codex. Undo it in Settings, Agents.".into()), note: true }]
    );
    for (agent, folder) in [("claude", ".claude"), ("codex", ".codex")] {
        assert!(home.join(folder).join("skills/cursio/SKILL.md").exists(), "{agent}: the skill is linked in its own folder");
    }
    let claude = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(claude.contains("SessionStart"), "Claude Code is told when a session starts: {claude}");
    // An agent that is not on this Mac is never written to: its folder is not made for it.
    assert!(!home.join(".cursor").exists(), "{:?}", std::fs::read_dir(&home).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());

    // The same agent set up by the Set up switch of Settings, in a home of its own, is the same files: one code, not two.
    let (other, others) = home_of("continue-by-switch");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&other, agent);
        assert!(agents_page::change(&others, agent, false).is_empty());
    }
    assert_eq!(files_under(&home, &places), files_under(&other, &others));
    finish(&home);
    finish(&other);
}

/// Every file under a home, as its path from there and what it holds, without the library that the test made first.
fn files_under(home: &Path, _places: &Places) -> BTreeMap<String, String> {
    fn walk(folder: &Path, home: &Path, into: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let at = path.strip_prefix(home).unwrap().display().to_string();
            if path.is_dir() && !path.is_symlink() {
                walk(&path, home, into);
            } else if at.starts_with("library") {
                continue;
            } else {
                let held = if path.is_symlink() {
                    std::fs::read_link(&path).map(|to| to.strip_prefix(home).unwrap_or(&to).display().to_string()).unwrap_or_default()
                } else {
                    std::fs::read_to_string(&path).unwrap_or_default().replace(&home.display().to_string(), "HOME")
                };
                into.insert(at, held);
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(home, home, &mut files);
    files
}

#[cfg(unix)]
#[gpui_kit::test]
fn what_continue_writes_for_omp_is_what_the_plan_gives_it_its_skill_and_nothing_to_watch_it(cx: &mut TestAppContext) {
    // Claude Code stands beside it: the agent that is watched by what is written for it, to show what is in its folder that is not in omp's.
    let (home, places) = home_of("omp-line");
    let rows = vec![ready(Agent::Claude), ready(Agent::Omp)];
    for agent in [Agent::Claude, Agent::Omp] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), Some(places.clone()), WIDE);
    let plan = plan::plan(&rows, true);
    let gets = plan.gets().iter().find(|gets| gets.agent == Agent::Omp).expect("omp is in the plan");
    assert_eq!((gets.watching, gets.skill, gets.note), (plan::Watching::Itself, true, false));
    // What Continue writes is what the plan gives it: its skill is in its folder, and nothing else is, for nothing is written to
    // watch an agent that tells Cursio by itself. Claude Code, which is watched by what Cursio writes, has its hooks.
    click(cx, handle, &view, "welcome-next");
    let omp = files_under(&Agent::Omp.spec().default_home_in(&home), &places);
    assert_eq!(omp.keys().map(String::as_str).collect::<Vec<_>>(), ["skills/cursio"], "{omp:?}");
    let claude = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(claude.contains("SessionStart"), "{claude}");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn what_continue_wrote_for_each_agent_is_what_the_plan_says_of_it(cx: &mut TestAppContext) {
    use crate::welcome::plan::Watching;
    // Every card, each ready, each with a folder: the plan is what is true of the files after Continue, agent by agent.
    let (home, places) = home_of("table");
    let rows: Vec<Row> = Agent::all().iter().copied().map(ready).collect();
    for &agent in Agent::all() {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), Some(places.clone()), WIDE);
    click(cx, handle, &view, "welcome-next");
    for gets in plan::plan(&rows, true).gets() {
        let agent = gets.agent;
        // And the files say it: a skill is linked where the agent has a folder of skills, and only there.
        let skill = crate::library::Agent::try_from(crate::vendors::VendorId::from(agent))
            .ok()
            .and_then(|who| places.folders.skills_dir(who))
            .map(|dir| dir.join("cursio/SKILL.md").exists());
        // Mended to the new fact (b3968): OpenCode reads Claude Code's folder of skills as well, so while Claude Code's link of the skill stands, OpenCode's own link is left out and the card still says
        // it has the skill (Claude Code's link stands for it).
        let covered = agent == Agent::OpenCode && plan::plan(&rows, true).gets().iter().any(|other| other.agent == Agent::Claude && other.skill);
        assert_eq!(skill.unwrap_or(false) || covered, gets.skill, "{agent:?}: the skill");
        // Hooks are written for an agent that has them, in its own folder: the extensions of pi and OpenCode are written only where the
        // real ones are, which a home of a test's own never is.
        if gets.watching == Watching::Writes && !matches!(agent, Agent::Pi | Agent::OpenCode) {
            let folder = agent.spec().default_home_in(&home);
            let (hooked, _) = crate::install::hooked_in_folder(agent.spec().key, &folder);
            assert!(matches!(hooked, crate::install::Hooked::Yes | crate::install::Hooked::Untrusted(_)), "{agent:?}: {hooked:?}");
        }
        // And an agent that tells Cursio by itself has nothing of Cursio's in its folder but the skill, where it has a folder of skills (omp has one; Antigravity was one that had none and wrote
        // nothing, until its hooks were seen on a real 1.5.11 and it became an agent that is written for): nothing is written to watch it. Mended to the new fact: Hermes Agent tells
        // Cursio by itself and has no folder of skills either (its card knows none), so nothing at all is in its folder. Mended to the new
        // fact (the card of Devin): the agent that tells Cursio by itself and has no folder of skills that is known has nothing of Cursio's in its folder at all.
        if gets.watching == Watching::Itself {
            let kept = files_under(&agent.spec().default_home_in(&home), &places);
            let wanted: &[&str] = if gets.skill { &["skills/cursio"] } else { &[] };
            assert_eq!(kept.keys().map(String::as_str).collect::<Vec<_>>(), wanted, "{agent:?}: {kept:?}");
        }
    }
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_switch_off_continue_closes_with_nothing_written_and_nothing_said(cx: &mut TestAppContext) {
    let (home, places) = home_of("switch-off");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-switch");
    click(cx, handle, &view, "welcome-next");
    assert_eq!(*heard.borrow(), [Heard::Continued { told: None, note: false }]);
    let left: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["library"], "nothing is in the home but the library the test made: {left:?}");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_is_not_ready_is_never_written_to_and_the_ones_that_are_ready_are(cx: &mut TestAppContext) {
    let rows = vec![signed_out(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (home, _places, heard) = told_after_continue(cx, rows, "not-ready");
    assert_eq!(
        heard,
        [Heard::Continued { told: Some("Cursio is set up for Codex. Undo it in Settings, Agents.".into()), note: true }]
    );
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists());
    assert!(!home.join(".claude").exists() && !home.join(".cursor").exists(), "an agent that is signed out or away is left as it is");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_takes_no_note_is_set_up_without_the_note_being_asked_for(cx: &mut TestAppContext) {
    // omp and pi are taught, and take no note at the start of a session: nothing is asked of the setting.
    let (home, _places, heard) = told_after_continue(cx, vec![ready(Agent::Omp), away(Agent::Claude)], "no-note");
    assert_eq!(
        heard,
        [Heard::Continued { told: Some("Cursio is set up for omp. Undo it in Settings, Agents.".into()), note: false }]
    );
    assert!(home.join(".omp/agent/skills/cursio/SKILL.md").exists());
    finish(&home);
}

// ---- Esc and Enter ----------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn escape_closes_with_nothing_set_up_and_enter_is_continue(cx: &mut TestAppContext) {
    let (home, places) = home_of("close");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()), WIDE);
    let (heard, _listening) = listen(cx, &view);
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(*heard.borrow(), [Heard::Done]);
    // Mended to the new fact: a card that has told the window it is over is nobody's (`ended`), so another Esc says nothing again, where it said `Done` again and a Return after it was Continue's
    // (the window takes the card away at the first, and a second press, or a repeated Enter, would otherwise start a second Thread). Nothing is written by either.
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(*heard.borrow(), [Heard::Done]);
    let left: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["library"], "nothing was written: {left:?}");
    // Enter is Continue's while the card itself has the keyboard: on a card that is still open.
    drop(view);
    let (handle, view) = open_welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    cx.simulate_keystrokes(handle, "enter");
    assert_eq!(heard.borrow().len(), 1);
    assert!(matches!(heard.borrow()[0], Heard::Continued { told: Some(_), note: true }), "{:?}", heard.borrow());
    assert!(home.join(".claude/skills/cursio/SKILL.md").exists());
    finish(&home);
}

// ---- when something cannot be written ----------------------------------------------------------------------------------------

/// A home where Claude Code's folder cannot be written to and Codex's can.
#[cfg(unix)]
fn home_where_claude_cannot_be_written(name: &str) -> (PathBuf, Places) {
    use std::os::unix::fs::PermissionsExt as _;
    let (home, places) = home_of(name);
    let claude = folder_of(&home, Agent::Claude);
    folder_of(&home, Agent::Codex);
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o555)).unwrap();
    (home, places)
}

/// A folder that is read-only does not stop a user that may do anything (a build that runs as root): the test is for the others.
#[cfg(unix)]
fn can_write_where_it_should_not(home: &Path) -> bool {
    std::fs::write(home.join(".claude/probe"), "x").map(|_| true).unwrap_or(false)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_folder_that_cannot_be_written_keeps_the_welcome_open_says_which_agent_and_why_and_the_next_continue_goes_on(cx: &mut TestAppContext) {
    let (home, places) = home_where_claude_cannot_be_written("failed");
    if can_write_where_it_should_not(&home) {
        finish(&home);
        return;
    }
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex)];
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    // The welcome stays. Codex was set up; Claude Code was not, and the one line says why in plain words.
    assert!(heard.borrow().is_empty(), "the welcome does not close on a failure: {:?}", heard.borrow());
    let said = describe(cx, &view);
    assert!(said.contains("  Claude Code: could not be set up\n") && said.contains("  Codex: ready\n"), "{said}");
    assert!(said.contains("  set up: Codex\n"), "{said}");
    let why = said.lines().find(|line| line.starts_with("  failed: ")).unwrap_or_else(|| panic!("{said}"));
    assert!(why.starts_with("  failed: Claude Code could not be set up: ") && why.ends_with('.'), "{why}");
    assert!(!why.contains("os error") && !why.contains("Err(") && !why.contains('\n'), "{why}");
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists());
    assert!(is_drawn(cx, handle, "welcome-next") && is_drawn(cx, handle, "welcome-mark-claude-code"));

    // Continue again tries once more, and goes on whatever it finds, saying both things once.
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert_eq!(
        *heard.borrow(),
        [Heard::Continued {
            told: Some("Cursio is set up for Codex. Claude Code could not be set up: try again in Settings, Agents.".into()),
            note: true
        }]
    );
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_double_click_on_a_continue_that_failed_does_not_go_on_in_the_same_gesture(cx: &mut TestAppContext) {
    let (home, places) = home_where_claude_cannot_be_written("double");
    if can_write_where_it_should_not(&home) {
        finish(&home);
        return;
    }
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    // The first click of a double click fails; its second comes at once, and is not an answer to a failure nobody has read.
    press_where_it_is(cx, handle, "welcome-next", 1);
    press_where_it_is(cx, handle, "welcome-next", 2);
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    // Not even later: it is the second click of the gesture that showed it.
    let_the_failure_be_read(cx, &view);
    press_where_it_is(cx, handle, "welcome-next", 2);
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    press_where_it_is(cx, handle, "welcome-next", 1);
    assert_eq!(heard.borrow().len(), 1);
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn escape_after_a_failure_goes_on_and_says_what_was_set_up_and_what_was_not(cx: &mut TestAppContext) {
    let (home, places) = home_where_claude_cannot_be_written("escape-after");
    if can_write_where_it_should_not(&home) {
        finish(&home);
        return;
    }
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(heard.borrow().is_empty());
    // Esc is a way out, and what Continue had already done is not left unsaid.
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(
        *heard.borrow(),
        [Heard::Continued {
            told: Some("Cursio is set up for Codex. Claude Code could not be set up: try again in Settings, Agents.".into()),
            note: true
        }]
    );
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn turning_the_switch_off_after_a_failure_lets_the_failure_go_and_continue_closes_with_nothing_more(cx: &mut TestAppContext) {
    let (home, places) = home_where_claude_cannot_be_written("off-after");
    if can_write_where_it_should_not(&home) {
        finish(&home);
        return;
    }
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(describe(cx, &view).contains("  failed: "));
    click(cx, handle, &view, "welcome-switch");
    assert!(!describe(cx, &view).contains("  failed: ") && describe(cx, &view).contains("  Claude Code: ready\n"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    // What was set up before the failure is still said once; Claude Code is not named as a failure the person turned away from.
    assert_eq!(
        *heard.borrow(),
        [Heard::Continued { told: Some("Cursio is set up for Codex. Undo it in Settings, Agents.".into()), note: true }]
    );
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_setting_that_cannot_be_saved_is_said_and_the_next_continue_goes_on_without_it(cx: &mut TestAppContext) {
    let (home, places) = home_of("unsaved");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(matches!(heard.borrow()[..], [Heard::Continued { note: true, .. }]), "{:?}", heard.borrow());
    // The window could not save the setting of the note, and says so to the welcome, which was still open.
    cx.update(|cx| view.update(cx, |view, cx| view.fail("the config file cannot be written".into(), cx)));
    assert!(describe(cx, &view).contains("  trouble: the config file cannot be written\n"), "{}", describe(cx, &view));
    // A click that is the rest of the gesture that showed it is not an answer; one that is, goes on, and does not ask for the note again.
    press_where_it_is(cx, handle, "welcome-next", 1);
    assert_eq!(heard.borrow().len(), 1, "a line nobody has read is not answered");
    let_the_failure_be_read(cx, &view);
    press_where_it_is(cx, handle, "welcome-next", 1);
    assert_eq!(
        heard.borrow()[1],
        Heard::Continued { told: Some("Cursio is set up for Claude Code and Codex. Undo it in Settings, Agents.".into()), note: false }
    );
    // Esc after it is the same way out.
    cx.update(|cx| view.update(cx, |view, cx| view.fail("the config file cannot be written".into(), cx)));
    cx.simulate_keystrokes(handle, "escape");
    assert!(matches!(heard.borrow()[2], Heard::Continued { note: false, .. }), "{:?}", heard.borrow());
    finish(&home);
}

// ---- no agent -------------------------------------------------------------------------------------------------------------------

/// A Mac with every agent of the list, and none of them on it.
fn none_found() -> Vec<Row> {
    Agent::all().iter().copied().map(away).collect()
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_no_agent_found_the_marks_are_quiet_one_line_says_so_there_is_no_switch_and_nothing_to_install(cx: &mut TestAppContext) {
    let (home, places) = home_of("none");
    let (_guard, handle, view) = welcome_window(cx, none_found(), Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    let said = describe(cx, &view);
    // Mended to the new fact: the line goes on after its first sentence, after a colon, to say where to go next, so the old words are its start and not the whole of it; it is the line that
    // the palette says (`controls::no_agent_found_line`).
    assert!(said.contains("  line: No agent found on this Mac: Settings, Agents shows how to install one\n"), "{said}");
    assert!(said.contains(&format!("  line: {}\n", controls::no_agent_found_line(controls::AgentKind::Thread, controls::Host::ThisMac))), "the first screen says what every place says: {said}");
    for &agent in Agent::all() {
        assert!(said.contains(&format!("  {}: not installed\n", agent.title())), "{agent:?}\n{said}");
    }
    let names = drawn(cx, handle);
    for gone in ["welcome-switch", "welcome-switch-words", "first-tab-install", "welcome-install", "welcome-table"] {
        assert!(!names.iter().any(|name| name.starts_with(gone)), "{gone} is drawn where nothing is found: {names:?}");
    }
    assert!(!said.contains("  switch:") && !said.contains("    install:"), "{said}");
    // A mark for each card, and Continue. There are thirteen cards.
    assert_eq!(names.iter().filter(|name| name.starts_with("welcome-mark-")).count(), Agent::all().len(), "{names:?}");
    assert_eq!(Agent::all().len(), 13);
    assert!(names.iter().any(|name| name == "welcome-next"));
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());

    // Continue still goes on, to the plain tab, with nothing written and nothing said.
    click(cx, handle, &view, "welcome-next");
    assert_eq!(*heard.borrow(), [Heard::Continued { told: None, note: false }]);
    let left: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["library"], "{left:?}");
    finish(&home);
}

// ---- the look -----------------------------------------------------------------------------------------------------------------

/// Every agent, each of them here and signed in: the longest row of marks.
fn every_agent_ready() -> Vec<Row> {
    Agent::all().iter().copied().map(ready).collect()
}

#[gpui_kit::test]
fn no_control_is_over_another_or_beyond_the_side_of_the_card_at_any_size_in_any_state(cx: &mut TestAppContext) {
    let states: Vec<(&str, Vec<Row>)> = vec![
        ("three agents", vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)]),
        ("one to sign in, one ready", vec![signed_out(Agent::Claude), ready(Agent::Codex)]),
        ("one to sign in, alone", vec![signed_out(Agent::Claude), away(Agent::Codex)]),
        ("every agent", every_agent_ready()),
        ("none", none_found()),
    ];
    for size in [WIDE, LOW, NARROW] {
        for (state, rows) in &states {
            let (_guard, handle, _view) = welcome_window(cx, rows.clone(), None, size);
            let spots = spots(cx, handle);
            // The card's inside ends one margin from the card's edge. It is worked out from the card and not read from a button: the spot of a button is its label's, which has a margin of the button at each side.
            let side = (size.0 + WIDTH.min(0.94 * size.0)) / 2.0 - controls::XL;
            // What is in the head and the foot of the card is not in the body that scrolls.
            let body: Vec<(&String, &[f32; 4])> = spots.iter().filter(|(name, _)| !["welcome-title", "welcome-next"].contains(&name.as_str())).collect();
            assert!(!body.is_empty(), "{state} at {size:?}: {:?}", spots.keys().collect::<Vec<_>>());
            for (ix, (a, [ax, ay, aw, ah])) in body.iter().enumerate() {
                assert!(ax + aw <= side + 1.0, "{state} at {size:?}: {a} reaches {} and the card ends at {side}", ax + aw);
                // The marks wrap into rows when the card is narrow, and the rest does not touch them.
                for (b, [bx, by, bw, bh]) in &body[ix + 1..] {
                    let across = (ax + aw).min(bx + bw) - ax.max(*bx);
                    let down = (ay + ah).min(by + bh) - ay.max(*by);
                    // Mended to the new fact: the words `Settings, Agents` are a press that stands inside the line under the switch's words, so those two are one over the other by design.
                    let words_and_link = [a.as_str(), b.as_str()].contains(&"welcome-agents-link") && [a.as_str(), b.as_str()].contains(&"welcome-switch-words");
                    let one_in_the_other = (a.starts_with("welcome-switch") && b.starts_with("welcome-switch")) || words_and_link;
                    // Mended to the new fact: the line that names the dots stands with the switch under the body and not in it, so in a low window, where the body scrolls, what is under the body's fold is
                    // clipped by the body and has a place on paper beyond it, over the line and the switch that stand under the body; what is not drawn is not over anything. The line and the switch are
                    // over each other's place at no size.
                    let in_the_body = |name: &str| name.starts_with("welcome-mark-") || name.starts_with("welcome-failed-");
                    let under_the_body = |name: &str| name.starts_with("welcome-switch") || name == "welcome-legend" || name == "welcome-agents-link";
                    let low = size.1 < 540.0;
                    let clipped = low && ((in_the_body(a) && under_the_body(b)) || (under_the_body(a) && in_the_body(b)));
                    assert!(one_in_the_other || clipped || !(across > 1.0 && down > 1.0), "{state} at {size:?}: {a} and {b} are one over the other");
                }
            }
        }
    }
}

#[gpui_kit::test]
fn every_control_that_is_pressed_is_at_least_a_hand_wide_and_high(cx: &mut TestAppContext) {
    // What is not pressed: the marks (they say how an agent stands) and the title.
    const NOT_PRESSED: [&str; 2] = ["welcome-mark-", "welcome-title"];
    // Mended to the new fact: the words `Settings, Agents` are a press too, and a press that is a few words of a sentence is as high as a line of it: a hand high and wide is the rule for a
    // control that stands by itself, and a link in running text is left out of it.
    const IN_A_SENTENCE: [&str; 1] = ["welcome-agents-link"];
    for rows in [vec![signed_out(Agent::Claude), ready(Agent::Codex), ready(Agent::Gemini)], none_found()] {
        let (_guard, handle, _view) = welcome_window(cx, rows, None, WIDE);
        for (name, [_, _, w, h]) in spots(cx, handle) {
            if NOT_PRESSED.iter().chain(IN_A_SENTENCE.iter()).any(|quiet| name.starts_with(quiet)) {
                continue;
            }
            assert!(w >= controls::HIT && h >= controls::HIT, "{name} is {w} by {h}: a control is {} points at the least", controls::HIT);
        }
    }
}

/// The screen with a body longer than the card (every agent in a low window, where the marks take three rows): the body scrolls under a fixed footer and says so with a fade where it goes on.
#[gpui_kit::test]
fn in_a_low_window_a_body_that_is_longer_than_the_card_scrolls_under_a_fixed_footer_and_says_so_with_a_fade(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, every_agent_ready(), None, (480.0, 300.0));
    let at_rest = spots(cx, handle);
    let most = cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y));
    assert!(most > 0.0, "the body has more than it shows: {most}");
    assert!(describe(cx, &view).contains("  scroll: more below\n"), "{}", describe(cx, &view));
    scroll_to(cx, handle, &view, most);
    assert!(describe(cx, &view).contains("  scroll: more above\n"), "{}", describe(cx, &view));
    let at_the_end = spots(cx, handle);
    assert_eq!(at_rest["welcome-next"], at_the_end["welcome-next"], "Continue stays where it is while the body scrolls");
    // A screen that fits says nothing of it.
    drop(view);
    let (handle, small) = open_welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    spots(cx, handle);
    assert!(!describe(cx, &small).contains("  scroll:"), "{}", describe(cx, &small));
}

/// What Continue gives stays in the first view whatever the window and the text: in a window too low for the marks only they scroll, and the line that names the dots, the switch with its sentence and
/// Continue stand where they stood while the marks go (the sizes are the least window, 560 by 360, at the text 125 % and 140 % large, and a window of 480 by 300).
#[gpui_kit::test]
fn the_switch_and_its_sentence_stay_in_the_first_view_while_only_the_marks_scroll(cx: &mut TestAppContext) {
    const NOT_SCROLLED: [&str; 4] = ["welcome-legend", "welcome-switch", "welcome-switch-words", "welcome-next"];
    for size in [(480.0, 300.0), (448.0, 288.0), (400.0, 257.0)] {
        let (_guard, handle, view) = welcome_window(cx, every_agent_ready(), None, size);
        let at_rest = spots(cx, handle);
        let most = cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y));
        assert!(most > 0.0, "the marks are more than the card shows at {size:?}: {most}");
        for name in NOT_SCROLLED {
            let [x, y, w, h] = at_rest[name];
            assert!(x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1, "{name} is at {x}, {y} ({w} by {h}) and not in a window {size:?}");
        }
        let [_, switch_y, _, switch_h] = at_rest["welcome-switch-words"];
        assert!(switch_y + switch_h <= at_rest["welcome-next"][1] + 1.0, "the sentence is over Continue at {size:?}: {at_rest:?}");
        let [_, legend_y, _, legend_h] = at_rest["welcome-legend"];
        assert!(legend_y + legend_h <= switch_y + 1.0, "the line that names the dots is not over the switch's row at {size:?}: {at_rest:?}");
        scroll_to(cx, handle, &view, most);
        let at_the_end = spots(cx, handle);
        for name in NOT_SCROLLED {
            assert_eq!(at_rest[name], at_the_end[name], "{name} went with the marks at {size:?}");
        }
    }
}

/// The line that names the dots is in the first view at the least window (560 by 360) at every size of text the window has, from 100 % to 140 %: the window is that many points smaller as the text
/// grows, so each size is the least window divided by the scale. It is whole inside the window, over the switch's row and under nothing that scrolls, in the states that have it (every agent here,
/// one to sign in, and the screen that says it could not set an agent up). A text of 105 % was the first that put it under the fold, with the marks ending where it began.
#[cfg(unix)]
#[gpui_kit::test]
fn the_line_that_names_the_dots_is_in_the_first_view_of_the_least_window_at_every_size_of_text(cx: &mut TestAppContext) {
    let (home, places) = home_where_claude_cannot_be_written("legend-floor");
    let refusable = !can_write_where_it_should_not(&home);
    for scale in [1.0_f32, 1.05, 1.1, 1.25, 1.4] {
        let size = (560.0 / scale, 360.0 / scale);
        for (state, rows) in [("every agent", every_agent_ready()), ("one to sign in", vec![signed_out(Agent::Claude), ready(Agent::Codex), away(Agent::Pi)])] {
            let (_guard, handle, view) = welcome_window(cx, rows, None, size);
            let at_rest = spots(cx, handle);
            let [x, y, w, h] = at_rest["welcome-legend"];
            assert!(x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1, "{state} at {scale}: the line is at {x}, {y} ({w} by {h}), not in a window {size:?}");
            let [_, switch_y, _, _] = at_rest["welcome-switch-words"];
            assert!(y + h <= switch_y + 1.0, "{state} at {scale}: the line is over the switch's row: {at_rest:?}");
            // It stays where it is while the marks scroll under it.
            let most = cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y));
            scroll_to(cx, handle, &view, most);
            assert_eq!(at_rest["welcome-legend"], spots(cx, handle)["welcome-legend"], "{state} at {scale}: it went with the marks");
        }
        if refusable {
            // The screen that says why Continue was refused has the line too, and the reason is above it in the body.
            let (_guard, handle, view) = welcome_window(cx, every_agent_ready(), Some(places.clone()), size);
            click(cx, handle, &view, "welcome-next");
            let shown = spots(cx, handle);
            let [_, legend_y, _, legend_h] = shown["welcome-legend"];
            assert!(legend_y >= 0.0 && legend_y + legend_h <= size.1, "refused at {scale}: the line is at {legend_y} ({legend_h} high), not in a window {size:?}");
            let (_, &[_, reason_top, _, _]) = shown.iter().find(|(name, _)| name.starts_with("welcome-failed-")).unwrap_or_else(|| panic!("no reason is drawn: {:?}", shown.keys().collect::<Vec<_>>()));
            assert!(reason_top < legend_y, "refused at {scale}: the reason stands over the line that names the dots");
        }
    }
    finish(&home);
}

#[gpui_kit::test]
fn the_welcome_follows_the_theme_while_it_is_open_and_never_starts_anything(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    let (heard, _listening) = listen(cx, &view);
    cx.update(|cx| view.update(cx, |view, cx| view.set_theme(Theme::new(Appearance::Light), cx)));
    assert!(is_drawn(cx, handle, "welcome-next"));
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}
