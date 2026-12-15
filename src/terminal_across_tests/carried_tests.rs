//! The sessions whose whole talk a Thread has above its own session (`Terminal::carries_sessions`, `fix_continued_session_offered_1128`): the window keeps the id of
//! the session that a Thread went on from with the Thread, in the file of its rows, so that a pane that is made again, and the pane that takes its place, still know
//! it. A Thread that went on before this has them read out of the briefs that its pointers name.

use super::*;
use crate::handoff::{self, Where};

fn carried_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| terminal.read(cx).carried_sessions().to_vec())
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| id.to_string()).collect()
}

/// A moment for the brief of a test, after every other brief that the tests of this process make (they are written under the real time, and the folder keeps the newest
/// `handoff::MOST_KEPT` of them, so an older one would be taken away by the next that is written), and a different one each time.
fn stamp_of_a_brief() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
    now + 100_000 + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The pointer that the first message of a Thread has, to the brief of a switch that came from the session `from` of omp: the brief is saved where the window saves its briefs.
fn brief_pointer(from: &str) -> String {
    let briefs = crate::config::data_dir().join("handoffs");
    let origin = handoff::Origin { product: "omp".to_string(), session: Some(from.to_string()), folder: "/work/app".to_string(), branch: None };
    let markdown = handoff::Brief::from(&handoff::View { origin, items: &[], changed: &[] }).to_markdown_for(handoff::HandoffMode::Full, &handoff::Extras::default(), handoff::DEFAULT_LIMIT);
    let path = handoff::save(&briefs, "omp", "Antigravity", &markdown, stamp_of_a_brief()).expect("the brief is saved");
    handoff::first_prompt("omp", "/work/app", Where::File(&path))
}

/// The rows that an older build filed for a Thread that went on from omp: what omp said, and the note of the switch. The pointer is not among them (it is the new session's own first message).
fn rows_of_omp() -> Vec<(Item, String)> {
    vec![
        (Item::User { text: "what is two plus two".to_string(), queued: false, files: Vec::new() }, "omp".to_string()),
        (Item::Said("Four.".to_string()), "omp".to_string()),
        (Item::Note { text: format!("{CONTINUED}Antigravity \u{b7} Everything"), bad: false }, "omp".to_string()),
    ]
}

#[gpui_kit::test]
fn the_sessions_a_thread_went_on_from_are_filed_when_its_session_is_told_and_a_pane_made_again_has_them(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7710, Some("Parser work"));
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.carries_sessions(ids(&["carried-old-a", "carried-old-b"]))));
    assert_eq!(carried_of(cx, &terminal), ids(&["carried-old-a", "carried-old-b"]), "the pane knows them at once, before its agent is up");
    assert_eq!(crate::chat_kept::load("carried-new-1"), None, "and no file stands for a session that is not told yet");
    hear(cx, &terminal, &up("Beta", "carried-new-1"));
    assert_eq!(crate::chat_kept::load("carried-new-1").map(|kept| kept.carried), Some(ids(&["carried-old-a", "carried-old-b"])), "the file of the new session says them");

    // The window is opened again: a pane that goes back to the session has what the file says.
    let (_again_session, again) = pane(7711, cx);
    cx.update(|cx| again.update(cx, |terminal, _| terminal.resumes("carried-new-1".to_string())));
    assert_eq!(carried_of(cx, &again), ids(&["carried-old-a", "carried-old-b"]));
}

#[gpui_kit::test]
fn a_pane_that_takes_the_place_of_a_thread_goes_on_from_its_session_and_from_the_ones_it_carried(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7720, cx);
    assert!(cx.update(|cx| terminal.read(cx).carried_if_replaced()).is_empty(), "a pane that is in no session and carries none leaves none");
    hear(cx, &terminal, &up("Beta", "carried-b"));
    assert_eq!(cx.update(|cx| terminal.read(cx).carried_if_replaced()), ids(&["carried-b"]), "its own session is what the next one goes on from");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.carries_sessions(ids(&["carried-a"]))));
    assert_eq!(cx.update(|cx| terminal.read(cx).carried_if_replaced()), ids(&["carried-a", "carried-b"]), "the second continuation leaves both old sessions out, the oldest first");
}

#[gpui_kit::test]
fn the_sessions_go_along_where_the_rows_above_go_to_the_pane_of_the_other_form(cx: &mut TestAppContext) {
    let (_session, terminal) = switched(cx, 7730, None);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.carries_sessions(ids(&["carried-held-old"]))));
    let held = cx.update(|cx| terminal.read(cx).held_above()).expect("rows are above the session");
    assert_eq!(held.2, ids(&["carried-held-old"]));
    let (_other_session, other) = pane(7731, cx);
    cx.update(|cx| other.update(cx, |terminal, _| terminal.holds_above(held)));
    assert_eq!(carried_of(cx, &other), ids(&["carried-held-old"]));
}

#[gpui_kit::test]
fn a_thread_that_went_on_before_the_window_kept_them_has_them_read_out_of_its_pointers(cx: &mut TestAppContext) {
    // The brief of the first hop is in the folder that briefs are saved in, as the window saved it, and its pointer is among the rows above the new session: the Thread went on twice.
    let mut rows = rows_of_omp();
    rows.push((Item::User { text: brief_pointer("carried-brief-old"), queued: false, files: Vec::new() }, String::new()));
    // What a build before this filed: the rows, and no word of the sessions they carry.
    let kept = crate::chat_kept::Kept { rows, ..Default::default() };
    crate::testkit::chat_kept::save("carried-brief-new", &kept).expect("the rows are filed");
    let (_pane_session, terminal) = pane(7740, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.resumes("carried-brief-new".to_string())));
    assert_eq!(carried_of(cx, &terminal), ids(&["carried-brief-old"]));

    // A Thread that never went on has none, and a file that has no pointer among its rows gives none.
    let (_plain_session, plain) = pane(7741, cx);
    cx.update(|cx| plain.update(cx, |terminal, _| terminal.resumes("carried-brief-never".to_string())));
    assert!(carried_of(cx, &plain).is_empty());
}

#[gpui_kit::test]
fn a_thread_that_went_on_once_before_the_window_kept_them_is_told_the_session_by_its_own_first_message(cx: &mut TestAppContext) {
    // What a build before this filed for a Thread that went on from omp once: the rows of omp, no pointer among them, no word of what is carried. The session that the work came
    // from is in the brief that the new session's own first message points to.
    let pointer = brief_pointer("carried-once-old");
    crate::testkit::chat_kept::save("carried-once-new", &crate::chat_kept::Kept { rows: rows_of_omp(), ..Default::default() }).expect("the rows are filed");
    let (_session, terminal) = pane(7750, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.resumes("carried-once-new".to_string())));
    assert!(carried_of(cx, &terminal).is_empty(), "nothing in the rows above names a brief: the session is not known before the Thread is heard");

    hear(cx, &terminal, &up("Antigravity", "carried-once-new"));
    hear(cx, &terminal, &[user(&pointer), Event::Started]);
    assert_eq!(carried_of(cx, &terminal), ids(&["carried-once-old"]), "the first message of the session says it");
    assert_eq!(
        crate::chat_kept::load("carried-once-new").map(|kept| kept.carried),
        Some(ids(&["carried-once-old"])),
        "and the file says it from now on: the next window does not look in the briefs again"
    );

    // What follows is the person's own words: a message that looks like a pointer later on is no news.
    let later = brief_pointer("carried-once-later");
    hear(cx, &terminal, &[said("Read it."), done(), user(&later), Event::Started]);
    assert_eq!(carried_of(cx, &terminal), ids(&["carried-once-old"]));
}

#[gpui_kit::test]
fn a_pointer_that_is_heard_adds_nothing_where_the_file_says_what_the_thread_carries_or_there_is_no_file(cx: &mut TestAppContext) {
    // The file of the session says what the Thread carries: it is a file of this build, and the pointer that the session begins with is what it was made from.
    let (_session, filed) = switched(cx, 7760, None);
    cx.update(|cx| filed.update(cx, |terminal, _| terminal.carries_sessions(ids(&["carried-said-old"]))));
    hear(cx, &filed, &up("Beta", "carried-said-new"));
    let (_again_session, again) = pane(7761, cx);
    cx.update(|cx| again.update(cx, |terminal, _| terminal.resumes("carried-said-new".to_string())));
    hear(cx, &again, &up("Beta", "carried-said-new"));
    hear(cx, &again, &[user(&brief_pointer("carried-stray-a")), Event::Started]);
    assert_eq!(carried_of(cx, &again), ids(&["carried-said-old"]));

    // A Thread that never went on has no file: a message of the person's that is a pointer to a brief of the window's is no word of what the Thread carries.
    let (_plain_session, plain) = pane(7762, cx);
    hear(cx, &plain, &up("Beta", "carried-plain-session"));
    hear(cx, &plain, &[user(&brief_pointer("carried-stray-b")), Event::Started]);
    assert!(carried_of(cx, &plain).is_empty());
}
