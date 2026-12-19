//! The Changes tab with a diff in it (his A1089a, way B of the sessions study): the list of the changed files and the diff of the one that is looked at stand in the body of the tab. The
//! diff is at the right of the list where the panel is wide enough for both (`changes_columns`), under it where the panel is narrow and high, and alone in the tab where it is neither: the cross
//! of its head, or Esc, puts it away and the list is there again. The change is no card over the panes: the panel is the card, so the Thread keeps the room it has whatever is looked at and
//! nothing a pane shows is ever covered. The sums come first and are tested with no window; the drawing is `Workspace::changes_body`.

use super::*;
use crate::workspace::files_panel::{CHANGES_LIST_PAD, CHANGES_SWITCH};
use crate::workspace::files_view::DOCK_HEAD;

/// The line between the list and the diff, in points.
pub(in crate::workspace) const HAIRLINE: f32 = 1.0;
/// How wide the list is while the diff stands at its right: the switch of the scopes and the room round it, and a little over. It is the same whatever the panel is.
pub(in crate::workspace) const LIST_WIDTH: f32 = 260.0;
const _: () = assert!(LIST_WIDTH >= CHANGES_SWITCH + 2.0 * CHANGES_LIST_PAD + 2.0, "the list beside the diff holds the switch of the scopes");
/// The least that the diff has beside the list: its head, the two numbers of a line and about forty letters of code.
pub(in crate::workspace) const BESIDE_DIFF_LEAST: f32 = 400.0;
/// How wide the panel is from where the diff stands beside the list.
pub(in crate::workspace) const BESIDE_LEAST: f32 = LIST_WIDTH + HAIRLINE + BESIDE_DIFF_LEAST;
/// What the list keeps when the diff is under it (its scope bar and two rows), and what the diff keeps under the list (a head and a few lines).
pub(in crate::workspace) const UNDER_LIST_LEAST: f32 = 170.0;
pub(in crate::workspace) const UNDER_DIFF_LEAST: f32 = 240.0;
/// How high the body of the tab must be for the two to stand one over the other: below it the diff has the tab alone.
pub(in crate::workspace) const UNDER_LEAST_HEIGHT: f32 = UNDER_LIST_LEAST + HAIRLINE + UNDER_DIFF_LEAST;
/// How much of the height the list has over the diff, where there is more than the two least.
const UNDER_LIST_SHARE: f32 = 0.4;

/// What the body of the Changes tab shows in the room it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) enum Changes {
    /// No change is looked at: the list in all of the tab.
    List,
    /// The list at the left, `list` wide, and the diff at its right.
    Beside { list: f32 },
    /// The list over the diff, `list` high: a panel too narrow for them to stand side by side and high enough for both.
    Under { list: f32 },
    /// The diff in all of the tab: a panel that is narrow and low. Its cross, or Esc, brings the list back.
    Diff,
}

impl Changes {
    /// The word that a scripted run reads.
    fn word(self) -> &'static str {
        match self {
            Changes::List => "list",
            Changes::Beside { .. } => "beside",
            Changes::Under { .. } => "under",
            Changes::Diff => "alone",
        }
    }
}

/// How the body of the Changes tab is shared in a panel `panel` wide whose body (the panel less its head) is `body` high, and whether a change is looked at. Side by side from `BESIDE_LEAST`;
/// one over the other from `UNDER_LEAST_HEIGHT` of height, the list with `UNDER_LIST_SHARE` of it and never less than its least nor so much that the diff has less than its own; else the diff alone.
pub(in crate::workspace) fn changes_columns(panel: f32, body: f32, diff_open: bool) -> Changes {
    if !diff_open {
        return Changes::List;
    }
    if panel >= BESIDE_LEAST {
        return Changes::Beside { list: LIST_WIDTH };
    }
    if body >= UNDER_LEAST_HEIGHT {
        let list = (body * UNDER_LIST_SHARE).clamp(UNDER_LIST_LEAST, body - HAIRLINE - UNDER_DIFF_LEAST).floor();
        return Changes::Under { list };
    }
    Changes::Diff
}

/// The boxes of the two parts in a tab `panel` wide and `body` high, as `(width, height)` of the list and of the diff; a part that is not drawn is `(0, 0)`.
pub(in crate::workspace) fn changes_parts(how: Changes, panel: f32, body: f32) -> ((f32, f32), (f32, f32)) {
    match how {
        Changes::List => ((panel, body), (0.0, 0.0)),
        Changes::Beside { list } => ((list, body), (panel - list - HAIRLINE, body)),
        Changes::Under { list } => ((panel, list), (panel, body - list - HAIRLINE)),
        Changes::Diff => ((0.0, 0.0), (panel, body)),
    }
}

/// What a change that is looked at was drawn as in the last frame: the panel's width, the height of its body and how they were shared. A scripted run reads it, and the keyboard that the
/// diff holds is let go of when none was drawn (`Workspace::change_is_in_panel`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct ChangeSeen {
    pub(in crate::workspace) panel: f32,
    pub(in crate::workspace) body: f32,
    pub(in crate::workspace) how: Changes,
}

impl ChangeSeen {
    /// The line of the description of the window: how the tab was shared and how large each part was.
    pub(in crate::workspace) fn said(&self) -> String {
        let (list, diff) = changes_parts(self.how, self.panel, self.body);
        format!(
            "change: in the panel | {} | panel {:.0} | list {:.0}x{:.0} | diff {:.0}x{:.0}\n",
            self.how.word(),
            self.panel,
            list.0,
            list.1,
            diff.0,
            diff.1
        )
    }
}

impl Workspace {
    /// The body of the Changes tab in `rect`, the room of the whole panel: the list alone while no change is looked at, and with one the list and the diff as `changes_columns` shares the tab.
    /// The diff's own element holds the keys of the change (`render_peek`), so a diff beside the list is read, scrolled, commented and sent to the agent as it was over the panes.
    pub(in crate::workspace) fn changes_body(&self, rect: Rect, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        // The repositories of the Thread listed together: no change is looked at beside it (it is put away when they are asked for), and the list is all there is (`repo_changes.rs`).
        if self.repos_together() {
            self.files.change_seen.set(None);
            return self.repos_overview(rect.w, window, cx);
        }
        let body = (rect.h - DOCK_HEAD).max(0.0);
        let how = changes_columns(rect.w, body, self.card_peeking());
        self.files.change_seen.set((how != Changes::List).then_some(ChangeSeen { panel: rect.w, body, how }));
        let theme = self.theme;
        let line = crate::design::line(&theme, crate::design::Tone::Panel);
        let (_, diff_box) = changes_parts(how, rect.w, body);
        let slot = |element: gpui_kit::AnyElement| {
            probe::named(div().id("changes-diff").flex_1().min_w_0().min_h_0().flex().flex_col().child(element), || "changes-diff".to_string())
        };
        match how {
            Changes::List => self.card_changes(rect.w, rect.h, window, cx),
            Changes::Diff => div().flex_1().min_h_0().flex().flex_col().child(slot(self.render_peek(diff_box, window, cx))).into_any_element(),
            Changes::Beside { list } => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_row()
                .child(div().w(px(list)).flex_none().min_h_0().flex().flex_col().child(self.card_changes(list, rect.h, window, cx)))
                .child(div().w(px(HAIRLINE)).h_full().flex_none().bg(line))
                .child(slot(self.render_peek(diff_box, window, cx)))
                .into_any_element(),
            // The list is asked as the height of "the card, its head too" (`ship_view::one_column`), so the head that is not over this part is added.
            Changes::Under { list } => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(div().h(px(list)).flex_none().min_h_0().flex().flex_col().child(self.card_changes(rect.w, list + DOCK_HEAD, window, cx)))
                .child(div().h(px(HAIRLINE)).w_full().flex_none().bg(line))
                .child(slot(self.render_peek(diff_box, window, cx)))
                .into_any_element(),
        }
    }

    /// Whether the change that is looked at is one that the next frame draws in the panel: the panel is open with room, on its Changes tab. What holds the keyboard for it (`peek_focus`) is kept
    /// only while this is so; a window that has not drawn it yet (a change that was just asked for) counts, because this reads the state and not the last picture.
    pub(in crate::workspace) fn change_is_in_panel(&self, window: &Window) -> bool {
        self.card_peeking() && self.files.open && self.files.card.view == View::Changes && self.dock_drawn(window)
    }

    /// A change is asked for (`card_peek`, `card_peek_past`, `card_peek_commit`): the panel is where it is looked at, so the panel is shown on its Changes tab. A panel that is shut opens, one that
    /// shows the Files or a plugin's page turns to the changes, and nothing else is put away. A window that has no room for the panel says so, as the key that opens it does: the change waits in the
    /// state and is drawn when the window is wide enough.
    pub(in crate::workspace) fn files_for_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_open = self.files.open;
        self.card_open(View::Changes, window, cx);
        if was_open {
            self.say_if_no_room(window, cx);
        }
    }
}
