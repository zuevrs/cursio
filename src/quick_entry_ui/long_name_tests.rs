//! The row at the foot of the bar has the buttons in it (the file chooser, the frame, the microphone and Send) beside the chip of the target, and they stand where a person looks for them
//! whatever the target is called. What an agent or a person called a pane may be as long as a title is (`tabs::MAX_TITLE`), and a chip that is as wide as its name pushes what stands
//! after it out of the card, where it is cut off: a Send button that nobody can see or press.

use super::*;
use crate::quick_entry::Kind;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// An agent at rest in a folder, called `name`: the bar goes to it, as it goes to the agent used last.
fn called(name: &str) -> Agent {
    Agent { pane: (None, 1), name: name.to_string(), place: Some("C:\\Users\\me\\Projects\\cursio".to_string()), kind: Kind::Terminal, look: Look::Idle, secs: 0, ask: None }
}

#[gpui_kit::test]
fn the_send_button_is_in_sight_whatever_the_target_is_called(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let title = "Refactor the whole of the authentication module and its tests ".repeat(4).chars().take(200).collect::<String>();
    let project = "a-folder-of-a-project-that-has-a-long-name-".repeat(5);
    let cases: Vec<(&str, Vec<Agent>, Option<String>)> = vec![
        ("an agent with a short name", vec![called("api")], None),
        ("an agent called by sixty letters of Russian", vec![called(&"Ж".repeat(60))], None),
        ("an agent called by a title of two hundred letters", vec![called(&title)], None),
        ("a new Thread in a folder with two hundred letters in its name", Vec::new(), Some(project)),
    ];
    for (what, agents, project) in cases {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px((quick_entry::WIDTH + 2.0 * quick_entry::MARGIN) as f32), gpui_kit::px(quick_entry::window_height() as f32)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| view.set_agents(agents, Vec::new(), vec![(None, 1)], project, window, cx));
            for _ in 0..3 {
                window.render_frame(cx);
            }
        })
        .expect("the window is open");
        let seen = crate::probe::visible_part("quick-entry-send").unwrap_or([0.0; 4]);
        assert!(
            seen[2] >= SEND - 1.0 && seen[3] >= SEND - 1.0,
            "for {what}, {:.0} x {:.0} of the {SEND} x {SEND} points of the Send button are in sight",
            seen[2].max(0.0),
            seen[3].max(0.0)
        );
    }
}