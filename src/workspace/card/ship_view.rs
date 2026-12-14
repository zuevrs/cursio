//! What the Changes view draws (the model and the work are `ship`): the list of the files in its groups with a box to tick on
//! each, the box that the message of a commit is written in with the one button that commits and the menu behind its "..." (amend,
//! push, pull, the pull request, recent commits), the chip of the pull request in the head of the panel with the popover of its
//! checks, and the sheet in which a pull request is made. It is a child of `card` so that
//! it can use the words and the small controls that the panels there are made of.

use super::*;
use crate::gitops::{CheckState, Kind};
use crate::workspace::card::session_rows::SessionMenu;
use crate::workspace::card::turn_group::{self, Section};
use crate::workspace::peek::Looked;
use crate::workspace::ship::{self, BranchMenu, BranchState, Go, Group, Light, Problem, Row, Sheet, SheetState, Where};
use crate::workspace::ship_steps;
use crate::whole_letters::WholeLetters as _;
use crate::workspace::ship_text::{Aim, Offer};
use gpui_kit::component::input::{Escape, MoveUp, Textarea};
use gpui_kit::component::switch::Switch;
use crate::design::{Form, Lit, Shaped};

/// A tooltip that is made when it is shown. A button has one of several, so it is held as a box.
type TipOf = Box<dyn Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView>;

/// The most checks the popover of the chip lists.
const MOST_CHECKS: usize = 40;

/// A button of the foot of the panel: a word or two. It is dim and does nothing when it cannot be pressed, and its tooltip says
/// why.
pub(super) fn foot_button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, enabled: bool, theme: Theme) -> Stateful<gpui_kit::Div> {
    small_button(id, label, primary, theme).when(!enabled, |button| button.opacity(controls::DISABLED).cursor_default())
}

/// The name that a script knows the button of a field by, and its word: `Write`, or `Cancel` while the agent writes.
fn ship_write_name(aim: Aim, offer: Offer) -> (&'static str, &'static str) {
    match (aim, offer) {
        (Aim::Commit, Offer::Cancel) => ("ship-write-cancel", tr!("Cancel")),
        (Aim::Commit, _) => ("ship-write", tr!("Write")),
        (Aim::PullRequest, Offer::Cancel) => ("ship-sheet-write-cancel", tr!("Cancel")),
        (Aim::PullRequest, _) => ("ship-sheet-write", tr!("Write")),
    }
}

/// How far in from the left of its column the kit's text box keeps its words (measured on the pictures `golden_ship_write_*`: the placeholder and
/// the typed words start 10 points in): what stands under the words takes the same step to be on their line.
const TEXT_INSET: f32 = 10.0;

/// What the field says while the agent writes into it: a quiet line under the words that are there, which stay until the new ones come.
fn writing_line(theme: Theme) -> gpui_kit::Div {
    probe::named(
        div().flex_none().pt(px(design::XS)).pl(px(TEXT_INSET)).text_size(px(11.5)).text_color(theme.text_dim).child(tr!("Writing\u{2026}")),
        || "ship-write-line".to_string(),
    )
}

/// The well that the message of a commit is typed in, laid in the same pocket as the field of the head (`files_view::search_well`): the form fill and the form border, the lit
/// edge while the keyboard is in the well.
pub(super) fn message_well(theme: Theme, focused: bool) -> gpui_kit::Div {
    div()
        .flex_none()
        .flex()
        .items_start()
        .min_h(px(controls::CONTROL + design::LG))
        .px(px(design::MD))
        .py(px(design::SM))
        .shaped(Form::Control)
        .pocket(&theme, focused)
}

/// The box that a file is ticked in: a quiet tone, and the accent with a tick when it is in the next commit. No line round it. It is drawn
/// 16 and found in 24 (`controls::hit_box`): the handlers the caller gives are of the whole box, and it takes the room of the drawn one.
pub(super) fn tick_box(id: impl Into<ElementId>, on: bool, locked: bool, theme: Theme) -> Stateful<gpui_kit::Div> {
    let drawn = div()
        .size(px(16.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        // accent: press — the fill of a switch that is on
        .bg(if on { theme.accent } else { design::pressed(&theme, Tone::Raised) })
        .when(on, |tick| tick.child(glyph(assets::CHECK, controls::ICON_SMALL, gpui_kit::white())));
    controls::hit_box(id, (16.0, 16.0))
        .when(!locked, |tick| tick.cursor_pointer())
        .when(locked, |tick| tick.opacity(controls::DISABLED).cursor_default())
        .child(drawn)
}

/// What the Changes view says when there is nothing to list: that nothing has changed, or that the folder is not in a git
/// repository and what to do about it (a quiet picture and a line, `controls::state_block`).
pub(super) fn empty_changes(in_repository: bool, branch: Option<&str>, theme: Theme) -> StateBlock {
    // A clean branch says `No changes` and, under it, which branch it is (design65, his A949j: `nothing_changed_line`).
    state_block(Phase::Empty, Room::Panel, nothing_changed(in_repository), &theme)
        .icon(assets::GIT_BRANCH)
        .hint(nothing_changed_line(in_repository, branch))
        .named("state-changes-empty")
}

/// What the Changes view says when git is not there to ask: the sentence names the computer that lacks it (this Mac, or the name that
/// was given to the other one), and the line under it says what to do.
pub(super) fn no_git_words(machine: Option<&str>) -> (String, &'static str) {
    (tr_f!("Git is not installed on {computer}", computer = machine.unwrap_or(crate::this_computer::in_a_sentence())), tr!("Install Git, then try again"))
}

/// What the line over the list of changes says they come to. A list that git's answer was cut to (`cut` is how many there were past
/// the last that is kept, `gitops::Status::more`) says how many of how many, so that the most that is kept is not taken for all there
/// are; a whole list says its count and nothing else, with its thousands told apart as the cut one does (b205).
pub(super) fn changes_count_words(shown: usize, cut: usize) -> String {
    if cut > 0 {
        return tr_f!("{shown} of {all} files", shown = diff::thousands(shown), all = diff::thousands(shown + cut));
    }
    tr_n!(shown, "{count} file", "{count} files", count = diff::thousands(shown))
}

/// What the line over the list says that the lines come to: the lines added and taken out in the files. The list of the staged files adds up its own
/// rows: the total of all the changes would put the lines of the files that are not staged into a list that does not show them.
fn lines_over_list<'a>(scope: ReviewScope, shown: impl Iterator<Item = &'a str>, lookup: &ChangesLookup) -> Option<(usize, usize)> {
    let all = lookup.total?;
    if scope != ReviewScope::StagedOnly {
        return Some(all);
    }
    Some(shown.filter_map(|path| lookup.by_path.get(path).and_then(|(_, count)| *count)).fold((0, 0), |(added, removed), count| (added + count.added, removed + count.removed)))
}

/// The words over a section of files: its name and how many files it holds. Where the line over the list says that the list was cut
/// (`cut`), the files of a section are at least that many, and the count says so (b52).
fn group_words(label: &str, count: usize, cut: bool) -> String {
    format!("{label} \u{b7} {}", diff::at_least(count, cut))
}

/// What the button of a Changes view that could not ask git does to what is kept: it forgets that git failed, and that it was left
/// alone for a few seconds after it, so that the next look asks at once.
fn forget_the_failure(ship: &mut ship::Ship) {
    ship.failed_at = None;
    ship.stale = true;
}

/// A line of what went wrong or what is to be known, in a soft box: a tone of its own, the red's when it went wrong. No line round it.
pub(super) fn notice(theme: Theme, bad: bool) -> gpui_kit::Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(design::SM))
        .px(px(design::SM))
        .py(px(design::SM))
        .shaped(Form::Card)
        .bg(if bad { design::refused(&theme) } else { design::hover(&theme, Tone::Raised) })
        .text_size(px(11.5))
        .text_color(theme.text_dim)
}

/// The whole path of a changed file, as the tip of its row, only where the row shows less of it: the folders were cut from their middle, or a word stands
/// where they would be (a rename, a conflict, a file that changed since it was viewed). A row that shows all of its folders, and a file at the root of the
/// project, have nothing to add. It is the Files tree's rule for a name that it cut (`files_list::name_tip`, b322), and the same tip.
fn path_tip(path: &str, folders: &str, aside: &str) -> Option<String> {
    (!folders.is_empty() && aside != folders).then(|| path.trim_end_matches('/').to_string())
}

/// What a light of the chip is as a tone of the Branch view, which is how a dot is given its colour (`branch_dot`): the four lights are the four
/// tones (green is done, amber waits for something or has a conflict to settle, red fails, grey has nothing to say and keeps the faint ink it had).
fn light_tone(light: Light) -> crate::chat_ui::BranchTone {
    use crate::chat_ui::BranchTone;
    match light {
        Light::Green => BranchTone::Done,
        Light::Red => BranchTone::Danger,
        Light::Amber => BranchTone::Waiting,
        Light::Grey => BranchTone::Quiet,
    }
}

/// The dot in the chip of a pull request, painted in this one place for both ways that the chip is made (b116): the tone of the whole state of
/// the branch where the Branch view has a plan to read (`plan_tone`, `Plan::tone`), and the colour of what the pull request comes to
/// (`ship::light_of`) where it has none. Both are the one rule of `branch_view::pr_tone` since b206, so they never differ. Both go through `branch_dot`, which paints the chip over the field of a Thread too, so a dot takes the tokens for dots (`done`,
/// `waiting`, `danger`) and never the pair for words (`ok`, `warn`), and one state is one colour whichever way the window has. It is a part of
/// its own so that a test reads its colour back.
fn chip_dot(pr: &gitops::Pr, plan_tone: Option<crate::chat_ui::BranchTone>, theme: Theme) -> gpui_kit::Div {
    let tone = plan_tone.unwrap_or_else(|| light_tone(ship::light_of(pr)));
    widgets::dot(crate::chat_ui::branch_dot(tone, theme), 7.0)
}

/// The one quiet line of the popover, over the list of the checks, when the pull request conflicts with its base: the words that the Board's
/// card says it in (`ship::conflict_said`), in `warn`, the colour of a state said in words. No button comes with it: the way to have an agent
/// settle the conflict is the robot's menu (`Ask::Conflicts`).
fn conflict_line(pr: &gitops::Pr, theme: Theme) -> Option<gpui_kit::Div> {
    ship::conflicts_with_base(pr).then(|| {
        probe::named(
            div().flex_none().px(px(design::SM)).text_size(px(11.5)).text_color(theme.warn).child(SharedString::from(ship::conflict_said(pr))),
            || "ship-ci-conflict".to_string(),
        )
    })
}

fn check_colour(state: CheckState, theme: Theme) -> gpui_kit::Hsla {
    match state {
        CheckState::Passed => theme.ok,
        CheckState::Failed => theme.danger,
        CheckState::Pending => theme.warn,
        CheckState::Skipped | CheckState::Cancelled | CheckState::Unknown => theme.text_faint,
    }
}

/// What the button of a failed check says, and the title and the line of its tip: the one name of the act while the log is not yet
/// being read, and then the word for the reading. Nothing is sent: the end of the log and the link land on the prompt of an agent.
fn check_door_words(reading: bool) -> (&'static str, &'static str, &'static str) {
    (
        if reading { tr!("Reading\u{2026}") } else { tr!(ADD_TO_PROMPT) },
        tr!("Add the failure to an agent\u{2019}s prompt"),
        tr!("The end of its log, and the link"),
    )
}

/// The slice of rows (`first..last`) in a group of `count` rows (each `row_h` high) that intersects `[rel_top, rel_bottom]`.
pub(super) fn visible_group_rows(rel_top: f32, rel_bottom: f32, row_h: f32, count: usize) -> (usize, usize) {
    if count == 0 || row_h <= 0.0 || rel_bottom <= 0.0 {
        return (0, 0);
    }
    let factor = crate::scale::factor();
    let rel_top = rel_top.min(rel_top / factor);
    let rel_bottom = rel_bottom.max(rel_bottom / factor);
    let total_h = count as f32 * row_h;
    if rel_top >= total_h {
        return (count, count);
    }
    let first = ((rel_top.max(0.0) / row_h).floor() as usize).min(count);
    let last = ((rel_bottom.max(0.0) / row_h).ceil() as usize).clamp(first, count);
    (first, last)
}

/// How high the panel (the whole card, its head too) must be for the list of changes and the box of the commit to stand as two parts, the box at the foot. The box is 72 points
/// and its facts and the lines of the recent commits come with it: in a panel under this the list has a few points left, and the header of the list, with the Ask and Fold buttons,
/// lies under the box with nothing to scroll (the layout hunt's R02). Under it the header, the list and the box scroll as ONE column, the box the last of it; above it nothing is
/// changed. 340 leaves the list a viewport of its header, its scope switch and about three rows with the box at the foot.
pub(super) const ONE_COLUMN_UNDER: f32 = 340.0;

/// Whether the panel of this height scrolls as one column (`ONE_COLUMN_UNDER`).
pub(super) fn one_column(height: f32) -> bool {
    height < ONE_COLUMN_UNDER
}

/// The change that a row of the list is looked at as, when the tree of the project has none for it: the group of the row says whether git knows the file, and where a
/// file that was renamed was from goes along (`Change::from`), so that the head of what is looked at says "old to new".
fn change_of_row(entry: &Row) -> crate::disk::Change {
    let renamed = entry.kind() == Some(Kind::Renamed);
    crate::disk::Change {
        path: entry.file.path.clone(),
        mark: match (renamed, entry.group == Group::Untracked) {
            (true, _) => files::Mark::Renamed,
            (false, true) => files::Mark::Untracked,
            (false, false) => files::Mark::Modified,
        },
        from: entry.file.from.clone().filter(|_| renamed),
    }
}

impl Workspace {
    // ---- the view ---------------------------------------------------------------------

    /// The button of a Changes view that could not ask git: git is asked again now, and not when the few seconds are up.
    fn ship_again(&mut self, cx: &mut Context<Self>) {
        forget_the_failure(&mut self.files.card.ship);
        self.card_follow(cx);
        cx.notify();
    }

    /// What the Changes view shows: the files in groups, and at the foot the box for the message and the row of the push. A panel that is `height` high and under
    /// `ONE_COLUMN_UNDER` has the box at the end of the list's own scrolling, not at its foot.
    pub(in crate::workspace) fn card_changes(&self, width: f32, height: f32, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(tree) = self.files.tree.as_ref() else {
            return state_block(Phase::Empty, Room::Panel, tr!("Open a folder to see what has changed"), &theme)
                .icon(assets::FOLDER)
                .action("changes-go-to-project", tr!(GO_TO_PROJECT), cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                .named("state-changes-nofolder")
                .into_any_element();
        };
        let ship = &self.files.card.ship;
        let again = |cx: &mut Context<Self>| Way::retry("changes-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.ship_again(cx)));
        match &ship.trouble {
            Some(gitops::Error::NotARepo) => return self.changes_without_repository(tree, theme, cx),
            Some(gitops::Error::NoGit) => {
                let (title, line) = no_git_words(self.machine.as_deref());
                return StateBlock::failed(Room::Panel, title, Why::plain(line), again(cx), &theme).named("state-changes-nogit").into_any_element();
            }
            // A repository that git cannot use is not a folder with no repository (no button starts one over it), and the files that a broken index lists are no list of what changed:
            // the panel says one sentence and stops, with what git said under it, and keeps no list of an older reading beside it.
            Some(gitops::Error::Damaged { part, said }) => {
                let title = match part {
                    gitops::Damage::Repository => tr!("This folder's git repository is damaged"),
                    gitops::Damage::Index => tr!("The index of this git repository is damaged"),
                };
                let why = Why::said(said, SharedString::from(self.config.font.family.clone()));
                return StateBlock::failed(Room::Panel, title, why, again(cx), &theme).named("state-changes-damaged").into_any_element();
            }
            _ => {}
        }
        let low = one_column(height);
        let end = (low && ship.read.is_some()).then(|| self.ship_foot(window, cx, true));
        let list = match &ship.read {
            Some(_) => self.ship_list(width, end, window, cx),
            // What git said was nothing, or git has not been asked yet: not what git could not say (`changes_failed`), which is told as not known.
            None if tree.changes().is_empty() && ship.trouble.is_none() && !tree.changes_failed() => self.changes_nothing(tree, theme, cx),
            // What git said is the line under the sentence, in the font of the terminal.
            None => match &ship.trouble {
                Some(error) => {
                    // That git could not be started is not something that it said: the sentence is plain.
                    let why = match error {
                        gitops::Error::NotStarted { .. } => Why::plain(error.to_string()),
                        _ => Why::said(&error.to_string(), SharedString::from(self.config.font.family.clone())),
                    };
                    StateBlock::failed(Room::Panel, tr!("The changes did not load"), why, again(cx), &theme)
                        .named("state-changes-failed")
                        .into_any_element()
                }
                None => state_block(Phase::Loading, Room::Panel, tr!("Reading what has changed\u{2026}"), &theme).named("state-changes-reading").into_any_element(),
            },
        };
        // The box that narrows a long list is made after the list, which says what it drew; it stands over it and not in it, where the list's own keys do not take its letters.
        let filter_bar = ship.read.is_some().then(|| self.changes_filter_bar(window, cx)).flatten();
        let mut body = div().flex_1().min_h_0().flex().flex_col().children(filter_bar).child(list);
        if ship.read.is_some() && !low {
            body = body.child(self.ship_foot(window, cx, false));
        }
        // What asks for Escape (a Discard, the force push, the menu) has the keyboard; the chip's own popover tracks it for itself.
        if let Some(focus) = ship.focus.as_ref().filter(|_| ship.asking() && !ship.chip) {
            body = body.track_focus(focus).on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_key(event, window, cx)));
        }
        body.into_any_element()
    }

    /// The words of the line over the list of changes, and whether they say that the list is cut: what the scope that is picked lists.
    /// `listed` is the rows of a scope that is not the uncommitted changes; for those it is what git said, and where its answer was cut
    /// to the most that are kept the line says how many of how many (the other two scopes are made from rows that are kept as they
    /// are, and say their own count).
    pub(in crate::workspace) fn changes_head_now(&self, listed: usize) -> (String, bool) {
        let (shown, cut) = match (self.files.card.changes_scope, self.files.card.ship.read.as_ref()) {
            (ReviewScope::Uncommitted, Some(read)) => (read.status.files.len(), read.status.more),
            (ReviewScope::Uncommitted, None) => (self.files.tree.as_ref().map_or(0, |tree| tree.changed()), 0),
            _ => (listed, 0),
        };
        (changes_count_words(shown, cut), cut > 0)
    }

    /// The files, in the groups of `ship::rows`, under a line that says what they come to. `end` is what stands after the last of them inside the list's own scrolling: the box of the
    /// commit, in a panel that is too low for it to stand at the foot (`one_column`).
    fn ship_list(&self, width: f32, end: Option<gpui_kit::AnyElement>, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let Some(tree) = self.files.tree.as_ref() else { return div().into_any_element() };
        let review_scope = self.files.card.changes_scope;
        let rows: Vec<Row> = match review_scope {
            ReviewScope::Uncommitted => ship.rows(),
            ReviewScope::StagedOnly => ship.rows().into_iter().filter(|row| row.group == Group::Staged).collect(),
            ReviewScope::BranchVsBase => ship.branch_rows(),
        };
        // The files that are viewed (`card::viewed`): how many of the rows are, and the change of each that has a tick is read where it is stale.
        self.viewed_tally(&rows, review_scope);
        self.viewed_follow(&rows, review_scope, cx);
        let changes = tree.changes();
        let counts = self.counted_now();
        {
            let mut guard = self.files.card.changes_lookup.borrow_mut();
            if !guard.as_ref().is_some_and(|lookup| lookup.matches(changes, counts)) {
                *guard = Some(ChangesLookup::build(changes, counts, &self.files.card.changes_count_lookups));
            }
        }
        let total = self.files.card.changes_lookup.borrow().as_ref().and_then(|lookup| lines_over_list(review_scope, rows.iter().map(|row| row.file.path.as_str()), lookup));
        let (head_words, head_cut) = self.changes_head_now(rows.len());
        // Once a file is viewed the line says how many (`card::viewed`): beside the count of files where it has the room, in its place where not.
        let counts_letters = total.map_or(0, |(added, removed)| {
            let (added, removed) = (diff::thousands(added).chars().count(), diff::thousands(removed).chars().count());
            2 + added + removed
        });
        let head_made = self.viewed_head(head_words, head_cut, counts_letters, width);
        // The line over the list and the counts in it tell of every file the agent changed; the rows under them are what the box and the funnel over the list let through.
        let (rows, hidden) = self.changes_filtered(rows, review_scope);
        self.changes_filter_drawn(0, 0);
        let list_focus = self.card_stop_handle("changes-list", cx);
        let list_focused = list_focus.is_focused(window);
        let folded = self.files.card.changes_folded;
        let scope_choice = |id: &'static str, label: &'static str, target: ReviewScope, cx: &mut Context<Self>| {
            self.card_stop(
                id,
                probe::named(
                    controls::segment(id, label, review_scope == target, theme).px(px(design::SM)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.files.card.changes_scope = target;
                            if target == ReviewScope::BranchVsBase {
                                this.files.card.ship.stale = true;
                            }
                            cx.notify();
                        },
                    )),
                    move || id.to_string(),
                ),
                Form::Chip.corner(),
                window,
                cx,
                move |this, _, cx| {
                    this.files.card.changes_scope = target;
                    if target == ReviewScope::BranchVsBase {
                        this.files.card.ship.stale = true;
                    }
                    cx.notify();
                },
            )
        };
        let scope_bar = div()
            .flex_none()
            .pt(px(design::XS))
            .flex()
            .items_center()
            // Three plain words, the one that is chosen lit, with no track under them.
            .child(probe::named(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(scope_choice("changes-scope-uncommitted", tr!("Uncommitted"), ReviewScope::Uncommitted, cx))
                    .child(scope_choice("changes-scope-branch", tr!("Branch"), ReviewScope::BranchVsBase, cx))
                    .child(scope_choice("changes-scope-staged", tr!("Staged"), ReviewScope::StagedOnly, cx)),
                || "changes-scope".to_string(),
            ));
        // Nothing is listed and the filter left nothing out: there is no count to say and nothing to fold, and the words under the head say `No changes`. The robot's menu is the one thing
        // of the head that does not depend on a file, so it keeps its place where it has an ask, and with none the head is not drawn at all.
        let bare = rows.is_empty() && hidden == 0;
        let ask = self.ask_agent_button(cx);
        let head_has_nothing = bare && ask.is_none();
        let head = div()
            .flex_none()
            .h(px(GROUP))
            .pt(px(design::SM))
            .pl(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::SM))
            // A cut list's words are the longest the line has: where the panel is narrow they give way to the counts and the buttons.
            .when(!bare, |head| {
                let words = div()
                    .flex_none()
                    .when(head_made.cut, |words| words.flex_shrink(1.0).min_w_0().truncate())
                    .text_size(px(12.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .child(SharedString::from(head_made.words));
                let words = if head_made.in_words { probe::named(words, || "changes-viewed-count".to_string()).into_any_element() } else { words.into_any_element() };
                head.child(words).children(total.and_then(|(added, removed)| counts_text(Some(&diff::Count { added, removed, binary: false }), theme)))
            })
            .child(div().flex_1())
            .children(self.changes_filter_note(hidden, window, cx))
            .children(head_made.aside.map(|count| self.viewed_count_element(count)))
            // What can be asked of the agent is asked from the line of facts: one menu, of the asks that fit (the review of what is
            // listed is the first of them, when something is listed).
            .children(ask)
            .when(!bare, |head| head.child(self.card_stop(
                "changes-fold",
                probe::named(
                    controls::icon_button("changes-fold", if folded { assets::CHEVRONS_DOWN } else { assets::CHEVRONS_UP }, theme)
                        .tooltip(widgets::tip_for_icon(if folded { tr!("Expand all") } else { tr!("Collapse all") }, None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.files.card.changes_folded = !this.files.card.changes_folded;
                            cx.notify();
                        })),
                    || "changes-fold".to_string(),
                ),
                Form::Chip.corner(),
                window,
                cx,
                |this, _, cx| {
                    this.files.card.changes_folded = !this.files.card.changes_folded;
                    cx.notify();
                },
            )));
        let picked = self.files.card.peek.as_ref().map(|peek| (peek.path.as_str(), peek.scope));
        // The Branch scope begins with where the branch stands (`branch_block`); it has one height, which the rows under it are placed by.
        let (branch_block, branch_h) = match (review_scope == ReviewScope::BranchVsBase).then(|| self.branch_panel_block(tree.root(), cx)).flatten() {
            Some((block, height)) => (Some(block), height),
            None => (None, 0.0),
        };
        // A commit that was opened stands in place of the view (`branch_panel_block`), and nothing is under its page: not the line, not the list.
        let commit_open = branch_block.is_some() && review_scope == ReviewScope::BranchVsBase && self.branch_commit_shown(tree.root());
        // The Branch scope under its view is that view and ONE line (`branch_line_of`), and not the list of the files again.
        let branch_line = if commit_open { None } else { self.branch_line_of().map(|words| self.branch_line_block(words, cx)) };
        let mut list = div()
            .id("card-changes-list")
            .key_context(controls::stop_context("changes-list"))
            .track_focus(&list_focus)
            .tab_stop(true)
            .on_key_down(cx.listener(Self::changes_list_key))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.files.card.scroll_changes)
            .px(px(6.0))
            .pb(px(8.0))
            .flex()
            .flex_col()
            // A click on the list beside what answers it is "no" to what was asked a second time.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.ship_cancel(window, cx)))
            .child(scope_bar)
            .children(branch_block);
        let one_line = branch_line.is_some();
        list = match branch_line {
            Some(line) => list.child(line),
            None if commit_open => list,
            None if head_has_nothing => list,
            None => list.child(head),
        };
        // A Task's folder says under that line how much room its Worktree takes (`tasks/clear_build.rs`); none for a folder that is not a Task's.
        if one_line && let Some(words) = self.build_card_line(tree.root()) {
            list = list.child(self.build_card_row(words));
        }
        let has_banner = if let Some(banner) = self.review_banner(cx) {
            list = list.child(banner);
            true
        } else {
            false
        };
        if one_line || commit_open {
            self.files.card.changes_rows_drawn.set(0);
            return widgets::scrolling(list.children(end), &self.files.card.scroll_changes).into_any_element();
        }
        // The turns of the Thread in front: the picker, and under an older turn that was picked its files in place of the groups of git.
        let turns = if review_scope == ReviewScope::Uncommitted {
            let begins = design::XS + controls::ICON_BUTTON + branch_h + if head_has_nothing { 0.0 } else { GROUP } + if has_banner { 36.0 } else { 0.0 };
            self.turn_list(begins, width, window, cx)
        } else {
            None
        };
        let turns_h = turns.as_ref().map_or(0.0, |turns| turns.height);
        if let Some(turns) = turns {
            list = list.children(turns.parts);
            if turns.past {
                self.files.card.changes_rows_drawn.set(turns.built);
                return widgets::scrolling(list.children(end), &self.files.card.scroll_changes).into_any_element();
            }
        }
        self.changes_filter_drawn(hidden, rows.len() + hidden);
        if rows.is_empty() {
            self.files.card.changes_rows_drawn.set(0);
            // Files that the filter left out are not "no changes": the box over the list is still there to take its words back.
            let nothing = if hidden > 0 {
                quiet(assets::FILTER, tr!("No file matches the filter"), theme).named("state-changes-filtered").into_any_element()
            } else {
                self.changes_nothing(tree, theme, cx)
            };
            list = list.child(nothing);
            return widgets::scrolling(list.children(end), &self.files.card.scroll_changes).into_any_element();
        }
        let review = self.files.card.review.as_ref().filter(|review| review.root == tree.root());
        let mut notes_by_path: HashMap<&str, usize> = HashMap::new();
        if let Some(review) = review {
            for comment in &review.comments {
                *notes_by_path.entry(comment.path.as_str()).or_insert(0) += 1;
            }
        }
        // Once anything is in the next commit the boxes are shown on every row, so that what is in and what is out can be seen.
        let ticking = ship.staged() > 0;
        let row_h = calm::change_row_height();
        let scroll_top = (-f32::from(self.files.card.scroll_changes.offset().y)).max(0.0);
        let bound_h = f32::from(self.files.card.scroll_changes.bounds().size.height);
        let viewport_h = if bound_h > 0.0 {
            bound_h
        } else {
            f32::from(window.viewport_size().height).max(400.0)
        };
        let overscan = 2.0 * row_h;
        let vis_top = (scroll_top - overscan).max(0.0);
        let vis_bottom = scroll_top + viewport_h + overscan;
        let mut cursor_y = design::XS + controls::ICON_BUTTON + branch_h + GROUP + if has_banner { 36.0 } else { 0.0 } + turns_h;
        let mut listed_total = 0usize;
        let mut built_rows = 0usize;
        // The files that the last turn of a Thread changed come out of the groups that are not staged and are the first section after
        // what is in conflict. Against the branch and among the staged only, there is no such turn.
        let turn = if review_scope == ReviewScope::Uncommitted { self.turn_paths(tree.root()) } else { &[] };
        let sections = turn_group::sections(&rows, turn);
        let turn_shown = sections.iter().any(|(section, _)| *section == Section::Turn);
        // The one `Stage all` is on the first section that has files to stage: the turn's, else the changed ones, else the new ones.
        let stage_all_on = sections
            .iter()
            .map(|(section, _)| *section)
            .find(|section| matches!(section, Section::Turn | Section::Group(Group::Changes | Group::Untracked)));
        if !folded {
            for (section, places) in &sections {
                let here: Vec<(usize, &Row)> = places.iter().map(|&place| (place, &rows[place])).collect();
                list = list.child(self.ship_group_head(*section, here.len(), (turn_shown, stage_all_on == Some(*section)), head_cut, cx));
                cursor_y += GROUP;
                // A group folded to its head lists none of its files, and what it holds is not counted against the most that is listed (`ship_visual_rows` leaves it out as well).
                if self.files.card.groups_folded.contains(section) {
                    continue;
                }
                let remaining = MOST_LISTED.saturating_sub(listed_total);
                let shown = &here[..here.len().min(remaining)];
                let group_base = listed_total;
                listed_total += shown.len();
                if !shown.is_empty() {
                    let (first, last) = visible_group_rows(vis_top - cursor_y, vis_bottom - cursor_y, row_h, shown.len());
                    if first > 0 {
                        list = list.child(div().h(px(first as f32 * row_h)).flex_none());
                    }
                    for (local, &(ix, row)) in shown[first..last].iter().enumerate() {
                        built_rows += 1;
                        let vis_ix = group_base + first + local;
                        let row_focused = list_focused && self.files.card.change_pick == vis_ix;
                        let (change, count) = {
                            let guard = self.files.card.changes_lookup.borrow();
                            let found = guard.as_ref().and_then(|lookup| lookup.by_path.get(&row.file.path));
                            (found.map(|(change, _)| change.clone()), found.and_then(|(_, count)| *count))
                        };
                        let notes = notes_by_path.get(row.file.path.as_str()).copied().unwrap_or(0);
                        let scope = if review_scope == ReviewScope::BranchVsBase && row.group != Group::Untracked {
                            Some(gitops::Scope::BranchBase)
                        } else {
                            ship::scope_of(row.group)
                        };
                        list = list.child(self.ship_row(
                            ix,
                            row,
                            change.as_ref(),
                            (count.as_ref(), notes),
                            (picked == Some((row.file.path.as_str(), scope)), row_focused, width, ticking),
                            cx,
                        ));
                    }
                    if last < shown.len() {
                        list = list.child(div().h(px((shown.len() - last) as f32 * row_h)).flex_none());
                    }
                    cursor_y += shown.len() as f32 * row_h;
                }
            }
            if rows.len() > MOST_LISTED {
                list = list.child(said(tr_f!("and {more} more: the list is cut here", more = diff::thousands(rows.len() - MOST_LISTED)), theme));
            }
        }
        self.files.card.changes_rows_drawn.set(built_rows);
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::List) {
            list = list.child(div().px(px(4.0)).py(px(4.0)).child(self.ship_problem(problem, cx)));
        }
        widgets::scrolling(list.children(end), &self.files.card.scroll_changes).into_any_element()
    }

    /// The words over a section of files, how many there are, and the button that does something to all of them. `turn_shown` says that
    /// the last turn of a Thread has a section, which makes what is left of the changed files `Other changes`; `stage_all` that the
    /// section has the one `Stage all`, which puts everything that is not in conflict in the next commit, wherever it stands. `cut` is that
    /// the list was cut (the line over it says so), so that the count of a section is a least.
    fn ship_group_head(&self, section: Section, count: usize, (turn_shown, stage_all): (bool, bool), cut: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let busy = ship.busy.is_some();
        let label = match section {
            Section::Turn => tr!("Changed in the last turn"),
            Section::Group(Group::Changes) if turn_shown => tr!("Other changes"),
            Section::Group(group) => group.label(),
        };
        let folded = self.files.card.groups_folded.contains(&section);
        let conflicts = section == Section::Group(Group::Conflicts);
        let staged = section == Section::Group(Group::Staged);
        // While the box or the funnel leave files out, the buttons act on the files that are listed and say so.
        let listed = self.changes_filter_cuts();
        let button = if staged {
            let help = if listed { tr!("Take the files that are listed out of the next commit") } else { tr!("Take everything out of the next commit") };
            Some(("ship-unstage-all", tr!("Unstage all"), help))
        } else if stage_all {
            let help = if listed { tr!("Put the files that are listed, but not those in conflict, in the next commit") } else { tr!("Put everything that is not in conflict in the next commit") };
            Some(("ship-stage-all", tr!("Stage all"), help))
        } else {
            None
        };
        // The head is a row as every row is, as tall as one (`GROUP_HEAD`): a faint arrow that says whether the files of the group are listed, the small grey label with its count, and the group's one button at the
        // end; a step of space over it sets the group apart (no line does, `GROUP_GAP`). A press on it folds the group into it, and the others are as they were.
        let name = format!("ship-group-{}", crate::probe::slug(label, || "group".to_string()));
        let head = div()
            .id(SharedString::from(name.clone()))
            .flex_none()
            .h(px(GROUP_HEAD))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .shaped(Form::of_height(GROUP_HEAD))
            .cursor_pointer()
            .lit_shaped(&theme, Lit::Row)
            .text_size(px(11.0))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(if conflicts { theme.danger } else { theme.text_faint })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_fold_group(section, cx)))
            .child(glyph(if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_faint))
            .child(SharedString::from(group_words(label, count, cut)));
        // The pill is drawn 22 high and found in 24 (`controls::hit_tall`): the handlers and the name are of the box, the pill is its face. A press on it is its own and does not fold the group.
        let head = match button {
            Some((id, label, help)) => head.child(div().flex_1()).child(probe::named(
                controls::hit_tall(id, 22.0)
                    .tooltip(widgets::tip(help, None, None, theme))
                    .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                    .when(!busy, |button| {
                        button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if staged {
                                this.changes_unstage_listed(window, cx);
                            } else {
                                this.changes_stage_listed(window, cx);
                            }
                        }))
                    })
                    .child(foot_button((id, 0usize), label, false, !busy, theme)),
                move || id.to_string(),
            )),
            None => head,
        };
        div().flex_none().pt(px(GROUP_GAP)).child(probe::named(head, move || name)).into_any_element()
    }

    /// The head of a group folds its files into itself, or lists them again; the other groups are as they were.
    fn ship_fold_group(&mut self, section: Section, cx: &mut Context<Self>) {
        let folded = &mut self.files.card.groups_folded;
        match folded.iter().position(|one| *one == section) {
            Some(at) => {
                folded.remove(at);
            }
            None => folded.push(section),
        }
        cx.notify();
    }

    /// One file of the list: how it differs (a quiet coloured letter), its name, and what it came to. The click on the row looks at
    /// what changed in it. The box that stages it or takes it out is there while the row is pointed at, and on every row once
    /// anything is staged; Discard is in the slot of the counts, while the row is pointed at, and asks once more.
    fn ship_row(
        &self,
        ix: usize,
        entry: &Row,
        change: Option<&crate::disk::Change>,
        (count, notes): (Option<&diff::Count>, usize),
        (picked, row_focused, width, ticking): (bool, bool, f32, bool),
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let kind = entry.kind();
        let tint = match (entry.group, kind) {
            (Group::Conflicts, _) => theme.danger,
            (_, Some(Kind::Deleted)) => theme.diff_del(),
            (Group::Untracked, _) | (_, Some(Kind::Added)) => theme.diff_add(),
            (_, Some(Kind::Renamed | Kind::Copied)) => theme.text_dim,
            _ => theme.warn,
        };
        // Git names a file from the top of the working tree; the row says it from the project's folder, which is where a person looks for it (b4014). The name that actions and the viewer take stays git's.
        let prefix = ship.read.as_ref().map_or("", |read| ship.prefix_for(&read.root));
        let (folders, name) = ship::shown_name(prefix, &entry.file.path);
        // A rename, a delete and a conflict are said in words where the folders would be.
        let told = matches!(entry.group, Group::Conflicts) || matches!(kind, Some(Kind::Renamed | Kind::Copied | Kind::Deleted | Kind::TypeChanged));
        // In `Colour` (`file_icons`, build148) the row has the glyph of its file before the name, as the Files tree has it, 16 points and the row's own gap;
        // in `Calm` it has none, and nothing about the row is as it was not. The room the glyph takes is taken off what the folders have.
        let file_icon = (self.config.file_icons == crate::config::FileIcons::Colour).then(|| {
            let (path, dir) = (&entry.file.path, entry.file.path.ends_with('/'));
            let ink = crate::files_list::icon_ink(self.config.file_icons, path, dir, &theme);
            crate::workspace::glyph(crate::files_list::icon_of(path, dir, false), controls::ICON, ink)
        });
        let icon_room = if file_icon.is_some() { controls::ICON + design::SM } else { 0.0 };
        // The counts are the numbers only (`counts_text`), which is 44 points where the numbers and five little cells were 96.
        let spent = 150.0 + icon_room + viewed::SLOT + name.chars().count() as f32 * 6.6 + if notes > 0 { 22.0 } else { 0.0 } + if count.is_some() { 44.0 } else { 0.0 };
        let room = ((width - spent) / 5.6).max(8.0) as usize;
        // A word that does not fit is left out and not drawn cut in the middle (`both... it`): the red letter and the red heading say that a
        // file is in conflict, and the tooltip of the letter says the word whole. Folders are cut from the middle as they always were.
        let aside = if told {
            let said = entry.word();
            if said.chars().count() > room { String::new() } else { said }
        } else {
            middle(&folders, room)
        };
        let mark = match (entry.group, change) {
            (Group::Staged, _) | (_, None) => entry.letter().to_string(),
            (_, Some(change)) => change.mark.letter().to_string(),
        };
        let group_name = SharedString::from(format!("ship-row-{ix}"));
        let armed = ship.discarding.asked() == Some(&entry.key());
        let staged = entry.group == Group::Staged;
        let locked = !entry.tickable();
        let busy = ship.busy.is_some();
        let clicked = match change {
            Some(change) => change.clone(),
            None => change_of_row(entry),
        };
        let scope = if self.files.card.changes_scope == ReviewScope::BranchVsBase && entry.group != Group::Untracked {
            Some(gitops::Scope::BranchBase)
        } else {
            ship::scope_of(entry.group)
        };
        // Whether the file is viewed (`card::viewed`): such a row is quiet, and one that changed since says so where its folders would be.
        let face = self.viewed_face(&entry.file.path, scope);
        let quiet = face.quiet();
        // A file that changed since it was viewed says so where its folders would be, in the longest words that fit what the row has left
        // (`viewed::changed_words`: the whole sentence from a panel of about 400 points, the short ones below it); a row with no room for even the
        // one word keeps its folders.
        let said_changed = if face == viewed::Face::Changed && !told {
            viewed::changed_words(viewed::words_room(width, name.chars().count(), count.is_some(), notes > 0))
        } else {
            None
        };
        let aside = said_changed.map_or(aside, str::to_string);
        let said_changed = said_changed.is_some();
        let viewed_box = self.viewed_tick(ix, face, (&clicked.path, scope, clicked.mark), group_name.clone(), cx);
        let tick = entry.clone();
        let (discard, discard_again) = (entry.clone(), entry.clone());
        let line = calm::list_row(("change", ix), calm::change_row_height(), theme).gap(px(design::SM)).group(group_name.clone());
        let line = if picked || row_focused { picked_row(line, theme) } else { line };
        let line = line.when(row_focused, |line| line.shadow(controls::focus_ring(&theme)));
        // The box keeps its room when it is not shown, so that the names do not move when it comes.
        let tick_box = probe::named(
            {
                let boxed = tick_box(("ship-stage", ix), staged, locked, theme)
                    .tooltip(widgets::tip(
                        match (entry.group, locked) {
                            (_, true) => tr!("In conflict: settle the file first"),
                            (Group::Staged, _) => tr!("Staged: take it out of the next commit"),
                            _ => tr!("Put it in the next commit"),
                        },
                        None,
                        None,
                        theme,
                    ))
                    .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                    .when(!locked && !busy, |tick_box| {
                        tick_box.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.ship_tick(&tick, window, cx);
                        }))
                    });
                if ticking || locked { boxed } else { calm::when_pointed(boxed, group_name.clone()) }
            },
            move || format!("ship-stage-{ix}"),
        );
        // At the end: the counts, which give their place to Discard while the row is pointed at; once Discard is asked it stays,
        // as the word that asks again.
        let counts = counts_text(count, theme).map(|counts| {
            if quiet { div().opacity(viewed::QUIET).child(counts).into_any_element() } else { counts.into_any_element() }
        });
        let menu_open = self.files_menu.is_some();
        // The whole path, for a row that shows less of it, and not while a menu is open (a tip over a menu is in the way).
        let whole_path = path_tip(&ship::from_project(prefix, &entry.file.path), &folders, &aside).filter(|_| !menu_open);
        let discarding = if armed {
            let button = div()
                .id(("ship-discard", ix))
                .h(px(controls::HIT))
                .px(px(design::SM))
                .flex_none()
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .cursor_pointer()
                .bg(theme.danger)
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(gpui_kit::white())
                .when(!menu_open, |el| el.tooltip(widgets::tip(tr!("Click again to discard it for good"), Some(tr!("Esc, or a click elsewhere, keeps it")), None, theme)))
                .child(tr!("Discard?"));
            Some(button.on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation()).when(!busy, |button| {
                button.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.ship_discard(&discard_again, event.click_count() > 1, window, cx);
                }))
            }))
        } else {
            None
        };
        let trailing = match (discarding, entry.discardable()) {
            (Some(asked), _) => Some(probe::named(asked, move || format!("ship-discard-{ix}")).into_any_element()),
            (None, true) => {
                let button = probe::named(
                    controls::icon_button(("ship-discard", ix), assets::UNDO, theme)
                        .lifted()
                        .when(!menu_open, |btn| btn.tooltip(widgets::tip(tr!("Discard this change"), Some(tr!("It cannot be undone: it asks once more")), None, theme)))
                        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                        .when(!busy, |button| {
                            button.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.ship_discard(&discard, event.click_count() > 1, window, cx);
                            }))
                        }),
                    move || format!("ship-discard-{ix}"),
                );
                Some(calm::slot(counts.unwrap_or_else(|| div().into_any_element()), vec![button.into_any_element()], group_name.clone()).into_any_element())
            }
            (None, false) => counts,
        };
        probe::named(
            line.child(viewed_box)
                .child(tick_box)
                .child(
                    div()
                        .id(("ship-letter", ix))
                        .w(px(12.0))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(tint)
                        .when(!menu_open, |el| el.tooltip(widgets::tip_of(entry.word(), None, theme)))
                        .when(quiet, |letter| letter.opacity(viewed::QUIET))
                        .child(mark),
                )
                .when_some(file_icon, |line, icon| {
                    let boxed = div().size(px(controls::ICON)).flex_none().when(quiet, |boxed| boxed.opacity(viewed::QUIET)).child(icon);
                    line.child(probe::named(boxed, move || format!("change-icon-{ix}")))
                })
                .child(
                    div()
                        .id(("change-path", ix))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_baseline()
                        .gap(px(design::XS))
                        .when_some(whole_path, |line, whole| line.tooltip(widgets::tip_of(whole, None, theme)))
                        .child(probe::named(
                            div()
                                .flex_none()
                                .max_w_full()
                                .truncate()
                                .text_size(px(13.0))
                                .text_color(if quiet { theme.text_dim } else { theme.text })
                                .when(kind == Some(Kind::Deleted), |name_| name_.line_through())
                                .child(SharedString::from(name)),
                            // Named for the window test that holds the name whole where the glyph of `Colour` comes before it (`file_icons_window_tests.rs`).
                            move || format!("change-name-{ix}"),
                        ))
                        .when(!aside.is_empty(), |line| {
                            let said = div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(if entry.group == Group::Conflicts { theme.danger } else { theme.text_faint })
                                .child(SharedString::from(aside.clone()));
                            // What a file that changed since it was viewed says is named for a script, with its words (`viewed::said_name`).
                            if said_changed { line.child(probe::named(said, move || viewed::said_name(ix, &aside))) } else { line.child(said) }
                        })
                        // The room that a file that changed since it was viewed has for its words, for the window test that pins what the row says to it.
                        .when(face == viewed::Face::Changed, move |room| probe::named(room, move || viewed::room_name(ix))),
                )
                .when(notes > 0, |line| {
                    line.child(
                        div()
                            .flex_none()
                            .min_w(px(16.0))
                            .h(px(16.0))
                            .px(px(design::XS))
                            .flex()
                            .items_center()
                            .justify_center()
                            .shaped(Form::Chip)
                            .bg(design::selected(&theme, Tone::Raised))
                            .text_size(px(10.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.text_dim)
                            .child(notes.to_string()),
                    )
                })
                .children(trailing)
                .on_mouse_down(MouseButton::Right, {
                    let path = clicked.path.clone();
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        if let Some(root) = this.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) {
                            // The path is the name that git gives, from the top of the working tree, which is not the project's folder when that is a folder inside the tree (b4014).
                            this.open_files_menu(gitops::top_asked(&root).join(&path), false, event.position, window, cx);
                        }
                    })
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.viewed_opened(&clicked.path, scope, cx);
                    this.card_peek(clicked.clone(), scope, window, cx);
                })),
            move || format!("change-{ix}"),
        )
        .into_any_element()
    }

    // ---- the foot ---------------------------------------------------------------------------

    /// The foot of the panel: the box for the message with the one thing to do with it, and one line of what is true of the branch. No
    /// line sets it apart from the list: the list ends and a step of space comes before it.
    ///
    /// `in_list` is the box at the end of the list's scrolling (a low panel, `one_column`): the list has six points at each side and eight under it already, so the box keeps
    /// what it had less those, and a press in it is not a press on the list, which would cancel a question that is being asked (`ship_cancel`) and take the keyboard from the box.
    fn ship_foot(&self, window: &Window, cx: &mut Context<Self>, in_list: bool) -> gpui_kit::AnyElement {
        let (side, under) = if in_list { (design::SM - 6.0, design::SM - 8.0) } else { (design::SM, design::SM) };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(design::SM))
            .px(px(side))
            .pt(px(design::SM))
            .pb(px(under))
            .when(in_list, |foot| foot.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()))
            .child(self.ship_commit_box(window, cx))
            .child(self.ship_facts(cx))
            .child(self.ship_recent(cx))
            // The stashes, when there are some (`ship_depth`): nothing is drawn, and no gap made, while there is nothing to say.
            .children(self.ship_depth_view(cx))
            .into_any_element()
    }

    /// The last few commits of the branch, and Undo on the one at the tip when it is not pushed yet (`Ship::undo_offered`). It is there
    /// when the menu behind the three dots has opened it, and not before.
    fn ship_recent(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        if !ship.recent_open {
            return div().into_any_element();
        }
        let mut column = div().flex_none().flex().flex_col().child(popover_kit::caption(tr!("Recent commits"), theme));
        let mono = SharedString::from(self.config.font.family.clone());
        match ship.recent.as_ref().map(|recent| &recent.commits) {
            None => column = column.child(said(tr!("Reading\u{2026}"), theme)),
            Some(Err(error)) => column = column.child(said(tr_f!("Commits did not load: {why}", why = ship::explain(error).0), theme)),
            Some(Ok(commits)) if commits.is_empty() => column = column.child(said(tr!("No commit yet"), theme)),
            Some(Ok(commits)) => {
                let undo = ship.undo_offered();
                let idle = ship.busy.is_none();
                for (ix, commit) in commits.iter().enumerate().take(ship::RECENT) {
                    // The copy button at the end of the row is clear until the row is pointed at, as the buttons of the other rows are (`calm::when_pointed`).
                    let group = SharedString::from(format!("ship-recent-row-{ix}"));
                    let mut line = div()
                        .id(("ship-recent", ix))
                        .group(group.clone())
                        .flex_none()
                        .h(px(26.0))
                        .px(px(design::SM))
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .shaped(Form::Chip)
                        .tooltip(widgets::tip_with(commit.subject.clone(), tr_f!("{short} by {author}", short = commit.short, author = commit.author), theme))
                        .child(div().flex_none().font_family(mono.clone()).text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(commit.short.clone())))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.5))
                                .text_color(if ix == 0 { theme.text } else { theme.text_dim })
                                .child(SharedString::from(commit.subject.clone())),
                        );
                    if ix == 0 && undo {
                        line = line.child(probe::named(
                            small_action("ship-undo-commit", assets::UNDO, tr!("Undo"), theme)
                                .tooltip(widgets::tip(
                                    tr!("Take this commit back"),
                                    Some(tr!("Its changes are staged again and its message is back")),
                                    None,
                                    theme,
                                ))
                                .when(!idle, |button| button.opacity(controls::DISABLED).cursor_default())
                                .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_undo(window, cx)))),
                            || "ship-undo-commit".to_string(),
                        ));
                    }
                    // The whole hash goes on the clipboard (the row shows seven letters of it), and the pane says `Copied` (`ship_copy`).
                    let oid = commit.oid.clone();
                    line = line.child(calm::when_pointed(
                        div().flex_none().child(probe::named(
                            controls::small_button(("ship-recent-copy", ix), assets::COPY, theme)
                                .tooltip(widgets::tip_for_icon(tr!("Copy SHA"), None, theme))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.ship_copy(oid.clone(), cx);
                                })),
                            move || format!("ship-recent-copy-{ix}"),
                        )),
                        group,
                    ));
                    column = column.child(probe::named(line, move || format!("ship-recent-{ix}")));
                }
            }
        }
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::Recent) {
            column = column.child(self.ship_problem(problem, cx));
        }
        column.into_any_element()
    }

    /// The message of a commit in a well, and under it the one thing to do: Commit, with the three dots beside it for the rest
    /// (amend, push, the pull request, the commits that were made).
    fn ship_commit_box(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let Some(message) = ship.message.as_ref() else { return div().into_any_element() };
        let blocked = self.ship_blocked(cx);
        let busy = ship.busy;
        let focused = message.focus_handle(cx).is_focused(window);
        let write = self.ship_write_offer(Aim::Commit, cx);
        // The well holds its words a step lower than its top edge (the kit's own space above the first line): the button goes down by the same
        // step, so that its word sits on the line of the first line of the words.
        let write_button = (write != Offer::Hidden)
            .then(|| div().flex_none().mt(px(design::SM)).child(self.ship_write_button(Aim::Commit, write, window, cx)).into_any_element());
        let field = probe::named(
            message_well(theme, focused)
                .id("ship-message")
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        // The arrow up in a box with nothing in it brings back the last message; it is asked before the field
                        // is, which would move its caret.
                        .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                            if this.ship_recall(window, cx) {
                                cx.stop_propagation();
                            }
                        }))
                        .whole_letters_of(message)
                        .child(Textarea::new(message).appearance(false).bordered(false).text_size(px(12.5)))
                        .when(write == Offer::Cancel, |column| column.child(writing_line(theme))),
                )
                .children(write_button),
            || "ship-message".to_string(),
        );
        let who = match &ship.author {
            Some((_, Ok(who))) if !who.is_empty() => Some(who.clone()),
            _ => None,
        };
        let label = match busy {
            Some(doing) if ship::is_commit_word(doing) => doing,
            _ if ship.amend => tr!("Amend"),
            _ => tr!("Commit"),
        };
        // One tooltip of three kinds: why not, as whom, or only what the button does.
        let tip: TipOf = match (blocked, who) {
            (Some(why), _) => Box::new(widgets::tip(why, None, None, theme)),
            (None, Some(who)) => {
                Box::new(widgets::tip_with(tr!("Commit what is staged").to_string(), tr_f!("As {who}. {key} does it from the box", who = who, key = ship::commit_key()), theme))
            }
            (None, None) => {
                let hint = SharedString::from(tr_f!("{key} does it from the box", key = ship::commit_key()));
                Box::new(widgets::tip_rows_of(vec![(SharedString::from(tr!("Commit what is staged")), None)], Some(hint), theme))
            }
        };
        let can_commit = blocked.is_none();
        let go = self.card_stop(
            "ship-commit",
            probe::named(
                calm::primary_button("ship-commit", label, can_commit, theme)
                    .flex_1()
                    .tooltip(tip)
                    .when(can_commit, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_commit(window, cx)))),
                || "ship-commit".to_string(),
            ),
            Form::Chip.corner(),
            window,
            cx,
            move |this, window, cx| {
                if can_commit {
                    this.ship_commit(window, cx);
                }
            },
        )
        .flex_1();
        let more = self.card_stop(
            "ship-more",
            probe::named(
                controls::icon_button("ship-more", assets::MORE, theme)
                    .opens_list(false)
                    .tooltip(widgets::tip_for_icon(tr!("More"), None, theme))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.open_ship_menu(event.position(), window, cx))),
                || "ship-more".to_string(),
            ),
            Form::Chip.corner(),
            window,
            cx,
            |this, window, cx| this.open_ship_menu(window.mouse_position(), window, cx),
        );
        let buttons = div().flex_none().flex().items_center().gap(px(design::XS)).child(go).child(more);
        let mut column = div().flex_none().flex().flex_col().gap(px(design::SM)).child(field);
        if let Some((Aim::Commit, words)) = &ship.write.failed {
            column = column.child(probe::named(div().flex_none().child(self.ship_notice(words, None, true, cx)), || "ship-write-failed".to_string()));
        }
        column = column.child(buttons);
        // Before any commit was tried the missing name and email is a calm line with the button that sets them; red is for a commit that was tried and stopped for it, and then that
        // one card says it and the failed commit is not told a second time.
        let author = ship.author.as_ref().map(|(_, who)| who);
        let repeated = ship.problem.as_ref().is_some_and(|problem| problem.at == Where::Commit && ship::problem_repeats_the_author_card(author, problem));
        if let Some((_, Err(error))) = &ship.author {
            column = column.child(self.ship_who(error, super::ship_who::card_is_red(error, ship.problem.as_ref()), window, cx));
        }
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::Commit && !repeated) {
            column = column.child(self.ship_problem(problem, cx));
        }
        column.into_any_element()
    }

    /// The quiet button beside a field that asks the agent of the Thread for its words: `Write`, and `Cancel` while the agent writes. It is
    /// a ghost: words, and a tone when it is pointed at, so that the one button with a fill of the place stays Commit (or Create).
    fn ship_write_face(&self, aim: Aim, offer: Offer, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        let theme = self.theme;
        let (name, label) = ship_write_name(aim, offer);
        let tip: TipOf = if offer == Offer::Cancel {
            Box::new(widgets::tip(tr!("Stop writing"), None, None, theme))
        } else {
            Box::new(widgets::tip(tr!("Write it with the agent"), Some(tr!("It lands in the field. Undo brings yours back")), None, theme))
        };
        probe::named(
            small_button(name, label, false, theme).tooltip(tip).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.ship_write(aim, window, cx))),
            || name.to_string(),
        )
    }

    /// The button of the commit box, which is a stop of the Tab key as the buttons under it are.
    pub(super) fn ship_write_button(&self, aim: Aim, offer: Offer, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let face = self.ship_write_face(aim, offer, cx);
        self.card_stop(ship_write_name(aim, offer).0, face, Form::Chip.corner(), window, cx, move |this, window, cx| this.ship_write(aim, window, cx)).into_any_element()
    }

    /// A sentence, and under it the command to run, with a button that copies it.
    pub(super) fn ship_notice(&self, words: &str, command: Option<&str>, bad: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let mut notice = notice(theme, bad).child(SharedString::from(words.to_string()));
        if let Some(command) = command {
            let copied = command.to_string();
            notice = notice.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(px(design::SM))
                            .py(px(design::XS))
                            .shaped(Form::Chip)
                            .tone(&theme, Tone::Sunken)
                            .font_family(mono)
                            .text_size(px(11.0))
                            .text_color(theme.text)
                            .child(SharedString::from(command.to_string())),
                    )
                    .child(probe::named(
                        foot_button("ship-copy-command", tr!("Copy"), false, true, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_copy(copied.clone(), cx))),
                        || "ship-copy-command".to_string(),
                    )),
            );
        }
        notice.into_any_element()
    }

    /// What went wrong in a thing that was done: the words, the command when there is one, and what the program said, which is
    /// shown when it is asked for (a hook says why it stopped the commit).
    pub(super) fn ship_problem(&self, problem: &Problem, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let mut column = div().flex_none().flex().flex_col().gap(px(5.0)).child(self.ship_notice(&problem.words, problem.command.as_deref(), true, cx));
        if let Some(output) = problem.output.as_ref().filter(|output| !output.trim().is_empty()) {
            let open = problem.open;
            column = column.child(probe::named(
                div()
                    .id("ship-output-toggle")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .hover(|style| style.text_color(theme.text))
                    .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_dim))
                    .child(if open { tr!("Hide what it said") } else { tr!("Show what it said") })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ship_open_problem(cx))),
                || "ship-output-toggle".to_string(),
            ));
            if open {
                column = column.child(probe::named(
                    div()
                        .id("ship-output")
                        .flex_none()
                        .max_h(px(150.0))
                        .overflow_y_scroll()
                        .px(px(design::SM))
                        .py(px(design::SM))
                        .shaped(Form::Chip)
                        .tone(&theme, Tone::Sunken)
                        .font_family(mono)
                        .text_size(px(10.5))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(output.trim_end().to_string())),
                    || "ship-output".to_string(),
                ));
            }
        }
        column.into_any_element()
    }

    /// One line of what is true of the branch: how much is staged, the branch (a click on it opens the picker for another) and how it
    /// stands with what it follows. Under it, only when there is something to say: what is being done, what was done, what the force
    /// push is asking, and what went wrong.
    fn ship_facts(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let Some(read) = ship.read.as_ref() else { return div().into_any_element() };
        let push = ship::push_row(&read.status.branch);
        let busy = ship.busy;
        let idle = busy.is_none();
        let picking = ship.branch_menu.is_some();
        let staged = ship.staged();
        // While a file is in conflict the line says that (in red), and not "nothing staged": the commit waits for it.
        let conflicts = ship.rows().iter().filter(|row| row.group == Group::Conflicts).count();
        // The branch is a button: the picker opens under it.
        let branch = probe::named(
            controls::chip("ship-branch", SharedString::from(push.branch.clone()), theme)
                .icon(assets::GIT_BRANCH)
                .chevron()
                .selected(picking)
                .bright(true)
                .min_w_0()
                .flex_shrink(1.0)
                .tooltip(widgets::tip(tr!("Switch branch"), Some(tr!("Or make a new one")), None, theme))
                .when(idle, |chip| {
                    chip.on_click(cx.listener(|this, click: &ClickEvent, window, cx| {
                        // A press on the chip is a press beside the picker: it has put it away already, and its click must not open it again (b471).
                        if !this.ship_press_put_it_away(click) {
                            this.ship_toggle_branches(window, cx);
                        }
                    }))
                })
                // The right button opens a menu of one line, `Copy name` (b3370), at any time: a name can be copied while something else is being done too.
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_branch_name_menu(event.position, window, cx);
                    }),
                ),
            || "ship-branch".to_string(),
        );
        let line = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .pl(px(design::SM))
                    .text_size(px(11.5))
                    .text_color(if conflicts > 0 { theme.danger } else if staged == 0 { theme.text_faint } else { theme.text_dim })
                    .child(SharedString::from(if conflicts > 0 {
                        ship::conflicts_to_settle(conflicts, ship.cut())
                    } else {
                        ship.staged_words()
                    })),
            )
            .child(branch)
            .children(push.counts.clone().map(|counts| {
                probe::named(
                    div()
                        .id("ship-counts")
                        .flex_none()
                        .text_size(px(11.5))
                        .text_color(theme.text_dim)
                        .tooltip(widgets::tip_of(
                            tr_n!(push.ahead, "{n} commit to push, {behind} to bring in", "{n} commits to push, {behind} to bring in", behind = push.behind),
                            push.upstream.is_some().then_some(tr!("What it follows is said by the push")),
                            theme,
                        ))
                        .child(SharedString::from(counts)),
                    || "ship-counts".to_string(),
                )
            }));
        let picker = ship.branch_menu.as_ref().map(|menu| self.ship_branch_menu(menu, cx));
        let mut column = div().flex_none().flex().flex_col().gap(px(design::SM)).child(line).children(picker);
        if let Some(doing) = busy.filter(|doing| ship::is_net_word(doing)) {
            column = column.child(div().px(px(design::SM)).text_size(px(11.5)).text_color(theme.text_dim).child(doing));
        }
        // A stage of many files, while it goes in steps: how far it is, and the button that ends it.
        if let Some(steps) = ship.steps {
            column = column.child(self.ship_steps_line(steps, cx));
        }
        if let Some(note) = &ship.note {
            column = column.child(probe::named(
                div().id("ship-note").px(px(design::SM)).text_size(px(11.5)).text_color(theme.ok).child(SharedString::from(note.clone())),
                || "ship-note".to_string(),
            ));
        }
        if ship.force {
            let branch = push.branch.clone();
            column = column.child(
                notice(theme, true)
                    .child(SharedString::from(tr_f!(
                        "Force push {branch}? What the remote has for it is replaced by yours, unless someone added to it since you last looked.", branch = branch
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(design::SM))
                            .child(probe::named(
                                foot_button("ship-force-yes", SharedString::from(tr_f!("Force push {branch}", branch = branch)), true, idle, theme)
                                    .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_force(window, cx)))),
                                || "ship-force-yes".to_string(),
                            ))
                            .child(probe::named(
                                foot_button("ship-force-no", tr!("Cancel"), false, true, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_cancel(window, cx))),
                                || "ship-force-no".to_string(),
                            )),
                    ),
            );
        }
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::Push) {
            column = column.child(self.ship_problem(problem, cx));
        }
        // A switch that a hook of the person's stopped halfway: ONE note that stands (the Commit buttons are off while it does), with the way back and its Copy.
        if let Some(standing) = self.halfway_standing() {
            let (words, command) = ship::explain(&gitops::Error::Halfway { old: standing.old.clone(), new: standing.new.clone() });
            column = column.child(probe::named(div().flex_none().child(self.ship_notice(&words, command.as_deref(), true, cx)), || "ship-halfway".to_string()));
        }
        column.into_any_element()
    }

    /// The line that stands under the facts while a stage goes in steps (`ship_steps`): how far it is, and Stop, which ends it between two steps. Once Stop is pressed the line says so and
    /// the button is dim.
    fn ship_steps_line(&self, steps: ship_steps::Steps, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .pl(px(design::SM))
            .child(probe::named(
                div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(steps.words())),
                || "ship-steps".to_string(),
            ))
            .child(probe::named(
                foot_button("ship-stop", tr!("Stop"), false, !steps.stop, theme)
                    .when(!steps.stop, |button| button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ship_stop(cx)))),
                || "ship-stop".to_string(),
            ))
            .into_any_element()
    }

    /// Opens the menu behind the three dots where it was asked for: what else there is to do with the commits (`ship_lines`). It is
    /// the menu of a session's row again: the panel's one popup, closed by a click beside it or by Esc.
    fn open_ship_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let ship = &self.files.card.ship;
        let Some(read) = ship.read.as_ref() else { return };
        let push = ship::push_row(&read.status.branch);
        let named = read.status.branch.name.is_some() && read.status.branch.oid.is_some();
        let pull_request = PullRequest::of(ship.pr(), named, read.status.branch.oid.as_deref());
        let mut lines = review_lines((self.viewed_can_mark(), self.viewed_can_clear()));
        lines.extend(ship_lines(&push, ship.busy.is_none(), ship.amend, ship.recent_open, pull_request));
        // What reaches beside the commit comes before the one line that asks twice.
        let at_force = lines.iter().position(|line| line.act == ShipDo::Force).unwrap_or(lines.len());
        lines.splice(at_force..at_force, depth_lines(ship.busy.is_none(), !read.status.files.is_empty(), ship.depth.tags.open));
        let menu_has_review = lines.first().is_some_and(|line| matches!(line.act, ShipDo::MarkAllViewed | ShipDo::ClearViewed));
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(232.0));
            for line in lines {
                let this = this.clone();
                let (act, name, enabled) = (line.act, line.name, line.enabled);
                if act == ShipDo::Force || (act == ShipDo::Amend && menu_has_review) {
                    menu = menu.separator();
                }
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let row = ship_line(&line, theme);
                        let row = match line.tip.clone() {
                            Some((title, Some(hint))) => row.id(name).tooltip(widgets::tip_with(title, hint, theme)).into_any_element(),
                            Some((title, None)) => row.id(name).tooltip(widgets::tip_of(title, None, theme)).into_any_element(),
                            None => row.into_any_element(),
                        };
                        probe::named(div().w_full().child(row), move || name.to_string())
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.files.card.menu = None;
                            this.focus_current(window, cx);
                            match act {
                                ShipDo::Amend => this.ship_amend(window, cx),
                                ShipDo::Push => this.ship_push(window, cx),
                                ShipDo::Pull => this.ship_pull(window, cx),
                                ShipDo::Pr => this.ship_open_sheet(window, cx),
                                ShipDo::Chip => this.ship_toggle_chip(window, cx),
                                ShipDo::Recent => this.ship_toggle_recent(cx),
                                ShipDo::Force => this.ship_force_ask(window, cx),
                                ShipDo::Stash => this.depth_stash(window, cx),
                                ShipDo::Tags => this.depth_toggle_tags(window, cx),
                                ShipDo::MarkAllViewed => this.viewed_mark_all(cx),
                                ShipDo::ClearViewed => this.viewed_clear(cx),
                            }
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

    /// The picker under the branch: where to find a branch or to name a new one, the branches that fit (the first is where Enter goes
    /// when something is typed), and the row that makes a branch of what is typed.
    fn ship_branch_menu(&self, menu: &BranchMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let typed = menu.query.read(cx).text().to_string();
        let mut rows = div().flex_none().flex().flex_col();
        match &menu.state {
            BranchState::Loading => rows = rows.child(said(tr!("Reading the branches\u{2026}"), theme)),
            BranchState::Failed(error) => rows = rows.child(said(tr_f!("Branches did not load: {why}", why = ship::explain(error).0), theme)),
            BranchState::Ready(found) => {
                let (listed, more) = ship::branch_choices(found, &typed);
                let typing = !typed.trim().is_empty();
                for (ix, branch) in listed.iter().enumerate() {
                    let name = branch.name.clone();
                    let here = branch.current;
                    rows = rows.child(probe::named(
                        popover_kit::choice(("ship-branch-pick", ix), ix == 0 && typing, theme)
                            .child(div().w(px(controls::ICON_SMALL)).flex_none().when(here, |slot| slot.child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(if here { theme.text } else { theme.text_dim })
                                    .child(SharedString::from(name.clone())),
                            )
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.ship_switch(Go::Switch(name.clone()), window, cx);
                            })),
                        move || format!("ship-branch-pick-{ix}"),
                    ));
                }
                if listed.is_empty() && !typing {
                    rows = rows.child(said(tr!("No branch yet"), theme));
                }
                if more > 0 {
                    rows = rows.child(said(tr_f!("{more} more: type to narrow them down", more = more), theme));
                }
                if let Some(name) = ship::new_branch_of(&typed, found) {
                    let make = name.clone();
                    rows = rows.child(probe::named(
                        popover_kit::choice("ship-branch-new", listed.is_empty(), theme)
                            // accent: press — the plus before the word that makes a branch
                            .child(glyph(assets::PLUS, controls::ICON_SMALL, theme.accent))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.0))
                                    // accent: press — the word that makes a branch
                                    .text_color(theme.accent)
                                    .child(SharedString::from(tr_f!("Create branch {name}", name = name))),
                            )
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.ship_switch(Go::Create(make.clone()), window, cx);
                            })),
                        || "ship-branch-new".to_string(),
                    ));
                }
            }
        }
        probe::named(
            div().id("ship-branch-menu").flex_none().child(popover_kit::arrive(
                popover_kit::surface(theme)
                    .flex_none()
                    .gap(px(design::XS))
                    // A click in it is not a click beside it (which puts it away), and it does not take the keyboard from the field.
                    .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                    // A press anywhere else in the window puts it away and goes on to what it hit, as the cards of a pane's head do (b471).
                    .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| this.ship_put_branches_away(event.position, window, cx)))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_branch_key(event, window, cx)))
                    .child(probe::named(
                        popover_kit::well(theme).id("ship-branch-input").child(menu.query.clone()),
                        || "ship-branch-input".to_string(),
                    ))
                    .child(rows),
                "ship-branch-menu",
            )),
            || "ship-branch-menu".to_string(),
        )
        .into_any_element()
    }

    // ---- the pull request -----------------------------------------------------------------------

    /// The chip of a pull request: its number and a dot for what its checks say. In the head of the panel (`in_head`) it is what gives
    /// way when the head is crowded: its words are cut with an ellipsis, down to `HEAD_CHIP_LEAST`, before anything else of the head
    /// is touched (see `head_fit`); elsewhere it keeps the size it has.
    fn ship_chip_button(&self, name: &'static str, pr: &gitops::Pr, in_head: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let light = ship::light_of(pr);
        // The dot takes the colour of the whole state of the branch (`branch_view`): amber while something is waited for or to be settled,
        // green when it is ready or merged, red when a check failed. Where the branch has no plan to read, it is the pull request's own
        // light; `chip_dot` paints both in the one way (`ship_conflict_window_tests` read it back).
        let plan_tone = self.files.tree.as_ref().and_then(|tree| self.branch_plan_of(tree.root(), cx)).map(|plan| plan.tone);
        let failing = match pr.checks.summary {
            gitops::Summary::Failing(count) if light == Light::Red => format!(" ({count})"),
            _ => String::new(),
        };
        probe::named(
            div()
                .id(name)
                .flex_none()
                .when(in_head, |chip| chip.flex_shrink(1.0).min_w(px(HEAD_CHIP_LEAST)).ml(px(HEAD_EDGE)))
                .h(px(20.0))
                .px(px(design::SM))
                .flex()
                .items_center()
                .gap(px(design::XS))
                .cursor_pointer()
                .bg(design::hover(&theme, Tone::Raised))
                .lit(&theme, Lit::Chip)
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child(div().flex_none().child(chip_dot(pr, plan_tone, theme)))
                .child(div().min_w_0().truncate().child(SharedString::from(format!("#{}{failing}", pr.number))))
                .tooltip(widgets::tip_with(ship::pr_said(pr), pr.title.clone(), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_toggle_chip(window, cx))),
            move || name.to_string(),
        )
        .into_any_element()
    }

    /// The chip in the head of the panel, when the branch has a pull request.
    pub(in crate::workspace) fn ship_chip(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let pr = self.files.card.ship.pr()?;
        Some(self.ship_chip_button("ship-chip", pr, true, cx))
    }

    /// What goes over the panel: the checks of the pull request, when the chip is open, and the sheet for a new one.
    pub(in crate::workspace) fn ship_overlays(&self, rect: Rect, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let ship = &self.files.card.ship;
        let mut over = Vec::new();
        if ship.chip && let Some(pr) = ship.pr() {
            over.push(self.ship_popover(pr, rect, cx));
        }
        if let Some(sheet) = ship.sheet.as_ref() {
            over.push(self.ship_sheet(sheet, rect, cx));
        }
        over
    }

    /// Each check of the pull request, how it stands, and where to read it; when GitHub was last asked, and the button that asks
    /// again.
    fn ship_popover(&self, pr: &gitops::Pr, rect: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let width = (rect.w - 16.0).clamp(200.0, 320.0);
        let mut list = div().flex_none().flex().flex_col().max_h(px((rect.h - 150.0).max(80.0))).overflow_y_hidden();
        for (ix, check) in pr.checks.items.iter().enumerate().take(MOST_CHECKS) {
            let url = check.url.clone();
            let linked = url.is_some();
            list = list.child(probe::named(
                div()
                    .id(("ship-ci-check", ix))
                    .flex_none()
                    .h(px(controls::MENU_PITCH))
                    .px(px(design::SM))
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .shaped(Form::Chip)
                    .when(linked, |line| line.cursor_pointer().lit_shaped(&theme, Lit::Menu))
                    .child(widgets::dot(check_colour(check.state, theme), 7.0))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text).child(SharedString::from(ship::check_name(check))))
                    .child(if check.state == CheckState::Failed {
                        // A failed check has a button in place of its word (the dot says it): what it said is added to the prompt of an agent.
                        let reading = ship.sending.as_ref().is_some_and(|(name, _)| *name == ship::check_name(check));
                        let (label, tip, tip_line) = check_door_words(reading);
                        probe::named(
                            small_action(("ship-check-send", ix), ADD_ICON, label, theme)
                                .tooltip(widgets::tip(tip, Some(tip_line), None, theme))
                                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                                .when(reading, |button| button.opacity(controls::DISABLED).cursor_default())
                                .when(!reading, |button| {
                                    button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.ship_send_check(ix, window, cx);
                                    }))
                                }),
                            move || format!("ship-check-send-{ix}"),
                        )
                        .into_any_element()
                    } else {
                        div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(ship::check_word(check.state)).into_any_element()
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(url) = url.as_deref() {
                            this.ship_open_url(url, cx);
                        }
                    })),
                move || format!("ship-ci-check-{ix}"),
            ));
        }
        if pr.checks.items.is_empty() {
            list = list.child(div().px(px(design::SM)).py(px(design::XS)).text_size(px(11.5)).text_color(theme.text_faint).child(tr!("This pull request has no checks.")));
        }
        let url = pr.url.clone();
        let since = ship.prs.at.map(|at| at.elapsed());
        let card = popover_kit::surface(theme)
            .absolute()
            .top(px(DOCK_HEAD_TOP))
            .right(px(design::SM))
            .w(px(width))
            .gap(px(design::SM))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            // A press anywhere outside the card, in a pane or the bar too: the layer under it is the panel's only (b471).
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| this.ship_cancel(window, cx)))
            .child(
                div()
                    .flex_none()
                    .px(px(design::SM))
                    .child(div().truncate().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(format!("#{} {}", pr.number, pr.title))))
                    .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(ship::pr_said(pr)))),
            )
            .children(conflict_line(pr, theme))
            .child(list)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .px(px(design::SM))
                    .child(probe::named(
                        div()
                            .id("ship-ci-checked")
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(ship::checked_said(since))),
                        || "ship-ci-checked".to_string(),
                    ))
                    .child(probe::named(
                        foot_button("ship-ci-refresh", tr!("Refresh"), false, true, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ship_refresh_pr(cx))),
                        || "ship-ci-refresh".to_string(),
                    ))
                    .when(pr.state == gitops::PrState::Open, |foot| {
                        foot.child(probe::named(
                            foot_button("ship-ci-edit", tr!("Edit"), false, true, theme)
                                .tooltip(widgets::tip(tr!("Change its title and description"), None, None, theme))
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_edit_pr(window, cx))),
                            || "ship-ci-edit".to_string(),
                        ))
                    })
                    .child(probe::named(
                        foot_button("ship-ci-open", tr!("Open"), false, true, theme)
                            .tooltip(widgets::tip(tr!("Open the pull request in the browser"), None, None, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_open_url(&url, cx))),
                        || "ship-ci-open".to_string(),
                    )),
            );
        let focus = ship.focus.clone();
        div()
            .id("ship-popover-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            // What lies under the layer hears no press: the chip that opened the checks is under it, and a second press on it must put the
            // checks away and leave them away, not put them away and be heard by the chip, which opens them again (b471). A wheel goes on.
            .block_mouse_except_scroll()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.ship_cancel(window, cx)))
            .when_some(focus, |layer, focus| {
                layer.track_focus(&focus).on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_key(event, window, cx)))
            })
            .child(popover_kit::arrive(card, "ship-popover"))
            .into_any_element()
    }

    /// The sheet in which a pull request is made, over the body of the panel.
    fn ship_sheet(&self, sheet: &Sheet, rect: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let branch = self.files.card.ship.read.as_ref().and_then(|read| read.status.branch.name.clone()).unwrap_or_default();
        let label = |words: &'static str| div().flex_none().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_faint).child(words);
        let editing = sheet.editing.is_some();
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(if editing { tr!("Edit pull request") } else { tr!("Create pull request") }),
            )
            .child(probe::named(
                controls::icon_button("ship-sheet-close", assets::CLOSE, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx))),
                || "ship-sheet-close".to_string(),
            ));
        let mut column = div().flex_1().min_h_0().flex().flex_col().gap(px(design::SM)).child(head);
        match &sheet.state {
            SheetState::Unusable(error) => {
                let (words, command) = ship::explain(error);
                column = column.child(self.ship_notice(&words, command.as_deref(), false, cx)).child(
                    div().flex().justify_end().child(probe::named(
                        foot_button("ship-sheet-cancel", tr!("Close"), false, true, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx))),
                        || "ship-sheet-cancel".to_string(),
                    )),
                );
            }
            SheetState::Made(url) => {
                let (open, copy) = (url.clone(), url.clone());
                column = column
                    .child(div().text_size(px(12.5)).text_color(theme.ok).child(tr!("The pull request is created.")))
                    .child(probe::named(
                        div()
                            .id("ship-sheet-url")
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .text_size(px(12.0))
                            // accent: press — the link to the pull request
                            .text_color(theme.accent)
                            .hover(|style| style.underline())
                            .tooltip(widgets::tip(tr!("Open it in the browser"), None, None, theme))
                            .child(SharedString::from(url.clone()))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_open_url(&open, cx))),
                        || "ship-sheet-url".to_string(),
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .justify_end()
                            .child(probe::named(
                                foot_button("ship-sheet-copy", tr!("Copy link"), false, true, theme)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_copy(copy.clone(), cx))),
                                || "ship-sheet-copy".to_string(),
                            ))
                            .child(probe::named(
                                foot_button("ship-sheet-done", tr!("Done"), true, true, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx))),
                                || "ship-sheet-done".to_string(),
                            )),
                    );
            }
            // What GitHub has is read before the fields are shown, so that nothing typed meanwhile is written over.
            SheetState::Loading if editing => {
                column = column.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(tr!("Reading the pull request\u{2026}"))).child(div().flex_1()).child(
                    div().flex().justify_end().child(probe::named(
                        foot_button("ship-sheet-cancel", tr!("Cancel"), false, true, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx))),
                        || "ship-sheet-cancel".to_string(),
                    )),
                );
            }
            state => {
                let making = matches!(state, SheetState::Making);
                let ready = matches!(state, SheetState::Ready | SheetState::Failed(_));
                // `Save` is for what differs from what GitHub had.
                let changed = sheet.editing.as_ref().and_then(|edit| edit.was.as_ref()).is_some_and(|(was_title, was_body)| {
                    let (now_title, now_body) = (sheet.title.read(cx).text().to_string(), sheet.body.read(cx).value().to_string());
                    !ship::same_words(was_title, &now_title) || !ship::same_words(was_body, &now_body)
                });
                let bases = div().flex().flex_wrap().items_center().gap(px(design::XS)).children(sheet.bases.iter().enumerate().map(|(ix, base)| {
                    probe::named(
                        controls::chip(("ship-sheet-base", ix), SharedString::from(base.clone()), theme)
                            .on(Tone::Floating)
                            .selected(ix == sheet.base)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_sheet_base(ix, cx))),
                        move || format!("ship-sheet-base-{ix}"),
                    )
                }));
                // Where it goes is said once: a line of words, and under it the branches to pick from when there are some.
                let words = ship::base_words(&branch, &sheet.bases, sheet.trunk.as_deref(), matches!(state, SheetState::Loading));
                let picking = !editing && !sheet.bases.is_empty() && !matches!(state, SheetState::Loading);
                // Writing the words from what the branch adds is for a pull request that is not made yet.
                let write = if editing { Offer::Hidden } else { self.ship_write_offer(Aim::PullRequest, cx) };
                let write_button = (write != Offer::Hidden).then(|| self.ship_write_face(Aim::PullRequest, write, cx));
                let into = (!editing).then(|| {
                    probe::named(div().id("ship-sheet-into").text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(words)), || "ship-sheet-into".to_string())
                });
                // Whether it is made as a draft is asked of a pull request that is to be made, not of one that is made.
                let draft = (!editing).then(|| {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(probe::named(
                            div().id("ship-sheet-draft").flex().flex_none().child(
                                Switch::new("ship-sheet-draft-switch").checked(sheet.draft).on_click(cx.listener(|this, _: &bool, _, cx| this.ship_sheet_draft(cx))),
                            ),
                            || "ship-sheet-draft".to_string(),
                        ))
                        .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(tr!("Draft")))
                });
                column = column
                    .children(into)
                    .children(picking.then_some(bases))
                    .child(div().flex_none().flex().items_center().child(label(tr!("Title"))).child(div().flex_1()).children(write_button))
                    .child(probe::named(
                        popover_kit::well(theme).id("ship-sheet-title").child(sheet.title.clone()),
                        || "ship-sheet-title".to_string(),
                    ))
                    .child(label(tr!("Description")))
                    .child(probe::named(
                        div()
                            .id("ship-sheet-body")
                            .flex_none()
                            .min_h(px(60.0))
                            .px(px(design::SM))
                            .py(px(design::SM))
                            .shaped(Form::Chip)
                            .tone(&theme, Tone::Sunken)
                            .edge(&theme, Tone::Sunken)
                            .whole_letters_of(&sheet.body)
                            .child(Textarea::new(&sheet.body).appearance(false).bordered(false).text_size(px(12.0)))
                            .when(write == Offer::Cancel, |body| body.child(writing_line(theme))),
                        || "ship-sheet-body".to_string(),
                    ))
                    .children(draft);
                if let Some((Aim::PullRequest, words)) = &self.files.card.ship.write.failed {
                    column = column.child(probe::named(div().flex_none().child(self.ship_notice(words, None, true, cx)), || "ship-sheet-write-failed".to_string()));
                }
                if let SheetState::Failed(error) = state {
                    let (words, command) = ship::explain(error);
                    column = column.child(self.ship_notice(&words, command.as_deref(), true, cx));
                }
                column = column.child(div().flex_1()).child(
                    div()
                        .flex_none()
                        .flex()
                        .justify_end()
                        .gap(px(6.0))
                        .child(probe::named(
                            foot_button("ship-sheet-cancel", tr!("Cancel"), false, !making, theme)
                                .when(!making, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_close_sheet(window, cx)))),
                            || "ship-sheet-cancel".to_string(),
                        ))
                        .child(probe::named(
                            if editing {
                                foot_button("ship-sheet-save", if making { tr!("Saving\u{2026}") } else { tr!("Save") }, true, ready && changed, theme)
                                    .when(ready && changed, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_save_pr_text(window, cx))))
                            } else {
                                foot_button("ship-create", if making { tr!("Creating\u{2026}") } else { tr!("Create") }, true, ready, theme)
                                    .when(ready, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_make_pr(window, cx))))
                            },
                            move || (if editing { "ship-sheet-save" } else { "ship-create" }).to_string(),
                        )),
                );
            }
        }
        probe::named(
            div()
                .id("ship-sheet")
                .absolute()
                .top(px(DOCK_HEAD_TOP))
                .left_0()
                .w(px(rect.w))
                .h(px((rect.h - DOCK_HEAD_TOP).max(0.0)))
                .px(px(design::MD))
                .pb(px(design::MD))
                .pt(px(design::XS))
                .flex()
                .flex_col()
                .occlude()
                .tone(&theme, Tone::Floating)
                .shaped_bottom(Form::Card)
                .track_focus(&sheet.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.ship_close_sheet(window, cx);
                    }
                }))
                .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                    cx.stop_propagation();
                    this.ship_close_sheet(window, cx);
                }))
                .child(column),
            || "ship-sheet".to_string(),
        )
        .into_any_element()
    }

    // ---- one piece of a change ---------------------------------------------------------------------

    /// The buttons over a piece of a change: Stage/Unstage hunk, and (for unstaged hunks) Discard hunk. Each is a stop of the Tab key while
    /// it can be pressed.
    pub(in crate::workspace) fn ship_hunk_buttons(&self, ix: usize, window: &Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let Some(peek) = self.files.card.peek.as_ref() else { return Vec::new() };
        let Some(scope) = peek.scope else { return Vec::new() };
        if !matches!(peek.state, Looked::Shown(_)) || scope == gitops::Scope::BranchBase {
            return Vec::new();
        }
        let staged = scope == gitops::Scope::Staged;
        let idle = self.files.card.ship.busy.is_none();
        let mut buttons = Vec::new();
        if !staged {
            // What it throws away is in no commit, so a click asks first as a click on Discard does, and the question wears the look of that one (`ship_ask_revert_hunk`).
            let asked = self.files.card.peek_hunk(ix).is_some_and(|(path, head, _)| self.files.card.ship.discarding.asked() == Some(&ship::hunk_key(&path, &head)));
            let revert = if asked {
                probe::named(
                    asked_chip(("peek-revert", ix), tr!("Discard hunk?"), theme).when(idle, |button| {
                        button.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.ship_ask_revert_hunk(ix, event.click_count() > 1, window, cx);
                        }))
                    }),
                    move || format!("peek-revert-{ix}"),
                )
            } else {
                probe::named(
                    foot_button(("peek-revert", ix), tr!("Discard hunk"), false, idle, theme)
                        .tooltip(widgets::tip(tr!("Discard this hunk"), Some(tr!("The rest of the file stays as it is")), None, theme))
                        .when(idle, |button| {
                            button.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.ship_ask_revert_hunk(ix, event.click_count() > 1, window, cx)))
                        }),
                    move || format!("peek-revert-{ix}"),
                )
            };
            buttons.push(if idle {
                self.card_stop(&format!("peek-revert-{ix}"), revert, Form::Chip.corner(), window, cx, move |this, window, cx| this.ship_revert_hunk(ix, window, cx))
                    .flex_none()
                    .into_any_element()
            } else {
                revert.into_any_element()
            });
        }
        let stage = probe::named(
            foot_button(("peek-stage", ix), if staged { tr!("Unstage hunk") } else { tr!("Stage hunk") }, false, idle, theme)
                .tooltip(widgets::tip(
                    if staged { tr!("Take this piece out of the next commit") } else { tr!("Put this piece in the next commit") },
                    Some(tr!("The rest of the file stays as it is")),
                    None,
                    theme,
                ))
                .when(idle, |button| button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.ship_hunk(ix, window, cx)))),
            move || format!("peek-stage-{ix}"),
        );
        buttons.push(if idle {
            self.card_stop(&format!("peek-stage-{ix}"), stage, Form::Chip.corner(), window, cx, move |this, window, cx| this.ship_hunk(ix, window, cx))
                .flex_none()
                .into_any_element()
        } else {
            stage.into_any_element()
        });
        buttons
    }

    /// The listed change rows in the visual order drawn by `ship_list` (in the sections of `turn_group::sections`, up to `MOST_LISTED`).
    pub(in crate::workspace) fn ship_visual_rows(&self) -> Vec<Row> {
        // Nothing is listed where the Branch scope is the view and its one line, or the page of a commit, and the keys have no row to walk.
        let paged = self.files.card.changes_scope == ReviewScope::BranchVsBase && self.files.tree.as_ref().is_some_and(|tree| self.branch_commit_shown(tree.root()));
        if self.files.card.changes_folded || self.branch_line_of().is_some() || paged {
            return Vec::new();
        }
        let ship = &self.files.card.ship;
        let scope = self.files.card.changes_scope;
        let rows: Vec<Row> = match scope {
            ReviewScope::Uncommitted => ship.rows(),
            ReviewScope::StagedOnly => ship.rows().into_iter().filter(|row| row.group == Group::Staged).collect(),
            ReviewScope::BranchVsBase => ship.branch_rows(),
        };
        // The rows that the box over the list leaves out are no rows of the walk either.
        let (rows, _) = self.changes_filtered(rows, scope);
        let turn = match self.files.tree.as_ref() {
            Some(tree) if scope == ReviewScope::Uncommitted => self.turn_paths(tree.root()),
            _ => &[],
        };
        let mut out = Vec::new();
        for (section, places) in turn_group::sections(&rows, turn) {
            // A group folded to its head has no row drawn, so the keys have none of it to walk.
            if self.files.card.groups_folded.contains(&section) {
                continue;
            }
            for place in places {
                if out.len() >= MOST_LISTED {
                    break;
                }
                out.push(rows[place].clone());
            }
        }
        out
    }

    /// Whether `card_changes` draws the list (`card-changes-list`) that holds the keyboard handle of the panel: it does where git has been read, and
    /// not where the panel says one sentence in its place (no folder, no repository, no git, the answer still to come, a failure with nothing read).
    /// Where it does not, the sentence's own container holds that handle (`files_view`, the body of the card), so that the handle is never one that
    /// no element holds. Keep it as `card_changes` is: the two must say the same thing, or two elements hold one handle, or none does.
    pub(in crate::workspace) fn changes_list_is_drawn(&self) -> bool {
        let ship = &self.files.card.ship;
        self.files.tree.is_some() && !matches!(ship.trouble, Some(gitops::Error::NotARepo | gitops::Error::NoGit | gitops::Error::Damaged { .. })) && ship.read.is_some()
    }

    /// Opens the Changes panel if closed and puts keyboard focus on its changes list, selecting the peeked change or the current pick.
    /// The handle is taken at once, also where the list is not drawn yet or at all: what holds it then is the panel's body (see
    /// `changes_list_is_drawn`), so the keyboard is always somewhere the keys of the window can go from (the window monkey, seed 1010, found
    /// a handle that nothing held), and where the list comes a moment later the handle is its (`keys_panels_gui.sh`, `files_keys_gui.sh`).
    /// A diff that has the tab to itself (a panel too low for it to stand beside or under the list) hides the list that these keys are about, so it is put away first and the list is what is there
    /// (the row of that diff is the pick); a diff beside the list or under it stays.
    pub(in crate::workspace) fn focus_changes_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.card_open(super::View::Changes, window, cx);
        let alone = self.files.change_seen.get().is_some_and(|seen| seen.how == super::diff_columns::Changes::Diff);
        let rows = self.ship_visual_rows();
        if !rows.is_empty() {
            let review_scope = self.files.card.changes_scope;
            if let Some(peek) = self.files.card.peek.as_ref()
                && let Some(pos) = rows.iter().position(|row| {
                    let scope = if review_scope == ReviewScope::BranchVsBase && row.group != Group::Untracked {
                        Some(gitops::Scope::BranchBase)
                    } else {
                        ship::scope_of(row.group)
                    };
                    row.file.path == peek.path && scope == peek.scope
                })
            {
                self.files.card.change_pick = pos;
            } else if self.files.card.change_pick >= rows.len() {
                self.files.card.change_pick = 0;
            }
        } else {
            self.files.card.change_pick = 0;
        }
        if alone {
            self.close_peek(window, cx);
        }
        let handle = self.card_stop_handle("changes-list", cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// A letter typed on the Changes list: the pick goes to the next file whose name begins with it (`files_view::letter_pick`, the rule of the Files tree too), the name being the file's
    /// and not its folder's. `V` is the key of "viewed" and keeps it (Shift-V is the letter). True when the pick went and the key is used up.
    fn changes_letter(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let keystroke = &event.keystroke;
        if keystroke.key == "v" && !keystroke.modifiers.shift {
            return false;
        }
        if self.files.card.changes_scope == ReviewScope::Uncommitted && self.turn_past_shown() {
            return false;
        }
        let rows = self.ship_visual_rows();
        let at = self.files.card.change_pick.min(rows.len().saturating_sub(1));
        let name_of = |row: usize| rows.get(row).and_then(|entry| std::path::Path::new(&entry.file.path).file_name()).map(|name| name.to_string_lossy().into_owned());
        let Some(next) = crate::workspace::files_view::letter_pick(keystroke, at, rows.len(), name_of) else { return false };
        self.files.card.change_pick = next;
        cx.stop_propagation();
        cx.notify();
        true
    }

    /// The end or a page of the files, asked of the filter that stands above them (`Field::list_keys`): the keyboard goes into the list as the arrow down puts it there, and the pick to the file
    /// that the key names. Where no file is listed (or an older turn stands in place of them) the answer is no, and the key is the filter's.
    pub(in crate::workspace) fn changes_key_from_filter(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.files.card.changes_scope == ReviewScope::Uncommitted && self.turn_past_shown() {
            return false;
        }
        if self.ship_visual_rows().is_empty() {
            return false;
        }
        self.focus_changes_panel(window, cx);
        let total = self.ship_visual_rows().len();
        self.files.card.change_pick = controls::step(self.files.card.change_pick, key, total, controls::PAGE);
        cx.notify();
        true
    }

    /// Handles keyboard navigation inside the Changes panel list (`Up`/`Down`/`Home`/`End`/`PageUp`/`PageDown`, a letter goes to the next file that begins with it, `Left`/`Right` fold, `Return`/`Space` preview, `Esc` back to pane, or puts the panel back where it fills the window).
    pub(super) fn changes_list_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.changes_letter(event, cx) {
            return;
        }
        let key = event.keystroke.key.as_str();
        let m = &event.keystroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        if key == "escape" {
            cx.stop_propagation();
            self.escape_from_the_panel(event, window, cx);
            return;
        }
        // An older turn stands in place of the rows of git, which the arrows would walk without being seen: its rows are looked at with a click.
        if self.files.card.changes_scope == ReviewScope::Uncommitted && self.turn_past_shown() {
            return;
        }
        let rows = self.ship_visual_rows();
        let total = rows.len();
        if matches!(key, "up" | "down" | "home" | "end")
            && let Some(next) = controls::walk(key, self.files.card.change_pick, total, event.is_held)
        {
            cx.stop_propagation();
            self.files.card.change_pick = next;
            cx.notify();
            return;
        }
        if matches!(key, "pageup" | "pagedown") {
            cx.stop_propagation();
            if let Some(next) = controls::walk_page(key, self.files.card.change_pick, total, controls::PAGE) {
                self.files.card.change_pick = next;
                cx.notify();
            }
            return;
        }
        match key {
            "left" | "right" => {
                cx.stop_propagation();
                let want_folded = key == "left";
                if self.files.card.changes_folded != want_folded {
                    self.files.card.changes_folded = want_folded;
                    cx.notify();
                }
            }
            // `V` marks the file that is picked as viewed, or takes it back (`card::viewed`): the same press as on its box.
            "v" if !m.shift => {
                if total == 0 {
                    return;
                }
                cx.stop_propagation();
                // A held key repeats, and a repeat is nobody's second press: V marked the file and took the mark back at every repeat.
                if event.is_held {
                    return;
                }
                let pick = self.files.card.change_pick.min(total - 1);
                self.files.card.change_pick = pick;
                let entry = &rows[pick];
                let scope = if self.files.card.changes_scope == ReviewScope::BranchVsBase && entry.group != Group::Untracked {
                    Some(gitops::Scope::BranchBase)
                } else {
                    ship::scope_of(entry.group)
                };
                let mark = self.viewed_mark_of(entry);
                self.viewed_toggle(&entry.file.path, scope, mark, cx);
            }
            "enter" | "space" => {
                if total == 0 {
                    return;
                }
                cx.stop_propagation();
                // The change is opened once, by the press that began the key: a repeat would read it again.
                if event.is_held {
                    return;
                }
                let pick = self.files.card.change_pick.min(total - 1);
                self.files.card.change_pick = pick;
                let entry = &rows[pick];
                let clicked = self
                    .files
                    .card
                    .changes_lookup
                    .borrow()
                    .as_ref()
                    .and_then(|lookup| lookup.by_path.get(&entry.file.path).map(|(c, _)| c.clone()))
                    .unwrap_or_else(|| change_of_row(entry));
                let scope = if self.files.card.changes_scope == ReviewScope::BranchVsBase && entry.group != Group::Untracked {
                    Some(gitops::Scope::BranchBase)
                } else {
                    ship::scope_of(entry.group)
                };
                self.card_peek(clicked, scope, window, cx);
            }
            _ => {}
        }
    }
}

/// The top of what lies over the body of the panel: under the head of it.
const DOCK_HEAD_TOP: f32 = 38.0;

fn can_force_push(idle: bool, upstream: Option<&str>) -> bool {
    idle && upstream.is_some()
}

/// What a line of the menu behind the three dots does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShipDo {
    Amend,
    Push,
    Pull,
    Pr,
    Chip,
    Recent,
    Force,
    /// Puts the changes aside (`ship_depth`).
    Stash,
    /// Opens the tags, or puts them away (`ship_tags`).
    Tags,
    /// The review of the list (`card::viewed`).
    MarkAllViewed,
    ClearViewed,
}

/// Where the branch stands with a pull request, for the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PullRequest {
    /// It has none and one can be made.
    None,
    /// It has no name or no commit yet: none can be made.
    Cannot,
    /// It has one: its number.
    Made(String),
    /// It had one that is over, merged or closed (its number and which), and the branch has a commit that pull request did not hold: another can
    /// be made, and the old one stays beside it as history.
    Ended(String, gitops::PrState),
}

impl PullRequest {
    /// What the menu says of the branch: `pr` is the pull request of the branch in whatever state it is in, `named` that the branch has a name
    /// and a commit, and `tip` the commit it is at.
    fn of(pr: Option<&gitops::Pr>, named: bool, tip: Option<&str>) -> PullRequest {
        match pr {
            Some(pr) if has_gone_on(pr, tip) => PullRequest::Ended(pr.number.to_string(), pr.state),
            Some(pr) => PullRequest::Made(pr.number.to_string()),
            None if named => PullRequest::None,
            None => PullRequest::Cannot,
        }
    }
}

/// Whether the pull request is over (merged, or closed with no merge) and the branch is at a commit that it did not hold: `headRefOid`, which is what
/// the branch stood at on GitHub when the pull request was read, is not the commit the branch is at. Where either is not known (a reading that has no
/// `headRefOid`, a branch with no commit) the branch is not taken to have gone on.
fn has_gone_on(pr: &gitops::Pr, tip: Option<&str>) -> bool {
    pr.state != gitops::PrState::Open && !pr.head_sha.is_empty() && tip.is_some_and(|tip| !tip.is_empty() && !tip.eq_ignore_ascii_case(&pr.head_sha))
}

/// One line of that menu: the words, the name the scripts know it by, whether it can be chosen, a tick when what it switches is on,
/// what it adds at the end (how many commits there are to push), and what its tooltip says.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ShipLine {
    act: ShipDo,
    label: String,
    name: &'static str,
    enabled: bool,
    ticked: bool,
    meta: Option<String>,
    tip: Option<(String, Option<String>)>,
}

/// The lines of the menu behind the three dots, in the order of what comes after what: amend, push and pull, the pull request, the
/// commits that were made, and last what asks twice. It is short: what is not possible now (no pull when there is nothing to bring in,
/// no pull request on a branch with no commit) is not there.
fn ship_lines(push: &ship::PushRow, idle: bool, amend: bool, recent: bool, pull_request: PullRequest) -> Vec<ShipLine> {
    let line = |act, label: &str, name, enabled, ticked, meta, tip: Option<(&str, Option<&str>)>| ShipLine {
        act,
        label: label.to_string(),
        name,
        enabled,
        ticked,
        meta,
        tip: tip.map(|(title, hint)| (title.to_string(), hint.map(str::to_string))),
    };
    let mut lines = vec![line(ShipDo::Amend, tr!("Amend last commit"), "ship-amend", idle, amend, None, None)];
    let push_tip = match (push.block, push.first) {
        (Some(why), _) => (why, None),
        // What the first push does is said once, here, and not in a line under the buttons.
        (None, true) => (tr!("Push, and follow it"), Some(tr!("The first push sets what this branch follows"))),
        (None, false) => (tr!("Push to the remote"), None),
    };
    let ahead = (push.upstream.is_some() && push.ahead > 0).then(|| format!("\u{2191}{}", push.ahead));
    lines.push(line(ShipDo::Push, tr!("Push"), "ship-push", idle && push.block.is_none(), false, ahead, Some(push_tip)));
    if push.pull {
        let tip = Some((tr!("Bring in what the remote has"), Some(tr!("Only as a fast-forward: it never makes a merge"))));
        lines.push(line(ShipDo::Pull, tr!("Pull (fast-forward)"), "ship-pull", idle, false, Some(format!("\u{2193}{}", push.behind)), tip));
    }
    let create = line(ShipDo::Pr, tr!("Create pull request\u{2026}"), "ship-pr", idle, false, None, Some((tr!("Of this branch, on GitHub"), None)));
    let chip = |number: &str, meta: Option<String>| line(ShipDo::Chip, &tr_f!("Pull request #{number}", number = number), "ship-pr-chip", true, false, meta, None);
    match pull_request {
        PullRequest::None => lines.push(create),
        PullRequest::Made(number) => lines.push(chip(&number, None)),
        // The old one is history: it stays, with how it ended at the end of its line, and the new one is made beside it.
        PullRequest::Ended(number, state) => {
            let ended = if state == gitops::PrState::Merged { tr!("merged") } else { tr!("closed") };
            lines.push(create);
            lines.push(chip(&number, Some(ended.to_string())));
        }
        PullRequest::Cannot => {}
    }
    lines.push(line(ShipDo::Recent, tr!("Recent commits"), "ship-recent-toggle", true, recent, None, None));
    let tip = Some((tr!("Replace what the remote has"), Some(tr!("It asks for a yes that names the branch"))));
    lines.push(line(ShipDo::Force, tr!("Force push (with lease)\u{2026}"), "ship-force", can_force_push(idle, push.upstream.as_deref()), false, None, tip));
    lines
}

/// The lines of that menu that are about the review of the list (`card::viewed`), which come before the others: "Mark all viewed" while a
/// listed file is not viewed, "Clear viewed" while a file of the project is (`review` says which); what is not possible now is not there.
fn review_lines(review: (bool, bool)) -> Vec<ShipLine> {
    let line = |act, label: &str, name, tip: Option<(&str, &str)>| ShipLine {
        act,
        label: label.to_string(),
        name,
        enabled: true,
        ticked: false,
        meta: None,
        tip: tip.map(|(title, hint)| (title.to_string(), Some(hint.to_string()))),
    };
    let mut lines = Vec::new();
    if review.0 {
        lines.push(line(ShipDo::MarkAllViewed, tr!("Mark all viewed"), "changes-viewed-all", Some((tr!("Mark every listed file as viewed"), tr!("Each stays viewed until that file changes")))));
    }
    if review.1 {
        lines.push(line(ShipDo::ClearViewed, tr!("Clear viewed"), "changes-viewed-clear", Some((tr!("Take every viewed mark of this project back"), tr!("The files are shown as they were before")))));
    }
    lines
}

/// The lines of that menu that reach what lies beside the commit (`ship_depth`): put the changes aside. It can be chosen when one thing is not being
/// done already and some file has changed (a new one counts: it is taken with the rest).
fn depth_lines(idle: bool, changed: bool, tags_open: bool) -> Vec<ShipLine> {
    let tip = (tr!("Put the changes aside").to_string(), Some(tr!("The new files too. They come back from the list of stashes").to_string()));
    let tags = (tr!("Tags").to_string(), Some(tr!("Name this commit, or take a name away").to_string()));
    vec![
        ShipLine { act: ShipDo::Stash, label: tr!("Stash changes").to_string(), name: "ship-stash-save", enabled: idle && changed, ticked: false, meta: None, tip: Some(tip) },
        ShipLine { act: ShipDo::Tags, label: tr!("Tags").to_string(), name: "ship-tags", enabled: true, ticked: tags_open, meta: None, tip: Some(tags) },
    ]
}

/// A line of that menu as it is drawn: a place for the tick, the words, and what it adds at the end.
fn ship_line(line: &ShipLine, theme: Theme) -> gpui_kit::Div {
    let words = if !line.enabled {
        theme.text_faint
    } else if line.act == ShipDo::Force {
        theme.danger
    } else {
        theme.text
    };
    div()
        .w_full()
        .h(px(controls::MENU_ROW))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .text_size(px(12.5))
        .text_color(words)
        .child(
            div()
                .size(px(controls::ICON))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(line.ticked, |tick| tick.child(glyph(assets::CHECK, controls::ICON, theme.text))),
        )
        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(line.label.clone())))
        .children(line.meta.clone().map(|meta| controls::menu_aside(SharedString::from(meta), &theme)))
}

#[cfg(test)]
mod tests {
    use crate::config::{Density, UiScale};

    /// In `heading` (height 34 pt, top padding 12 pt, `items_center`), both the group label (11.0 pt text) and the
    /// `foot_button` (height 22 pt, `items_center`, 11.5 pt text) are centered on the content box's vertical midline unless the
    /// button carries a bottom margin (`mb`), which shifts the button's midline up by `mb / 2`.
    fn group_head_baseline_delta(pct: u32, button_margin_bottom_design: f32) -> f32 {
        let lens = |v: f32| v * (pct as f32 / 100.0);
        let head_h = lens(34.0);
        let head_pt = lens(12.0);
        let content_mid = head_pt + (head_h - head_pt) * 0.5;
        let label_baseline = content_mid + lens(11.0) * 0.35;
        let button_mid = content_mid - lens(button_margin_bottom_design) * 0.5;
        let button_baseline = button_mid + lens(11.5) * 0.35;
        (label_baseline - button_baseline).abs()
    }

    #[test]
    fn stage_all_and_changes_heading_share_one_baseline_across_scales_and_densities() {
        for density in [Density::Comfortable, Density::Compact] {
            for pct in (UiScale::LEAST..=UiScale::MOST).step_by(UiScale::STEP as usize) {
                // With the old `.mb(px(4.0))`, "Stage all" sat ~2.6..3.0 px above "Changes · 4" at 140%.
                if pct == 140 {
                    assert!(group_head_baseline_delta(pct, 4.0) > 2.4);
                }
                let delta = group_head_baseline_delta(pct, 0.0);
                assert!(delta <= 0.5, "scale {pct}% density {density:?}: baseline delta {delta}");
            }
        }
    }

    use super::{PullRequest, ShipDo, check_door_words, forget_the_failure, no_git_words, ship_lines};
    use crate::workspace::ship::{PushRow, Ship};

    #[test]
    fn the_line_over_the_staged_files_adds_up_the_lines_of_those_files_and_not_of_all_the_changes() {
        use super::{ChangesLookup, Counted, ReviewScope, lines_over_list};
        use crate::diff::Count;
        use crate::disk::{Change, Mark};
        let change = |path: &str, mark| Change { path: path.to_string(), mark, from: None };
        let count = |added, removed| Count { added, removed, binary: false };
        let changes = [change("a.rs", Mark::Added), change("b.rs", Mark::Modified), change("c.txt", Mark::Deleted)];
        let counts = std::collections::HashMap::from([("a.rs".to_string(), count(3, 0)), ("b.rs".to_string(), count(2, 1)), ("c.txt".to_string(), count(0, 1))]);
        let counted = Counted::new(std::path::PathBuf::from("project"), changes.to_vec(), counts);
        let lookup = ChangesLookup::build(&changes, Some(&counted), &std::cell::Cell::new(0));
        // Every file is in the whole list, and the line over it says all they come to.
        let all = ["a.rs", "b.rs", "c.txt"];
        assert_eq!(lines_over_list(ReviewScope::Uncommitted, all.into_iter(), &lookup), Some((5, 2)));
        assert_eq!(lines_over_list(ReviewScope::BranchVsBase, all.into_iter(), &lookup), Some((5, 2)));
        // The list of the staged files is two of them, and says what those two come to: it said +5 -2 over rows that come to +3 -1.
        assert_eq!(lines_over_list(ReviewScope::StagedOnly, ["a.rs", "c.txt"].into_iter(), &lookup), Some((3, 1)));
        assert_eq!(lines_over_list(ReviewScope::StagedOnly, std::iter::empty(), &lookup), Some((0, 0)));
        // Nothing was counted yet: nothing is said, as it was.
        let unread = ChangesLookup::build(&changes, None, &std::cell::Cell::new(0));
        assert_eq!(lines_over_list(ReviewScope::StagedOnly, all.into_iter(), &unread), None);
    }

    #[test]
    fn the_button_of_a_failed_check_adds_to_the_prompt_and_does_not_say_it_sends() {
        // It said `Send to agent` and `Send the failure to an agent`, and it only puts the end of the log on an agent's prompt.
        assert_eq!(
            check_door_words(false),
            ("Add to prompt", "Add the failure to an agent\u{2019}s prompt", "The end of its log, and the link")
        );
        // While the log is read the button says so, and the tip is the same.
        assert_eq!(check_door_words(true).0, "Reading\u{2026}");
        assert_eq!(check_door_words(true).1, check_door_words(false).1);
        for words in [check_door_words(false), check_door_words(true)] {
            for said in [words.0, words.1, words.2] {
                assert!(!said.to_lowercase().contains("send"), "{said}");
            }
        }
    }

    #[test]
    fn git_that_is_missing_is_said_with_a_capital_names_the_computer_and_says_what_to_install() {
        assert_eq!(no_git_words(None), ("Git is not installed on this Mac".to_string(), "Install Git, then try again"));
        // On another computer it is that computer that lacks it, by the name it was given.
        assert_eq!(no_git_words(Some("devbox")).0, "Git is not installed on devbox");
    }

    #[test]
    fn try_again_in_the_changes_view_forgets_that_git_failed_so_that_the_next_look_asks_at_once() {
        let mut ship = Ship::default();
        ship.failed_at = Some((std::path::PathBuf::from("/work/app"), std::time::Instant::now()));
        ship.stale = false;
        forget_the_failure(&mut ship);
        assert!(ship.failed_at.is_none(), "the six seconds that git is left alone after a failure are over");
        assert!(ship.stale, "what git said last is not believed: it is asked again");
    }

    fn standing(upstream: Option<&str>, ahead: usize, behind: usize) -> PushRow {
        PushRow {
            branch: "main".to_string(),
            counts: upstream.map(|_| format!("\u{2191}{ahead} \u{2193}{behind}")),
            first: upstream.is_none(),
            block: if upstream.is_some() && ahead == 0 { Some("Nothing new to push: it is up to date") } else { None },
            pull: upstream.is_some() && behind > 0,
            behind,
            ahead,
            upstream: upstream.map(str::to_string),
        }
    }

    fn names(lines: &[super::ShipLine]) -> Vec<&'static str> {
        lines.iter().map(|line| line.name).collect()
    }

    #[test]
    fn the_menu_behind_the_three_dots_is_short_and_in_the_order_of_what_comes_next() {
        let lines = ship_lines(&standing(Some("origin/main"), 2, 0), true, false, false, PullRequest::None);
        assert_eq!(names(&lines), ["ship-amend", "ship-push", "ship-pr", "ship-recent-toggle", "ship-force"]);
        assert_eq!(lines[1].meta.as_deref(), Some("\u{2191}2"), "how many commits there are to push is said at the end of Push");
        assert!(lines.iter().all(|line| line.enabled), "with something to push and nothing going on every line can be chosen");
    }

    #[test]
    fn pull_is_there_only_when_there_is_something_to_bring_in_and_a_pull_request_takes_the_place_of_making_one() {
        let behind = ship_lines(&standing(Some("origin/main"), 1, 3), true, false, false, PullRequest::Made("12".to_string()));
        assert_eq!(names(&behind), ["ship-amend", "ship-push", "ship-pull", "ship-pr-chip", "ship-recent-toggle", "ship-force"]);
        assert_eq!(behind[2].meta.as_deref(), Some("\u{2193}3"));
        assert_eq!(behind[3].label, "Pull request #12");
        // No commit, or no name: there is nothing to make a pull request of.
        let bare = ship_lines(&standing(None, 0, 0), true, false, false, PullRequest::Cannot);
        assert_eq!(names(&bare), ["ship-amend", "ship-push", "ship-recent-toggle", "ship-force"]);
    }

    #[test]
    fn a_pull_request_that_is_over_leaves_the_way_to_make_another_when_the_branch_has_a_commit_it_did_not_hold() {
        use crate::gitops::{Checks, Mergeable, Pr, PrState};
        // What the pull request held when it was read (`headRefOid`), and a commit that it did not.
        const HELD: &str = "1111111111111111111111111111111111111111";
        const NEW: &str = "2222222222222222222222222222222222222222";
        // A commit that has letters in it, to be written in small letters and in capitals.
        const LETTERS: &str = "abcdefabcdefabcdefabcdefabcdefabcdefabcd";
        let pull = |state, head_sha: &str| Pr {
            number: 12,
            state,
            url: "https://example.invalid/p/12".to_string(),
            title: "A change".to_string(),
            draft: false,
            mergeable: Mergeable::Yes,
            review: None,
            head: "feature".to_string(),
            base: "main".to_string(),
            head_sha: head_sha.to_string(),
            checks: Checks::of(Vec::new()),
        };
        let menu = |pr: Option<Pr>, tip: Option<&str>| {
            let lines = ship_lines(&standing(Some("origin/main"), 1, 0), true, false, false, PullRequest::of(pr.as_ref(), true, tip));
            (names(&lines), lines)
        };
        let only_the_old = ["ship-amend", "ship-push", "ship-pr-chip", "ship-recent-toggle", "ship-force"];
        let both = ["ship-amend", "ship-push", "ship-pr", "ship-pr-chip", "ship-recent-toggle", "ship-force"];
        // An open one is the one to look at, whatever the branch is at: there is no second to make beside it.
        assert_eq!(menu(Some(pull(PrState::Open, HELD)), Some(NEW)).0, only_the_old);
        // One that is over, and a branch that is where it left it: nothing new to make a pull request of, so the old one is all there is, as it was.
        for state in [PrState::Merged, PrState::Closed] {
            assert_eq!(menu(Some(pull(state, HELD)), Some(HELD)).0, only_the_old, "{state:?}, nothing new on the branch");
        }
        // One that is over, and a branch with a commit that it did not hold: Create is there beside the old one, whichever way it ended.
        for state in [PrState::Merged, PrState::Closed] {
            assert_eq!(menu(Some(pull(state, HELD)), Some(NEW)).0, both, "{state:?}, and the branch went on");
        }
        // What is not known is not guessed: no commit that it held (a reading with none), or no commit of the branch.
        assert_eq!(menu(Some(pull(PrState::Merged, "")), Some(NEW)).0, only_the_old);
        assert_eq!(menu(Some(pull(PrState::Merged, HELD)), None).0, only_the_old);
        // The same commit is the same in whatever case it is written: a branch that is at what the pull request held has nothing new, if one of them is in capitals.
        let capitals = LETTERS.to_uppercase();
        for state in [PrState::Merged, PrState::Closed] {
            assert_eq!(menu(Some(pull(state, LETTERS)), Some(capitals.as_str())).0, only_the_old, "{state:?}, the commit it held in capitals");
        }
        // A tip that is an empty word is no commit either: it is not a commit that the pull request did not hold, whichever way the pull request ended.
        for state in [PrState::Merged, PrState::Closed] {
            assert_eq!(menu(Some(pull(state, HELD)), Some("")).0, only_the_old, "{state:?}, and the branch has a tip with nothing in it");
            assert_eq!(PullRequest::of(Some(&pull(state, HELD)), true, Some("")), PullRequest::Made("12".to_string()), "{state:?}");
        }
        // The old one is shown as what it was, with how it ended at the end of its line; the new one can be chosen when nothing is going on.
        for (state, word) in [(PrState::Merged, "merged"), (PrState::Closed, "closed")] {
            let (_, lines) = menu(Some(pull(state, HELD)), Some(NEW));
            let old = lines.iter().find(|line| line.act == ShipDo::Chip).unwrap();
            assert_eq!((old.label.as_str(), old.meta.as_deref(), old.enabled), ("Pull request #12", Some(word), true));
            let create = lines.iter().find(|line| line.act == ShipDo::Pr).unwrap();
            assert!(create.enabled && create.label.starts_with("Create pull request") && create.meta.is_none());
        }
        // While git is at work the new one waits, as it does on a branch that has none.
        let busy = ship_lines(&standing(Some("origin/main"), 1, 0), false, false, false, PullRequest::of(Some(&pull(PrState::Closed, HELD)), true, Some(NEW)));
        assert!(!busy.iter().find(|line| line.act == ShipDo::Pr).unwrap().enabled);
        // And it is the same menu as before for the rest: a branch with no pull request, or none that can be made.
        assert_eq!(PullRequest::of(None, true, Some(NEW)), PullRequest::None);
        assert_eq!(PullRequest::of(None, false, None), PullRequest::Cannot);
        assert_eq!(PullRequest::of(Some(&pull(PrState::Open, HELD)), true, Some(NEW)), PullRequest::Made("12".to_string()));
    }

    #[test]
    fn the_first_push_says_what_it_does_in_its_tooltip_and_not_in_a_line_of_its_own() {
        let lines = ship_lines(&standing(None, 0, 0), true, false, false, PullRequest::None);
        let push = lines.iter().find(|line| line.act == ShipDo::Push).unwrap();
        let (title, hint) = push.tip.clone().unwrap();
        assert_eq!(title, "Push, and follow it");
        assert!(hint.unwrap().contains("follows"));
        assert!(push.meta.is_none(), "a branch that follows nothing has no count to say");
        let blocked = ship_lines(&standing(Some("origin/main"), 0, 0), true, false, false, PullRequest::None);
        let push = blocked.iter().find(|line| line.act == ShipDo::Push).unwrap();
        assert!(!push.enabled, "an up to date branch has nothing to push");
        assert_eq!(push.tip.clone().unwrap().0, "Nothing new to push: it is up to date", "and its tooltip says why");
    }

    #[test]
    fn while_git_is_at_work_the_lines_that_start_more_of_it_wait_and_the_force_push_needs_a_branch_that_follows() {
        let busy = ship_lines(&standing(Some("origin/main"), 2, 1), false, true, true, PullRequest::None);
        for line in &busy {
            let waits = matches!(line.act, ShipDo::Amend | ShipDo::Push | ShipDo::Pull | ShipDo::Pr | ShipDo::Force);
            assert_eq!(line.enabled, !waits, "{}", line.name);
        }
        assert!(busy[0].ticked && busy.iter().find(|line| line.act == ShipDo::Recent).unwrap().ticked, "what is switched on has its tick");
        let alone = ship_lines(&standing(None, 0, 0), true, false, false, PullRequest::None);
        assert!(!alone.iter().find(|line| line.act == ShipDo::Force).unwrap().enabled, "with nothing followed there is nothing to replace");
    }

    #[test]
    fn the_review_lines_of_the_menu_are_there_only_while_they_can_do_something() {
        let named = |review| super::review_lines(review).iter().map(|line| line.name).collect::<Vec<_>>();
        assert!(named((false, false)).is_empty(), "with nothing to do the menu has no review line");
        assert_eq!(named((true, false)), ["changes-viewed-all"]);
        assert_eq!(named((false, true)), ["changes-viewed-clear"]);
        assert_eq!(named((true, true)), ["changes-viewed-all", "changes-viewed-clear"]);
        let both = super::review_lines((true, true));
        assert_eq!((both[0].act, both[1].act), (super::ShipDo::MarkAllViewed, super::ShipDo::ClearViewed));
        for line in &both {
            assert!(line.enabled && !line.ticked && line.meta.is_none(), "{} is a plain line of the menu", line.name);
            assert!(line.tip.is_some(), "{} says what it does", line.name);
        }
    }

    #[test]
    fn force_push_and_changes_actions_gate_on_idle() {
        assert!(super::can_force_push(true, Some("origin/main")));
        assert!(!super::can_force_push(false, Some("origin/main")), "force push handler must not fire while busy");
        assert!(!super::can_force_push(true, None), "force push handler requires an upstream");
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_perf_tests.rs"]
mod ship_perf_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_head_tests.rs"]
mod ship_head_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_conflict_window_tests.rs"]
mod ship_conflict_window_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_cut_tests.rs"]
mod ship_cut_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_write_window_tests.rs"]
mod ship_write_window_tests;
#[cfg(test)]
#[path = "ship_path_tip_tests.rs"]
mod ship_path_tip_tests;



