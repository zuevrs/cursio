//! The chips of the links to the project's own issues and pull requests (`g5`, `build95_git_where_the_thread_is`), in a window of GPUI's test
//! platform: a Thread in a folder of the test's own (real git, a throwaway repository whose remote is a GitHub address that nothing ever
//! opens), and a stand-in `gh` that answers from files, so GitHub is never reached and the real `gh` is never run. What is pinned: a link of the
//! Thread's own remote is read once, away from the window, and is a chip once GitHub has answered; a link to another repository is never
//! asked about and stays a link; a folder that has no GitHub remote asks nothing; a link that GitHub does not answer stays a link.
//!
//! This file is a child of `branch_window_tests` and uses its stand-ins (`scene`, `until`, `spots`, `git`, `temp`) and the helpers of `git_bar_window_tests`.

#[cfg(unix)]
use super::git_bar_window_tests::{beat, dirty, hear};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::chat::{Event, How};
#[cfg(unix)]
use crate::chat_ui::issue_chip::{self, Ref};
#[cfg(unix)]
use crate::chat_ui::issue_chip::Standing;

/// A `gh` of the test's own: `issue view ADDRESS` and `pr view ADDRESS` print what the file named `issues-N` or `pull-N` has (the word of the
/// address, and its number), and say that there is no such issue where there is no file; anything else is refused. Every call is kept.
#[cfg(unix)]
struct ItemGh {
    dir: PathBuf,
}

#[cfg(unix)]
impl ItemGh {
    #[cfg(unix)]
    fn new(name: &str) -> ItemGh {
        let dir = temp().join(format!("cursio-issue-gh-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let script = [
            "#!/bin/sh",
            "D=\"$(dirname \"$0\")/..\"",
            "echo \"$*\" >> \"$D/calls\"",
            "case \"$1 $2\" in",
            "  \"issue view\"|\"pr view\")",
            "    kind=\"$(basename \"$(dirname \"$3\")\")\"; n=\"$(basename \"$3\")\"",
            "    [ -f \"$D/$kind-$n\" ] && { cat \"$D/$kind-$n\"; exit 0; }",
            "    echo \"Could not resolve to an Issue with the number of $n.\" >&2; exit 1 ;;",
            "esac",
            "echo \"stand-in gh: not supported: $*\" >&2",
            "exit 2",
            "",
        ]
        .join("\n");
        crate::testkit::stage::executable(&dir.join("bin/gh"), script);
        crate::testkit::gitops::use_gh_in_tests(Some(dir.join("bin/gh")));
        ItemGh { dir }
    }

    /// GitHub knows `word/number` (`issues/12`, `pull/7`) as `json`.
    fn knows(&self, word: &str, number: u64, json: &str) {
        fs::write(self.dir.join(format!("{word}-{number}")), json).unwrap();
    }

    /// Each call the stand-in has had, as one line of its arguments.
    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }
}

#[cfg(unix)]
impl Drop for ItemGh {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// `dirty`, with a remote that is a GitHub address (nothing of it is ever opened: `gh` is the stand-in and git is not asked to fetch).
#[cfg(unix)]
fn on_github(name: &str, remote: &str) -> PathBuf {
    let dir = dirty(name);
    git(&dir, &["remote", "add", "origin", remote]);
    dir
}

#[cfg(unix)]
fn said(text: &str) -> Vec<Event> {
    vec![Event::Said { text: text.to_string(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// What the Thread's agent says, heard by the pane, and the Thread told that the pane changed: a pane's program does that when it has said
/// something (`hears` is for the tests of the Thread's own window and leaves it to the one who is listening).
#[cfg(unix)]
fn tell(cx: &mut TestAppContext, scene: &Scene, events: &[Event]) {
    hear(cx, scene, PANE, events);
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |_, cx| cx.notify());
    });
    cx.run_until_parked();
}

/// What the stand-in has been asked to read of an issue or a pull request by its address (the window's own `pr view` of the branch is not that).
#[cfg(unix)]
fn item_reads(gh: &ItemGh) -> Vec<String> {
    gh.calls().into_iter().filter(|call| call.starts_with("issue view https://") || call.starts_with("pr view https://")).collect()
}

/// Where a chip that did not come stopped: the Thread's state, how many rows it has, and the folder the window took for it.
#[cfg(unix)]
fn stopped_at(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| {
        let ws = scene.workspace.read(cx);
        let pane = &ws.panes[&PANE];
        let rows = pane.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let state = pane.chat.as_ref().map_or_else(
            || "no Thread view".to_string(),
            |chat| format!("{} (view {:?}, {} rows looked at)", chat.read(cx).state_line(cx), chat.entity_id(), chat.read(cx).links_seen()),
        );
        let folder = pane.project.as_ref().map(|project| (project.kind == projects::Kind::Git, project.worktree().display().to_string()));
        format!("the Thread is {state:?} with {rows} rows, the pane's project is {folder:?}, polls {}", ws.files.card.ship.branches_on)
    })
}

/// What the Thread told the window of its links (`ChatEvent::IssueRefs`), kept by `listen`.
#[cfg(unix)]
type Told = std::rc::Rc<std::cell::RefCell<Vec<Vec<Ref>>>>;

/// Listens to the Thread of `PANE` for the links it tells the window of.
#[cfg(unix)]
fn listen(cx: &mut TestAppContext, scene: &Scene) -> (Told, gpui_kit::Subscription) {
    let told = Told::default();
    let kept = told.clone();
    let chat = cx.update(|cx| scene.workspace.read(cx).panes[&PANE].chat.clone().expect("the pane shows a Thread"));
    let listening = cx.update(|cx| {
        cx.subscribe(&chat, move |_, event: &crate::chat_ui::ChatEvent, _| {
            if let crate::chat_ui::ChatEvent::IssueRefs(refs) = event {
                kept.borrow_mut().push(refs.clone());
            }
        })
    });
    (told, listening)
}

/// Frames until what GitHub said of `each` is kept, and then until its chip is drawn: the two are told apart in the failure, with what the
/// stand-in was asked and what the Thread told.
#[cfg(unix)]
fn chip_comes(cx: &mut TestAppContext, scene: &Scene, each: &Ref, gh: &ItemGh, told: &Told) {
    for _ in 0..200 {
        beat(cx, scene);
        if issue_chip::known(each).is_some() {
            break;
        }
    }
    assert!(
        issue_chip::known(each).is_some(),
        "GitHub was never heard of {}: the stand-in was asked {:?}; the Thread told {:?}; {}",
        each.key(),
        gh.calls(),
        told.borrow(),
        stopped_at(cx, scene)
    );
    let name = format!("chat-issue-chip-{}", each.number);
    for _ in 0..80 {
        beat(cx, scene);
        if spots(cx, scene.handle, "chat-issue-chip").contains_key(&name) {
            return;
        }
    }
    panic!("GitHub was heard of {} and no {name} is drawn: {:?}", each.key(), spots(cx, scene.handle, "chat-").keys().collect::<Vec<_>>());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_link_to_the_projects_own_issue_is_read_away_from_the_window_and_is_a_chip_when_github_answered(cx: &mut TestAppContext) {
    let (gh, repo) = (ItemGh::new("g5-chip"), on_github("g5-chip", "https://github.com/chips-w/widgets.git"));
    gh.knows(
        "issues",
        12,
        r#"{"number":12,"title":"Crash on an empty file","state":"OPEN","url":"https://github.com/chips-w/widgets/issues/12","labels":[],"body":"It crashes."}"#,
    );
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    let (told, _listening) = listen(cx, &scene);
    tell(cx, &scene, &said("It is https://github.com/chips-w/widgets/issues/12 and not https://github.com/stranger/other/issues/5 .\n"));
    let own = Ref { owner: "chips-w".into(), repo: "widgets".into(), number: 12, pull: false };
    chip_comes(cx, &scene, &own, &gh, &told);
    let stranger = Ref { owner: "stranger".into(), repo: "other".into(), number: 5, pull: false };
    assert_eq!(*told.borrow(), [vec![own.clone(), stranger]], "the Thread told the window of both links, once; the window reads only its own");
    let known = issue_chip::known(&own).expect("what GitHub said is kept");
    assert_eq!((known.pull, known.title.as_str(), known.standing), (false, "Crash on an empty file", Standing::Open));
    let calls = item_reads(&gh);
    assert_eq!(calls.len(), 1, "one read for the one link of the project, and none for the stranger's: {calls:?}");
    assert!(calls[0].starts_with("issue view https://github.com/chips-w/widgets/issues/12 --json "), "{calls:?}");
    assert!(!spots(cx, scene.handle, "chat-issue-chip").contains_key("chat-issue-chip-5"), "a link to another repository stays as it is");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pull_request_is_a_chip_too_and_a_link_that_github_does_not_answer_stays_a_link(cx: &mut TestAppContext) {
    let (gh, repo) = (ItemGh::new("g5-pull"), on_github("g5-pull", "git@github.com:chips-p/widgets.git"));
    gh.knows(
        "pull",
        41,
        r#"{"number":41,"title":"Add the parser","state":"MERGED","url":"https://github.com/chips-p/widgets/pull/41","labels":[],"body":""}"#,
    );
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    let (told, _listening) = listen(cx, &scene);
    tell(cx, &scene, &said("Merged: https://github.com/chips-p/widgets/pull/41. Still open: https://github.com/chips-p/widgets/issues/99\n"));
    let merged = Ref { owner: "chips-p".into(), repo: "widgets".into(), number: 41, pull: true };
    chip_comes(cx, &scene, &merged, &gh, &told);
    let known = issue_chip::known(&merged).unwrap();
    assert_eq!((known.pull, known.standing), (true, Standing::Merged));
    assert!(!spots(cx, scene.handle, "chat-issue-chip").contains_key("chat-issue-chip-99"), "gh has no issue 99: the link is as it was");
    assert!(item_reads(&gh).iter().any(|call| call.contains("/issues/99")), "it was asked, and not answered: {:?}", item_reads(&gh));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_plain_words_of_the_projects_own_issue_are_a_chip_and_the_same_words_in_code_or_of_a_stranger_are_not(cx: &mut TestAppContext) {
    let (gh, repo) = (ItemGh::new("t4-plain"), on_github("t4-plain", "https://github.com/chips-x/widgets.git"));
    gh.knows("issues", 21, r#"{"number":21,"title":"Plain words","state":"OPEN","url":"https://github.com/chips-x/widgets/issues/21","labels":[],"body":""}"#);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    let (told, _listening) = listen(cx, &scene);
    tell(cx, &scene, &said("Fixed chips-x/widgets#21 and not stranger/other#5; `chips-x/widgets#22` is code.\n"));
    let own = Ref { owner: "chips-x".into(), repo: "widgets".into(), number: 21, pull: false };
    chip_comes(cx, &scene, &own, &gh, &told);
    let stranger = Ref { owner: "stranger".into(), repo: "other".into(), number: 5, pull: false };
    assert_eq!(*told.borrow(), [vec![own.clone(), stranger]], "the Thread told the window of the two plain references, once; the one in code is no reference");
    let calls = item_reads(&gh);
    assert_eq!(calls.len(), 1, "one read, for the one of the project; none for the stranger's and none for the one in code: {calls:?}");
    assert!(calls[0].starts_with("issue view https://github.com/chips-x/widgets/issues/21 --json "), "{calls:?}");
    let chips = spots(cx, scene.handle, "chat-issue-chip");
    assert!(!chips.contains_key("chat-issue-chip-5") && !chips.contains_key("chat-issue-chip-22"), "words of another repository and words in code stay words: {:?}", chips.keys());
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_plain_words_of_a_pull_request_are_a_chip_too_when_there_is_no_issue_of_that_number(cx: &mut TestAppContext) {
    let (gh, repo) = (ItemGh::new("t4-plain-pull"), on_github("t4-plain-pull", "https://github.com/chips-y/widgets.git"));
    gh.knows("pull", 41, r#"{"number":41,"title":"Add the parser","state":"MERGED","url":"https://github.com/chips-y/widgets/pull/41","labels":[],"body":""}"#);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    let (told, _listening) = listen(cx, &scene);
    tell(cx, &scene, &said("Merged in chips-y/widgets#41.\n"));
    let merged = Ref { owner: "chips-y".into(), repo: "widgets".into(), number: 41, pull: false };
    chip_comes(cx, &scene, &merged, &gh, &told);
    let known = issue_chip::known(&merged).expect("what GitHub said is kept");
    assert_eq!((known.pull, known.standing), (true, Standing::Merged), "the answer says that it is a pull request");
    let calls = item_reads(&gh);
    assert_eq!(calls.len(), 2, "the issue first, and the pull request when GitHub has no issue of that number: {calls:?}");
    assert!(calls[0].starts_with("issue view ") && calls[1].starts_with("pr view https://github.com/chips-y/widgets/pull/41 "), "{calls:?}");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_folder_with_no_github_remote_asks_nothing_and_a_link_is_a_link(cx: &mut TestAppContext) {
    let (gh, repo) = (ItemGh::new("g5-none"), dirty("g5-none"));
    gh.knows("issues", 3, r#"{"number":3,"title":"T","state":"OPEN","url":"https://github.com/chips-n/widgets/issues/3","labels":[],"body":""}"#);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    let (told, _listening) = listen(cx, &scene);
    tell(cx, &scene, &said("See https://github.com/chips-n/widgets/issues/3\n"));
    for _ in 0..30 {
        beat(cx, &scene);
    }
    assert_eq!(told.borrow().len(), 1, "the Thread did tell the window of its link (so that nothing asked is the window's own doing): {:?}", told.borrow());
    assert!(item_reads(&gh).is_empty(), "no remote of the project is on GitHub: nothing is asked of it: {:?}", item_reads(&gh));
    assert!(!spots(cx, scene.handle, "chat-issue-chip").contains_key("chat-issue-chip-3"));
    let _ = fs::remove_dir_all(&repo);
}
