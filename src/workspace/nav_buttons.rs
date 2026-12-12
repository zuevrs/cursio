//! The capsule of Back and Forward in the top bar and in the head of the list of tabs (b4145; Rex Beta draws a capsule of two halves, a chevron that points left and a chevron that
//! points right, behind a switch that is off at rest). Its halves walk the places of the window as the keys `⌥⌘[` and `⌥⌘]` do (`nav_history.rs`: a place is a tab, the pane that had the
//! keyboard in it and the file over it): a press is one step, the same step. There is ONE switch for both stands of the capsule, `nav_buttons`, off until the file or Settings says
//! otherwise, so a window at rest shows none; the palette has the same switch as `Show back and forward buttons` (the row of Settings is `Back and forward`).
//!
//! The capsule stands in the bar's row where no list is beside it (the tabs along the top, a list that is put away or hides itself) and in the head of the list where one is (`side_column`):
//! never in both. A half is dim while there is no place that way, and takes no press then.
//!
//! A press that is HELD for `HOLD` goes nowhere: it lists the places that way instead, the nearest first, each by the name of its tab and the pane that had the keyboard in it, and a row goes
//! straight to its place. While a run of steps goes on a small badge on the capsule says how many steps the run has taken; it stays for `WALK` after the last step, however the step
//! was made (a half, a key, a row of the palette).

use super::*;
use crate::design;
use crate::keymap::live::tip_keys;
use std::time::{Duration, Instant};

/// How long a half is held before it lists the places instead of going one step.
pub(super) const HOLD: Duration = Duration::from_millis(400);

/// How long a walk lasts after its last press: the badge with the count of its steps stays that long.
pub(super) const WALK: Duration = Duration::from_millis(2000);

/// The id that tells the badge's fade from the number chips of the tabs (`tab_numbers::chip_named`): no tab has a place that high.
const BADGE_ID: u64 = 1 << 40;

/// The most that the badge says: a run that is longer has taken more steps than a chip of two digits has room to count.
const BADGE_MOST: u32 = 99;

/// A run of presses and the steps it has taken. A press that comes less than `WALK` after the one before it goes on the run; one that comes later begins another.
#[derive(Default)]
pub(super) struct Walk {
    steps: u32,
    last: Option<Instant>,
}

impl Walk {
    /// A press at `now`; `moved` says whether it went anywhere (a press at the end of the places is a press and takes no step).
    pub(super) fn press(&mut self, now: Instant, moved: bool) {
        if self.last.is_none_or(|last| now.saturating_duration_since(last) >= WALK) {
            self.steps = 0;
        }
        self.steps = self.steps.saturating_add(u32::from(moved));
        self.last = Some(now);
    }

    /// The count that the badge says at `now`: the steps of the run while it lasts, and none before a step was taken or once `WALK` has passed since the last press.
    pub(super) fn badge(&self, now: Instant) -> Option<u32> {
        let last = self.last?;
        (self.steps > 0 && now.saturating_duration_since(last) < WALK).then_some(self.steps)
    }

    /// How long from `now` until the badge is gone: none when it is not up.
    pub(super) fn gone_in(&self, now: Instant) -> Option<Duration> {
        let last = self.last?;
        (self.steps > 0).then(|| (last + WALK).saturating_duration_since(now)).filter(|left| !left.is_zero())
    }
}

/// The half that is held down: which it is, the number of the press (a timer asks whether the press it was made for is still the one that is held) and whether the menu has come of
/// it, which makes the end of the press go nowhere.
#[derive(Clone, Copy)]
struct Held {
    forward: bool,
    press: u64,
    listed: bool,
}

/// What the window keeps for the capsule: the run that is going on, and the press that is held.
#[derive(Default)]
pub(super) struct Buttons {
    pub(super) walk: Walk,
    held: Option<Held>,
    presses: u64,
}

/// How much room the capsule takes in the bar's row at the most: its two halves side by side in a plate as thick as the strip's capsules along the top, the thickest plate there is (`bar_group`,
/// `rhythm::plate_width`).
pub(super) fn room() -> f32 {
    design::rhythm::plate_width(2, design::top_row().strip.capsule)
}

impl Workspace {
    /// Whether the capsule is drawn at all: the switch is on. The window of an agent taken out of another has the bar and the list, and so the capsule, as the first window has it.
    pub(super) fn nav_buttons_shown(&self) -> bool {
        self.config.nav_buttons
    }

    /// The capsule: the half that goes back, the half that goes forward, and the badge of the run that is going on while there is one. None while the switch is off.
    pub(super) fn nav_capsule(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.nav_buttons_shown() {
            return None;
        }
        let steps = self.nav.buttons.walk.badge(widgets::now()).map(|steps| u8::try_from(steps.min(BADGE_MOST)).unwrap_or(u8::MAX));
        let badge = steps.map(|steps| super::tab_numbers::chip_named("nav-steps".to_string(), BADGE_ID, steps, 0, self.theme));
        self.bar_group("bar-capsule-nav", super::bar_capsules::Holding::Capsule, [Some(self.nav_half(false, cx)), Some(self.nav_half(true, cx)), badge])
    }

    /// One half of the capsule. It is dim while `nav_can` says there is no place that way, and then has no press; the tip says what a press does and what a hold does.
    fn nav_half(&self, forward: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let can = self.nav_can(forward);
        let (name, icon, label, keys) = if forward {
            ("nav-forward", assets::CHEVRON_RIGHT, tr!("Forward"), tip_keys("go-forward", "\u{2325}\u{2318}]"))
        } else {
            ("nav-back", assets::CHEVRON_LEFT, tr!("Back"), tip_keys("go-back", "\u{2325}\u{2318}["))
        };
        let button = controls::bar_button(name, icon, theme)
            .in_plate(true)
            .icon_size(controls::ICON_SMALL)
            .disabled(!can)
            .when(self.sidebar.menu.is_none() && self.mark_menu.is_none(), |button| {
                button.tooltip(widgets::tip(label, Some(tr!("Hold to list the places")), keys, theme))
            });
        let button = if can {
            button
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, window, cx| this.nav_hold_begin(forward, event.position, window, cx)))
                .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &gpui_kit::MouseUpEvent, _, _| this.nav_hold_end()))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.nav_press(forward, window, cx)))
        } else {
            button
        };
        probe::named(button, move || name.to_string()).into_any_element()
    }

    /// The pointer went down on a half: the press is held from now, and if it still is `HOLD` later the menu of the places opens where the pointer is.
    pub(super) fn nav_hold_begin(&mut self, forward: bool, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.nav.buttons.presses += 1;
        let press = self.nav.buttons.presses;
        self.nav.buttons.held = Some(Held { forward, press, listed: false });
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            let _ = this.update_in(cx, |this, window, cx| this.nav_hold_passed(press, at, window, cx));
        })
        .detach();
    }

    /// `HOLD` has passed since the press `press` began: if it is still the one that is held, the places are listed, and its end will go nowhere.
    fn nav_hold_passed(&mut self, press: u64, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.nav.buttons.held.as_mut().filter(|held| held.press == press && !held.listed) else { return };
        let forward = held.forward;
        // The hold menu stands under its button and clear of it, where every menu of the bar does, and not at the pointer, which is on the button (Rex Beta's is 4 under it, 0x1000bf9f0).
        let at = gpui_kit::point(at.x, self.bar_menu_y(window));
        let listed = self.open_nav_menu(forward, at, window, cx);
        if let Some(held) = self.nav.buttons.held.as_mut().filter(|_| listed) {
            held.listed = true;
        }
    }

    /// The pointer was let go away from the half it went down on: nothing is held, and no step is taken.
    pub(super) fn nav_hold_end(&mut self) {
        self.nav.buttons.held = None;
    }

    /// A press on a half ended on it: one step that way, as the key takes, unless the hold of it opened the menu, which took the press for itself.
    pub(super) fn nav_press(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav.buttons.held.take().is_some_and(|held| held.listed) {
            return;
        }
        self.nav_go(forward, window, cx);
    }

    /// The menu of the places that way: a row for each, the nearest first, by the name of the tab and what says where in it. Whether it was opened (it is not where there is no place).
    fn open_nav_menu(&mut self, forward: bool, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let rows = self.nav_rows(forward, cx);
        if rows.is_empty() {
            return false;
        }
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(236.0)).max_h(px(340.0)).scrollable(true);
            for (position, (index, title, detail)) in rows.iter().cloned().enumerate() {
                let this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(super::sidebar::closed_line(&title, &detail, theme), move || format!("nav-menu-{position}")))
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.nav_menu_do(index, window, cx)).ok();
                        }),
                );
            }
            menu
        });
        self.show_tab_menu("nav-menu", None, at, popup, window, cx);
        true
    }

    /// Asks for a frame when the badge is due to go: a press that begins or goes on a run lets the badge stay `WALK` more. The capsule's badge and the one that stands over the panes
    /// where the capsule is not drawn (`place_back.rs`) go at the same time, so it asks either way.
    pub(super) fn keep_walk_badge(&mut self, cx: &mut Context<Self>) {
        let Some(left) = self.nav.buttons.walk.gone_in(widgets::now()) else { return };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left + Duration::from_millis(20)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_millis(millis)
    }

    #[test]
    fn a_run_of_presses_counts_the_steps_it_took_and_the_badge_stays_two_seconds_after_the_last() {
        let mut walk = Walk::default();
        assert_eq!(walk.badge(at(0)), None, "before any press there is nothing to count");
        walk.press(at(0), true);
        walk.press(at(500), true);
        walk.press(at(1000), true);
        assert_eq!(walk.badge(at(1000)), Some(3), "three presses, three steps");
        assert_eq!(walk.badge(at(2999)), Some(3), "the badge stays until two seconds after the last press");
        assert_eq!(walk.badge(at(3000)), None, "and is gone at two seconds");
        assert_eq!(walk.gone_in(at(1000)), Some(WALK), "from the last press it is due to go in the walk's time");
        assert_eq!(walk.gone_in(at(2500)), Some(Duration::from_millis(500)));
        assert_eq!(walk.gone_in(at(3000)), None, "once it is gone nothing is due");
    }

    #[test]
    fn a_press_within_the_walk_goes_on_the_run_and_one_after_it_begins_another() {
        let mut walk = Walk::default();
        walk.press(at(0), true);
        walk.press(at(1900), true);
        assert_eq!(walk.badge(at(1900)), Some(2), "a press 1.9 s after the last is the same run");
        walk.press(at(3800), true);
        assert_eq!(walk.badge(at(3800)), Some(3), "and each press moves the end of the walk on");
        walk.press(at(6000), true);
        assert_eq!(walk.badge(at(6000)), Some(1), "a press 2.2 s after the last begins a run of its own: one step");
    }

    #[test]
    fn a_press_that_went_nowhere_is_no_step_and_a_run_of_such_presses_says_nothing() {
        let mut walk = Walk::default();
        walk.press(at(0), false);
        walk.press(at(300), false);
        assert_eq!(walk.badge(at(300)), None, "no step was taken, so there is no count to say");
        assert_eq!(walk.gone_in(at(300)), None);
        walk.press(at(600), true);
        walk.press(at(900), false);
        assert_eq!(walk.badge(at(900)), Some(1), "a press at the end of the places keeps the run going and adds no step");
        assert_eq!(walk.gone_in(at(900)), Some(WALK), "and holds the badge for the walk's time more");
    }
}
