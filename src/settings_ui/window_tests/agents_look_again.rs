//! The Agents page says `Not installed` for an agent that the person installed in a terminal while the page was open or behind another window: it read the computer when it was
//! opened and again only when it was left and opened anew. It looks again now when the window comes back to the front, when a command ends in a pane while the page is open, and when
//! the page is shown (`catalogue_look_again`). The agent here is one of the person's own, named for a program that no computer has, and the program is put in a folder that the test
//! gave first to the lookups of its thread (`testkit::programs_first`) the way an install puts one: after the page was drawn.

use super::*;
use crate::catalogue::State;
use crate::config::AcpAgentConfig;
use crate::testkit::programs_first;
#[cfg(unix)]
use crate::testkit::stage;

const PROGRAM: &str = "late-agent-only-here-7c1e";
const ID: &str = "late-agent";

fn config() -> Config {
    Config { own_acp: vec![AcpAgentConfig { name: "Late Agent".to_string(), command: PROGRAM.to_string(), ..Default::default() }], ..Config::default() }
}

fn state(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> State {
    cx.update(|cx| view.read(cx).catalogue_state(ID))
}

/// What `npm install -g` did: a program of that name, in the place that is looked in.
fn install(folder: &std::path::Path) {
    #[cfg(unix)]
    stage::executable(&folder.join(PROGRAM), "#!/bin/sh\nexit 0\n");
    #[cfg(windows)]
    std::fs::write(folder.join(format!("{PROGRAM}.cmd")), "@exit /b 0\r\n").unwrap();
}

#[gpui_kit::test]
fn an_agent_installed_while_the_page_was_open_is_found_when_the_window_comes_back(cx: &mut TestAppContext) {
    let here = programs_first::with(&[]);
    let (_guard, _handle, view) = settings_window(cx, Page::Agents, &config());
    assert_eq!(state(cx, &view), State::NotFound, "nothing is installed yet, and the page says so");
    install(here.folder());
    assert_eq!(state(cx, &view), State::NotFound, "the page does not know until it looks");
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_back(cx)));
    assert_eq!(state(cx, &view), State::Found, "the window came back to the front: the page looked again and the agent is here");
}

#[gpui_kit::test]
fn the_end_of_a_command_in_a_pane_makes_the_open_page_look_again(cx: &mut TestAppContext) {
    let here = programs_first::with(&[]);
    let (_guard, _handle, view) = settings_window(cx, Page::Agents, &config());
    // A look is made now, and not the one that the page made when it was opened: how long ago that was depends on how long this computer took to draw the window, and a look that is older than
    // `catalogue_page::LOOK_AGAIN` (a second and a half) is no look a moment ago.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_looked_long_ago();
            view.catalogue_command_ended(cx);
        })
    });
    install(here.folder());
    // That was a look a moment ago: a command that ends in the same moment asks for none, which is a run of short commands being one look.
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_command_ended(cx)));
    assert_eq!(state(cx, &view), State::NotFound, "a look was just made");
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_looked_long_ago();
            view.catalogue_command_ended(cx);
        })
    });
    assert_eq!(state(cx, &view), State::Found, "the install ran in a pane and its command ended: the page says the agent is here");
}

#[gpui_kit::test]
fn a_page_that_is_not_the_agents_page_does_not_look_and_the_agents_page_looks_when_it_is_shown(cx: &mut TestAppContext) {
    let here = programs_first::with(&[]);
    let (_guard, handle, view) = settings_window(cx, Page::General, &config());
    install(here.folder());
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_looked_long_ago();
            view.catalogue_command_ended(cx);
            view.catalogue_back(cx);
        })
    });
    assert_eq!(state(cx, &view), State::NotFound, "no Agents page is open: nothing is read for a page that is not shown");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Agents, window, cx))).unwrap();
    assert_eq!(state(cx, &view), State::Found, "the page that is shown reads the computer");
}

#[gpui_kit::test]
fn an_agent_that_is_nowhere_stays_not_installed_and_one_that_was_taken_away_is_not_installed_again(cx: &mut TestAppContext) {
    let here = programs_first::with(&[]);
    let (_guard, _handle, view) = settings_window(cx, Page::Agents, &config());
    let look = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            view.update(cx, |view, cx| {
                view.catalogue_looked_long_ago();
                view.catalogue_command_ended(cx);
            })
        })
    };
    look(cx);
    assert_eq!(state(cx, &view), State::NotFound, "a command ended and nothing was installed");
    install(here.folder());
    look(cx);
    assert_eq!(state(cx, &view), State::Found);
    #[cfg(unix)]
    std::fs::remove_file(here.folder().join(PROGRAM)).unwrap();
    #[cfg(windows)]
    std::fs::remove_file(here.folder().join(format!("{PROGRAM}.cmd"))).unwrap();
    look(cx);
    assert_eq!(state(cx, &view), State::NotFound, "the program is gone, and the page says it is not here");
}
