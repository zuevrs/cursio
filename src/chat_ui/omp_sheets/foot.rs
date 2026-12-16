//! What the foot of a picker sheet gives up when the sheet is narrow (`fix200` t1, his b835). The foot is one row: the scope switch at the left, the keys that work in the
//! middle and the buttons at the right with the main one last. At a pane of 410 points the sheet of the sessions is 378 wide and has 346 inside; the row of a session of
//! another folder needed 356, so the main button ran out of the sheet and read `Ne`. Nothing gave way before. Now the row is measured the way the window draws it
//! (`parts`) and gives up, one step at a time and only as far as the room asks:
//!
//! 1. the keys in the middle (`keys_wanted`): they are the quiet words, were never drawn under 640 points, and are drawn at 640 and over only while nothing else has been given up;
//! 2. the button that has another way to do what it does (`Close`: Escape, the head's own close and a click beside the sheet all shut the sheet);
//! 3. the scope switch's words, one step shorter (`Scope::folder_short` and `all_short`, kept beside the whole words);
//! 4. and where even that is not enough (a sheet of four buttons, or a pane of 320 points), the buttons stand in rows of their own under the scope switch.
//!
//! The main button is never given up and its words are never cut: every button is as wide as its words, and a row that cannot hold them is made into two (`wrapped`).
//! `plan` is the rule as data, with its tests; `parts` is what measures.

use super::picker::{Action, Do};
use super::resume::Scope;
use crate::controls;
use gpui_kit::{FontWeight, SharedString, Window};

/// What a measure is trusted to: the words are shaped the way the window draws them, but the library's button and the track of the switch have lines and corners of their
/// own, and a row that fits to the point is not cut by a hair of rounding.
const SLACK: f32 = 4.0;

/// What the card keeps of its width for its own line: the foot has the rest, less its padding at each side.
const FRAME: f32 = 2.0;

/// The card width from which the keys are drawn at all, as it was before the mend: a sheet that wide has room for the foot and its keys (they may take two lines, as they did).
const KEYS_FROM: f32 = 640.0;

/// What a button takes besides its words: the padding of `widgets::button`, 14 points at each side.
const BUTTON_PAD: f32 = 28.0;

/// How big the words of a button are drawn. `widgets::button` asks the library's small button for 12.5 points, but the library sets the size of its own words on the line that
/// holds them (`button_text_size`: `text_sm`, seven eighths of a rem, 14 points at 100 per cent) and that is what is drawn. A measure at 12.5 was an eighth too narrow: the
/// window's own walk (`window_tests/omp_sheet_foot.rs`) found each button 5 to 14 points wider than the row was made for.
const BUTTON_TEXT: f32 = 14.0;

#[cfg(test)]
thread_local! {
    /// Whether this test thread asks for the foot as it was before `fix200`: one row whatever the room, and the keys from 640 points whatever else is drawn.
    static BEFORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether the foot drawn last on this test thread had its keys (`note_keys`, `keys_were_drawn`).
    static KEYS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The foot says whether it drew its keys, for a test that compares a wide sheet with what it was.
#[cfg(test)]
pub(super) fn note_keys(drawn: bool) {
    KEYS.with(|keys| keys.set(drawn));
}

/// Whether the foot that was drawn last had its keys in the middle.
#[cfg(test)]
pub(in crate::chat_ui) fn keys_were_drawn() -> bool {
    KEYS.with(std::cell::Cell::get)
}

/// The foot as it was before the mend, for a test that must see that its walk finds what was wrong (`window_tests/omp_sheet_foot.rs`): `plan` gives up nothing and the keys
/// are drawn from 640 points, until the guard is let go.
#[cfg(test)]
pub(in crate::chat_ui) fn the_foot_as_it_was() -> impl Drop {
    struct Before;
    impl Drop for Before {
        fn drop(&mut self) {
            BEFORE.with(|before| before.set(false));
        }
    }
    BEFORE.with(|before| before.set(true));
    Before
}

/// What the track of the scope switch takes besides the words of its two choices (`controls::segmented` and `segment`): the track's own padding at each side, the gap
/// between the choices, and for each choice the room at its sides and the margin of a point.
const TRACK_ROOM: f32 = 2.0 * controls::HAIR + controls::HAIR + 2.0 * (2.0 * controls::MD + 2.0);

/// What the foot is made of, as widths in design points.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Parts {
    /// How wide the scope switch is with its words whole, and how wide with the shorter ones; none where the sheet has no scope.
    pub scope: Option<(f32, f32)>,
    /// The buttons in their order, the main one last.
    pub buttons: Vec<Piece>,
}

/// One button of the foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Piece {
    pub width: f32,
    /// Whether the foot can do without it where there is no room: a button that has another way to do what it does (`gives_way`).
    pub gives_way: bool,
}

/// What the foot does about its room: each step is taken only when the steps before it were not enough.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Plan {
    /// The buttons that have another way are not drawn.
    pub gives_way: bool,
    /// The scope switch has its shorter words.
    pub short: bool,
    /// The buttons stand under the scope switch, in as many rows as they need.
    pub wrapped: bool,
}

/// Whether the foot may do without this button when it has no room for it: `Close` that is not the main button of its sheet. A sheet shuts with Escape, with the close
/// of its head and with a click beside it, so the button is the one way that can go.
pub(super) fn gives_way(action: &Action) -> bool {
    action.what == Do::Close && !action.primary
}

/// What of a card of `card` points is the foot's own: its width, less the padding of the foot at each side and the line of the card.
pub(super) fn room_of(card: f32) -> f32 {
    card - 2.0 * controls::LG - FRAME
}

/// How wide the row is when it is one row (`PickerSheet::foot`) and the keys are not in it: the scope switch, the room of the keys (a child of the row whether it has words or not,
/// so that its gap is always there) and the buttons that stay, with a gap of `controls::MD` between these three and of `controls::SM` between the buttons.
fn row_width(parts: &Parts, plan: Plan) -> f32 {
    let kept: Vec<f32> = parts.buttons.iter().filter(|piece| !(plan.gives_way && piece.gives_way)).map(|piece| piece.width).collect();
    let buttons = kept.iter().sum::<f32>() + kept.len().saturating_sub(1) as f32 * controls::SM;
    let scope = parts.scope.map(|(whole, short)| if plan.short { short } else { whole });
    let children = 2 + usize::from(scope.is_some());
    scope.unwrap_or(0.0) + buttons + (children - 1) as f32 * controls::MD
}

/// What the foot gives up in `room` points (`room_of`). The keys are not in the count: they are the first to go (`keys_wanted`), so what stays is decided as if they were not
/// there.
pub(super) fn plan(room: f32, parts: &Parts) -> Plan {
    #[cfg(test)]
    {
        if BEFORE.with(std::cell::Cell::get) {
            return Plan::default();
        }
    }
    let room = room - SLACK;
    let fits = |plan: Plan| row_width(parts, plan) <= room;
    let mut plan = Plan::default();
    if !fits(plan) && parts.buttons.iter().any(|piece| piece.gives_way) {
        plan.gives_way = true;
    }
    if !fits(plan) && parts.scope.is_some() {
        plan.short = true;
    }
    if !fits(plan) {
        plan.wrapped = true;
    }
    plan
}

/// Whether the keys are drawn in the middle of a card `width` points wide that `plan` left as it was: from 640 points as before, and only while nothing else was given up,
/// since the keys are the first to go and a foot that had to give up a button or words has no room to spare.
pub(super) fn keys_wanted(width: f32, plan: Plan) -> bool {
    width >= KEYS_FROM && plan == Plan::default()
}

/// How wide `text` is when the window draws it at `size` design points and `weight`, in design points.
fn text_width(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    let line = window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(size), &[run], None);
    crate::scale::design(f32::from(line.width))
}

/// How wide a button is as `widgets::button` draws it: its words and the room at its two sides. The window's walk reads it too, to see that the drawn button is as wide as
/// this says (`window_tests/omp_sheet_foot.rs`).
pub(in crate::chat_ui) fn button_width(window: &Window, label: &str) -> f32 {
    text_width(window, label, BUTTON_TEXT, crate::theme::medium()) + BUTTON_PAD
}

/// How wide the scope switch is with the words of `folder` and `all`: its track and the room of its two choices (`controls::segmented`).
fn scope_width(window: &Window, folder: &str, all: &str) -> f32 {
    text_width(window, folder, 12.5, crate::theme::medium()) + text_width(window, all, 12.5, crate::theme::medium()) + TRACK_ROOM
}

/// The foot as `actions` make it (the scope is drawn by `scope`, not as a button): how wide each part is.
pub(super) fn parts(window: &Window, scope: Option<Scope>, actions: &[Action]) -> Parts {
    Parts {
        scope: scope.map(|scope| {
            (scope_width(window, scope.folder_label(), scope.all_label()), scope_width(window, scope.folder_short(), scope.all_short()))
        }),
        buttons: actions
            .iter()
            .filter(|action| action.what != Do::Scope)
            .map(|action| Piece { width: button_width(window, &action.label), gives_way: gives_way(action) })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The foot of the window of the sessions as a session of this folder has it: `Close`, `New tab` and `Resume`, and the scope switch.
    fn resume() -> Parts {
        Parts { scope: Some((200.0, 115.0)), buttons: vec![Piece { width: 61.0, gives_way: true }, Piece { width: 75.0, gives_way: false }, Piece { width: 72.0, gives_way: false }] }
    }

    /// A sheet that has no scope: `Close` and a main button.
    fn plain() -> Parts {
        Parts { scope: None, buttons: vec![Piece { width: 61.0, gives_way: true }, Piece { width: 117.0, gives_way: false }] }
    }

    /// The rooms at which the plan changes, found by walking down from a wide one in steps of a hundredth: where `Close` goes, where the scope shortens, where the
    /// buttons are put under it.
    fn thresholds(parts: &Parts) -> (Option<f32>, Option<f32>, Option<f32>) {
        let (mut close, mut short, mut wrapped) = (None, None, None);
        let mut room = 1200.0_f32;
        while room > 0.0 {
            let plan = plan(room, parts);
            if plan.gives_way && close.is_none() {
                close = Some(room);
            }
            if plan.short && short.is_none() {
                short = Some(room);
            }
            if plan.wrapped && wrapped.is_none() {
                wrapped = Some(room);
            }
            room -= 0.01;
        }
        (close, short, wrapped)
    }

    #[test]
    fn where_there_is_room_nothing_is_given_up() {
        assert_eq!(plan(1000.0, &resume()), Plan::default());
        assert_eq!(plan(1000.0, &plain()), Plan::default());
    }

    #[test]
    fn a_row_that_fits_to_the_point_stays_whole_and_one_point_short_of_it_lets_close_go() {
        // 200 + 61 + 75 + 72 and two gaps of 8 between the buttons, and two of 12 between the three parts of the row, and the slack.
        let whole = 200.0 + 61.0 + 75.0 + 72.0 + 2.0 * controls::SM + 2.0 * controls::MD;
        assert_eq!(plan(whole + SLACK, &resume()), Plan::default());
        assert_eq!(plan(whole + SLACK - 0.5, &resume()), Plan { gives_way: true, short: false, wrapped: false });
    }

    #[test]
    fn the_steps_come_in_the_order_close_then_the_scope_then_the_rows_and_each_only_when_the_ones_before_it_did_not_suffice() {
        let (close, short, wrapped) = thresholds(&resume());
        let (close, short, wrapped) = (close.expect("close goes"), short.expect("the scope shortens"), wrapped.expect("the rows"));
        assert!(close > short && short > wrapped, "Close first, then the words of the scope, then the rows: {close} {short} {wrapped}");
        // Between the steps the plan has only the steps that were needed.
        assert_eq!(plan((close + short) / 2.0, &resume()), Plan { gives_way: true, short: false, wrapped: false });
        assert_eq!(plan((short + wrapped) / 2.0, &resume()), Plan { gives_way: true, short: true, wrapped: false });
        assert_eq!(plan(wrapped - 1.0, &resume()), Plan { gives_way: true, short: true, wrapped: true });
        // A step is never taken back at a smaller room.
        let mut last = Plan::default();
        let mut room = 1200.0_f32;
        while room > 0.0 {
            let now = plan(room, &resume());
            assert!(now.gives_way >= last.gives_way && now.short >= last.short && now.wrapped >= last.wrapped, "{room}: {last:?} then {now:?}");
            last = now;
            room -= 1.0;
        }
    }

    #[test]
    fn the_main_button_is_never_given_up_whatever_the_room() {
        for parts in [resume(), plain()] {
            for room in [1000.0, 400.0, 300.0, 250.0, 100.0, 0.0] {
                let plan = plan(room, &parts);
                let kept: Vec<&Piece> = parts.buttons.iter().filter(|piece| !(plan.gives_way && piece.gives_way)).collect();
                assert_eq!(kept.last().copied(), parts.buttons.last(), "{room}: the main button, the last, stays: {plan:?}");
                assert!(parts.buttons.last().is_some_and(|main| !main.gives_way), "the main button is the last and cannot give way");
            }
        }
    }

    #[test]
    fn a_sheet_without_a_scope_never_shortens_one_and_goes_to_rows_only_after_close() {
        let (close, short, wrapped) = thresholds(&plain());
        assert!(close.is_some() && short.is_none() && wrapped.is_some(), "{close:?} {short:?} {wrapped:?}");
        assert!(close > wrapped);
        // Close and a main button of 117 points are 186 with their gap and 198 with the row's own, so that 202 is the room with the slack; without Close it is 129 and 133.
        assert_eq!(plan(202.0, &plain()), Plan::default());
        assert_eq!(plan(140.0, &plain()), Plan { gives_way: true, short: false, wrapped: false });
        assert_eq!(plan(130.0, &plain()), Plan { gives_way: true, short: false, wrapped: true });
    }

    #[test]
    fn a_button_that_does_not_give_way_is_never_dropped_even_where_it_is_called_close() {
        // The only button of a sheet: `Close` that is its main one stays, and a sheet of it alone fits anywhere a sheet can be.
        let only = Parts { scope: None, buttons: vec![Piece { width: 61.0, gives_way: false }] };
        assert_eq!(plan(1000.0, &only), Plan::default());
        let plan = plan(40.0, &only);
        assert!(!plan.gives_way, "{plan:?}");
    }

    #[test]
    fn the_keys_are_drawn_from_640_points_as_they_were_and_only_while_nothing_else_was_given_up() {
        assert!(keys_wanted(640.0, Plan::default()));
        assert!(keys_wanted(828.0, Plan::default()));
        assert!(!keys_wanted(639.5, Plan::default()), "a narrow card never had them");
        for given_up in [Plan { gives_way: true, ..Plan::default() }, Plan { short: true, ..Plan::default() }, Plan { wrapped: true, ..Plan::default() }] {
            assert!(!keys_wanted(900.0, given_up), "the keys go before anything else does: {given_up:?}");
        }
    }

    #[test]
    fn the_keys_go_before_close_does() {
        // Where the plan has to let `Close` go, the keys are already gone: no width draws the keys beside a foot that gave something up.
        let parts = resume();
        let mut room = 1200.0_f32;
        while room > 0.0 {
            let plan = plan(room, &parts);
            if plan != Plan::default() {
                assert!(!keys_wanted(room + 34.0, plan), "{room}: {plan:?}");
            }
            room -= 1.0;
        }
    }

    #[test]
    fn the_room_of_a_card_is_what_the_padding_and_the_line_leave() {
        assert_eq!(room_of(378.0), 378.0 - 32.0 - FRAME);
    }

    #[test]
    fn the_shorter_words_are_the_scopes_own_and_are_shorter() {
        for scope in [Scope::Folder, Scope::All] {
            assert!(scope.folder_short().len() < scope.folder_label().len() && scope.all_short().len() < scope.all_label().len());
        }
    }
}
