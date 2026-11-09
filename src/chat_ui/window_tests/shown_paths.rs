//! The row of a call says its file from the Thread's folder (b777, fix189 t1): `src/lib.rs`, and not `/private/var/.../proj/src/lib.rs`, when the
//! path that the agent said lies under the folder of the Thread in either of the two texts that name it: the one the window says (a folder reached
//! through a link) and the real one, which an agent that asks the system where it is says. A path under neither is whole: the folder is told only
//! where it is the Thread's. The tests read the width of the path of each row, which is the width of its words, so a row that says `src/lib.rs`
//! is as wide as the row that the agent worded so itself.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, message, tell};
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
use crate::widgets;

/// A call with its two events: the agent says `verb` and the path in the title, as Claude Code's adapter words an edit or a read.
fn call(id: usize, kind: &str, verb: &str, path: &str) -> Vec<Event> {
    let title = if kind == "edit" { format!("{verb} `{path}`") } else { format!("{verb} {path}") };
    vec![began(&id.to_string(), &title, kind), ended(&id.to_string(), &title)]
}

/// How wide the path of the row of the item `item` was drawn, when the frame has it.
fn width(boxes: &Drawn, item: usize) -> f32 {
    boxes.get(&format!("chat-line-path-{item}")).unwrap_or_else(|| panic!("the row of item {item} has no path: {:?}", boxes.keys().collect::<Vec<_>>())).2
}

/// A folder that is reached through a link: `base/link/proj` is the window's text of it and `base/real/proj` (every link of it resolved) is the agent's.
/// Where the temporary folder is itself behind a link (a Mac's `/var`) the two texts differ in more than the one link that this makes.
#[cfg(unix)]
struct Folder {
    _base: Scratch,
    /// The folder as the window says it.
    said: String,
    /// The folder as the system resolves it.
    real: String,
}

#[cfg(unix)]
fn folder_by_a_link() -> Folder {
    let base = Scratch::new("shown-paths");
    let path = base.create().to_path_buf();
    std::fs::create_dir_all(path.join("real/proj/src")).unwrap();
    std::os::unix::fs::symlink(path.join("real"), path.join("link")).unwrap();
    let said = path.join("link/proj").to_string_lossy().into_owned();
    let real = crate::os_fs::canonical(&path.join("real/proj")).unwrap().to_string_lossy().into_owned();
    assert_ne!(said, real, "the two texts are two");
    Folder { _base: base, said, real }
}

fn hello(cwd: &str) -> Event {
    Event::Hello { who: "Claude".into(), cwd: cwd.into(), ready: true, session: Some("s1".into()) }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_path_under_the_threads_folder_is_said_from_the_folder_in_either_text_that_names_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let folder = folder_by_a_link();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    // Item 0 is the message. 1: the agent says the REAL folder (the one the window does not), 2: it says the window's text, 3: it says `src/lib.rs`
    // itself (what the others must read as), 4: a folder that only shares the letters of the Thread's, 5 and 6 the same of a read.
    let mut said = vec![hello(&folder.said), message("go")];
    said.extend(call(1, "edit", "Edit", &format!("{}/src/lib.rs", folder.real)));
    said.extend(call(2, "edit", "Edit", &format!("{}/src/lib.rs", folder.said)));
    said.extend(call(3, "edit", "Edit", "src/lib.rs"));
    said.extend(call(4, "edit", "Edit", &format!("{}x/src/lib.rs", folder.real)));
    said.extend(call(5, "read", "Read", &format!("{}/src/lib.rs", folder.real)));
    said.extend(call(6, "read", "Read", "src/lib.rs"));
    cx.update_window(handle, |_, window, cx| {
        tell(window, cx, &terminal, &view, said);
        let boxes = at_rest(window, cx);
        let reference = width(&boxes, 3);
        for (item, what) in [(1, "an edit under the real text of the folder"), (2, "an edit under the window's text of it")] {
            let wide = width(&boxes, item);
            assert!((wide - reference).abs() < 0.5, "{what} reads `src/lib.rs`, as wide as the agent's own `src/lib.rs` ({reference} points), not {wide}");
        }
        let read = (width(&boxes, 5), width(&boxes, 6));
        assert!((read.0 - read.1).abs() < 0.5, "a read under the real text of the folder reads `src/lib.rs` as well: {read:?}");
        let alike = width(&boxes, 4);
        assert!(alike > reference + 20.0, "a folder that only shares the letters of the Thread's is not under it: its path stays whole ({alike} against {reference})");
        // The folder is said again as `/` (a Thread that was started where the server is): nothing is under it, so every path is whole, and the rows
        // that were `src/lib.rs` a moment ago are as long as the agent said them.
        tell(window, cx, &terminal, &view, vec![hello("/")]);
        let boxes = at_rest(window, cx);
        let (first, relative) = (width(&boxes, 1), width(&boxes, 3));
        assert!(first > relative + 20.0, "a Thread in `/` has the whole path, as no folder is cut from it: {first} against {relative}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_folder_with_no_link_in_it_is_cut_by_its_own_words_and_by_the_home_the_engine_writes_as_a_tilde(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // `chat_window` says the Thread's folder is `/w`.
    let mut said = vec![message("go")];
    said.extend(call(1, "edit", "Edit", "/w/src/lib.rs"));
    said.extend(call(2, "edit", "Edit", "src/lib.rs"));
    said.extend(call(3, "edit", "Edit", "/wx/src/lib.rs"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = at_rest(window, cx);
        assert!((width(&boxes, 1) - width(&boxes, 2)).abs() < 0.5, "a path under `/w` reads `src/lib.rs`");
        assert!(width(&boxes, 3) > width(&boxes, 2) + 10.0, "`/wx` is not under `/w`: {:?}", (width(&boxes, 3), width(&boxes, 2)));
        // omp says the home folder as `~` and writes the paths under it so.
        let mut again = vec![hello("~/proj")];
        again.extend(call(4, "read", "Read", "~/proj/src/lib.rs"));
        again.extend(call(5, "read", "Read", "src/lib.rs"));
        tell(window, cx, &terminal, &view, again);
        let boxes = at_rest(window, cx);
        assert!((width(&boxes, 4) - width(&boxes, 5)).abs() < 0.5, "a path under `~/proj` reads `src/lib.rs` where the Thread's folder is `~/proj`");
    })
    .unwrap();
}
