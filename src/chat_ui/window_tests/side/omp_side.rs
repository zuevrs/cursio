//! A side of omp, in a window (`fix174`, t4). omp over its own protocol cannot fork a session it is not in, and has no mode that only reads: its side is a
//! copy of the Thread's session file that the side's program is sent into (`acp::omp_copy`), started with no tools and no extensions, and the copy is
//! taken away when the side ends. The bridge and the engine that make the copy are tried with a stand-in omp in `acp/tests/omp_fork_copy.rs`; here is what
//! the window starts the side with and what it takes away.

use super::*;
use crate::sessions::{self, Homes};
use std::path::{Path, PathBuf};

const PARENT: &str = "01a19dcf-67d4-73f2-8379-f6fc06616d7e";
const COPY: &str = "01a19dd0-0000-7000-8000-000000000001";

/// A Thread of omp over its own protocol (`--omp-rpc`), asked something and answered, in the session `PARENT`, in a window that has a way to start a side.
fn omp_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let (guard, handle, terminal, view, standing) = thread(cx, true);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name omp --omp-rpc -- omp");
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: work_folder(), ready: true, session: Some(PARENT.into()) }], cx);
        });
    });
    (guard, handle, terminal, view, standing)
}

/// What omp wrote for a session: its title record, its header (with `parentSession` for a copy) and one message.
fn omp_file(path: &Path, id: &str, parent: Option<&Path>) {
    // The path goes into the text of a JSON line through the library, where the `\` of a Windows path would start an escape.
    let parent = parent.map(|parent| format!(r#","parentSession":{}"#, serde_json::to_string(&parent.display().to_string()).unwrap())).unwrap_or_default();
    let lines = [
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-11-02T20:00:00.000Z","cwd":"/tmp"{parent}}}"#),
        r#"{"type":"message","id":"u1","message":{"role":"user","content":[{"type":"text","text":"what is in this folder"}]}}"#.to_string(),
    ];
    std::fs::write(path, lines.join("\n") + "\n").expect("the file");
}

#[gpui_kit::test]
fn a_side_of_omp_starts_with_no_tools_and_no_extensions_which_is_what_holds_it_to_reading(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = omp_thread(cx);
    assert!(open(cx, handle, &view), "omp has a way to read only over its own protocol: its card names the flags that make it");
    let lines = standing.borrow().lines.clone();
    // Mended to the new fact (fix176, `--name` is kept): the side keeps the Thread's name, so its card says `omp` and not `omp rpc`.
    assert_eq!(
        lines,
        [format!(
            "\"$CURSIO_BIN\" acp --name omp --omp-rpc --approve ask --tools none --fork {PARENT} --side mode=plan -- omp --no-tools --no-extensions"
        )]
    );
}

#[gpui_kit::test]
fn the_copy_that_a_side_of_omp_ran_in_is_taken_away_when_the_side_ends_and_the_session_of_the_thread_is_not(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("omp-side-copy-gone");
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    let folder = homes.omp.join("sessions/--private-tmp--");
    std::fs::create_dir_all(&folder).unwrap();
    let original = folder.join(format!("2026-11-02T20-00-00-000Z_{PARENT}.jsonl"));
    omp_file(&original, PARENT, None);
    let copy = folder.join(format!("2026-11-02T20-05-00-000Z_{COPY}.jsonl"));
    omp_file(&copy, COPY, Some(&original));
    let _homes = sessions::homes_for_test(homes);
    let (_guard, handle, _terminal, view, standing) = omp_thread(cx);
    assert!(open(cx, handle, &view));
    // The side's program says the session it is in: the copy that was made for it.
    side_hears(cx, &standing, vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some(COPY.into()) }]);
    press(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "Escape ends the side");
    assert!(!copy.exists(), "the copy goes with the side");
    assert!(original.exists(), "the Thread's own session stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder of omp's sessions that has the Thread's own session `PARENT` and `other`, which says it is a fork of `parent` (when there is one).
fn home_with_the_threads_session(name: &str, other: Option<&Path>) -> (PathBuf, PathBuf, PathBuf, impl Drop) {
    let dir = crate::testkit::scratch::fresh(name);
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    let folder = homes.omp.join("sessions/--private-tmp--");
    std::fs::create_dir_all(&folder).unwrap();
    let original = folder.join(format!("2026-11-02T20-00-00-000Z_{PARENT}.jsonl"));
    omp_file(&original, PARENT, None);
    let kept = folder.join(format!("2026-11-02T20-06-00-000Z_{COPY}.jsonl"));
    omp_file(&kept, COPY, other);
    (dir, original, kept, sessions::homes_for_test(homes))
}

#[gpui_kit::test]
fn a_session_that_is_a_fork_of_another_session_is_not_taken_away_with_the_side(cx: &mut TestAppContext) {
    // A session of the person's own, made as a fork of ANOTHER session, which a side happens to say it is in: it is not what this side made.
    let (dir, original, other, _homes) = home_with_the_threads_session("omp-side-copy-kept", Some(Path::new("/tmp/2026-11-01_somebody-elses-session.jsonl")));
    let (_guard, handle, _terminal, view, standing) = omp_thread(cx);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some(COPY.into()) }]);
    press(cx, handle, "escape");
    assert!(other.exists(), "a fork of another session is not what this side made");
    assert!(original.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_side_that_is_in_the_threads_own_session_takes_nothing_of_it_away(cx: &mut TestAppContext) {
    let (dir, original, _other, _homes) = home_with_the_threads_session("omp-side-own-kept", None);
    let (_guard, handle, _terminal, view, standing) = omp_thread(cx);
    assert!(open(cx, handle, &view));
    // The side's program says the Thread's own session (it was no fork): nothing that is the Thread's is ever taken away.
    side_hears(cx, &standing, vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some(PARENT.into()) }]);
    press(cx, handle, "escape");
    assert!(original.exists(), "the Thread's own session is never taken away");
    let _ = std::fs::remove_dir_all(&dir);
}
