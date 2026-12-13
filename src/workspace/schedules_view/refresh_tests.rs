//! The glance at the automations stays true while it is open: an automation that an agent's ask has just made (the config file read again) is in it at once, and one that is gone is not, with no need to
//! close it and open it again.

use super::super::chrome_window_tests::scene;
use super::super::plugin_prompt_window_tests::frames;
use super::*;
use gpui_kit::TestAppContext;

/// What the open glance lists now, as a script reads it.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| {
        let open = workspace.read(cx).schedules_open.as_ref().expect("the glance is open");
        open.view().read(cx).describe(crate::schedule_words::unix_now()).lines().filter(|line| line.starts_with("coming: ")).map(str::to_string).collect()
    })
}

fn with_schedules(cx: &mut TestAppContext, workspace: &Entity<Workspace>, text: &str) {
    let read = Config::parse(text).expect("the file is well made");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { schedules: read.schedules.clone(), ..ws.config.clone() };
            ws.apply_config(&config, cx);
        })
    });
}

#[gpui_kit::test]
fn the_open_glance_shows_an_automation_that_the_config_gets_while_it_is_open_and_drops_one_that_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1200.0, &[91], None, None);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_glance(window, cx))).expect("the window is open");
    frames(cx, handle);
    assert!(listed(cx, &workspace).is_empty(), "nothing is made yet: {:?}", listed(cx, &workspace));

    with_schedules(cx, &workspace, "[[schedule]]\nname = \"morning\"\nwhen = 'every 20m'\ncommand = \"true\"\n");
    frames(cx, handle);
    let now = listed(cx, &workspace);
    assert!(now.len() == 1 && now[0].starts_with("coming: morning | "), "what was made is listed at once: {now:?}");

    with_schedules(cx, &workspace, "");
    frames(cx, handle);
    assert!(listed(cx, &workspace).is_empty(), "and one that was removed is gone: {:?}", listed(cx, &workspace));
}
