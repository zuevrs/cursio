//! Where an agent is, as the rail says it (`build167_surfaces_strip_and_rail_card`, s5, the owner's A613: the folder line shows the Project): the name a
//! person gave first, then the Project the pane is in, then the folder it stands in. The home folder is told as `~` and the card and the bubble word it
//! `Home` (`rail::folder_words`, tested where it is).

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_pane_in_a_project_is_where_its_project_is_and_one_in_none_is_where_its_folder_is(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = Some("rail-place-test".to_string());
        tab_of(&mut ws, &[1], "dsh", window, cx);
        // `tab_of` names its tab, and a name that a person gave comes first: this one is left to say where it is by itself.
        ws.tabs.last_mut().expect("a tab").name = None;
        ws.panes[&1].terminal.update(cx, |term, cx| {
            term.process = Some("dsh".to_string());
            term.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "dsh".into(), cwd: "/tmp/project".into(), ready: true, session: None },
                    crate::chat::Event::Started,
                ],
                cx,
            );
            // After the Thread has said where it is: the folder this test is about.
            term.cwd = Some(std::path::PathBuf::from("/tmp/work/cursio/src/deep"));
        });
        ws
    });
    let place = |cx: &mut TestAppContext| -> Option<String> {
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.agents(cx).into_iter().find(|agent| agent.key.1 == 1).and_then(|agent| agent.place)))
    };
    // In no project that is known: the folder it stands in, as it was.
    assert_eq!(place(cx).as_deref(), Some("deep"));
    // In a project: where the project is, and not a folder deep inside it that tells nothing about it.
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.panes.get_mut(&1).expect("pane 1").project = Some(crate::projects::Found::new("/tmp/work/cursio".into(), Some("main".to_string())));
        })
    });
    assert_eq!(place(cx).as_deref(), Some("cursio"));
    // The name that a person gave the tab is the last word: it is what he calls the place.
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.tabs.last_mut().expect("a tab").name = Some("api".to_string());
        })
    });
    assert_eq!(place(cx).as_deref(), Some("api"));
}
