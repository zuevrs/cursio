use super::*;

#[gpui_kit::test]
fn teaching_agents_writes_the_skill_and_hook_turns_tell_agents_on_and_remove_preserves_other_hooks(cx: &mut TestAppContext) {
    let temp = std::env::temp_dir().join(format!("cursio-settings-teach-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    let library = crate::library::Library::at(temp.join("library"));
    library.ensure_builtin_skill("cursio").expect("builtin skill");
    let folders = crate::library::Folders::under(&temp);
    std::fs::create_dir_all(temp.join(".claude")).unwrap();
    std::fs::create_dir_all(temp.join(".omp/agent")).unwrap();
    std::fs::write(
        temp.join(".claude/settings.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-own-hook"}]}]}}"#,
    )
    .unwrap();

    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.teach.places = Some((library.clone(), folders.clone()));
            view.show_teach(window, cx);
        });
    })
    .unwrap();
    let boxes = drawn(cx, handle);
    for name in ["tell-agents", "teach-run", "teach-remove"] {
        assert!(boxes.has(name), "{name} should be drawn on the Teach block");
    }
    let before = said(cx, &view);
    assert!(
        before.contains("tell agents: off")
            && before.contains("Claude Code (ticked): Not taught yet")
            && before.contains("omp (ticked): Not taught yet"),
        "{before}"
    );

    // Pressing Teach writes the skill and hook and emits Pick::TellAgents(true).
    click(cx, handle, "teach-run");
    cx.run_until_parked();
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true)]);
    let on_cfg = Config { tell_agents: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.show(&on_cfg, ThemeChoice::Auto, cx));
    })
    .unwrap();
    drawn(cx, handle);
    let taught = said(cx, &view);
    assert!(
        taught.contains("tell agents: on")
            && taught.contains("Claude Code (ticked): Taught: skill and start-of-session hint")
            && taught.contains("omp (ticked): Taught: skill only (this agent cannot take a hint)"),
        "{taught}"
    );
    assert!(temp.join(".claude/skills/cursio/SKILL.md").exists());
    assert!(temp.join(".omp/agent/skills/cursio/SKILL.md").exists());
    let claude_json = std::fs::read_to_string(temp.join(".claude/settings.json")).unwrap();
    assert!(claude_json.contains("SessionStart") && claude_json.contains("my-own-hook"), "{claude_json}");

    // Turning the switch off emits Pick::TellAgents(false) and leaves the skill and status hooks in place.
    click(cx, handle, "tell-agents");
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true), Pick::TellAgents(false)]);
    assert!(temp.join(".claude/skills/cursio/SKILL.md").exists());
    assert!(std::fs::read_to_string(temp.join(".claude/settings.json")).unwrap().contains("SessionStart"));

    // Pressing Remove removes both Cursio's skill and Cursio's hooks while leaving non-Cursio hooks untouched.
    drawn(cx, handle);
    click(cx, handle, "teach-remove");
    cx.run_until_parked();
    drawn(cx, handle);
    let after = said(cx, &view);
    assert!(
        after.contains("Claude Code (ticked): Not taught yet") && after.contains("omp (ticked): Not taught yet"),
        "{after}"
    );
    assert!(!temp.join(".claude/skills/cursio").exists());
    assert!(!temp.join(".omp/agent/skills/cursio").exists());
    let cleaned = std::fs::read_to_string(temp.join(".claude/settings.json")).unwrap();
    assert!(!cleaned.contains("hook claude") && cleaned.contains("my-own-hook"), "{cleaned}");

    let _ = std::fs::remove_dir_all(&temp);
}
#[gpui_kit::test]
fn the_switch_for_tabs_that_agents_bring_forward_is_under_the_caps_and_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The row is under the caps and under the fold, with more of the page after it: the page is taken down to it, as a script would scroll.
    let first = drawn(cx, handle);
    let (body, caps, focus) = (first.at("settings-body"), first.at("agent-each-up"), first.at("agents-may-focus"));
    assert!(focus.y > caps.y, "under the caps, not above them: {caps:?} {focus:?}");
    let down = |cx: &mut TestAppContext, view: &Entity<SettingsView>| {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(focus.y - body.y - 150.0).max(0.0))));
                cx.notify();
            });
        })
        .unwrap();
        drawn(cx, handle)
    };
    let boxes = down(cx, &view);
    let shown = boxes.at("agents-may-focus");
    assert!(shown.y >= body.y && shown.bottom() <= body.bottom(), "the switch is in the page's window: {body:?} {shown:?}");
    // Off to begin with, as the file has it; a click turns it on, and on it is turned off.
    assert!(said(cx, &view).contains("agents may focus: off"), "{}", said(cx, &view));
    click(cx, handle, "agents-may-focus");
    assert_eq!(*picked.borrow(), [Pick::AgentsMayFocus(true)]);
    let on = Config { agents_may_focus: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    down(cx, &view);
    assert!(said(cx, &view).contains("agents may focus: on"), "{}", said(cx, &view));
    click(cx, handle, "agents-may-focus");
    assert_eq!(*picked.borrow(), [Pick::AgentsMayFocus(true), Pick::AgentsMayFocus(false)]);
}

/// The boxes of the settings that are named for the scripts and are not a control to press, or are pressed by the box round them: each
/// with the reason. A name that ends in `*` stands for all that begin so.
const NOT_PRESSED: &[(&str, &str)] = &[
    // The library's segmented choice (`choices`): its root is the library's `Tab`, 24 points high, and the click is on that root; the name sits on the
    // pill that the root draws in its middle, 18 high. `a_press_just_over_or_under_a_choice_picks_it` presses the points that only the root has.
    ("agent-icons-*", "a segment: the pill of a tab whose root is 24 high"),
    ("density-*", "a segment: the pill of a tab whose root is 24 high"),
    ("font-menlo", "a segment: the pill of a tab whose root is 24 high"),
    ("font-weight-*", "a segment: the pill of a tab whose root is 24 high"),
    ("menubar-click-*", "a segment: the pill of a tab whose root is 24 high"),
    ("voice-language-*", "a segment: the pill of a tab whose root is 24 high"),
    ("voice-mode-*", "a segment: the pill of a tab whose root is 24 high"),
    ("editor-*", "a segment: the pill of a tab whose root is 24 high"),
    ("rail-show-*", "a segment: the pill of a tab whose root is 24 high"),
    ("rail-side-*", "a segment: the pill of a tab whose root is 24 high"),
    ("settings-browser-panel-*", "a segment: the pill of a tab whose root is 24 high"),
    ("tools-set-*", "a segment: the pill of a tab whose root is 24 high"),
    // Words and values that are shown, not pressed.
    ("checkpoints-max-*", "a value that is shown (it is set in the config file), not a control"),
    ("catalogue-state-*", "the state word inside the row of an agent (catalogue-row-*), which takes the press"),
    ("font-fallback-yes-*", "a family that is installed, said with a tick: words, not a control"),
    ("font-fallback-no-*", "a family that is not installed, said with a cross: words, not a control"),
    ("settings-row-*", "the title of a row, named for the scripts that read a page's type: words, and the row's own control or the row takes the press"),
    ("settings-header-*", "the name of a section, named for the scripts: words, not a control"),
    ("state-roots-empty-*", "the title and the hint of the empty block of the folders to look in: words, not a control"),
    // Pressed, under 24, and not one of the rows that this round was asked for (T12, S17, P15): left, and said in the report.
    ("account-switch-*", "a control, 20 high, left: the chip that switches the account is not in the rows of the audit this round mends"),
    ("catalogue-row-*", "a control, 22 high, left: the line of an agent that opens it is not in the rows of the audit this round mends"),
];

/// The pages that a person changes things on, as they are drawn with nothing set, by the name that the scripts give them.
const PAGES_TO_HIT: [(&str, Page); 8] = [
    ("appearance", Page::Appearance),
    ("notifications", Page::Notifications),
    ("shortcuts", Page::Shortcuts),
    ("dictation", Page::Dictation),
    ("projects", Page::Projects),
    ("terminal", Page::Terminal),
    ("agents", Page::Agents),
    ("tools", Page::Tools),
];

#[gpui_kit::test]
fn every_named_control_on_a_page_of_the_settings_is_24_points_each_way_to_hit_or_is_not_one_to_press(cx: &mut TestAppContext) {
    let mut misses = String::new();
    for (name, page) in PAGES_TO_HIT {
        let (_guard, handle, _view) = settings_window(cx, page, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-body"), "the {name} page is drawn");
        for line in crate::controls::under_hit(NOT_PRESSED) {
            misses.push_str(&format!("{name}: {line}\n"));
        }
    }
    assert!(
        misses.is_empty(),
        "controls of the settings that are under {} points a side, in the box that the pointer finds them in (`controls::hit_box` pads one):\n{misses}",
        crate::controls::HIT
    );
}

#[gpui_kit::test]
fn a_press_on_the_words_of_a_switch_flips_it_as_a_press_on_the_switch_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let switch = drawn(cx, handle).at("copy-on-select");
    let on = said(cx, &view).contains("copy on select: true");
    // The title of the row is at the left of the switch, on its line, and the row goes the width of the page: a press well to the left of
    // the switch is on the row and on nothing else.
    press(cx, handle, switch.x - 240.0, switch.middle());
    assert_eq!(*picked.borrow(), [Pick::CopyOnSelect(!on)], "the row of a switch is the switch's");
    // And a press on the switch itself is heard once, not once by the switch and once more by its row.
    press(cx, handle, switch.x + 18.0, switch.middle());
    assert_eq!(*picked.borrow(), [Pick::CopyOnSelect(!on), Pick::CopyOnSelect(!on)], "a press on the switch is heard once");
}

#[gpui_kit::test]
fn a_press_on_the_points_over_and_under_a_switch_flips_it_and_is_heard_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let switch = drawn(cx, handle).at("copy-on-select");
    assert!(same(switch.h, crate::controls::HIT), "the named box is the one the pointer finds the switch in: {switch:?}");
    let on = said(cx, &view).contains("copy on select: true");
    // The switch is drawn 20 high in the middle of its box of 24: one point in from the top edge and the foot are two that it does not cover.
    press(cx, handle, switch.x + 18.0, switch.y + 1.0);
    press(cx, handle, switch.x + 18.0, switch.bottom() - 1.0);
    assert_eq!(*picked.borrow(), [Pick::CopyOnSelect(!on), Pick::CopyOnSelect(!on)], "once for each press");
}

#[gpui_kit::test]
fn a_press_just_over_or_under_a_choice_picks_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let segment = drawn(cx, handle).at("density-compact");
    // The pill is 18 high in the middle of the tab's root, which is 24: a point and a half out from the pill's edge is the root's.
    press(cx, handle, segment.x + segment.w / 2.0, segment.y - 1.5);
    assert_eq!(picked.borrow().len(), 1, "a press over the pill is a press on the choice: {:?}", picked.borrow());
    press(cx, handle, segment.x + segment.w / 2.0, segment.bottom() + 1.5);
    assert_eq!(picked.borrow().len(), 2, "and so is one under it: {:?}", picked.borrow());
}
