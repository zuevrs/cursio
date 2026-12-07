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
        place: if here { "~/.stand-in/settings.json".into() } else { String::new() },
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
#[cfg(unix)]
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
    // Node.js is found, so the first screen of these tests has no line about it (`welcome::plan` tests the words of that line).
    let facts = Facts { rows, places, node_found: true };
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

mod keys;
mod every_agent;
mod coming_back;
mod install_lines;
mod update_line;
mod folders;
mod moved_keys;
mod language;
mod left_alone;
mod first_moments;
mod install_more;
mod install_failed;
mod skip_fetch;
mod continue_asking;
mod found_went;
mod not_here_last;
mod found_short;
mod long_list;
mod rooms;
mod permissions_line;
mod finish_keys;

/// What the window was asked for, in the order it was asked.
#[derive(Debug, PartialEq)]
enum Heard {
    Done,
    Continued { told: Option<String>, note: bool },
    Started { folder: PathBuf, told: Option<String>, note: bool },
    SignIn(Agent),
    Install(Agent, String),
    ShowInstallTab(crate::layout::PaneId),
    Permissions,
}

fn listen(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> (Rc<RefCell<Vec<Heard>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WelcomeEvent, _| {
            told.borrow_mut().push(match event {
                WelcomeEvent::Done => Heard::Done,
                WelcomeEvent::Continued { told, note } => Heard::Continued { told: told.clone(), note: *note },
                WelcomeEvent::Started { folder, told, note } => Heard::Started { folder: folder.clone(), told: told.clone(), note: *note },
                WelcomeEvent::SignIn(agent) => Heard::SignIn(*agent),
                WelcomeEvent::Install(agent, line) => Heard::Install(*agent, line.clone()),
                WelcomeEvent::ShowInstallTab(pane) => Heard::ShowInstallTab(*pane),
                WelcomeEvent::OpenPermissions => Heard::Permissions,
            });
        })
    });
    (heard, listening)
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

/// Where the body shows what it shows: its top and its bottom, in the window's own points.
fn seen_through(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> (f32, f32) {
    let bounds = cx.update(|cx| view.read(cx).scroll.bounds());
    (f32::from(bounds.origin.y), f32::from(bounds.origin.y) + f32::from(bounds.size.height))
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

/// Takes the body to where the foot of the control is at the foot of what is seen: the control is in sight, and what opens under it is not.
fn bring_to_the_foot(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &str) {
    let spots = spots(cx, handle);
    let [_, y, _, h] = spots[name];
    let (_, bottom) = seen_through(cx, view);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let offset = view.scroll.offset();
            let most = f32::from(view.scroll.max_offset().y);
            let moved = (f32::from(offset.y) - ((y + h + 2.0) - bottom)).clamp(-most, 0.0);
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
#[cfg(unix)]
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

#[gpui_kit::test]
fn the_welcome_is_one_screen_with_a_mark_for_each_agent_one_sentence_one_switch_and_one_button(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    let names = drawn(cx, handle);
    // A mark for each agent, whether it is here or not; one switch, its words and the press-down; the one button, and the word Skip, which is how a person leaves the card.
    for name in [
        "welcome-mark-claude-code",
        "welcome-mark-codex",
        "welcome-mark-cursor-agent",
        "welcome-switch",
        "welcome-switch-words",
        "welcome-exactly",
        "welcome-next",
        "welcome-close",
    ] {
        assert!(names.iter().any(|drawn| drawn == name), "{name} is not drawn; what is: {names:?}");
    }
    // Nothing of the steps that were here before: no look to pick, no keys, no folder and agent to start in, no Set up for each agent.
    for gone in ["welcome-back", "welcome-skip", "welcome-start", "welcome-done", "welcome-settings", "welcome-setup-all", "welcome-teach-yes"] {
        assert!(!names.iter().any(|drawn| drawn == gone), "{gone} is drawn: {names:?}");
    }
    for name in &names {
        assert!(
            !["set-up-", "install-", "welcome-theme-", "welcome-key-", "first-agent-", "welcome-tabs-", "welcome-mode-"].iter().any(|old| name.starts_with(old)),
            "{name} is a control of a step that is gone: {names:?}"
        );
    }
    let said = describe(cx, &view);
    assert!(said.contains("  Claude Code: ready\n") && said.contains("  Codex: ready\n") && said.contains("  Cursor Agent: not installed\n"), "{said}");
    assert!(said.contains("  line: Claude Code and Codex are ready\n"), "{said}");
    assert!(said.contains("  switch: on (Let Cursio watch and teach my agents)\n"), "{said}");
    assert!(
        said.contains(
            "  sentence: Cursio watches your agents to tell you when one needs you, and teaches them to use it. \
             It changes only their own settings folders, and you can undo it in Settings.\n"
        ),
        "{said}"
    );
    // The table waits for the press-down.
    assert!(said.contains("  exactly: closed [What exactly?]\n") && !names.iter().any(|name| name == "welcome-table"), "{said}");
}

#[gpui_kit::test]
fn one_agent_that_is_ready_is_named_in_the_line_and_the_screen_adds_no_exception_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let said = describe(cx, &view);
    assert!(said.contains("  line: Claude Code is ready\n"), "{said}");
    assert!(!said.contains("  also:"), "Claude Code is given all of what the sentence says: {said}");
    assert!(is_drawn(cx, handle, "welcome-switch"));
}

#[gpui_kit::test]
fn an_agent_that_needs_sign_in_says_so_beside_a_small_sign_in_and_the_switch_stays_for_the_ones_that_are_ready(cx: &mut TestAppContext) {
    let rows = vec![signed_out(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    let (heard, _listening) = listen(cx, &view);
    let said = describe(cx, &view);
    assert!(said.contains("  Claude Code: needs sign-in [Sign in]\n") && said.contains("  Codex: ready\n"), "{said}");
    assert!(said.contains("  line: Codex is ready\n") && said.contains("  line: Claude Code needs sign-in [Sign in]\n"), "{said}");
    assert!(said.contains("  switch: on"), "the switch is still there, for the one that is ready: {said}");
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "sign-in-claude-code") && names.iter().any(|name| name == "welcome-switch"), "{names:?}");
    // The sign-in is the agent's own, in a tab: the window is asked for it, and nothing is written.
    click(cx, handle, &view, "sign-in-claude-code");
    assert_eq!(*heard.borrow(), [Heard::SignIn(Agent::Claude)]);

    // With nothing else ready the line under the marks is the sign-in line, and there is no switch to turn.
    drop(view);
    let (handle, view) = open_welcome_window(cx, vec![signed_out(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let said = describe(cx, &view);
    assert!(said.contains("  line: Claude Code needs sign-in [Sign in]\n") && !said.contains("  switch:"), "{said}");
    assert!(!is_drawn(cx, handle, "welcome-switch") && is_drawn(cx, handle, "welcome-next"));
}

#[gpui_kit::test]
fn agents_that_are_not_taught_are_named_in_one_line_and_omp_is_said_as_it_is_in_the_table(cx: &mut TestAppContext) {
    // Gemini CLI and Grok are given no skill: they are watched, and not taught. dsh was named here too, and is not of them
    // any more: it reads `~/.dsh/skills` (its own docs, `p3_11_dsh_skills`), so it is given the skill and the note and has no line.
    // Mended to the new fact (2026-12-01, the first screen reads the card's skills cell): the two were a line each, since their cells said different things (Gemini CLI's was `Not`, Grok's `Unknown`),
    // where the pin said one line for the two with the words "there is no skills folder to teach in"; the words of the lines are not pinned (a pin of look), the agents of each line are.
    // Mended again to the NEW fact (2026-12-02, b4756): Gemini CLI's cell is `Unknown` too now (Cursio has not read where it keeps its skills; its card does not say that it has none), so the two have ONE reason
    // and ONE line names both.
    let mix = vec![ready(Agent::Claude), ready(Agent::Gemini), ready(Agent::Grok), ready(Agent::Dsh), away(Agent::Codex)];
    let (_guard, _handle, view) = welcome_window(cx, mix, None, WIDE);
    let said = describe(cx, &view);
    // Mended to the new fact (b4750: the lines say "Cursio watches Gemini CLI but cannot teach it yet" and no longer begin with the agent's name): each line is found by the agents it names.
    let also: Vec<&str> = said.lines().filter(|line| line.starts_with("  also:")).collect();
    assert_eq!(also.len(), 1, "a line for each reason, and the two have one: {said}");
    assert!(also[0].contains("Gemini CLI") && also[0].contains("Grok"), "{said}");
    assert!(also.iter().all(|line| !line.contains("dsh")), "dsh is taught: {said}");
    drop(view);

    // Claude Code alone is given all of it: no exception is said.
    let (_handle, alone) = open_welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    assert!(!describe(cx, &alone).contains("  also:"), "{}", describe(cx, &alone));
    drop(alone);

    // omp tells Cursio by itself and is still taught: Mended to the NEW fact (b4943): it has no sentence of its own any more (it was one of five lines in the box of the switch), so no line names it; the table says how it
    // is watched (`itself`) and that its skill is written, and never that nothing is written for it.
    let (handle, omp) = open_welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Omp)], None, WIDE);
    let said = describe(cx, &omp);
    assert!(!said.contains("  also:"), "both are taught, so nothing is said apart: {said}");
    click(cx, handle, &omp, "welcome-exactly");
    let said = describe(cx, &omp);
    assert!(said.contains("    omp: watching itself, skill yes"), "{said}");
    assert!(!said.contains("nothing is written for it"), "{said}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_row_of_omp_is_the_plans_and_the_plan_is_what_continue_writes_its_skill_and_nothing_to_watch_it(cx: &mut TestAppContext) {
    // Claude Code stands beside it: the agent that is watched by what is written for it, to show what is in its folder that is not in omp's.
    let (home, places) = home_of("omp-line");
    let rows = vec![ready(Agent::Claude), ready(Agent::Omp)];
    for agent in [Agent::Claude, Agent::Omp] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), Some(places.clone()), WIDE);
    // What the screen says of omp is built from what the plan gives it...
    let plan = plan::plan(&rows, true);
    let gets = plan.gets().iter().find(|gets| gets.agent == Agent::Omp).expect("omp is in the plan");
    assert_eq!((gets.watching, gets.skill, gets.note), (plan::Watching::Itself, true, false));
    // Mended to the NEW fact (b4943): the sentence that said it in the box of the switch is gone, and the table says it, in the row of omp.
    click(cx, handle, &view, "welcome-exactly");
    let said = describe(cx, &view);
    let line = said.lines().find(|line| line.starts_with("    omp: ")).unwrap_or_else(|| panic!("{said}"));
    let yes = |on: bool| if on { "yes" } else { "no" };
    assert!(line.contains("watching itself") && line.contains(&format!("skill {}", yes(gets.skill))) && line.contains(&format!("note {}", yes(gets.note))), "{line}");
    // ...and what Continue writes is what the plan gives it: its skill is in its folder, and nothing else is, for nothing is written to
    // watch an agent that tells Cursio by itself. Claude Code, which is watched by what Cursio writes, has its hooks.
    click(cx, handle, &view, "welcome-next");
    let omp = files_under(&Agent::Omp.spec().default_home_in(&home), &places);
    assert_eq!(omp.keys().map(String::as_str).collect::<Vec<_>>(), ["skills/cursio"], "{omp:?}");
    let claude = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(claude.contains("SessionStart"), "{claude}");
    finish(&home);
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
    assert!(!said.contains("is ready") && !said.contains("needs sign-in") && !said.contains("No agent found"), "{said}");
    let names = drawn(cx, handle);
    for name in ["welcome-switch", "welcome-exactly", "sign-in-codex"] {
        assert!(!names.iter().any(|drawn| drawn == name), "{name} is drawn before the programs have answered: {names:?}");
    }
    // Continue is there at once, and writes nothing until they have answered.
    assert!(names.iter().any(|name| name == "welcome-next"));
    cx.update(|cx| view.update(cx, |view, cx| {
        view.heard(Found::Done, cx);
    }));
    assert!(describe(cx, &view).contains("  line: Claude Code is ready\n"), "{}", describe(cx, &view));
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
    cx.simulate_keystrokes(handle, "space");
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
}

#[cfg(unix)]
#[gpui_kit::test]
fn continue_gives_each_agent_that_is_ready_what_the_set_up_switch_gives_it_and_says_so_once(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (home, places, heard) = told_after_continue(cx, rows, "continue");
    // Said once, as one quiet line that names the agents and where it is undone; the note at the start of a session is to be turned on.
    assert_eq!(
        heard,
        [Heard::Continued { told: Some("Cursio is set up for Claude Code and Codex. You can undo it in Settings, Agents.".into()), note: true }]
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
#[cfg(unix)]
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
fn what_exactly_says_of_each_agent_what_continue_wrote_for_it(cx: &mut TestAppContext) {
    use crate::welcome::plan::Watching;
    // Every card, each ready, each with a folder: the table is what is true of the files after Continue, agent by agent.
    let (home, places) = home_of("table");
    let rows: Vec<Row> = Agent::all().iter().copied().map(ready).collect();
    for &agent in Agent::all() {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), Some(places.clone()), WIDE);
    click(cx, handle, &view, "welcome-exactly");
    let said = describe(cx, &view);
    click(cx, handle, &view, "welcome-next");
    for gets in plan::plan(&rows, true).gets() {
        let agent = gets.agent;
        // The line of the table for the agent says the same as the card does.
        let yes = |on: bool| if on { "yes" } else { "no" };
        let watching = if gets.watching == Watching::Writes { "yes" } else { "itself" };
        assert!(said.contains(&format!("    {}: watching {watching}, skill {}, note {}", agent.title(), yes(gets.skill), yes(gets.note))), "{agent:?}\n{said}");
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
        [Heard::Continued { told: Some("Cursio is set up for Codex. You can undo it in Settings, Agents.".into()), note: true }]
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
        [Heard::Continued { told: Some("Cursio is set up for omp. You can undo it in Settings, Agents.".into()), note: false }]
    );
    assert!(home.join(".omp/agent/skills/cursio/SKILL.md").exists());
    finish(&home);
}

// ---- Esc, Skip and Enter ----------------------------------------------------------------------------------------------

#[cfg(unix)]
#[gpui_kit::test]
fn escape_and_skip_close_with_nothing_set_up_and_enter_is_continue(cx: &mut TestAppContext) {
    let (home, places) = home_of("close");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()), WIDE);
    let (heard, _listening) = listen(cx, &view);
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(*heard.borrow(), [Heard::Done]);
    click(cx, handle, &view, "welcome-close");
    assert_eq!(*heard.borrow(), [Heard::Done, Heard::Done], "the word Skip is the same");
    let left: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["library"], "nothing was written: {left:?}");
    // Enter is Continue's while the card itself has the keyboard.
    cx.simulate_keystrokes(handle, "enter");
    assert_eq!(heard.borrow().len(), 3);
    assert!(matches!(heard.borrow()[2], Heard::Continued { told: Some(_), note: true }), "{:?}", heard.borrow());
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
            told: Some("Cursio is set up for Codex. Claude Code could not be set up: you can try again in Settings, Agents.".into()),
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
            told: Some("Cursio is set up for Codex. Claude Code could not be set up: you can try again in Settings, Agents.".into()),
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
        [Heard::Continued { told: Some("Cursio is set up for Codex. You can undo it in Settings, Agents.".into()), note: true }]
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
        Heard::Continued { told: Some("Cursio is set up for Claude Code and Codex. You can undo it in Settings, Agents.".into()), note: false }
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
fn with_no_agent_found_the_marks_are_grey_one_line_says_so_there_is_no_switch_and_show_how_to_install_runs_nothing(cx: &mut TestAppContext) {
    let (home, places) = home_of("none");
    let (_guard, handle, view) = welcome_window(cx, none_found(), Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    let said = describe(cx, &view);
    assert!(said.contains("  line: No agent found on this Mac [Show how to install]\n"), "{said}");
    for &agent in Agent::all() {
        assert!(said.contains(&format!("  {}: not installed\n", agent.title())), "{agent:?}\n{said}");
    }
    let names = drawn(cx, handle);
    for gone in ["welcome-switch", "welcome-switch-words", "welcome-exactly", "welcome-table"] {
        assert!(!names.iter().any(|name| name == gone), "{gone} is drawn where nothing is found: {names:?}");
    }
    assert!(!said.contains("  switch:") && !said.contains("  sentence:"), "{said}");
    // A mark for each card, and the one action and Continue. Mended to the new fact (the cards of Droid, Hermes Agent, Antigravity and Devin): there are thirteen cards, and the count said nine.
    assert_eq!(names.iter().filter(|name| name.starts_with("welcome-mark-")).count(), Agent::all().len(), "{names:?}");
    assert_eq!(Agent::all().len(), 13);
    assert!(names.iter().any(|name| name == "first-tab-install") && names.iter().any(|name| name == "welcome-next"));
    assert!(!said.contains("    install:"), "the lines wait for the click: {said}");

    // The click shows the lines that install an agent, one for each that has one, and runs, types and copies nothing.
    click(cx, handle, &view, "first-tab-install");
    let said = describe(cx, &view);
    for (agent, line) in crate::testkit::firstrun::install_lines() {
        // Each line carries the control that types it into a new tab (build31, ob2): the line is said with it, as the other actions are. Mended to
        // the new fact (fix164, t8): the control says `Install in a terminal`, as it does on the Agents page and in the Thread's band.
        assert!(said.contains(&format!("    install: {}: {line} [Install in a terminal]\n", agent.title())), "{agent:?}\n{said}");
    }
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    // A second click puts them away.
    click(cx, handle, &view, "first-tab-install");
    assert!(!describe(cx, &view).contains("    install:"), "{}", describe(cx, &view));

    // Continue still goes on, to the plain tab, with nothing written and nothing said.
    click(cx, handle, &view, "welcome-next");
    assert_eq!(*heard.borrow(), [Heard::Continued { told: None, note: false }]);
    let left: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["library"], "{left:?}");
    finish(&home);
}

#[gpui_kit::test]
fn with_an_agent_found_nothing_offers_to_install_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    assert!(!describe(cx, &view).contains("No agent found") && !describe(cx, &view).contains("Show how to install"), "{}", describe(cx, &view));
    assert!(!is_drawn(cx, handle, "first-tab-install"));
}

// ---- the look -----------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn what_exactly_opens_a_table_of_what_each_agent_gets_and_is_scrolled_into_view_in_a_low_window(cx: &mut TestAppContext) {
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Gemini), ready(Agent::Dsh), away(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, LOW);
    assert!(!is_drawn(cx, handle, "welcome-table"));
    // The button is in sight at the foot of the body, and what opens under it is not.
    bring_to_the_foot(cx, handle, &view, "welcome-exactly");
    let (top, bottom) = seen_through(cx, &view);
    let button = spots(cx, handle)["welcome-exactly"];
    assert!(button[1] >= top - 1.0 && button[1] + button[3] <= bottom + 1.0, "the button is in sight: {button:?} in {top}..{bottom}");
    press_where_it_is(cx, handle, "welcome-exactly", 1);

    let said = describe(cx, &view);
    assert!(said.contains("  exactly: open [What exactly?]\n"), "{said}");
    for line in [
        "    Claude Code: watching yes, skill yes, note yes",
        "    Codex: watching yes, skill yes, note yes",
        "    Gemini CLI: watching yes, skill no, note no",
        // dsh reads `~/.dsh/skills`, so it is given the skill and, as it takes the note at the start of a session, the note (`p3_11_dsh_skills`;
        // this line said `skill no, note no`).
        "    dsh: watching yes, skill yes, note yes",
    ] {
        assert!(said.contains(line), "{line}\n{said}");
    }
    assert!(!said.contains("Cursor Agent: watching"), "an agent that is not here is not in the table: {said}");
    // The table has been brought into the window: the button and the first row of it are in what the body shows, and not below its foot.
    let spots = spots(cx, handle);
    let (top, bottom) = seen_through(cx, &view);
    for name in ["welcome-exactly", "welcome-row-claude-code"] {
        let [_, y, _, h] = spots[name];
        assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "{name} is in sight after the table opened: {:?} in {top}..{bottom}", spots[name]);
    }
    assert!(spots.contains_key("welcome-table"));
    // A second press puts it away.
    press_where_it_is(cx, handle, "welcome-exactly", 1);
    assert!(describe(cx, &view).contains("  exactly: closed [What exactly?]\n") && !is_drawn(cx, handle, "welcome-table"));
}

#[gpui_kit::test]
fn in_a_low_window_the_body_scrolls_under_a_fixed_footer_and_says_so_with_a_fade_where_it_goes_on(cx: &mut TestAppContext) {
    // The longest case: the mix of the drawing (the agent that is watched and not taught, Gemini CLI, and the one that tells Cursio by itself, omp,
    // add a line each to the box; dsh is given all of it since `p3_11_dsh_skills` and adds none) with three agents that have to sign in. The mix alone went on under the fold at 560 x 360 before fix14_welcome_small; the
    // short card is lower now and holds it (the next test), so the case that still goes on is this one.
    let mut rows = vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Gemini), ready(Agent::Dsh), ready(Agent::Omp)];
    rows.extend([signed_out(Agent::Cursor), signed_out(Agent::Pi), signed_out(Agent::OpenCode)]);
    let (_guard, handle, view) = welcome_window(cx, rows, None, LOW);
    let at_rest = spots(cx, handle);
    assert!(describe(cx, &view).contains("  scroll: more below\n"), "{}", describe(cx, &view));
    // The head and the footer do not move with the body, and the footer is inside the window.
    let [_, next_y, _, next_h] = at_rest["welcome-next"];
    assert!(next_y + next_h <= LOW.1, "Continue is inside the window: {:?}", at_rest["welcome-next"]);
    let most = cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y));
    // How much more it has is a look (40 points and more before the polish of the card made the body shorter: 34 now); that it has more than it shows is what the scrolling stands on.
    assert!(most > 0.0, "the body has more than it shows: {most}");
    scroll_to(cx, handle, &view, most / 2.0);
    assert!(describe(cx, &view).contains("  scroll: more above and below\n"), "{}", describe(cx, &view));
    scroll_to(cx, handle, &view, most);
    assert!(describe(cx, &view).contains("  scroll: more above\n"), "{}", describe(cx, &view));
    let at_the_end = spots(cx, handle);
    for fixed in ["welcome-next", "welcome-close"] {
        assert_eq!(at_rest[fixed], at_the_end[fixed], "{fixed} stays where it is while the body scrolls");
    }
    // Nothing of it is clipped by the foot: what is last in the body ends above the footer when it is taken to its end.
    let (_, bottom) = seen_through(cx, &view);
    assert!(bottom <= at_the_end["welcome-next"][1] + 1.0, "the body ends above the footer: {bottom} and {:?}", at_the_end["welcome-next"]);
    // A screen that fits says nothing of it.
    drop(view);
    let (handle, small) = open_welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    spots(cx, handle);
    assert!(!describe(cx, &small).contains("  scroll:"), "{}", describe(cx, &small));
}

#[gpui_kit::test]
fn the_mix_of_the_drawing_is_in_the_first_view_at_the_least_window_and_says_so_with_no_fade(cx: &mut TestAppContext) {
    // fix14_welcome_small: the mix went on under a fade at 560 x 360 (the pin of this test was `scroll: more below`); the short card is
    // lower now, so the extra line and What exactly? are in the first view and nothing says there is more. Mended to the NEW fact (b4943): the extra lines are ONE (who is not taught), and omp has none of its own.
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Gemini), ready(Agent::Dsh), ready(Agent::Omp)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, LOW);
    let at_rest = spots(cx, handle);
    let said = describe(cx, &view);
    assert!(said.lines().any(|line| line.starts_with("  also: ") && line.contains("Gemini CLI") && !line.contains("omp")), "{said}");
    assert!(!said.contains("  scroll:"), "{said}");
    let (top, bottom) = seen_through(cx, &view);
    let [_, y, _, h] = at_rest["welcome-exactly"];
    assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "What exactly? is at {y} high {h} and the body shows {top}..{bottom}");
    assert!(bottom <= at_rest["welcome-next"][1] + 1.0, "the body ends above Continue");
}

#[gpui_kit::test]
fn in_the_smallest_window_the_marks_the_switch_with_its_sentence_what_exactly_and_continue_are_all_in_the_first_view(cx: &mut TestAppContext) {
    // Three agents, one of them with nothing to say but that it is here: the screen of the owner's own Mac.
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), ready(Agent::Pi), away(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, LOW);
    let at_rest = spots(cx, handle);
    assert!(!describe(cx, &view).contains("  scroll:"), "nothing is below the fold, so no fade says so: {}", describe(cx, &view));
    let [_, next_y, _, _] = at_rest["welcome-next"];
    let [_, switch_y, _, switch_h] = at_rest["welcome-switch-words"];
    let [_, exactly_y, _, exactly_h] = at_rest["welcome-exactly"];
    assert!(exactly_y + exactly_h <= next_y, "What exactly? is above Continue: {:?} and {:?}", at_rest["welcome-exactly"], at_rest["welcome-next"]);
    // The sentence under the switch is a part of the box that begins with the switch: all of it is above What exactly?.
    assert!(switch_y + switch_h < exactly_y, "the switch is above What exactly?");
    let (_, bottom) = seen_through(cx, &view);
    assert!(exactly_y + exactly_h <= bottom + 1.0, "What exactly? is wholly in what the body shows: {exactly_y}+{exactly_h} in a body to {bottom}");
}

/// The small windows that the Welcome is looked at in, with the least of them first: five lower than `SHORT` (the smallest, two more
/// that the report's pictures could be taken at, and two in the band that was roomy before `SHORT` went from 440 to 500, and from 500 to 540
/// with the update line of build33_update_notices, u5: the roomy card, which has that line under the sentence, holds what these windows
/// hold from 540 on, and under it the line stands in the foot) and the first that is not short, where the roomy card has to hold the same.
const SMALL_SIZES: [(f32, f32); 7] = [LOW, (560.0, 400.0), (720.0, 420.0), (640.0, 480.0), (700.0, 500.0), (720.0, 530.0), (700.0, 540.0)];

/// `count` of Claude Code, Cursor Agent and Gemini CLI that have to sign in, and Codex, which is ready: the screen of the report's `c-small`
/// with one, and with more of them the one that has the most lines under the marks.
fn signed_out_beside_one_that_is_ready(count: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = [Agent::Claude, Agent::Cursor, Agent::Gemini].into_iter().take(count).map(signed_out).collect();
    rows.push(ready(Agent::Codex));
    rows
}

/// The names of the controls of the Sign in lines of these rows.
fn sign_in_names(rows: &[Row]) -> Vec<String> {
    let needing = rows.iter().filter(|row| Dot::of_row(row) == Dot::NeedsSignIn);
    needing.map(|row| format!("sign-in-{}", probe::slug(row.agent.title(), String::new))).collect()
}

#[gpui_kit::test]
fn in_a_small_window_the_switch_what_exactly_and_continue_are_in_the_first_view_with_one_and_two_agents_that_need_sign_in(cx: &mut TestAppContext) {
    for size in SMALL_SIZES {
        for count in [1, 2] {
            let rows = signed_out_beside_one_that_is_ready(count);
            let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, size);
            let at_rest = spots(cx, handle);
            let (top, bottom) = seen_through(cx, &view);
            // Everything that is pressed in the body is wholly in what the body shows, before anything is scrolled.
            let mut pressed = vec!["welcome-switch".to_string(), "welcome-switch-words".to_string(), "welcome-exactly".to_string()];
            pressed.extend(sign_in_names(&rows));
            for name in &pressed {
                let [_, y, _, h] = *at_rest.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", at_rest.keys()));
                assert!(
                    y >= top - 1.0 && y + h <= bottom + 1.0,
                    "{count} agent(s) to sign in, {size:?}: {name} is at {y} high {h} and the body shows {top}..{bottom}"
                );
            }
            // So nothing is under the fold, and no fade says that there is: and Continue is in the window, under the body.
            let said = describe(cx, &view);
            assert!(!said.contains("  scroll:"), "{count} agent(s) to sign in, {size:?}: {said}");
            let [_, next_y, _, next_h] = at_rest["welcome-next"];
            assert!(next_y + next_h <= size.1 && next_y >= bottom - 1.0, "{count}, {size:?}: Continue is {:?} under a body to {bottom}", at_rest["welcome-next"]);
        }
    }
}

#[gpui_kit::test]
fn with_three_agents_that_need_sign_in_in_a_short_window_the_body_goes_on_under_a_fade_and_continue_stays_where_it_is(cx: &mut TestAppContext) {
    let rows = signed_out_beside_one_that_is_ready(3);
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, LOW);
    let at_rest = spots(cx, handle);
    // The longest case does not fit: the body says so with its fade at the foot, and the three Sign in lines and the switch are in sight.
    assert!(describe(cx, &view).contains("  scroll: more below\n"), "{}", describe(cx, &view));
    let (top, bottom) = seen_through(cx, &view);
    for name in sign_in_names(&rows).iter().map(String::as_str).chain(["welcome-switch-words"]) {
        let [_, y, _, h] = at_rest[name];
        assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "{name} is at {y} high {h} and the body shows {top}..{bottom}");
    }
    // Taken to its end, what exactly? is in sight and above the foot, which has not moved; the fade then says that there is more above.
    let most = cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y));
    assert!(most > 0.0, "the body goes on: {most}");
    scroll_to(cx, handle, &view, most);
    assert!(describe(cx, &view).contains("  scroll: more above\n"), "{}", describe(cx, &view));
    let at_the_end = spots(cx, handle);
    for fixed in ["welcome-next", "welcome-close"] {
        assert_eq!(at_rest[fixed], at_the_end[fixed], "{fixed} stays where it is while the body scrolls");
    }
    let (top, bottom) = seen_through(cx, &view);
    let [_, y, _, h] = at_the_end["welcome-exactly"];
    assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "what exactly? is at {y} high {h} and the body shows {top}..{bottom} at its end");
    assert!(bottom <= at_the_end["welcome-next"][1] + 1.0, "the body ends above the footer");
    // It is pressed there, and opens its table.
    press_where_it_is(cx, handle, "welcome-exactly", 1);
    assert!(describe(cx, &view).contains("  exactly: open [What exactly?]\n"), "{}", describe(cx, &view));
}

#[gpui_kit::test]
fn no_control_is_over_another_or_beyond_the_side_of_the_card_at_either_size_in_any_state(cx: &mut TestAppContext) {
    let states: Vec<(&str, Vec<Row>, bool)> = vec![
        ("three agents", vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)], false),
        ("three agents, table open", vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)], true),
        ("two to sign in, one ready", signed_out_beside_one_that_is_ready(2), false),
        ("three to sign in, one ready, table open", signed_out_beside_one_that_is_ready(3), true),
        ("sign-in and ready", vec![signed_out(Agent::Claude), ready(Agent::Codex)], false),
        ("the mix, table open", vec![ready(Agent::Claude), ready(Agent::Gemini), ready(Agent::Dsh), ready(Agent::Omp), signed_out(Agent::Pi)], true),
        ("none", none_found(), false),
    ];
    for size in [WIDE, LOW] {
        for (state, rows, open) in &states {
            let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, size);
            if *open {
                click(cx, handle, &view, "welcome-exactly");
            }
            let spots = spots(cx, handle);
            // The card's inside ends one margin from the card's edge. It is worked out from the card and not read from a button: the spot of a button is its label's, which has a margin of the button at each side.
            let side = (size.0 + card_width(size.0)) / 2.0 - controls::XL;
            // Skip is the last thing of the head and the title ends before it begins.
            let [skip_x, _, skip_w, _] = spots["welcome-close"];
            let [title_x, _, title_w, _] = spots["welcome-title"];
            assert!(skip_x + skip_w <= side + 1.0, "{state} at {size:?}: Skip reaches {} and the card ends at {side}", skip_x + skip_w);
            assert!(title_x + title_w <= skip_x + 1.0, "{state} at {size:?}: the title ends at {} and Skip begins at {skip_x}", title_x + title_w);
            // What is in the head and the foot of the card is not in the body that scrolls, and may be drawn where the body would be: the
            // title is the head's, and the body is under it when it has been taken to the table. The
            // update line is the foot's where the window is short or no agent is ready (build33_update_notices, u5: the new fact of this
            // test), and it ends before Continue begins.
            let line_in_foot = size.1 < SHORT || !plan::readiness(rows).serves();
            let card: Vec<&str> = if line_in_foot {
                vec!["welcome-close", "welcome-title", "welcome-next", "welcome-update-line"]
            } else {
                vec!["welcome-close", "welcome-title", "welcome-next"]
            };
            if line_in_foot {
                let [line_x, _, line_w, _] = spots["welcome-update-line"];
                assert!(line_x + line_w <= spots["welcome-next"][0], "{state} at {size:?}: the line in the foot ends at {} and Continue begins at {}", line_x + line_w, spots["welcome-next"][0]);
            }
            let body: Vec<(&String, &[f32; 4])> = spots.iter().filter(|(name, _)| !card.contains(&name.as_str())).collect();
            assert!(body.len() >= 3, "{state} at {size:?}: {:?}", spots.keys().collect::<Vec<_>>());
            for (ix, (a, [ax, ay, aw, ah])) in body.iter().enumerate() {
                assert!(ax + aw <= side + 1.0, "{state} at {size:?}: {a} reaches {} and the card ends at {side}", ax + aw);
                // The marks wrap into lines when the card is narrow, and the rest does not touch them.
                for (b, [bx, by, bw, bh]) in &body[ix + 1..] {
                    let across = (ax + aw).min(bx + bw) - ax.max(*bx);
                    let down = (ay + ah).min(by + bh) - ay.max(*by);
                    let one_in_the_other = (a.starts_with("welcome-switch") && b.starts_with("welcome-switch"))
                        || (a.starts_with("welcome-table") && b.starts_with("welcome-row-"))
                        || (a.starts_with("welcome-row-") && b.starts_with("welcome-table"));
                    assert!(one_in_the_other || !(across > 1.0 && down > 1.0), "{state} at {size:?}: {a} and {b} are one over the other");
                }
            }
        }
    }
}

#[gpui_kit::test]
fn every_control_that_is_pressed_is_at_least_a_hand_wide_and_high(cx: &mut TestAppContext) {
    // What is not pressed: the marks (they say how an agent stands), the rows of the table, and the names over the install lines and the
    // sentence under one (the control beside each is what is pressed, `agent-install-terminal-AGENT`).
    const NOT_PRESSED: [&str; 5] = ["welcome-mark-", "welcome-row-", "welcome-table", "first-tab-install-name-", "first-tab-install-note-"];
    let rows = vec![signed_out(Agent::Claude), ready(Agent::Codex), ready(Agent::Gemini)];
    let (_guard, handle, view) = welcome_window(cx, rows, None, WIDE);
    click(cx, handle, &view, "welcome-exactly");
    for (name, [_, _, w, h]) in spots(cx, handle) {
        if NOT_PRESSED.iter().any(|quiet| name.starts_with(quiet)) {
            continue;
        }
        assert!(w >= controls::HIT && h >= controls::HIT, "{name} is {w} by {h}: a control is {} points at the least", controls::HIT);
    }
    drop(view);
    let (handle, view) = open_welcome_window(cx, none_found(), None, WIDE);
    click(cx, handle, &view, "first-tab-install");
    for (name, [_, _, w, h]) in spots(cx, handle) {
        if !NOT_PRESSED.iter().any(|quiet| name.starts_with(quiet)) {
            assert!(w >= controls::HIT && h >= controls::HIT, "{name} is {w} by {h}");
        }
    }
}

#[gpui_kit::test]
fn the_welcome_follows_the_theme_while_it_is_open_and_never_starts_anything(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    let (heard, _listening) = listen(cx, &view);
    cx.update(|cx| view.update(cx, |view, cx| view.set_theme(Theme::new(Appearance::Light), cx)));
    assert!(is_drawn(cx, handle, "welcome-next"));
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}
