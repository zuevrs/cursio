//! The welcome in GPUI's test context, over facts of its own: nothing of this Mac is looked at and no program is asked (a program of an
//! agent is never started), and nothing is written. What a click on a card or a key is, is only heard from the window.

use super::*;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, InputEvent as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The controls of a window are known to one registry for the whole process: one window at a time reads it.
use crate::probe::{WindowGuard, lock_window};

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
        teach_dismissed: false,
        teach_storage: None,
    }
}

/// The welcome over `facts`, with this config, in a window that is as GPUI's test platform gives it.
fn open_welcome_window(
    cx: &mut TestAppContext,
    config: &Config,
    facts: Facts,
) -> (AnyWindowHandle, Entity<WelcomeView>) {
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| WelcomeView::with(config, theme, facts, window, cx))
        })
        .expect("a window")
    })
}

fn welcome_window(
    cx: &mut TestAppContext,
    config: &Config,
    facts: Facts,
) -> (WindowGuard, AnyWindowHandle, Entity<WelcomeView>) {
    let guard = lock_window();
    let (handle, view) = open_welcome_window(cx, config, facts);
    (guard, handle, view)
}

/// What the window was asked for: each pick that was written, and in what order everything else was said (a pick is `picked` there).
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
            let said = match event {
                WelcomeEvent::Picks(picks) => {
                    heard.picks.push(picks.clone());
                    "picked".to_string()
                }
                WelcomeEvent::Start { command, .. } => format!("start {}", command.clone().unwrap_or_default()),
                WelcomeEvent::StartBare { .. } => "start bare".to_string(),
                WelcomeEvent::AllowVoice => "allow voice".to_string(),
                WelcomeEvent::Done => "done".to_string(),
                WelcomeEvent::Settings => "settings".to_string(),
                WelcomeEvent::SignIn(_) => "sign in".to_string(),
                WelcomeEvent::Import(_) => "import".to_string(),
                WelcomeEvent::Recording(on) => format!("recording {}", if *on { "on" } else { "off" }),
                WelcomeEvent::PointAtScreen => "point at the screen".to_string(),
                WelcomeEvent::VoiceKey(down) => format!("voice key {}", if *down { "down" } else { "up" }),
            };
            heard.others.push(said);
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

fn centre_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    for _ in 0..4 {
        if let Some(pos) = crate::probe::centre(name) {
            return pos;
        }
        spots(cx, handle);
    }
    crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"))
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

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &'static str) {
    bring_into_view(cx, handle, view, name);
    let (x, y) = centre_of(cx, handle, name);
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
    for line in ["theme: follows the system", "tabs: horizontal", "agents start as: terminal (Claude Code, Codex)", "cockpit tools: on (panes), checkpoints on"] {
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
    let (handle2, view2) = open_welcome_window(cx, &Config::default(), with);
    go(cx, handle2, &view2, Step::Look);
    let said = describe(cx, &view2);
    assert!(said.contains("step: 2 of 4 (Bring your look along)"), "it keeps the name it had when that was all it was for: {said}");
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
            vec![Pick::ChatTools(ChatTools::None)],
        ],
        "one write for each click, and the chats of both agents in one"
    );
    assert_eq!(heard.others, ["picked"; 5], "and nothing else was asked of the window");
}

#[gpui_kit::test]
fn a_choice_that_is_so_already_writes_nothing(cx: &mut TestAppContext) {
    let config = Config {
        theme: ThemeChoice::Scheme("nord"),
        tabs: TabsLayout::Vertical,
        acp_agents: vec!["Claude Code".into(), "Codex".into()],
        chat_tools: Some(ChatTools::Panes),
        checkpoints: Some(true),
        ..Config::default()
    };
    let (_guard, handle, view) = welcome_window(cx, &config, facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Look);
    let said = describe(cx, &view);
    for line in ["theme: Nord", "tabs: vertical", "agents start as: thread (Claude Code, Codex)", "cockpit tools: on (panes), checkpoints on"] {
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
    assert!(describe(cx, &view).contains("  agents start as: no agent here can run as a thread\n"), "{}", describe(cx, &view));
    for name in ["welcome-mode-chat", "welcome-mode-tui"] {
        click(cx, handle, &view, name);
    }
    assert!(heard.borrow().picks.is_empty(), "{:?}", heard.borrow().picks);
}

#[gpui_kit::test]
fn the_agents_step_offers_one_button_for_every_agent_that_is_here_and_has_hooks_to_set_up(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    let said = describe(cx, &view);
    assert!(said.contains("  all found agents: 2 agents can be set up [Set up all]\n"), "{said}");
    // The button of each agent is one word, Set up.
    assert!(said.contains("  Claude Code: ready, can be set up [Set up]\n"), "{said}");
    assert!(drawn(cx, handle).iter().any(|name| name == "welcome-setup-all"));

    // Where nothing can be set up there is no banner.
    let mut done = facts();
    for row in &mut done.rows {
        row.hooks = Standing::Done;
    }
    drop(view);
    let (handle2, view2) = open_welcome_window(cx, &Config::default(), done);
    assert!(!describe(cx, &view2).contains("all found agents"), "{}", describe(cx, &view2));
    assert!(!drawn(cx, handle2).iter().any(|name| name == "welcome-setup-all"));
}

/// A Mac with every agent of the list, and none of them on it.
fn facts_of_all_away() -> Facts {
    let mut facts = facts();
    facts.rows = Agent::ALL
        .into_iter()
        .map(|agent| row(agent, false, if agent == Agent::Omp { Standing::Itself } else { Standing::Absent }))
        .collect();
    facts
}

#[gpui_kit::test]
fn with_no_agent_found_the_agents_step_says_so_once_each_row_says_only_not_found_and_nothing_is_asked_of_agents_that_are_not_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts_of_all_away());
    let said = describe(cx, &view);
    // One sentence for the whole list.
    assert!(said.contains("  none: No agent found. Show command tells how to get one\n"), "{said}");
    // The question to the agents, and the offer for all of them, are not made where there is no agent.
    assert!(!said.contains("  teach:") && !said.contains("all found agents"), "{said}");
    let names = drawn(cx, handle);
    for name in ["welcome-teach-yes", "welcome-teach-not-now", "welcome-setup-all"] {
        assert!(!names.iter().any(|drawn| drawn == name), "{name} is drawn where nothing is found: {names:?}");
    }
    // Every row says that it was not found, and offers the command that installs it where there is one (Grok and dsh have none).
    for agent in Agent::ALL {
        let slug = probe::slug(agent.title(), String::new);
        let shows = firstrun::install_line(agent).is_some();
        assert_eq!(names.iter().any(|name| *name == format!("install-{slug}")), shows, "{agent:?}: {names:?}");
        let row = said.lines().find(|line| line.starts_with(&format!("  {}: not found", agent.title()))).unwrap_or_else(|| panic!("{agent:?}\n{said}"));
        assert_eq!(row.ends_with(" [Show command]"), shows, "{row}");
    }
    // The whole list is in sight: the last of the rows that has a button is above the foot of what the body shows.
    let spots = spots(cx, handle);
    let body = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.scroll.bounds())).expect("the window is open");
    let [_, omp, _, height] = spots["install-omp"];
    assert!(omp + height <= f32::from(body.origin.y) + f32::from(body.size.height), "the row of omp ends at {} and the body at {}", omp + height, f32::from(body.origin.y) + f32::from(body.size.height));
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

#[gpui_kit::test]
fn step_two_has_how_agents_start_first_in_sight_and_following_the_system_is_a_card_like_the_looks_and_the_first_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    go(cx, handle, &view, Step::Look);
    let spots = spots(cx, handle);
    let body = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.scroll.bounds())).expect("the window is open");
    let (top, foot) = (f32::from(body.origin.y), f32::from(body.origin.y) + f32::from(body.size.height));
    // What Thread and Terminal are is the choice that matters here: it is above the rest, and whole in the first view of the step.
    for name in ["welcome-mode-chat", "welcome-mode-tui"] {
        let [_, y, _, height] = spots[name];
        assert!(y >= top && y + height <= foot, "{name} is at {y}..{} and the body shows {top}..{foot}", y + height);
        for later in ["welcome-theme-nord", "welcome-tabs-horizontal", "welcome-cockpit-tools"] {
            assert!(y < spots[later][1], "{name} is above {later}: {y} and {}", spots[later][1]);
        }
    }
    // The choice that follows the system is a card as tall as a look, and stands first among them, and not a chip like a caption.
    let (auto, nord) = (spots["welcome-theme-auto"], spots["welcome-theme-nord"]);
    assert_eq!(auto[3], nord[3], "as tall as a look: {auto:?} {nord:?}");
    assert!(auto[1] <= nord[1] + 0.5 && auto[0] < nord[0], "first in the track: {auto:?} {nord:?}");
}

#[gpui_kit::test]
fn every_step_ends_with_where_the_choices_are_had_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    for step in [Step::Agents, Step::Look, Step::FirstTab, Step::Hints] {
        go(cx, handle, &view, step);
        let said = describe(cx, &view);
        assert!(said.contains("  footer: You can change all this in Settings\n"), "{step:?}\n{said}");
        assert!(!said.contains("Later: palette"), "{step:?}\n{said}");
    }
}

#[gpui_kit::test]
fn a_body_that_goes_on_says_so_with_a_fade_at_the_edge_where_it_goes_on(cx: &mut TestAppContext) {
    // Every agent of the list: the first step is longer than the card.
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts_of_all());
    spots(cx, handle);
    assert!(describe(cx, &view).contains("  scroll: more below\n"), "{}", describe(cx, &view));
    // Taken to the end, it goes on above only; in the middle, both ways.
    let take = |cx: &mut TestAppContext, fraction: f32| {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                let most = f32::from(view.scroll.max_offset().y);
                view.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-most * fraction)));
                cx.notify();
            })
        })
        .expect("the window is open");
        spots(cx, handle);
    };
    take(cx, 0.5);
    assert!(describe(cx, &view).contains("  scroll: more above and below\n"), "{}", describe(cx, &view));
    take(cx, 1.0);
    assert!(describe(cx, &view).contains("  scroll: more above\n"), "{}", describe(cx, &view));
    // A step that fits says nothing of it.
    go(cx, handle, &view, Step::FirstTab);
    spots(cx, handle);
    assert!(!describe(cx, &view).contains("  scroll:"), "{}", describe(cx, &view));
}

/// A Mac with no agent on it: the three the stand-in facts know are all away.
fn facts_of_none() -> Facts {
    let mut facts = facts();
    facts.rows = vec![
        row(Agent::Claude, false, Standing::Absent),
        row(Agent::Codex, false, Standing::Absent),
        row(Agent::Cursor, false, Standing::Absent),
    ];
    facts
}

#[gpui_kit::test]
fn with_no_agent_found_the_first_tab_step_says_so_in_one_line_with_one_action_that_shows_how_to_install_and_runs_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts_of_none());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::FirstTab);
    let said = describe(cx, &view);
    assert!(said.contains("  start: No agent found. Start opens a shell [Show how to install]\n"), "{said}");
    // There is no choice of an agent to make, and the agent that is not there is not named.
    assert!(!said.contains("  agent: ") && !said.contains("the agent"), "{said}");
    let names = drawn(cx, handle);
    assert!(names.iter().any(|name| name == "first-tab-install"), "{names:?}");
    assert!(!names.iter().any(|name| name.starts_with("first-agent-")), "{names:?}");
    assert!(!said.contains("    install:"), "the lines wait for the click: {said}");

    // The click shows the lines that the first step knows, one for each agent that has one; nothing is typed, run or copied.
    click(cx, handle, &view, "first-tab-install");
    let said = describe(cx, &view);
    for (agent, line) in firstrun::install_lines() {
        assert!(said.contains(&format!("    install: {}: {line}\n", agent.title())), "{agent:?}\n{said}");
    }
    assert!(heard.borrow().others.is_empty() && heard.borrow().picks.is_empty(), "{:?}", heard.borrow().others);
    // A second click puts them away.
    click(cx, handle, &view, "first-tab-install");
    assert!(!describe(cx, &view).contains("    install:"), "{}", describe(cx, &view));

    // Start opens the tab that says so over its empty place, and types nothing into it.
    click(cx, handle, &view, "welcome-start");
    assert_eq!(heard.borrow().others, ["start bare"]);
}

#[gpui_kit::test]
fn with_agents_found_the_first_tab_step_names_the_one_that_starts_and_offers_no_install(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::FirstTab);
    let said = describe(cx, &view);
    assert!(said.contains("  agent: Claude Code [chosen]\n") && said.contains("  start: Start opens a tab with Claude Code\n"), "{said}");
    assert!(!said.contains("No agent found") && !drawn(cx, handle).iter().any(|name| name == "first-tab-install"), "{said}");
    // The sentence follows the choice, and Start types the agent's line, as it did.
    click(cx, handle, &view, "first-agent-shell");
    assert!(describe(cx, &view).contains("  start: Start opens a tab with a shell\n"), "{}", describe(cx, &view));
    click(cx, handle, &view, "first-agent-codex");
    assert!(describe(cx, &view).contains("  start: Start opens a tab with Codex\n"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-start");
    assert_eq!(heard.borrow().others, ["start codex"]);
}

/// The pointer goes down on a control and stays there, or comes up over it: the two halves of a click, for what is done by each.
fn pointer(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &'static str, down: bool) {
    bring_into_view(cx, handle, view, name);
    let (x, y) = centre_of(cx, handle, name);
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        let input = if down {
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input()
        } else {
            gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
            }
            .to_platform_input()
        };
        window.dispatch_event(input, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Four keys of their own, all on: a window key, one for the agents, one for dictation and one for the screen.
fn keys_config() -> Config {
    let mut config = Config::default();
    config.hotkey.enabled = true;
    config.hotkey.key = "ctrl-alt-j".into();
    config.rail.key = "ctrl-alt-k".into();
    config.voice.enabled = true;
    config.voice.key = "ctrl-alt-v".into();
    config.region.enabled = true;
    config.region.key = "ctrl-alt-r".into();
    config.next_waiting = String::new();
    config
}

#[gpui_kit::test]
fn every_key_is_a_button_with_a_cross_and_dictation_and_the_screen_can_be_tried(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &keys_config(), facts());
    go(cx, handle, &view, Step::Hints);
    let names = drawn(cx, handle);
    for name in [
        "welcome-key-window",
        "welcome-key-rail",
        "welcome-key-voice",
        "welcome-key-region",
        "welcome-key-off-window",
        "welcome-key-off-rail",
        "welcome-key-off-voice",
        "welcome-key-off-region",
        "welcome-region-try",
        "welcome-voice-test",
    ] {
        assert!(names.iter().any(|drawn| drawn == name), "{name} is not drawn; what is: {names:?}");
    }
    // What the step said before is still said, and now it says what can be tried.
    let said = describe(cx, &view);
    let key = |spec: &str| crate::settings_ui::describe_key(true, spec);
    let keys = format!(
        "  keys: window {}, agents {}, dictation {}, screen {}\n",
        key("ctrl-alt-j"),
        key("ctrl-alt-k"),
        key("ctrl-alt-v"),
        key("ctrl-alt-r")
    );
    assert!(said.contains(&keys), "{keys}{said}");
    assert!(said.contains("  dictation: allowed\n") && said.contains("  dictation can be tried [Try it]\n") && said.contains("  the screen can be tried [Try it]\n"), "{said}");
    assert!(!said.contains("recording:") && !said.contains("heard:"), "{said}");
    drop(view);

    // A key that is off has no cross, and says so. Dictation that macOS has not allowed yet is asked for and not tried.
    let mut off = keys_config();
    off.hotkey.enabled = false;
    off.rail.key = String::new();
    let mut undecided = facts();
    undecided.access = Access::Undecided;
    let (handle2, view2) = open_welcome_window(cx, &off, undecided);
    go(cx, handle2, &view2, Step::Hints);
    let names = drawn(cx, handle2);
    for name in ["welcome-key-window", "welcome-key-rail", "welcome-allow", "welcome-region-try"] {
        assert!(names.iter().any(|drawn| drawn == name), "{name}");
    }
    for name in ["welcome-key-off-window", "welcome-key-off-rail", "welcome-voice-test"] {
        assert!(!names.iter().any(|drawn| drawn == name), "{name} is drawn");
    }
    assert!(describe(cx, &view2).contains("  keys: window off, agents off, "), "{}", describe(cx, &view2));
}

#[gpui_kit::test]
fn a_click_on_a_key_and_then_the_keys_to_have_is_one_pick_and_the_other_shortcuts_are_put_aside_meanwhile(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &keys_config(), facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Hints);
    click(cx, handle, &view, "welcome-key-window");
    assert!(describe(cx, &view).contains("  recording: window\n"), "{}", describe(cx, &view));
    assert_eq!(heard.borrow().others, ["recording on"], "the shortcuts that work from anywhere are put aside first");
    cx.simulate_keystrokes(handle, "ctrl-alt-m");
    assert_eq!(
        heard.borrow().picks,
        [vec![Pick::Shortcut(Shortcut::Window, Some("ctrl-alt-m".into()))]],
        "the keys pressed are the key"
    );
    // The shortcuts are given back before the pick is heard, so that the key is taken up with the rest.
    assert_eq!(heard.borrow().others, ["recording on", "recording off", "picked"]);
    assert!(!describe(cx, &view).contains("recording:"), "{}", describe(cx, &view));
}

#[gpui_kit::test]
fn escape_leaves_a_key_as_it_was_and_backspace_turns_it_off_and_neither_ends_the_welcome(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &keys_config(), facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Hints);
    click(cx, handle, &view, "welcome-key-rail");
    cx.simulate_keystrokes(handle, "escape");
    assert!(heard.borrow().picks.is_empty());
    assert_eq!(heard.borrow().others, ["recording on", "recording off"], "escape was for the recording, not for the welcome");
    assert!(!describe(cx, &view).contains("recording:"));

    click(cx, handle, &view, "welcome-key-rail");
    cx.simulate_keystrokes(handle, "backspace");
    assert_eq!(heard.borrow().picks, [vec![Pick::Shortcut(Shortcut::Agents, None)]]);
    assert_eq!(heard.borrow().others, ["recording on", "recording off", "recording on", "recording off", "picked"]);

    // Escape with nothing recorded is what it was: the welcome is read.
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(heard.borrow().others.last().map(String::as_str), Some("done"));
}

#[gpui_kit::test]
fn a_key_that_is_another_shortcuts_is_refused_with_the_reason_and_the_recording_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &keys_config(), facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Hints);
    click(cx, handle, &view, "welcome-key-voice");
    // The window's own key, and one that cannot be a shortcut at all.
    cx.simulate_keystrokes(handle, "ctrl-alt-j");
    let said = describe(cx, &view);
    assert!(said.contains("  recording: dictation (refused: Show Cursio uses that already)\n"), "{said}");
    cx.simulate_keystrokes(handle, "shift-tab");
    assert!(describe(cx, &view).contains("  recording: dictation (refused: "), "{}", describe(cx, &view));
    assert!(heard.borrow().picks.is_empty(), "{:?}", heard.borrow().picks);
    // Its own key is its own to take again, and a free key ends the recording in a pick.
    cx.simulate_keystrokes(handle, "ctrl-alt-n");
    assert_eq!(heard.borrow().picks, [vec![Pick::Shortcut(Shortcut::Dictation, Some("ctrl-alt-n".into()))]]);
    assert!(!describe(cx, &view).contains("recording:"));
}

#[gpui_kit::test]
fn the_cross_turns_a_key_off_and_leaving_the_step_leaves_a_key_that_was_being_recorded_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &keys_config(), facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Hints);
    click(cx, handle, &view, "welcome-key-off-region");
    assert_eq!(heard.borrow().picks, [vec![Pick::Shortcut(Shortcut::Region, None)]]);
    // A click on a key while another is recorded moves the recording; the shortcuts are put aside once.
    click(cx, handle, &view, "welcome-key-window");
    click(cx, handle, &view, "welcome-key-voice");
    assert!(describe(cx, &view).contains("  recording: dictation\n"), "{}", describe(cx, &view));
    // And one more click on the key that is recorded leaves it.
    click(cx, handle, &view, "welcome-key-voice");
    assert!(!describe(cx, &view).contains("recording:"));
    click(cx, handle, &view, "welcome-key-window");
    go(cx, handle, &view, Step::FirstTab);
    assert_eq!(
        heard.borrow().others,
        ["picked", "recording on", "recording off", "recording on", "recording off"],
        "the shortcuts are given back when the step is left"
    );
}

#[gpui_kit::test]
fn the_button_for_dictation_is_the_dictation_key_held_and_what_is_said_is_shown_in_the_welcome(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &keys_config(), facts());
    let (heard, _listening) = listen(cx, &view);
    go(cx, handle, &view, Step::Hints);
    pointer(cx, handle, &view, "welcome-voice-test", true);
    assert!(describe(cx, &view).contains("[Try it] (listening)"), "{}", describe(cx, &view));
    pointer(cx, handle, &view, "welcome-voice-test", false);
    assert_eq!(heard.borrow().others, ["voice key down", "voice key up"]);
    // A release that comes without a press (a click that was not on the button, anywhere in the card) is not the key.
    click(cx, handle, &view, "welcome-region-try");
    assert_eq!(heard.borrow().others, ["voice key down", "voice key up", "point at the screen"]);

    cx.update(|cx| view.update(cx, |view, cx| view.dictated("  open the browser  ", cx)));
    let said = describe(cx, &view);
    assert!(said.contains("  heard: \"open the browser\"\n"), "{said}");
    // Nothing that was not said is shown.
    cx.update(|cx| view.update(cx, |view, cx| view.dictated("   ", cx)));
    assert!(describe(cx, &view).contains("  heard: \"open the browser\"\n"));
}

#[gpui_kit::test]
fn no_control_of_a_step_is_over_another_or_beyond_the_side_of_the_card(cx: &mut TestAppContext) {
    let mut with = facts();
    with.looks = vec![crate::import::Found { source: crate::import::Source::Ghostty, path: PathBuf::from("/stand-in-home/ghostty") }];
    let (_guard, handle, view) = welcome_window(cx, &keys_config(), with);
    // What is in the head and the foot of the card is not in the body that scrolls, and may be drawn where the body would be.
    let card = ["welcome-close", "welcome-back", "welcome-skip", "welcome-next", "welcome-start", "welcome-done", "welcome-settings"];
    for step in [Step::Agents, Step::Look, Step::FirstTab, Step::Hints] {
        go(cx, handle, &view, step);
        let spots = spots(cx, handle);
        let [x, _, w, _] = spots["welcome-close"];
        let side = x + w;
        let body: Vec<(&String, &[f32; 4])> = spots.iter().filter(|(name, _)| !card.contains(&name.as_str())).collect();
        assert!(body.len() > 3, "{step:?}: {:?}", spots.keys().collect::<Vec<_>>());
        for (ix, (a, [ax, ay, aw, ah])) in body.iter().enumerate() {
            assert!(ax + aw <= side + 1.0, "{step:?}: {a} reaches {} and the card ends at {side}", ax + aw);
            for (b, [bx, by, bw, bh]) in &body[ix + 1..] {
                let across = (ax + aw).min(bx + bw) - ax.max(*bx);
                let down = (ay + ah).min(by + bh) - ay.max(*by);
                assert!(!(across > 1.0 && down > 1.0), "{step:?}: {a} and {b} are one over the other");
            }
        }
    }
}

/// A Mac with every agent in the list: Claude Code and Codex are here and want their hooks, the others are not (each says how to install it).
fn facts_of_all() -> Facts {
    let mut facts = facts();
    facts.rows = Agent::ALL
        .into_iter()
        .map(|agent| match agent {
            Agent::Claude | Agent::Codex => row(agent, true, Standing::Open),
            Agent::Omp => row(agent, false, Standing::Itself),
            _ => row(agent, false, Standing::Absent),
        })
        .collect();
    facts
}

/// How far below the top of the body the Install button of omp (the last agent that has one) was, in the step with every agent, when the
/// banner above the rows kept its words in a column beside its button: the banner was 165 pt tall, and `scroll 512 330 -30` of the
/// onboarding script, which is a short scroll and not one to the end, left the button below the card.
const OMP_INSTALL_BELOW_THE_TOP_BEFORE: f32 = 798.5;

#[gpui_kit::test]
fn the_agents_step_is_shorter_by_a_banner_that_keeps_its_button_on_its_title_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts_of_all());
    let spots = spots(cx, handle);
    let body = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.scroll.bounds())).expect("the window is open");
    let top = f32::from(body.origin.y);
    let [_, omp, _, _] = spots["install-omp"];
    assert!(
        omp - top <= OMP_INSTALL_BELOW_THE_TOP_BEFORE - 24.0,
        "the Install of omp is {} pt below the top of the body, and was {OMP_INSTALL_BELOW_THE_TOP_BEFORE}: a short scroll has to reach it",
        omp - top
    );
    // The button of the banner is on the line of its title, at the top of the body, and not in the middle of three lines of words.
    let [_, all, _, _] = spots["welcome-setup-all"];
    assert!(all - top < 32.0, "the banner begins the body, and its button is on its first line: {}", all - top);
    // Every control of the body is within the side of the card, and none is over another.
    let card = ["welcome-close", "welcome-back", "welcome-skip", "welcome-next"];
    let side = spots["welcome-close"][0] + spots["welcome-close"][2];
    let controls: Vec<(&String, &[f32; 4])> = spots.iter().filter(|(name, _)| !card.contains(&name.as_str())).collect();
    for (ix, (a, [ax, ay, aw, ah])) in controls.iter().enumerate() {
        assert!(ax + aw <= side + 1.0, "{a} reaches {} and the card ends at {side}", ax + aw);
        for (b, [bx, by, bw, bh]) in &controls[ix + 1..] {
            let across = (ax + aw).min(bx + bw) - ax.max(*bx);
            let down = (ay + ah).min(by + bh) - ay.max(*by);
            assert!(!(across > 1.0 && down > 1.0), "{a} and {b} are one over the other");
        }
    }
}

#[gpui_kit::test]
fn with_agents_found_each_row_has_one_set_up_and_one_set_up_all_serves_the_box_and_the_question_to_the_agents_is_a_section_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, &Config::default(), facts());
    let names = drawn(cx, handle);
    // One button that sets up for each agent that is here and can be set up, one for the box, and no other that sets anything up.
    let set_up: Vec<&String> = names.iter().filter(|name| name.starts_with("set-up-")).collect();
    assert_eq!(set_up, ["set-up-claude-code", "set-up-codex"], "{names:?}");
    assert_eq!(names.iter().filter(|name| name.contains("setup-all")).count(), 1, "{names:?}");
    // The question to the agents has its two answers, which are not the buttons of the rows.
    assert!(names.iter().any(|name| name == "welcome-teach-not-now") && names.iter().any(|name| name == "welcome-teach-yes"), "{names:?}");
    // The box says once what it is for; each row says what it writes (see `row_detail`), and no note over the list says it for all.
    let said = describe(cx, &view);
    assert!(said.contains("  teach: Teach my agents about Cursio [Not now] [Yes]\n"), "{said}");
    assert!(!said.contains("Let your agents know") && !said.contains("Tell agents they are in Cursio"), "{said}");
}

#[gpui_kit::test]
fn teaching_the_agents_about_cursio_is_asked_once_and_yes_teaches_them_and_not_now_is_remembered(cx: &mut TestAppContext) {
    let temp = std::env::temp_dir().join(format!("cursio-welcome-teach-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    let library = crate::library::Library::at(temp.join("library"));
    library.ensure_builtin_skill("cursio").expect("builtin skill");
    let folders = crate::library::Folders::under(&temp);
    std::fs::create_dir_all(temp.join(".claude")).unwrap();
    std::fs::create_dir_all(temp.join(".omp/agent")).unwrap();
    let data_dir = temp.join("data");

    let mut with = facts();
    with.teach_dismissed = welcome::teach_dismissed_in(&data_dir);
    with.teach_storage = Some((library.clone(), folders.clone(), data_dir.clone()));

    let (guard, handle, view) = welcome_window(cx, &Config::default(), with);
    let (heard, _listening) = listen(cx, &view);
    let before = describe(cx, &view);
    assert!(before.contains("  teach: Teach my agents about Cursio [Not now] [Yes]\n"), "{before}");
    // One line says what Yes writes, for the agents that were found and read skills.
    assert!(before.contains("    Adds a skill and a note at the start of each session to Claude Code and Codex\n"), "{before}");

    // One-click Yes teaches the present agents and emits Pick::TellAgents(true).
    click(cx, handle, &view, "welcome-teach-yes");
    assert_eq!(heard.borrow().picks, [[Pick::TellAgents(true)]]);
    assert!(temp.join(".claude/skills/cursio/SKILL.md").exists());
    assert!(temp.join(".omp/agent/skills/cursio/SKILL.md").exists());
    assert!(std::fs::read_to_string(temp.join(".claude/settings.json")).unwrap().contains("SessionStart"));
    let after = describe(cx, &view);
    assert!(after.contains("  teach: Teach my agents about Cursio: Done. The Set up switch of each agent, in Settings under Agents, takes it away\n"), "{after}");
    drop(guard);

    // "Not now" is remembered and asks nothing again when reopened.
    let data_dir2 = temp.join("data-dismissed");
    let mut with2 = facts();
    with2.teach_dismissed = welcome::teach_dismissed_in(&data_dir2);
    with2.teach_storage = Some((library.clone(), folders.clone(), data_dir2.clone()));
    let (guard2, handle2, view2) = welcome_window(cx, &Config::default(), with2);
    click(cx, handle2, &view2, "welcome-teach-not-now");
    assert!(welcome::teach_dismissed_in(&data_dir2));
    assert!(!describe(cx, &view2).contains("  teach:"), "{}", describe(cx, &view2));
    drop(guard2);

    let mut reopened = facts();
    reopened.teach_dismissed = welcome::teach_dismissed_in(&data_dir2);
    reopened.teach_storage = Some((library, folders, data_dir2));
    let (_guard3, handle3, view3) = welcome_window(cx, &Config::default(), reopened);
    let drawn = spots(cx, handle3);
    assert!(!drawn.contains_key("welcome-teach-yes") && !drawn.contains_key("welcome-teach-not-now"));
    assert!(!describe(cx, &view3).contains("  teach:"));

    let _ = std::fs::remove_dir_all(&temp);
}
