//! The band of a Thread whose folder is gone (b2246): what its first line says, and the folder that `Resume Thread` starts the agent in.
//!
//! The Thread worked in a folder that was then taken from the disk (moved, removed, a drive that was pulled out). A pane whose folder is not there is started where the
//! server is (`pty::spawn` leaves a folder that is no directory out), so the shell that stands in front of the ended Thread is not in the Thread's folder, and `Resume Thread`
//! and `Try again` took the folder of that shell for the one that the agent is started in: it was asked for its session in a place that has none and stopped at once
//! (`cursio acp --cwd GONE` says `GONE is not a folder: it is not there` and ends with 2), and the band said `stopped (exit code 2)` and no more, the words being behind
//! `Open in terminal`. The request carries the folder of the Thread, and the first line of the band says that the folder is gone, with its name.
//!
//! The window is the one of `switch_unwritten_tests`: a stand-in pane, the agents' sessions written by the test into homes made for it, nothing spawned. Two agents go
//! through it, one that wrote its session (the press goes back to it) and one that wrote none (the press begins a Thread in the place).

use super::popover_kit;
use super::switch_unwritten_tests::{command_of, folder, goes_back_to, homes_in, scene, session_of, stand_in_wrote, thread_ended, with};
use super::*;
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::path::PathBuf;

/// The name of the folder that the Thread worked in (it is under the folder of the test, which is made for it: `switch_unwritten_tests::folder`).
const NAME: &str = "project";

/// What the band says over a Thread whose folder is gone, and what its `Resume Thread` makes of the pane that takes the place of the Thread's.
#[derive(Debug, PartialEq, Eq)]
struct OnTheBand {
    /// The line of the Thread's state: the first line of the band.
    line: String,
    /// The folder that the new pane was asked to start in (the request to the server).
    started_in: Option<PathBuf>,
    /// Whether the agent is told to go back to the session of the Thread.
    goes_back_to_the_session: bool,
    /// Whether the new Thread says that it began anew.
    begins_anew: bool,
}

/// The Thread of `product` has had `messages` said in it, its folder is taken away, its program is gone and the shell in front of it stands in the folder above it (where
/// the server is, for a pane whose folder is not there), and `Resume Thread` is pressed. Returns what the band said before the press and what the press made of the pane, with
/// the folder that the Thread worked in.
fn press_resume_over_a_folder_that_is_gone(cx: &mut TestAppContext, product: Product, messages: usize, pane: PaneId) -> (OnTheBand, PathBuf) {
    let dir = folder(&format!("gone-{}", product.key()));
    let (root, session) = (dir.join(NAME), session_of(product));
    stand_in_wrote(&homes_in(&dir), &root, product, &session, messages);
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, pane, product, &session, &root);
    std::fs::remove_dir_all(&root).expect("the folder of the Thread is taken away");
    with(cx, handle, &workspace, |ws, _, cx| thread_ended(ws, pane, &dir, cx));
    assert!(popover_kit::drawn(cx, handle, "chat-ended").contains(&"chat-ended-line".to_string()), "{product:?}: the band of the ended Thread is drawn");
    let line = cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref().map(|view| view.read(cx).state_line(cx)).unwrap_or_default());
    popover_kit::click(cx, handle, "chat-ended", "chat-ended-resume");
    let after = cx.update(|cx| workspace.read(cx).tabs[0].focused);
    assert_ne!(after, pane, "{product:?}: Resume Thread puts another pane in the place of the band");
    let seen = cx.update(|cx| {
        let ws = workspace.read(cx);
        let terminal = ws.panes[&after].terminal.read(cx);
        OnTheBand {
            line,
            started_in: terminal.cwd.clone(),
            goes_back_to_the_session: goes_back_to(&command_of(ws, after, cx), &session),
            begins_anew: terminal.began_anew(),
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    (seen, root)
}

#[gpui_kit::test]
fn the_band_of_a_thread_whose_folder_is_gone_says_so_and_resume_starts_the_agent_in_that_folder_for_an_agent_with_a_session_and_one_without(cx: &mut TestAppContext) {
    // Claude Code wrote its session: the press goes back to it, and the session is looked for under the folder of the Thread, which is where the agent keeps it.
    // Codex wrote none: the press begins a Thread, which is asked to start in the folder of the one that ended. Neither is started in the folder of the shell.
    let mut wrong = Vec::new();
    for (n, (product, messages)) in [(Product::Claude, 1), (Product::Codex, 0)].into_iter().enumerate() {
        let (on_the_band, root) = press_resume_over_a_folder_that_is_gone(cx, product, messages, 600 + 10 * n as PaneId);
        let wanted = OnTheBand {
            line: format!("ended: Its folder is gone: {NAME}"),
            started_in: Some(root),
            goes_back_to_the_session: messages > 0,
            begins_anew: messages == 0,
        };
        if on_the_band != wanted {
            wrong.push(format!("{product:?}: {on_the_band:?}, wanted {wanted:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} of 2 agents have it wrong:\n{}", wrong.len(), wrong.join("\n"));
}
