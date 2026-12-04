//! A Thread's folder where `govern` compares a file's path with it (`fix186` t5, b760).
//!
//! `ChatLog::cwd` is what the engine SAID for a person (`~/Projects/x`), and the files that an agent names are whole paths (`/Users/me/Projects/x/src/a.rs`): `Always allow` for an
//! edit and the banner of what a turn changed outside its plan compared the two as they were, so for every project under the home folder no edit was offered for the session and the
//! banner named whole paths where it should say `src/network.rs`. The other tests of the asks give the Thread a whole path (`/w`), which is why they never saw it.

use super::super::govern;
use super::mentions_and_drafts::permission;
use super::*;

/// A path of these fixtures as this system tells it: a Windows path has a drive and its parts are parted by `\`, and a Unix path is as it was written.
fn native(path: &str) -> String {
    if cfg!(windows) { format!("C:{}", path.replace('/', "\\")) } else { path.to_string() }
}

fn edit(id: &str, path: &str) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: id.into(), title: format!("Edit {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: format!("Edit {path}"), ok: true, details: vec![Detail::File(path.into()), Detail::Added("x".into())], stopped: false },
    ]
}

#[gpui_kit::test]
fn always_allow_for_an_edit_is_offered_where_the_thread_says_its_folder_under_home(cx: &mut TestAppContext) {
    let _home = crate::testkit::procinfo::pin_home_in_test(std::path::PathBuf::from(native("/Users/me")));
    let mut said = vec![
        Event::Hello { who: "Claude".into(), cwd: "~/Projects/x".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "tidy up".into(), queued: false, files: Vec::new() },
    ];
    said.extend(permission(1, "Edit src/a.rs", "edit", vec![Detail::File(native("/Users/me/Projects/x/src/a.rs")), Detail::Added("x".into())]));
    said.extend(permission(2, "Edit src/b.rs", "edit", vec![Detail::File(native("/Users/me/Projects/y/src/b.rs")), Detail::Added("x".into())]));
    said.extend(permission(3, "Edit src/c.rs", "edit", vec![Detail::File(native("/Users/me/Projects/xx/src/c.rs")), Detail::Added("x".into())]));
    said.extend(permission(4, "Edit ../x/a.rs", "edit", vec![Detail::File(native("/Users/me/Projects/x/../y/a.rs")), Detail::Added("x".into())]));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, _window, cx| {
        let place = |id: u64, cx: &App| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Ask(ask) if ask.id == id)).unwrap();
        assert_eq!(view.read(cx).allowance(place(1, cx), cx), Some(("edit".to_string(), 0)), "a file inside the folder of the Thread is a change inside the project");
        for id in [2, 3, 4] {
            assert_eq!(view.read(cx).allowance(place(id, cx), cx), None, "ask {id} names a file that is not inside the folder of the Thread");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_banner_of_a_turn_that_went_outside_its_plan_names_the_files_from_the_folder_of_the_thread(cx: &mut TestAppContext) {
    let _home = crate::testkit::procinfo::pin_home_in_test(std::path::PathBuf::from(native("/Users/me")));
    let step = |what: &str| Step { what: what.into(), status: StepStatus::Done };
    let mut said = vec![
        Event::Hello { who: "Claude".into(), cwd: "~/Projects/x".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
        Event::Plan { steps: vec![step("Move the lexer into src/lexer.rs"), step("Fix its tests")] },
    ];
    said.extend(edit("e1", &native("/Users/me/Projects/x/src/lexer.rs")));
    said.extend(edit("e2", &native("/Users/me/Projects/x/src/network.rs")));
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Footer { .. })).unwrap());
    cx.update_window(handle, |_, _window, cx| {
        let strays = view.read(cx).strays_of(footer, cx).expect("a file went outside the plan");
        assert_eq!(strays.pending, [native("/Users/me/Projects/x/src/network.rs")], "the lexer is the plan's, the network is not");
        assert_eq!(strays.cwd, native("/Users/me/Projects/x"), "the folder that the names are given from is a folder of the disk");
        assert_eq!(
            crate::os_paths::with_slashes(govern::relative(&strays.pending[0], &strays.cwd)),
            "src/network.rs",
            "and the banner names the file from the root of the project"
        );
    })
    .unwrap();
}
