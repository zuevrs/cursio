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
