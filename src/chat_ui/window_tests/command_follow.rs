//! The card of a long command that is at work follows the line that is being written (`command_follow`): a script of forty lines that has no shell round it opens
//! while it goes, to the last lines with a gap over them, and a script that is over is one line again; one that was sent through a shell is cut at its head as it
//! was. What the lines say, and which loops are pinned over them, is read in `chat_ui/command_follow.rs`; here the card is read as drawn.

use super::*;
use crate::chat::{Detail, How};

/// A script of forty lines.
fn script() -> String {
    (0..40).map(|n| format!("echo {n}")).collect::<Vec<_>>().join("\n")
}

/// The window with one command of this title (`over`: it ended too, having printed a line), the row pressed open, and the height of the card of the command's own
/// lines: none where the row has none.
fn raw_height(cx: &mut TestAppContext, title: &str, over: bool) -> Option<f32> {
    let mut said = vec![
        Event::User { text: "run it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "c1".into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None },
    ];
    if over {
        said.push(Event::ToolEnded { id: "c1".into(), title: title.into(), ok: true, details: vec![Detail::Output("39".into())], stopped: false });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            cx.notify();
        });
        drawn_at(window, cx, 860.0);
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let rest = drawn_at(window, cx, 860.0);
        if !rest.contains_key("chat-tool-1") {
            return None;
        }
        click_on(window, cx, "chat-tool-1");
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn().get("chat-raw-1").map(|raw| raw.3)
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_long_script_at_work_opens_to_its_last_lines_and_is_one_line_again_when_it_is_over(cx: &mut TestAppContext) {
    let followed = raw_height(cx, &script(), false).expect("the row of a script at work opens to its lines");
    // Mended to the new fact (pack_thread_blocks_like_cursor_1129): the box holds `MOST_RAW` lines (it was six), so the last lines are many more, and still not the forty.
    let line = well::line();
    assert!(followed <= (rich::MOST_RAW as f32 + 1.0) * line + S2 && followed < 40.0 * line, "forty lines of a script at work are the last lines and a mark that the rest is over them: {followed}");
    assert_eq!(raw_height(cx, &script(), true), None, "a script that is over has no card of its own lines: its row is the first line and an ellipsis");
}

#[gpui_kit::test]
fn a_script_sent_through_a_shell_is_followed_at_work_and_cut_at_its_head_when_it_is_over(cx: &mut TestAppContext) {
    let wrapped = format!("/bin/zsh -lc 'cd /w && {}'", script());
    let (going, over) = (raw_height(cx, &wrapped, false).expect("the card is there at work"), raw_height(cx, &wrapped, true).expect("and when it is over"));
    // At work: the gap and the last five lines. Over: the first six lines and the gap. One row more, and a row is more than ten points.
    assert!(over - going >= 10.0, "the head is six lines and a gap, the followed window five lines and a gap: {going} {over}");
}
