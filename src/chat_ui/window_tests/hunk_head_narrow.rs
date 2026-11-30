//! The head of a hunk in a narrow pane (`fix204` t6, b899): at 410 points the line between the picture of the file and the counts has room for some twenty
//! letters, and the head, which is one line of the file and the words after it (`src/…/parser.rs · Hunk 1`), was cut at its END, which took the name of the
//! file and the number of the hunk first. The head is now two pieces in one row: the folders of the path, which give way first (they are cut at their end,
//! with the ellipsis), and the name of the file with the words after it, which are kept whole while the room has them (`rich::head_parts`).
//! This reads the boxes of the head at 300, 410, 440 and 860 points. What the pieces say is `chat_ui::tests::head_parts`. No agent runs.

use super::composer_and_bar::boxes_drawn;
use super::*;
use crate::chat::{Detail, How};

/// A path of folders that is longer than the head has room for, and a short name at its end.
const PATH: &str = "crates/engine/src/parser/statements/expressions/parser.rs";

fn said() -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-head".into()) },
        Event::User { text: "tidy the parser".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t42".into(), title: format!("Edit {PATH}"), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t42".into(),
            title: format!("Edit {PATH}"),
            ok: true,
            details: vec![
                Detail::File(PATH.into()),
                Detail::Same("pub fn parse(input: &str) {".into()),
                Detail::Removed("    step_one_v1(input);".into()),
                Detail::Added("    step_one_v2(input);".into()),
                Detail::Same("}".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

fn box_of(boxes: &super::edit_and_revert::Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", boxes.keys().filter(|key| key.contains("hunk")).collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn the_name_of_the_file_keeps_its_whole_width_when_the_pane_narrows_and_the_folders_give_way(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            // An edit is a line until it is pressed: its hunks are in what it opens to.
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        let mut at = Vec::new();
        for width in [860.0, 440.0, 300.0] {
            window.resize(gpui_kit::size(px(width), px(760.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                window.render_frame(cx);
            }
            crate::probe::forget();
            window.render_frame(cx);
            let boxes = boxes_drawn();
            let (head, name, accept) = (box_of(&boxes, "chat-hunk-head-t42-0"), box_of(&boxes, "chat-hunk-head-name-t42-0"), box_of(&boxes, "chat-hunk-accept-t42-0"));
            let front = boxes.get("chat-hunk-head-front-t42-0").copied();
            assert!(name.0 >= head.0 - 0.5 && name.0 + name.2 <= head.0 + head.2 + 0.5, "{width}: the name is inside the head: {name:?} {head:?}");
            assert!(head.0 + head.2 <= accept.0 + 0.5, "{width}: the head leaves the buttons their room: {head:?} {accept:?}");
            if let Some(front) = front {
                assert!(front.0 + front.2 <= name.0 + 0.5, "{width}: the folders stand before the name: {front:?} {name:?}");
            }
            at.push((width, front.map_or(0.0, |front| front.2), name.2));
        }
        // Mended to the new fact: the head is set in the small print, 13 points since `THREAD_META` moved from 12.5, and the name of the file with the words after it is 141 wide; the card
        // stands at the column's edge (the one outdent) and is as wide as the room of the pane, so the name is whole from 440 on, the folders are what gave way, and at the narrowest the
        // folders are gone and the name is cut to what is left. The pane width at which the folders are gone (410 before the card was widened) is not pinned: it is a look.
        let (wide, narrow, tight) = (at[0], at[1], at[2]);
        assert!((wide.2 - narrow.2).abs() <= 0.5, "the name is as wide at 440 as at 860, whole: {at:?}");
        assert!(narrow.1 < wide.1 - 1.0, "and the folders are what gave way: {at:?}");
        assert!(tight.1 < 0.5 && tight.2 < wide.2 - 1.0, "at the narrowest the folders are gone and the name is cut to the room that is left: {at:?}");
    })
    .unwrap();
}
