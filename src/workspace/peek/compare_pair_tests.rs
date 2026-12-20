//! Lines picked out of what separates two commits, where the Thread works in more than one repository and the repositories have a file of the same name (and, for a clone, the very same commits).
//! The words name the two commits whole and in the order the change goes, say which folder they are in where that is not the Thread's own, and lead back to both versions there, even after the
//! branch has moved on; what git says late is the answer of the repository it was asked in, whatever the panel shows by then; and the draft that was typed stays through all of it, with
//! nothing sent. The repositories are made here and git is the real one; nothing of a person's own folders is read.

use super::add_key_tests::{Folder, Scene, frame, press, scene, told};
use super::kit::selection_between;
use super::*;
use crate::workspace::project_repos_tests::told as folders_told;
use crate::workspace::thread_export_tests::hears;
use gpui_kit::TestAppContext;
use std::fs;
use std::process::Command;

/// What the words about lines of a comparison of `f.txt` begin with.
const HEAD: &str = "This part of the change in `f.txt` between two commits";

/// Git for the test's own setup, as nobody in particular and with no hooks of whoever runs the tests.
fn git(dir: &Path, args: &[&str]) -> String {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// The two repositories of the tests below: `app` is where the Thread works, and `web` is a clone of it, so the first two commits are the very same in both (the same hashes, and `f.txt` of ten
/// lines in each). Each then has a commit of its own on `main` that the other has not, which puts one line on the end of the file.
struct Pair {
    app: Folder,
    web: Folder,
    /// The commit with `f.txt` as it was written, and the next, which changes line 5 and takes line 8 out.
    first: String,
    second: String,
    /// The commit that only `app` has, and the one that only `web` has.
    app_only: String,
    web_only: String,
}

fn two_repositories(name: &str) -> Pair {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let stem = format!("cursio-peek-pair-{name}-{}", std::process::id());
    let (app, web) = (Folder(base.join(format!("{stem}-app"))), Folder(base.join(format!("{stem}-web"))));
    let _ = fs::remove_dir_all(&app.0);
    let _ = fs::remove_dir_all(&web.0);
    fs::create_dir_all(&app.0).unwrap();
    git(&app.0, &["init", "-q", "-b", "main"]);
    let text = |edited: bool| -> String {
        (1..=10).filter(|n| !(edited && *n == 8)).map(|n| if edited && n == 5 { "changed 5\n".to_string() } else { format!("line {n}\n") }).collect()
    };
    fs::write(app.0.join("f.txt"), text(false)).unwrap();
    git(&app.0, &["add", "f.txt"]);
    git(&app.0, &["commit", "-q", "-m", "Start"]);
    let first = git(&app.0, &["rev-parse", "HEAD"]);
    fs::write(app.0.join("f.txt"), text(true)).unwrap();
    git(&app.0, &["commit", "-q", "-am", "Change two lines"]);
    let second = git(&app.0, &["rev-parse", "HEAD"]);
    // The second repository is a clone: the same commits under the same names, in a folder of its own.
    git(&base, &["clone", "-q", &app.0.display().to_string(), &web.0.display().to_string()]);
    for (repo, word) in [(&app, "app"), (&web, "web")] {
        fs::write(repo.0.join("f.txt"), format!("{}{word}\n", text(true))).unwrap();
        git(&repo.0, &["commit", "-q", "-am", &format!("Only in {word}")]);
    }
    let (app_only, web_only) = (git(&app.0, &["rev-parse", "HEAD"]), git(&web.0, &["rev-parse", "HEAD"]));
    Pair { app, web, first, second, app_only, web_only }
}

/// What neither commit has: `f.txt` of both folders is written over, as a person's own work would be.
fn dirty(pair: &Pair) {
    for repo in [&pair.app, &pair.web] {
        fs::write(repo.0.join("f.txt"), "only in the folder\n").unwrap();
    }
}

/// What a folder is, as a look at two commits must leave it: the commit and the branch it is on, what is staged, and the file as it is written.
fn kept(repo: &Path) -> [String; 4] {
    [
        git(repo, &["rev-parse", "HEAD"]),
        git(repo, &["symbolic-ref", "HEAD"]),
        git(repo, &["diff", "--cached", "--name-only"]),
        fs::read_to_string(repo.join("f.txt")).unwrap_or_default(),
    ]
}

/// A window whose Thread works in `app` and whose agent has `web` as well, with the panel on the Thread's own folder.
fn thread_in_two(cx: &mut TestAppContext, pair: &Pair) -> Scene {
    let scene = scene(cx, &pair.app.0);
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(pair.app.0.clone()));
    });
    hears(cx, &scene.workspace, 1, vec![folders_told(&[pair.web.0.to_str().expect("a folder that has a name in text")], &[])]);
    scene.workspace.update(cx, |ws, cx| ws.files.following = ws.current_directory(cx));
    scene
}

/// The panel is turned to `folder`, which the Thread's agent has besides its own, or back to the Thread's own (`turned` false), and its tree stands on the folder it shows, as it does once a frame has
/// followed. No frame is drawn here: what comes while the window has not seen the turn is the test's to say.
fn turn_to(cx: &mut TestAppContext, scene: &Scene, folder: &Path, turned: bool) {
    scene.workspace.update(cx, |ws, cx| {
        ws.turn_panel_to(turned.then(|| folder.to_path_buf()), cx);
        ws.files.tree = Some(files::Tree::far(folder.to_path_buf()));
        ws.files.following = Some(folder.to_path_buf());
    });
}

/// The file of the comparison is asked for, as a press on its row in the page of the comparison does it: the card is made, and git has not answered yet.
fn ask_card(cx: &mut TestAppContext, scene: &Scene, folder: &Path, from: &str, to: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| ws.card_peek_compare(folder, from, to, "f.txt", gitops::Kind::Modified, window, cx))
    })
    .expect("the window is open");
}

/// Frames until the card in front has what git said of it, whatever that is.
fn read_card(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..16 {
        frame(cx, scene);
        if cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().is_some_and(|peek| !matches!(peek.state, Looked::Reading))) {
            return;
        }
    }
    panic!("what git says of the two commits in the file was not read");
}

/// The file of the comparison is looked at and its lines are shown.
fn open_between(cx: &mut TestAppContext, scene: &Scene, folder: &Path, from: &str, to: &str) {
    ask_card(cx, scene, folder, from, to);
    read_card(cx, scene);
    assert!(
        cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Shown(_)))),
        "what separates the two commits in the file was not shown"
    );
}

/// The card in front: the folder it was read in, the two commits it is of, and its lines with their signs.
fn card_facts(cx: &mut TestAppContext, scene: &Scene) -> (PathBuf, Option<(String, String)>, Vec<(diff::Side, String)>) {
    cx.update(|cx| {
        let peek = scene.workspace.read(cx).files.card.peek.as_ref().expect("a card is open");
        let lines = match &peek.state {
            Looked::Shown(shown) => shown.hunks.iter().flat_map(|hunk| hunk.lines.iter().map(|line| (line.side, line.text.clone()))).collect(),
            _ => Vec::new(),
        };
        (peek.root.clone(), peek.compare.clone(), lines)
    })
}

/// The lines of the card from the first named to the last named are picked, as a drag over their numbers picks them: each is the line of that text on that side, in the first piece.
fn pick_lines(cx: &mut TestAppContext, scene: &Scene, top: (&str, diff::Side), bottom: (&str, diff::Side)) {
    scene.workspace.update(cx, |ws, _| {
        let peek = ws.files.card.peek.as_mut().expect("a change is looked at");
        let Looked::Shown(shown) = &peek.state else { panic!("the change is shown") };
        let at = |(text, side): (&str, diff::Side)| shown.hunks[0].lines.iter().position(|line| line.text == text && line.side == side).expect("the line is in the piece");
        let (top, bottom) = (at(top), at(bottom));
        peek.draw.pick = Some(if top == bottom { pick::Pick::at((0, top)) } else { pick::Pick::at((0, top)).to((0, bottom)) });
    });
}

/// The person has begun a message in the Thread.
fn type_draft(cx: &mut TestAppContext, scene: &Scene, words: &str) {
    let chat = cx.update(|cx| scene.workspace.read(cx).panes[&1].chat.clone()).expect("a Thread");
    scene.handle.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
}

/// How many things the Thread has in it: a message that was sent would be one more.
fn items_of(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.workspace.read_with(cx, |ws, cx| ws.panes[&1].terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

/// The words about lines that were added last: from their head to the end of the draft.
fn last_quote(draft: &str) -> &str {
    &draft[draft.rfind(HEAD).expect("the draft has words about lines of a comparison")..]
}

/// The two commits that the page of the Branch view in `folder` is of, as it stands: none where no page is open.
fn page_of(cx: &mut TestAppContext, scene: &Scene, folder: &Path) -> Option<(String, String)> {
    cx.update(|cx| {
        let comparing = scene.workspace.read(cx).files.card.ship.folders.get(folder)?.compare.as_ref()?;
        Some((comparing.from.clone(), comparing.to.clone()))
    })
}

/// What git said of the pair that the page of the Branch view in `folder` is of: the two commits it names and the files it lists, or why git could not say. None while git has not answered.
fn said_of_page(cx: &mut TestAppContext, scene: &Scene, folder: &Path) -> Option<Result<(String, String, Vec<String>), String>> {
    cx.update(|cx| {
        let comparing = scene.workspace.read(cx).files.card.ship.folders.get(folder)?.compare.as_ref()?;
        Some(match comparing.got.as_ref()? {
            Ok(compare) => Ok((compare.from.oid.clone(), compare.to.oid.clone(), compare.files.iter().map(|file| file.path.clone()).collect())),
            Err(error) => Err(error.to_string()),
        })
    })
}

#[test]
fn the_words_of_a_pair_lead_back_to_both_versions_of_the_lines_where_they_were_read_and_nowhere_else() {
    let pair = two_repositories("back");
    // The words of every line of the one piece that `f.txt` has between two commits, with the patch that the lines were picked from.
    let words_of = |repo: &Path, from: &str, to: &str| {
        let patch = gitops::compare_patch(repo, from, to, Some("f.txt")).expect("both commits are in the repository");
        let shown = diff::parse(&patch);
        let all: Vec<(usize, usize)> = (0..shown.hunks[0].lines.len()).map(|at| (0, at)).collect();
        (selection_between("f.txt", None, &shown, &all, from, to), shown)
    };
    // What the hashes in the words give back when they are asked of a repository: the lines of the piece, as parsed.
    let read_again = |repo: &Path, from: &str, to: &str| diff::parse(&gitops::compare_patch(repo, from, to, Some("f.txt")).expect("both commits are in the repository"));
    let named = |words: &str| -> Vec<String> {
        words.lines().next().unwrap_or_default().split(|ch: char| !ch.is_ascii_hexdigit()).filter(|word| word.len() == 40).map(str::to_string).collect()
    };
    let (words, shown) = words_of(&pair.app.0, &pair.first, &pair.second);
    // Each line that the words number is that very line of that version in git: the lines that were taken out and the ones that stand are the first commit's, the ones put in and the ones that stand
    // are the second's.
    let version = |repo: &Path, commit: &str| -> Vec<String> { git(repo, &["show", &format!("{commit}:f.txt")]).lines().map(str::to_string).collect() };
    let (before, after) = (version(&pair.app.0, &pair.first), version(&pair.app.0, &pair.second));
    for line in shown.hunks.iter().flat_map(|hunk| &hunk.lines) {
        if let Some(old) = line.old {
            assert_eq!(before.get(old - 1), Some(&line.text), "line {old} of the first commit");
        }
        if let Some(new) = line.new {
            assert_eq!(after.get(new - 1), Some(&line.text), "line {new} of the second commit");
        }
    }
    assert!(words.contains(&format!("Before, in {}: lines 2-10\n", pair.first)) && words.contains(&format!("After, in {}: lines 2-9\n", pair.second)), "{words}");
    // The way back is the pair itself: the hashes that the words give, asked of the repository they were read in, give the piece that the lines were picked from.
    assert_eq!(named(&words), [pair.first.clone(), pair.second.clone()], "both commits, whole, in the order the change goes: {words}");
    assert_eq!(read_again(&pair.app.0, &pair.first, &pair.second), shown);
    // The clone has the same two commits, so the same words lead back there too: it is the folder that tells the repositories apart, and the words say it (`told_where_the_pair_is`).
    assert_eq!(read_again(&pair.web.0, &pair.first, &pair.second), shown);

    // A commit that only `app` has: the words about it lead back in `app`, and `web` has no such commit, which is never read as HEAD or as the files of its folder.
    let (own_words, own_shown) = words_of(&pair.app.0, &pair.second, &pair.app_only);
    assert_eq!(named(&own_words), [pair.second.clone(), pair.app_only.clone()], "{own_words}");
    assert_eq!(read_again(&pair.app.0, &pair.second, &pair.app_only), own_shown);
    assert!(matches!(gitops::compare_patch(&pair.web.0, &pair.second, &pair.app_only, Some("f.txt")), Err(gitops::Error::NoSuchCommit { .. })));
    assert!(matches!(gitops::compare_changes(&pair.web.0, &pair.second, &pair.app_only), Err(gitops::Error::NoSuchCommit { .. })));

    // The branch moves on: `app` is on another branch that stands where the first commit does, `main` is put back there too, and the second commit and the one after it are on no branch at all.
    // The words still lead back to both versions, for a commit does not move when a branch does.
    git(&pair.app.0, &["switch", "-q", "-c", "topic", &pair.first]);
    git(&pair.app.0, &["branch", "-f", "main", &pair.first]);
    assert_eq!(git(&pair.app.0, &["branch", "--contains", &pair.second]), "", "no branch has the second commit any more");
    assert_eq!(read_again(&pair.app.0, &pair.first, &pair.second), shown, "the pair is read as it was before the branch changed");
    assert_eq!(read_again(&pair.app.0, &pair.second, &pair.app_only), own_shown);
}

#[test]
fn the_lines_are_told_as_git_has_them_unicode_a_fence_and_the_blanks_at_the_ends_of_a_line_included() {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let folder = Folder(base.join(format!("cursio-peek-pair-original-{}", std::process::id())));
    let _ = fs::remove_dir_all(&folder.0);
    fs::create_dir_all(&folder.0).unwrap();
    git(&folder.0, &["init", "-q", "-b", "main"]);
    // A line with an accented letter, a dash, characters that are not Latin and one outside the basic plane: what the second commit has where the first has the plain word.
    let outside = "caf\u{e9} \u{2014} \u{65e5}\u{672c}\u{8a9e} \u{1f600}";
    // A page of Markdown whose own text has a fence and a line with blanks at both ends.
    let page = |make: &str, line: &str| format!("# Notes\n```sh\n{make}\n```\n{line}\n  indented  \n- one\n");
    fs::write(folder.0.join("notes.md"), page("make", "cafe")).unwrap();
    git(&folder.0, &["add", "notes.md"]);
    git(&folder.0, &["commit", "-q", "-m", "Start"]);
    let first = git(&folder.0, &["rev-parse", "HEAD"]);
    fs::write(folder.0.join("notes.md"), page("make all", outside)).unwrap();
    git(&folder.0, &["commit", "-q", "-am", "Change two lines"]);
    let second = git(&folder.0, &["rev-parse", "HEAD"]);

    let patch = gitops::compare_patch(&folder.0, &first, &second, Some("notes.md")).expect("both commits are in the repository");
    let shown = diff::parse(&patch);
    let all: Vec<(usize, usize)> = (0..shown.hunks[0].lines.len()).map(|at| (0, at)).collect();
    let words = selection_between("notes.md", None, &shown, &all, &first, &second);
    // A line of the page that is a fence cannot end the block of the words: the block is fenced with one more backtick than the longest run in it.
    assert!(words.contains("````diff\n") && words.ends_with("````\n"), "{words}");
    // The lines are the lines of the two versions: what git holds, letter for letter, with the blanks of the line that has them.
    let (was, is) = (git(&folder.0, &["show", &format!("{first}:notes.md")]), git(&folder.0, &["show", &format!("{second}:notes.md")]));
    let was_lines = ["-make".to_string(), "-cafe".to_string(), " ```sh".to_string(), "   indented  ".to_string()];
    let is_lines = ["+make all".to_string(), format!("+{outside}"), " ```sh".to_string(), "   indented  ".to_string()];
    for (version, wanted) in [(&was, &was_lines), (&is, &is_lines)] {
        for line in wanted {
            assert!(words.lines().any(|told| told == line.as_str()), "{line:?} is told: {words}");
            assert!(version.lines().any(|held| held == &line[1..]), "{:?} is a line of the version it is told from", &line[1..]);
        }
    }
}

#[gpui_kit::test]
fn the_lines_of_a_pair_are_told_with_their_folder_where_it_is_not_the_threads_own_and_come_back_the_same_where_it_is(cx: &mut TestAppContext) {
    let pair = two_repositories("quote");
    let scene = thread_in_two(cx, &pair);
    dirty(&pair);
    let (held_app, held_web) = (kept(&pair.app.0), kept(&pair.web.0));
    let (app_folder, web_folder) = (pair.app.0.display().to_string(), pair.web.0.display().to_string());
    type_draft(cx, &scene, "why was this changed?");
    let sent_before = items_of(cx, &scene);

    // The Thread's own repository: the words name the two commits and no folder, what was typed stays first, and nothing is sent.
    open_between(cx, &scene, &pair.app.0, &pair.first, &pair.second);
    pick_lines(cx, &scene, ("line 5", diff::Side::Removed), ("line 8", diff::Side::Removed));
    press(cx, &scene, "cmd-l");
    let own = told(cx, &scene);
    assert!(own.starts_with("why was this changed?"), "what was typed stays, and the lines come after it: {own:?}");
    let quote = last_quote(&own).to_string();
    assert!(quote.contains(&format!("git diff {} {}", pair.first, pair.second)), "both commits, whole and in order: {quote:?}");
    assert!(quote.contains(&format!("Before, in {}: lines 5-8", pair.first)) && quote.contains(&format!("After, in {}: lines 5-7", pair.second)), "{quote:?}");
    assert!(!quote.contains("git -C") && !quote.contains(&app_folder) && !quote.contains(&web_folder), "the folder that the agent works in is not named: {quote:?}");
    assert!(!quote.contains("only in the folder"), "nothing of the folder's file is told: {quote:?}");

    // The same pair of the clone, with the panel turned to it: the very same lines of the very same file between the very same two commits, and the folder is what tells the two messages apart.
    turn_to(cx, &scene, &pair.web.0, true);
    frame(cx, &scene);
    open_between(cx, &scene, &pair.web.0, &pair.first, &pair.second);
    pick_lines(cx, &scene, ("line 5", diff::Side::Removed), ("line 8", diff::Side::Removed));
    press(cx, &scene, "cmd-l");
    let both = told(cx, &scene);
    assert!(both.starts_with("why was this changed?") && both.matches(HEAD).count() == 2, "the draft has the two, after what was typed: {both:?}");
    let theirs = last_quote(&both);
    assert!(theirs.trim_end().starts_with(quote.trim_end()), "the words about the lines are the same as in the other repository: {theirs:?}");
    let note = crate::project_folders::for_the_agent::elsewhere_pair_note(&pair.web.0, &pair.first, &pair.second);
    assert!(theirs.trim_end().ends_with(note.trim()), "and the folder follows them, with the two commits to name by their hashes: {theirs:?}");
    assert!(theirs.contains(&format!("git -C \"{web_folder}\" diff {} {}", pair.first, pair.second)), "{theirs:?}");
    assert!(!both.contains(&app_folder), "the Thread's own folder is named in neither: {both:?}");

    // Back on the Thread's own folder, the pair again: it is told as it was the first time, and the draft has all three, in the order they were added.
    turn_to(cx, &scene, &pair.app.0, false);
    frame(cx, &scene);
    open_between(cx, &scene, &pair.app.0, &pair.first, &pair.second);
    pick_lines(cx, &scene, ("line 5", diff::Side::Removed), ("line 8", diff::Side::Removed));
    press(cx, &scene, "cmd-l");
    let end = told(cx, &scene);
    assert!(end.starts_with("why was this changed?") && end.matches(HEAD).count() == 3, "{end:?}");
    assert_eq!(last_quote(&end).trim_end(), quote.trim_end(), "the pair of the Thread's own folder is told as it was the first time");
    assert_eq!(items_of(cx, &scene), sent_before, "all of it was added to the draft and none of it was sent");
    assert_eq!((kept(&pair.app.0), kept(&pair.web.0)), (held_app, held_web), "nothing was checked out or staged, and the files of the folders are as they were");
}

#[gpui_kit::test]
fn a_card_that_is_still_being_read_when_the_panel_is_turned_is_put_away_and_what_comes_late_is_the_answer_of_no_other_repository(cx: &mut TestAppContext) {
    let pair = two_repositories("late");
    let scene = thread_in_two(cx, &pair);
    let web_folder = pair.web.0.display().to_string();
    type_draft(cx, &scene, "why was this changed?");
    let typed = told(cx, &scene);
    let sent_before = items_of(cx, &scene);

    // The card of the Thread's own repository is asked for, and the panel is turned to the other one before git has said a word of it.
    ask_card(cx, &scene, &pair.app.0, &pair.second, &pair.app_only);
    assert_eq!(card_facts(cx, &scene).0, pair.app.0, "the card is of the repository that the panel shows");
    turn_to(cx, &scene, &pair.web.0, true);
    // Git answers now, to a window that has not seen the turn yet, and the next frame is the first that finds the card is of a repository that is not shown.
    cx.run_until_parked();
    frame(cx, &scene);
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.is_none() && ws.files.card.pile.is_none()), "the card of the repository that is not shown is put away, whatever came for it");
    assert_eq!(told(cx, &scene), typed, "nothing of it reached the draft");

    // The other repository's own pair is looked at: its card is of that folder and that pair, and has the line that only that repository has.
    open_between(cx, &scene, &pair.web.0, &pair.second, &pair.web_only);
    let (root, compare, lines) = card_facts(cx, &scene);
    assert_eq!((root, compare), (pair.web.0.clone(), Some((pair.second.clone(), pair.web_only.clone()))), "the repository that is shown, and the pair that was asked for");
    assert!(lines.contains(&(diff::Side::Added, "web".to_string())) && !lines.iter().any(|(_, text)| text == "app"), "the lines are that repository's: {lines:?}");
    pick_lines(cx, &scene, ("web", diff::Side::Added), ("web", diff::Side::Added));
    press(cx, &scene, "cmd-l");
    let said = told(cx, &scene);
    assert!(said.starts_with("why was this changed?"), "what was typed stays: {said:?}");
    let quote = last_quote(&said);
    assert!(quote.contains(&format!("git diff {} {}", pair.second, pair.web_only)) && quote.contains("+web") && !quote.contains("Before, in"), "{quote:?}");
    assert!(quote.contains(&format!("After, in {}: line 10\n", pair.web_only)), "{quote:?}");
    assert!(quote.contains(&format!("git -C \"{web_folder}\" diff {} {}", pair.second, pair.web_only)), "the folder follows, with the commits to name by their hashes: {quote:?}");
    assert!(!said.contains(&pair.app_only) && !said.contains("+app"), "nothing of the other repository: {said:?}");

    // The sides swapped: the same file between the same two commits the other way round is the other change (what was put in is what is taken out), and the words name the commits in that order.
    open_between(cx, &scene, &pair.web.0, &pair.web_only, &pair.second);
    pick_lines(cx, &scene, ("web", diff::Side::Removed), ("web", diff::Side::Removed));
    press(cx, &scene, "cmd-l");
    let swapped = told(cx, &scene);
    let quote = last_quote(&swapped);
    assert!(quote.contains(&format!("git diff {} {}", pair.web_only, pair.second)) && quote.contains("-web") && !quote.contains("+web"), "{quote:?}");
    assert!(quote.contains(&format!("Before, in {}: line 10\n", pair.web_only)) && !quote.contains("After, in"), "{quote:?}");
    assert!(quote.contains(&format!("git -C \"{web_folder}\" diff {} {}", pair.web_only, pair.second)), "the folder follows with the commits in the order of the words: {quote:?}");

    // A commit that only the other repository has is not there in this one: the card says so and shows none of the other's lines, and there is nothing to add.
    ask_card(cx, &scene, &pair.web.0, &pair.second, &pair.app_only);
    read_card(cx, &scene);
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Said(_)))), "git says that the commit is not there");
    let before = told(cx, &scene);
    press(cx, &scene, "cmd-l");
    assert_eq!(told(cx, &scene), before, "no line of a repository that has no such commit is added");

    // Back on the Thread's own folder: the pair that only it has is there with its own line, and is told with no folder.
    turn_to(cx, &scene, &pair.app.0, false);
    frame(cx, &scene);
    open_between(cx, &scene, &pair.app.0, &pair.second, &pair.app_only);
    pick_lines(cx, &scene, ("app", diff::Side::Added), ("app", diff::Side::Added));
    press(cx, &scene, "cmd-l");
    let end = told(cx, &scene);
    let quote = last_quote(&end);
    assert!(quote.contains(&format!("git diff {} {}", pair.second, pair.app_only)) && quote.contains("+app") && !quote.contains("git -C"), "{quote:?}");
    assert!(end.starts_with("why was this changed?") && end.contains(&pair.web_only), "the draft keeps what it had: {end:?}");
    assert_eq!(items_of(cx, &scene), sent_before, "nothing was sent");
}

#[gpui_kit::test]
fn lines_picked_in_a_card_are_told_as_they_were_after_the_branch_of_the_folder_moved_on_under_it(cx: &mut TestAppContext) {
    let pair = two_repositories("branch");
    let scene = thread_in_two(cx, &pair);
    type_draft(cx, &scene, "why was this changed?");
    open_between(cx, &scene, &pair.app.0, &pair.first, &pair.second);
    pick_lines(cx, &scene, ("line 5", diff::Side::Removed), ("line 8", diff::Side::Removed));
    // What is told of these lines, made from what git says of the pair before anything moves: the five rows from the line that was taken out at 5 to the one at 8.
    let shown = diff::parse(&gitops::compare_patch(&pair.app.0, &pair.first, &pair.second, Some("f.txt")).expect("both commits are in the repository"));
    let wanted = selection_between("f.txt", None, &shown, &[(0, 3), (0, 4), (0, 5), (0, 6), (0, 7)], &pair.first, &pair.second);

    // The branch moves on under the card: `app` is switched to a branch that stands where the first commit does, and `main` is put back there, so that no branch has the second commit.
    git(&pair.app.0, &["switch", "-q", "-c", "topic", &pair.first]);
    git(&pair.app.0, &["branch", "-f", "main", &pair.first]);
    for _ in 0..4 {
        frame(cx, &scene);
    }
    assert_eq!(card_facts(cx, &scene).1, Some((pair.first.clone(), pair.second.clone())), "the card is still of the two commits it was opened for");
    press(cx, &scene, "cmd-l");
    let said = told(cx, &scene);
    assert!(said.starts_with("why was this changed?"), "{said:?}");
    assert_eq!(last_quote(&said).trim_end(), wanted.trim_end(), "the words are what they would have been before the branch moved: both commits whole, and the same lines of each");

    // The way back: the numbers of the words are the lines of the two versions that git gives for the hashes of the words, now that no branch has the second.
    let lines_of = |commit: &str| -> Vec<String> { git(&pair.app.0, &["show", &format!("{commit}:f.txt")]).lines().map(str::to_string).collect() };
    let (before, after) = (lines_of(&pair.first), lines_of(&pair.second));
    assert!(wanted.contains(&format!("Before, in {}: lines 5-8\n", pair.first)) && wanted.contains(&format!("After, in {}: lines 5-7\n", pair.second)), "{wanted}");
    assert_eq!(before[4..8], ["line 5", "line 6", "line 7", "line 8"], "lines 5 to 8 of the first commit");
    assert_eq!(after[4..7], ["changed 5", "line 6", "line 7"], "lines 5 to 7 of the second commit");
}

#[gpui_kit::test]
fn the_page_of_a_pair_that_git_fills_in_late_is_the_answer_of_the_repository_it_was_asked_in_and_a_commit_of_the_other_is_not_there(cx: &mut TestAppContext) {
    let pair = two_repositories("page");
    let scene = thread_in_two(cx, &pair);
    scene.workspace.update(cx, |ws, _| {
        for folder in [&pair.app.0, &pair.web.0] {
            ws.files.card.ship.folders.insert(folder.clone(), ship::branch::Folder::new(Some("main".to_string())));
        }
    });
    let open = |cx: &mut TestAppContext, folder: &Path, from: &str, to: &str| {
        cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.branch_compare_open(folder, from, to, window, cx))).expect("the window is open");
    };
    let listing = |from: &str, to: &str| -> Option<Result<(String, String, Vec<String>), String>> { Some(Ok((from.to_string(), to.to_string(), vec!["f.txt".to_string()]))) };

    // Both pages are asked for before either has an answer, with the panel turned to the other repository between the two asks: each answer is the page of the repository it was asked in.
    open(cx, &pair.app.0, &pair.second, &pair.app_only);
    turn_to(cx, &scene, &pair.web.0, true);
    open(cx, &pair.web.0, &pair.second, &pair.web_only);
    cx.run_until_parked();
    assert_eq!(said_of_page(cx, &scene, &pair.app.0), listing(&pair.second, &pair.app_only), "the page of the Thread's own repository");
    assert_eq!(said_of_page(cx, &scene, &pair.web.0), listing(&pair.second, &pair.web_only), "the page of the other one");

    // A commit that only `app` has, asked for in `web`, is not there: its page says so, and the page of `app` is as it was.
    open(cx, &pair.web.0, &pair.second, &pair.app_only);
    cx.run_until_parked();
    assert!(matches!(said_of_page(cx, &scene, &pair.web.0), Some(Err(_))), "{:?}", said_of_page(cx, &scene, &pair.web.0));
    assert_eq!(said_of_page(cx, &scene, &pair.app.0), listing(&pair.second, &pair.app_only));

    // The two commits of a page are swapped before git has answered: what comes is for the order that stands, and the order that was left is not heard.
    open(cx, &pair.web.0, &pair.second, &pair.web_only);
    scene.handle.update(cx, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.branch_compare_swap(&pair.web.0, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(said_of_page(cx, &scene, &pair.web.0), listing(&pair.web_only, &pair.second), "swapped, the change goes the other way");
    assert_eq!(said_of_page(cx, &scene, &pair.app.0), listing(&pair.second, &pair.app_only), "and the other repository's page is not touched by it");

    // The branch of `app` is switched while git is still reading its page: what the window knows of that folder begins anew (the page and the marks are not the new branch's), and what git says
    // late has nowhere to go. The folder is replaced by hand here, as the window's poll replaces it when it finds another branch.
    open(cx, &pair.app.0, &pair.first, &pair.second);
    assert_eq!(page_of(cx, &scene, &pair.app.0), Some((pair.first.clone(), pair.second.clone())), "the page of the pair is open");
    scene.workspace.update(cx, |ws, _| {
        ws.files.card.ship.folders.insert(pair.app.0.clone(), ship::branch::Folder::new(Some("topic".to_string())));
    });
    cx.run_until_parked();
    assert_eq!(page_of(cx, &scene, &pair.app.0), None, "the page of the branch that was left is gone, and what came for it is not put on the new one");
    assert_eq!(said_of_page(cx, &scene, &pair.web.0), listing(&pair.web_only, &pair.second), "the other repository's page is untouched");
}
