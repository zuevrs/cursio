//! The welcome in GPUI's test context, over facts of its own: nothing of this Mac is looked at and no program is asked (a program of an
//! agent is never started), and nothing is written. What a click on a card or a key is, is only heard from the window.

use super::*;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, InputEvent as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::rc::Rc;

/// The controls of a window are known to one registry for the whole process: one window at a time reads it.
static WINDOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn row(agent: Agent, here: bool, hooks: Standing) -> Row {
    Row {
        agent,
        here,
        program: here.then(|| PathBuf::from("/stand-in")),
        probe: Probe::Answered { version: Some("1.0".into()), signed_in: Some(true) },
        hooks,
        place: "~/.stand-in".into(),
    }
}

/// A Mac with Claude Code and Codex on it (and their hooks to be set up), Cursor Agent not on it, and `npx` for the chats of the two.
fn facts() -> Facts {
    Facts {
        rows: vec![
            row(Agent::Claude, true, Standing::Open),
            row(Agent::Codex, true, Standing::Open),
            row(Agent::Cursor, false, Standing::Absent),
        ],
        folders: vec![firstrun::Folder { label: "Home", path: PathBuf::from("/stand-in-home") }],
        looks: Vec::new(),
        access: Access::Ready,
        chat_found: ["npx".to_string()].into_iter().collect(),
    }
}

/// The welcome over `facts`, with this config, in a window that is as GPUI's test platform gives it.
fn welcome_window(
    cx: &mut TestAppContext,
    config: &Config,
    facts: Facts,
) -> (std::sync::MutexGuard<'static, ()>, AnyWindowHandle, Entity<WelcomeView>) {
    let guard = WINDOW_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| WelcomeView::with(config, theme, facts, window, cx))
        })
        .expect("a window")
    });
    (guard, handle, view)
}

/// What the window was asked for, in the order it was asked.
#[derive(Default)]
struct Heard {
    picks: Vec<Vec<Pick>>,
    others: Vec<String>,
}

fn listen(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> (Rc<RefCell<Heard>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Heard::default()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WelcomeEvent, _| {
            let mut heard = told.borrow_mut();
            match event {
                WelcomeEvent::Picks(picks) => heard.picks.push(picks.clone()),
                WelcomeEvent::Start { command, .. } => heard.others.push(format!("start {}", command.clone().unwrap_or_default())),
                WelcomeEvent::AllowVoice => heard.others.push("allow voice".into()),
                _ => heard.others.push("something else".into()),
            }
        })
    });
    (heard, listening)
}

fn go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, step: Step) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.go(step, cx))).expect("the window is open");
}

fn describe(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> String {
    cx.update(|cx| view.read(cx).describe())
}

/// A frame is drawn twice (a scrolled body knows its length one frame late), and the names of the controls it drew are read.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .expect("the window is open");
    crate::probe::all().lines().filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string())).collect()
}

/// Takes the body to where the control is in the middle of what is seen, so that a click on it lands on it and not on the footer or
/// on what is clipped (the scripts of the e2e suite do the same with `scroll`).
fn bring_into_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &str) {
    drawn(cx, handle);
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
    drawn(cx, handle);
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &'static str) {
    bring_into_view(cx, handle, view, name);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_look_is_the_second_of_four_steps_whether_or_not_another_terminal_left_settings(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    assert!(describe(cx, &view).contains("step: 1 of 4 (Your agents)"), "{}", describe(cx, &view));
    go(cx, handle, &view, Step::Look);
    let said = describe(cx, &view);
    assert!(said.contains("step: 2 of 4 (Look & workflow)"), "{said}");
    // What the config says now, in words.
    for line in ["theme: follows the system", "tabs: horizontal", "agents start as: terminal (Claude Code, Codex)", "cockpit tools: off, checkpoints off"] {
        assert!(said.contains(&format!("  {line}\n")), "{line}\n{said}");
    }
    // Nothing of another terminal's settings is said when none left any.
    assert!(!said.contains("terminal: ") && !said.contains("nothing of them has been read"), "{said}");
    go(cx, handle, &view, Step::FirstTab);
    assert!(describe(cx, &view).contains("step: 3 of 4 (Your first tab)"));
    go(cx, handle, &view, Step::Hints);
    assert!(describe(cx, &view).contains("step: 4 of 4 (From anywhere)"));
    drop(view);

    // With the settings of another terminal there, the step is the same, and says them too.
    let mut with = facts();
    with.looks = vec![crate::import::Found { source: crate::import::Source::Ghostty, path: PathBuf::from("/stand-in-home/ghostty") }];
    let (_guard2, handle2, view2) = {
        drop(_guard);
        welcome_window(cx, &Config::default(), with)
    };
    go(cx, handle2, &view2, Step::Look);
    let said = describe(cx, &view2);
    assert!(said.contains("step: 2 of 4 (Look & workflow)"), "{said}");
    assert!(said.contains("  terminal: Ghostty (") && said.contains("[Look at it]") && said.contains("  nothing of them has been read\n"), "{said}");
}

#[gpui_kit::test]
fn the_look_step_draws_a_card_for_every_choice_and_a_click_on_one_is_the_pick_it_shows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Look);
    let names = drawn(cx, handle);
    let mut wanted: Vec<String> = PRESETS.iter().map(|id| format!("welcome-theme-{id}")).collect();
    wanted.extend(["welcome-theme-auto", "welcome-tabs-horizontal", "welcome-tabs-vertical", "welcome-mode-chat", "welcome-mode-tui", "welcome-cockpit-tools"].map(String::from));
    for name in &wanted {
        assert!(names.contains(name), "{name} is not drawn; what is: {names:?}");
    }
    // The names of the controls that were always on the card are still there.
    for name in ["welcome-close", "welcome-back", "welcome-skip", "welcome-next"] {
        assert!(names.iter().any(|drawn| drawn == name), "{name}");
    }

    for name in ["welcome-theme-nord", "welcome-theme-dark", "welcome-tabs-vertical", "welcome-mode-chat", "welcome-cockpit-tools"] {
        click(cx, handle, &view, name);
    }
    let heard = heard.borrow();
    assert_eq!(
        heard.picks,
        [
            vec![Pick::Theme(ThemeChoice::Scheme("nord"))],
            vec![Pick::Theme(ThemeChoice::Dark)],
            vec![Pick::Tabs(TabsLayout::Vertical)],
            vec![Pick::AcpAgent("Claude Code".into(), true), Pick::AcpAgent("Codex".into(), true)],
            vec![Pick::ChatTools(ChatTools::Panes), Pick::Checkpoints(true)],
        ],
        "one write for each click, and the chats of both agents in one"
    );
    assert!(heard.others.is_empty(), "{:?}", heard.others);
}

#[gpui_kit::test]
fn a_choice_that_is_so_already_writes_nothing(cx: &mut TestAppContext) {
    let config = Config {
        theme: ThemeChoice::Scheme("nord"),
        tabs: TabsLayout::Vertical,
        acp_agents: vec!["Claude Code".into(), "Codex".into()],
        chat_tools: ChatTools::Panes,
        checkpoints: true,
        ..Config::default()
    };
    let (_guard, handle, view) = welcome_window(cx, &config, facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Look);
    let said = describe(cx, &view);
    for line in ["theme: Nord", "tabs: vertical", "agents start as: chat (Claude Code, Codex)", "cockpit tools: on (panes), checkpoints on"] {
        assert!(said.contains(&format!("  {line}\n")), "{line}\n{said}");
    }
    for name in ["welcome-theme-nord", "welcome-tabs-vertical", "welcome-mode-chat"] {
        click(cx, handle, &view, name);
    }
    assert!(heard.borrow().picks.is_empty(), "{:?}", heard.borrow().picks);
    // And to turn the tools off is one write for both.
    click(cx, handle, &view, "welcome-cockpit-tools");
    assert_eq!(heard.borrow().picks, [vec![Pick::ChatTools(ChatTools::None), Pick::Checkpoints(false)]]);
}

#[gpui_kit::test]
fn how_agents_start_is_not_offered_where_no_agent_has_a_chat_that_can_run(cx: &mut TestAppContext) {
    // Claude Code and Codex are here, but not `npx`, which their chats run through: they would be gone from the palette.
    let mut without = facts();
    without.chat_found.clear();
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), without);
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Look);
    assert!(describe(cx, &view).contains("  agents start as: no agent here has a chat form\n"), "{}", describe(cx, &view));
    for name in ["welcome-mode-chat", "welcome-mode-tui"] {
        click(cx, handle, &view, name);
    }
    assert!(heard.borrow().picks.is_empty(), "{:?}", heard.borrow().picks);
}

#[gpui_kit::test]
fn the_agents_step_offers_one_button_for_every_agent_that_is_here_and_has_hooks_to_set_up(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    let said = describe(cx, &view);
    assert!(said.contains("  all found agents: 2 agents can be set up [Set up all found agents]\n"), "{said}");
    // The buttons of each agent are as they were.
    assert!(said.contains("  Claude Code: ready, can be set up [Set up hooks]\n"), "{said}");
    assert!(drawn(cx, handle).iter().any(|name| name == "welcome-setup-all"));

    // Where nothing can be set up there is no banner.
    let mut done = facts();
    for row in &mut done.rows {
        row.hooks = Standing::Done;
    }
    drop(view);
    let (_guard2, handle2, view2) = {
        drop(_guard);
        welcome_window(cx, &Config::default(), done)
    };
    assert!(!describe(cx, &view2).contains("all found agents"), "{}", describe(cx, &view2));
    assert!(!drawn(cx, handle2).iter().any(|name| name == "welcome-setup-all"));
}

#[gpui_kit::test]
fn an_install_command_is_run_in_a_tab_only_by_the_button_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    let (heard, _listening) = listen(cx, &view);
    // Install shows the command and copies it: nothing is asked of the window.
    click(cx, handle, &view, "install-cursor-agent");
    assert!(heard.borrow().others.is_empty() && heard.borrow().picks.is_empty());
    let said = describe(cx, &view);
    assert!(said.contains("    install: curl https://cursor.com/install -fsS | bash\n"), "{said}");
    assert!(said.contains("    [Open in Terminal] runs it in a new tab\n"), "{said}");
    // Open in Terminal is the click that runs it, in a tab with no folder of its own.
    click(cx, handle, &view, "welcome-install-run-cursor-agent");
    assert_eq!(heard.borrow().others, ["start curl https://cursor.com/install -fsS | bash"]);
}
