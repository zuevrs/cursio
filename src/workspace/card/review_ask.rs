//! The control of the Changes view for what can be asked of the agent, and the review of what the list holds that is its first ask.
//! The control is one menu of the asks that fit (`git_asks`: commit, open the pull request, review against the base, ...), each with
//! its words under it.
//!
//! The request to review is a message that an agent can act on by itself: which changes they are and how to read them, the files with
//! how each differs and what it came to, and what a review is wanted to find. It is put on the line of the agent for the person to add
//! to and send, as everything that goes there is (`Send`): nothing is sent from here.

use super::*;
use crate::workspace::card::session_rows::SessionMenu;
use crate::workspace::ship::Row;

/// The most files the request names: the others are counted, not named.
const MOST_NAMED: usize = 40;

/// The width of the menu of asks and of what a line of it holds (the menu's own padding is taken off): a line is as wide as that and
/// no more, so that its words are cut with an ellipsis and the menu stays inside the window; the tooltip has the whole of them.
const MENU_WIDTH: f32 = 340.0;
const ROW_WIDTH: f32 = 316.0;

/// One file of the request.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    letter: &'static str,
    path: String,
    /// What is more to be said of it than its letter: renamed from what, in conflict how. Empty for a file that is only changed.
    said: String,
    /// Lines put in and taken out, where they were counted.
    counts: Option<(usize, usize)>,
}

/// A name or a word as it goes into the request: a control character in it (a file may have one in its name) would reach the
/// line as a key, as `files::mention` does not let it either, and is put as U+FFFD.
fn plain(text: &str) -> String {
    text.chars().map(|ch| if ch.is_control() { '\u{fffd}' } else { ch }).collect()
}

/// The files of the list for the request, each once (a file that is staged in part is in two groups of the list), in the order they
/// are listed in, with how many lines each came to when they were counted.
fn asked_files(rows: &[Row], count_of: impl Fn(&str) -> Option<(usize, usize)>) -> Vec<Asked> {
    let mut seen = std::collections::HashSet::new();
    let mut files = Vec::new();
    for row in rows {
        if !seen.insert(row.file.path.as_str()) {
            continue;
        }
        let word = row.word();
        files.push(Asked {
            letter: row.letter(),
            path: plain(&row.file.path),
            said: if word == "changed" { String::new() } else { plain(&word) },
            counts: count_of(&row.file.path),
        });
    }
    files
}

/// What the changes are, and how an agent reads them for itself, by the part of the changes that the list holds.
fn scope_words(scope: ReviewScope) -> (&'static str, &'static str) {
    match scope {
        ReviewScope::Uncommitted => (
            "the changes that are not committed yet, staged or not",
            "`git status`, then `git diff HEAD`; a file marked U is new and is not in that diff, so read the file itself",
        ),
        ReviewScope::StagedOnly => ("the changes that are staged, what the next commit would hold", "`git diff --staged`"),
        ReviewScope::BranchVsBase => (
            "the changes of this branch against the branch it was cut from",
            "`git log --oneline` and `git diff` from the merge base of this branch and the default branch of the project to HEAD",
        ),
    }
}

/// The request to the agent for a review of the changes in `files`. `project` and `branch` say where they are. `cut` is that git's answer
/// was cut to the most that is kept, so that `files` is not all of them: the agent is told that there are at least that many, and not that
/// there are that many (b52).
fn review_request(scope: ReviewScope, project: &str, branch: Option<&str>, files: &[Asked], cut: bool) -> String {
    let (what, how) = scope_words(scope);
    let counted: Vec<(usize, usize)> = files.iter().filter_map(|file| file.counts).collect();
    let total = if counted.is_empty() {
        String::new()
    } else {
        format!(
            ", +{} -{}",
            diff::thousands_en(counted.iter().map(|(added, _)| added).sum::<usize>()),
            diff::thousands_en(counted.iter().map(|(_, removed)| removed).sum::<usize>())
        )
    };
    let place = match branch {
        Some(branch) => format!("`{}` (branch `{}`)", plain(project), plain(branch)),
        None => format!("`{}`", plain(project)),
    };
    let count = if cut {
        format!("{}+ changed files", diff::thousands_en(files.len()))
    } else {
        format!("{} file{}", diff::thousands_en(files.len()), if files.len() == 1 { "" } else { "s" })
    };
    let mut text = format!("Review {what} in {place}: {count}{total}.\n\nFiles:\n");
    for file in files.iter().take(MOST_NAMED) {
        let counts = file.counts.map(|(added, removed)| format!("+{} -{}", diff::thousands_en(added), diff::thousands_en(removed)));
        let details: Vec<&str> = [Some(file.said.as_str()).filter(|said| !said.is_empty()), counts.as_deref()].into_iter().flatten().collect();
        if details.is_empty() {
            text.push_str(&format!("- {} {}\n", file.letter, file.path));
        } else {
            text.push_str(&format!("- {} {} ({})\n", file.letter, file.path, details.join(", ")));
        }
    }
    if files.len() > MOST_NAMED {
        text.push_str(&format!("- and {} more files that are not named here\n", diff::at_least(files.len() - MOST_NAMED, cut)));
    }
    text.push_str(&format!(
        "\nRead them with {how}. Look for bugs and cases that are not handled, security problems, tests that are missing or too weak, \
         and changes of behaviour or of an interface that do not look meant. Give each finding as file:line, what is wrong and why it \
         matters, and a concrete fix, the most serious first. Do not change any file unless I ask you to."
    ));
    text
}

impl Workspace {
    /// The rows that the list of the changes shows by the scope that is picked, less those that the box over the list leaves out: a review of what is listed is of what is listed.
    fn changes_rows(&self) -> Vec<Row> {
        let ship = &self.files.card.ship;
        let scope = self.files.card.changes_scope;
        let rows = match scope {
            ReviewScope::Uncommitted => ship.rows(),
            ReviewScope::StagedOnly => ship.rows().into_iter().filter(|row| row.group == ship::Group::Staged).collect(),
            ReviewScope::BranchVsBase => ship.branch_rows(),
        };
        self.changes_filtered(rows, scope).0
    }

    /// The request for a review of what is listed, when something is.
    fn review_request_now(&self) -> Option<String> {
        let tree = self.files.tree.as_ref()?;
        let rows = self.changes_rows();
        if rows.is_empty() {
            return None;
        }
        let scope = self.files.card.changes_scope;
        // What was counted is of the files as they are in the folder, not of the staged part or of the branch: it is told only where
        // the list is of what is not committed.
        let counted = self.counted_now().filter(|_| scope == ReviewScope::Uncommitted);
        let changes = tree.changes();
        let count_of = |path: &str| {
            let change = changes.iter().find(|change| change.path == path)?;
            let count = counted?.count_of(change).filter(|count| !count.binary)?;
            Some((count.added, count.removed))
        };
        let files = asked_files(&rows, count_of);
        let turned = self.panel_is_turned();
        // Another repository than the agent's own is named by its whole place, and the request says to read it there (`project_repos::elsewhere_note`).
        let project = if turned {
            tree.root().display().to_string()
        } else {
            tree.root().file_name().map_or_else(|| "the project".to_string(), |name| name.to_string_lossy().into_owned())
        };
        // Git's answer was cut only for the uncommitted changes (`changes_head_now`): the other scopes are made of rows that are kept as they are.
        let cut = scope == ReviewScope::Uncommitted && self.files.card.ship.cut();
        let mut text = review_request(scope, &project, tree.branch(), &files, cut);
        if turned {
            text.push_str(&crate::project_folders::for_the_agent::elsewhere_note(tree.root()));
        }
        Some(text)
    }

    /// The lines of the menu of asks as they are now: the review of what is listed when something is, then each ask about git that fits
    /// the project as the Changes view knows it.
    fn ask_lines_now(&self) -> Vec<AskLine> {
        ask_lines(self.review_request_now(), &git_asks::offers(&self.git_now(), &self.config))
    }

    /// The one control, in the line of facts over the list, for what can be asked of the agent: a menu of the asks that fit. It has no
    /// words of its own, the tooltip says them. It is not there when nothing fits.
    pub(in crate::workspace) fn ask_agent_button(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.ask_lines_now().is_empty() {
            return None;
        }
        let (theme, menu_open) = (self.theme, self.files.card.menu.is_some());
        Some(
            probe::named(
                controls::icon_button("changes-ask", assets::BOT, theme)
                    // A tooltip under the pointer would cover the first line of the menu that this button opens.
                    .when(!menu_open, |button| {
                        button.tooltip(widgets::tip(
                            tr!("Ask the agent"),
                            Some(tr!("Each ask goes on the agent’s line: read it, add to it, then send")),
                            None,
                            theme,
                        ))
                    })
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.open_ask_menu(event.position(), window, cx))),
                || "changes-ask".to_string(),
            )
            .into_any_element(),
        )
    }

    /// Opens the menu of asks where it was asked for: it is the panel's one popup again, closed by a click beside it or by Esc. A line
    /// of it puts its words on the line of the agent, as the review of the listed files always did.
    pub(in crate::workspace) fn open_ask_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let lines = self.ask_lines_now();
        if lines.is_empty() {
            return;
        }
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH));
            for line in lines {
                let this = this.clone();
                let (shown, name, text) = (line.clone(), line.name.clone(), line.text);
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let name = name.clone();
                        let row = ask_row(&shown, theme).id(SharedString::from(shown.name.clone()));
                        let row = row.tooltip(widgets::tip_with(tr!("Goes on the agent’s line").to_string(), clipped(&shown.text), theme));
                        probe::named(div().w(px(ROW_WIDTH)).child(row), move || name)
                    })
                    .on_click(move |_, window, cx| {
                        let text = text.clone();
                        this.update(cx, |this, cx| {
                            this.files.card.menu = None;
                            this.focus_current(window, cx);
                            this.send_to_agent(Send::Ask(text), window, cx);
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    /// What the control says it holds, in words, for the harness: the first line of the review request, and the asks that fit.
    pub(in crate::workspace) fn review_ask_describe(&self, out: &mut String) {
        if let Some(text) = self.review_request_now() {
            out.push_str(&format!("review request: {}\n", text.lines().next().unwrap_or_default()));
        }
        let lines = self.ask_lines_now();
        if !lines.is_empty() {
            let labels: Vec<&str> = lines.iter().map(|line| line.label.as_str()).collect();
            out.push_str(&format!("asks: {}\n", labels.join(" | ")));
        }
    }
}

/// One line of the menu of asks: what it says, the name that scripts know it by, the beginning of its words (under it), and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct AskLine {
    pub name: String,
    pub label: String,
    pub sub: String,
    pub text: String,
}

/// The lines of the menu of asks: the review of what is listed, when `listed` has its request, and then each of `offers`. The review
/// keeps the name that its button had.
pub(in crate::workspace) fn ask_lines(listed: Option<String>, offers: &[git_asks::Offer]) -> Vec<AskLine> {
    let line = |name: String, label: String, text: String| AskLine { sub: first_line(&text), name, label, text };
    let review = listed.map(|text| line("changes-ask-review".to_string(), tr!("Review these changes").to_string(), text));
    review.into_iter().chain(offers.iter().map(|offer| line(format!("changes-ask-{}", offer.ask.slug()), offer.label.clone(), offer.text.clone()))).collect()
}

/// What of a request is said under the line that asks it: its first line, in one line.
fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default().to_string()
}

/// A request as a tooltip holds it: not more than a few hundred characters.
fn clipped(text: &str) -> String {
    const MOST: usize = 320;
    match text.chars().nth(MOST) {
        Some(_) => format!("{}\u{2026}", crate::graphemes::head(text, MOST).trim_end()),
        None => text.to_string(),
    }
}

/// A line of that menu as it is drawn: what it says, and under it, dim, the beginning of what it puts on the line of the agent.
fn ask_row(line: &AskLine, theme: Theme) -> gpui_kit::Div {
    div()
        .w(px(ROW_WIDTH))
        .overflow_hidden()
        .min_h(px(controls::MENU_ROW))
        .py(px(design::XS))
        .flex()
        .flex_col()
        .justify_center()
        .child(div().text_size(px(12.5)).text_color(theme.text).truncate().child(SharedString::from(line.label.clone())))
        .child(div().text_size(px(11.0)).text_color(theme.text_faint).truncate().child(SharedString::from(line.sub.clone())))
}

#[cfg(test)]
mod hostile_tests;
#[cfg(all(test, feature = "offscreen"))]
mod cut_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitops::{File, Kind};
    use crate::workspace::ship::Group;

    fn file(path: &str) -> File {
        File { path: path.to_string(), from: None, index: None, worktree: Some(Kind::Modified), conflict: None, untracked: false }
    }

    fn row(group: Group, file: File) -> Row {
        Row { group, file, settled: false }
    }

    #[test]
    fn a_file_that_is_in_two_groups_is_named_once_and_each_has_its_letter_and_what_more_there_is_to_say() {
        let renamed = File { from: Some("old/name.rs".into()), index: Some(Kind::Renamed), worktree: None, ..file("new/name.rs") };
        let added = File { index: Some(Kind::Added), worktree: None, ..file("src/b.rs") };
        let new = File { untracked: true, worktree: None, ..file("notes.md") };
        let rows = vec![
            row(Group::Staged, renamed),
            row(Group::Staged, added),
            row(Group::Changes, file("src/a.rs")),
            row(Group::Changes, File { index: Some(Kind::Added), ..file("src/b.rs") }),
            row(Group::Untracked, new),
        ];
        let counts = |path: &str| (path == "src/a.rs").then_some((10, 2));
        let files = asked_files(&rows, counts);
        let told: Vec<_> = files.iter().map(|file| (file.letter, file.path.as_str(), file.said.as_str(), file.counts)).collect();
        assert_eq!(
            told,
            [
                ("R", "new/name.rs", "renamed from old/name.rs", None),
                ("A", "src/b.rs", "new", None),
                ("M", "src/a.rs", "", Some((10, 2))),
                ("U", "notes.md", "new", None),
            ],
            "src/b.rs is in the list twice and is named once, as the first group had it"
        );
    }

    #[test]
    fn the_request_names_where_the_changes_are_how_to_read_them_each_file_and_what_a_review_is_to_find() {
        let files = vec![
            Asked { letter: "M", path: "src/a.rs".into(), said: String::new(), counts: Some((10, 2)) },
            Asked { letter: "A", path: "src/b.rs".into(), said: "new".into(), counts: Some((100, 0)) },
            Asked { letter: "U", path: "notes.md".into(), said: "new".into(), counts: None },
        ];
        let text = review_request(ReviewScope::Uncommitted, "cursio", Some("par/r10"), &files, false);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Review the changes that are not committed yet, staged or not in `cursio` (branch `par/r10`): 3 files, +110 -2.");
        assert_eq!(lines[1], "");
        assert_eq!(lines[2], "Files:");
        assert_eq!(lines[3], "- M src/a.rs (+10 -2)");
        assert_eq!(lines[4], "- A src/b.rs (new, +100 -0)");
        assert_eq!(lines[5], "- U notes.md (new)");
        assert!(text.contains("`git status`, then `git diff HEAD`"), "{text}");
        assert!(text.contains("file:line"), "it says how a finding is to be given");
        assert!(text.contains("Do not change any file unless I ask you to."), "it asks for a review and not for changes");
        // What a review is to find, each of the five things that it is asked for: a request that asks for fewer is a smaller review.
        for find in [
            "bugs",
            "cases that are not handled",
            "security problems",
            "tests that are missing or too weak",
            "changes of behaviour or of an interface that do not look meant",
        ] {
            assert!(text.contains(find), "it asks for {find}: {text}");
        }
        assert!(!text.ends_with('\n'), "the line it goes on adds the space that follows");
        // Each scope is read in its own way.
        assert!(review_request(ReviewScope::StagedOnly, "p", None, &files, false).contains("`git diff --staged`"));
        let branch = review_request(ReviewScope::BranchVsBase, "p", Some("feature"), &files, false);
        assert!(branch.contains("against the branch it was cut from") && branch.contains("merge base"), "{branch}");
        // One file is said in the singular, and no count is made of lines that were not counted.
        let one = review_request(ReviewScope::StagedOnly, "p", None, &files[2..], false);
        assert!(one.lines().next().unwrap().ends_with("in `p`: 1 file."), "{one}");
    }

    #[test]
    fn a_change_of_many_files_names_the_first_and_counts_the_rest() {
        let files: Vec<Asked> =
            (0..MOST_NAMED + 7).map(|ix| Asked { letter: "M", path: format!("f{ix}.rs"), said: String::new(), counts: None }).collect();
        let text = review_request(ReviewScope::Uncommitted, "p", None, &files, false);
        assert_eq!(text.lines().filter(|line| line.starts_with("- M ")).count(), MOST_NAMED);
        assert!(text.contains("- and 7 more files that are not named here"), "{text}");
        assert!(text.lines().next().unwrap().contains(&format!("{} files", MOST_NAMED + 7)));
    }

    #[test]
    fn a_control_character_in_a_name_does_not_reach_the_line_as_a_key() {
        let hostile = File { from: Some("a\u{1b}[201~b".into()), index: Some(Kind::Renamed), worktree: None, ..file("x\u{1b}[201~; rm -rf ~\ny.rs") };
        let files = asked_files(&[row(Group::Staged, hostile)], |_| None);
        let text = review_request(ReviewScope::StagedOnly, "pro\u{7}ject", Some("br\u{3}anch"), &files, false);
        assert!(text.chars().all(|ch| ch == '\n' || !ch.is_control()), "{text:?}");
        assert!(text.contains("x\u{fffd}[201~; rm -rf ~\u{fffd}y.rs"), "{text:?}");
    }

    fn lines_of(listed: Option<&str>, git: &git_asks::Git) -> Vec<(String, String)> {
        let offers = git_asks::offers(git, &Config::default());
        ask_lines(listed.map(str::to_string), &offers).into_iter().map(|line| (line.name, line.label)).collect()
    }

    fn named(lines: &[(String, String)]) -> Vec<&str> {
        lines.iter().map(|(name, _)| name.as_str()).collect()
    }

    #[test]
    fn the_menu_of_asks_lists_exactly_the_asks_that_fit_for_a_clean_base_a_dirty_branch_and_a_branch_with_a_pull_request() {
        // The ask of conflicts names the folder the agent works in (`{folder}`) and is not offered without it, as every project that was
        // read has one: so this one has it too (mended to that fact when the words of the ask gained the folder).
        let on = |branch: &str| git_asks::Git { branch: Some(branch.into()), base: Some("main".into()), folder: Some("/work/p".into()), ..git_asks::Git::default() };
        // Clean, on the base: nothing is listed, so there is no control.
        assert!(lines_of(None, &on("main")).is_empty());
        // Changes on a branch of its own: the review of the listed files first, then what can be done about them.
        let dirty = git_asks::Git { staged: 1, changed: 2, ..on("feature/x") };
        let lines = lines_of(Some("Review the changes that are not committed yet."), &dirty);
        assert_eq!(
            named(&lines),
            ["changes-ask-review", "changes-ask-commit", "changes-ask-commit-push", "changes-ask-pull-request", "changes-ask-review-base"]
        );
        assert_eq!(
            lines.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(),
            ["Review these changes", "Commit", "Commit and push", "Open the pull request", "Review against main"]
        );
        // Committed, with an open pull request: it is updated, reviewed, and its comments are fixed.
        let pull = git_asks::Pull { number: 12, url: "https://github.com/o/r/pull/12".into(), conflicting: false };
        let with_pull = git_asks::Git { pull: Some(pull), ..on("feature/x") };
        let lines = lines_of(None, &with_pull);
        assert_eq!(named(&lines), ["changes-ask-pull-request", "changes-ask-review-base", "changes-ask-fix-comments"]);
        assert_eq!(lines[0].1, "Update PR #12");
        assert_eq!(lines[2].1, "Fix the comments on #12");
        // Behind its base, the branch can be brought up to date.
        let behind = git_asks::Git { behind: 2, ..on("feature/x") };
        assert_eq!(named(&lines_of(None, &behind)), ["changes-ask-pull-request", "changes-ask-review-base", "changes-ask-conflicts"]);
    }

    #[test]
    fn a_line_of_the_menu_has_the_words_it_puts_on_the_line_and_the_start_of_them_under_its_name() {
        let dirty = git_asks::Git { branch: Some("feature/x".into()), base: Some("main".into()), staged: 1, ..git_asks::Git::default() };
        let offers = git_asks::offers(&dirty, &Config::default());
        let lines = ask_lines(Some("Review the changes.\n\nFiles:\n- M a.rs".to_string()), &offers);
        assert_eq!(lines[0].sub, "Review the changes.", "the first line of what it says");
        assert_eq!(lines[0].text, "Review the changes.\n\nFiles:\n- M a.rs", "and all of it goes on the line");
        let commit = lines.iter().find(|line| line.name == "changes-ask-commit").expect("the commit ask fits");
        assert_eq!(commit.text, offers[0].text);
        assert_eq!(commit.sub, commit.text, "one line of words is its own sub-line");
        assert_eq!(first_line("\n  \n  second  \nthird"), "second", "blank lines do not count");
        assert_eq!(clipped("short"), "short");
        let long = "word ".repeat(100);
        assert!(clipped(&long).chars().count() <= 321 && clipped(&long).ends_with('\u{2026}'));
    }
}
