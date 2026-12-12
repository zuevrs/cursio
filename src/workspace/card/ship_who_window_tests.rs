//! The line of the commit box that says git does not know who the person is, as a person meets it: one calm line with the button that sets them, before any commit was tried; the two
//! lines that the button opens; what they do with nothing typed; and what is left when the name and the email are written. Nothing here writes the git config of whoever runs the tests:
//! the write is `gitops::set_author`'s test, in a home of its own, and the answer that comes back from it is handed to the window as it would come.

use super::*;
use crate::workspace::card::ship_who::Which;

/// The window of the commit box over a project, with the author that git is said to know: none.
#[cfg(unix)]
fn who_is_unknown(cx: &mut TestAppContext, project: &Path) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = thread_with_changes(cx, project, "true");
    let root = project.to_path_buf();
    view.update(cx, |ws, cx| {
        ws.files.card.ship.author = Some((root, Err(gitops::Error::NoIdentity)));
        cx.notify();
    });
    (guard, handle, view)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_missing_name_and_email_is_a_line_with_a_button_and_the_button_opens_two_lines_that_refuse_nothing_typed(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("who-window-lines");
    let (_guard, handle, view) = who_is_unknown(cx, &project);

    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-who-set".to_string()), "the button is there before anything was tried: {drawn:?}");
    assert!(!drawn.contains(&"ship-who-name".to_string()) && !drawn.contains(&"ship-who-trouble".to_string()), "{drawn:?}");
    assert!(drawn.contains(&"ship-commit".to_string()), "the rest of the box is drawn: {drawn:?}");

    click(cx, handle, "ship-who", "ship-who-set");
    let drawn = names(cx, handle);
    for name in ["ship-who-name", "ship-who-email", "ship-who-save", "ship-who-cancel"] {
        assert!(drawn.contains(&name.to_string()), "{name} is drawn once the button was pressed: {drawn:?}");
    }
    assert!(!drawn.contains(&"ship-who-set".to_string()), "the button gives way to the lines: {drawn:?}");

    // Save with nothing typed: refused, with why, on the name; nothing is written, and the lines stay.
    click(cx, handle, "ship-who", "ship-who-save");
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-who-trouble".to_string()), "{drawn:?}");
    assert!(drawn.contains(&"ship-who-name".to_string()), "the lines stay open: {drawn:?}");
    let still_unknown = view.read_with(cx, |ws, _| matches!(ws.files.card.ship.author, Some((_, Err(gitops::Error::NoIdentity)))));
    assert!(still_unknown, "nothing was written, so git still does not know");
    let refused = view.read_with(cx, |ws, _| ws.files.card.ship.who.as_ref().and_then(|who| who.refused()));
    assert_eq!(refused, Some(Which::Name));

    // Cancel puts the lines away and the button is there again.
    click(cx, handle, "ship-who", "ship-who-cancel");
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-who-set".to_string()) && !drawn.contains(&"ship-who-name".to_string()), "{drawn:?}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn when_git_has_the_name_and_email_the_line_is_gone_and_the_box_says_who_the_commit_is_by(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("who-window-written");
    let (_guard, handle, view) = who_is_unknown(cx, &project);
    click(cx, handle, "ship-who", "ship-who-set");
    assert!(names(cx, handle).contains(&"ship-who-name".to_string()));

    // What `set_author` and a second look at the author came to, as the write hands it back.
    let root = project.to_path_buf();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.who_written(root, Ok("Ada <ada@example.com>".to_string()), window, cx));
    })
    .expect("the window is open");
    let drawn = names(cx, handle);
    assert!(!drawn.iter().any(|name| name.starts_with("ship-who")), "no line is left: {drawn:?}");
    let known = view.read_with(cx, |ws, _| ws.files.card.ship.author.as_ref().map(|(_, who)| who.clone()));
    assert_eq!(known, Some(Ok("Ada <ada@example.com>".to_string())));
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.who.is_none()));
}

#[cfg(unix)]
#[gpui_kit::test]
fn git_that_refuses_the_write_leaves_the_lines_open_with_what_it_said(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("who-window-refused");
    let (_guard, handle, view) = who_is_unknown(cx, &project);
    click(cx, handle, "ship-who", "ship-who-set");
    let root = project.to_path_buf();
    let refusal = gitops::Error::Failed { code: Some(255), output: "error: could not lock config file".to_string() };
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.who_written(root, Err(refusal), window, cx))).expect("the window is open");
    let drawn = names(cx, handle);
    assert!(drawn.contains(&"ship-who-trouble".to_string()) && drawn.contains(&"ship-who-name".to_string()), "{drawn:?}");
    let still_unknown = view.read_with(cx, |ws, _| matches!(ws.files.card.ship.author, Some((_, Err(gitops::Error::NoIdentity)))));
    assert!(still_unknown);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_project_on_another_computer_keeps_the_command_to_run_there_and_has_no_button(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("who-window-far");
    let (_guard, handle, view) = who_is_unknown(cx, &project);
    assert!(names(cx, handle).contains(&"ship-who-set".to_string()));
    view.update(cx, |ws, _| ws.machine = Some("far".to_string()));
    let drawn = names(cx, handle);
    assert!(!drawn.contains(&"ship-who-set".to_string()), "nothing is written to another computer from here: {drawn:?}");
    assert!(drawn.contains(&"ship-copy-command".to_string()), "the command to run there is offered: {drawn:?}");
}
