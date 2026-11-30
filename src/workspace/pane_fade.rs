//! The fade of the panes that are not in front (`fade_inactive`, `fade_amount`, `fade_window_inactive`, item t2 of `build107_rex_p1a_panes_focus_and_fade`;
//! Tern's "Fade inactive panes: Surface & Content" and "Fade panes for inactive windows"). A pane that does not have the tab's keyboard is drawn a little
//! less clear, so that the one that does stands out without a line round it:
//!
//! - the SURFACE is the pane's own frame, its head with the name, the chips and the buttons, and the tone it stands on;
//! - the CONTENT is what is in the pane, the program's screen or the Thread.
//!
//! Neither is a grey laid over the pane: the part is drawn with less of its own colour (`opacity`), so it goes toward what is behind it, the tone of the
//! card, in every look and on a glass window alike. The pane that has the keyboard is never faded, nor is a pane that asks the person for something (an agent
//! that waits, a question, a sheet), whatever else is set; a window that is not in front fades EVERY pane with `fade_window_inactive` (what is set for the
//! panes, or the content when nothing is). What is asked is worked out here as data (`wanted`), the memory of where each pane is on its way (`Looks`) is
//! looked at once a frame, and a frame is asked for only while a pane is on its way: a fade that has come is a constant and costs the frame nothing.

use super::*;
use crate::config::FadeInactive;
use std::time::{Duration, Instant};

/// How long a pane takes to go from clear to faded, or back: one short fade, about 120 ms (A669, `build201_tabs_calm` t3: a keyboard move inside a tab is quiet; it
/// was 180 ms beside a strip that is gone). With the settings at their defaults a pane that is not in front fades, in both parts, by 0.3.
pub(super) const FADE_TIME: Duration = Duration::from_millis(120);

/// How much of a pane is taken away, from 0 (all of it is drawn) up to the amount of the setting.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Fade {
    /// Of the frame, the head and the tone of the pane.
    pub(super) surface: f32,
    /// Of what the pane holds.
    pub(super) content: f32,
}

impl Fade {
    pub(super) const NONE: Fade = Fade { surface: 0.0, content: 0.0 };

    fn mix(self, to: Fade, along: f32) -> Fade {
        let step = |from: f32, to: f32| from + (to - from) * along;
        Fade { surface: step(self.surface, to.surface), content: step(self.content, to.content) }
    }

    pub(super) fn is_none(self) -> bool {
        self == Fade::NONE
    }
}

/// What the settings say, read at the moment of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rule {
    pub(super) mode: FadeInactive,
    /// From `config::fade_amount_of`: always in range.
    pub(super) amount: f32,
    pub(super) window: bool,
}

impl Rule {
    /// Whether anything is to fade at all: with `fade_inactive = "none"` and the window's fade off nothing is, and the frame does not look.
    pub(super) fn is_off(&self) -> bool {
        self.mode == FadeInactive::None && !self.window
    }
}

/// What the decision reads of one pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    /// The pane has the keyboard of the tab in front.
    pub(super) in_front: bool,
    /// The pane asks the person for something: an agent waits for him, a question or a sheet is open in it.
    pub(super) asks: bool,
}

/// What a pane is to be at, by the settings and the facts, once its way is over.
pub(super) fn wanted(rule: Rule, facts: Facts, window_in_front: bool) -> Fade {
    if rule.is_off() || facts.asks {
        return Fade::NONE;
    }
    let by = if !window_in_front && rule.window {
        // A window that is away fades every pane, the one that has the keyboard too. Where the panes are set to fade nothing, the window's fade is the
        // content's: a setting that did nothing on its own would be a switch that is broken.
        Some(if rule.mode == FadeInactive::None { FadeInactive::Content } else { rule.mode })
    } else if facts.in_front {
        None
    } else {
        Some(rule.mode)
    };
    match by {
        Some(mode) => Fade { surface: if mode.surface() { rule.amount } else { 0.0 }, content: if mode.content() { rule.amount } else { 0.0 } },
        None => Fade::NONE,
    }
}

/// A pane's way from what it was to what it is to be: since when, and from where.
#[derive(Clone, Copy, Debug)]
struct Way {
    from: Fade,
    to: Fade,
    at: Instant,
}

impl Way {
    fn resting_at(fade: Fade, at: Instant) -> Way {
        Way { from: fade, to: fade, at }
    }

    fn progress(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.at).as_secs_f32() / FADE_TIME.as_secs_f32()).clamp(0.0, 1.0)
    }

    fn shown(&self, now: Instant) -> Fade {
        if self.from == self.to {
            return self.to;
        }
        self.from.mix(self.to, crate::widgets::settle(self.progress(now)))
    }

    fn is_over(&self, now: Instant) -> bool {
        self.from == self.to || self.progress(now) >= 1.0
    }
}

/// Where each pane of the tab in front is on its way, kept between frames. A pane that the memory has not seen begins where it is to be: a tab that
/// comes to the front, or a pane that is new, is not faded in, and neither is the first frame of a window.
#[derive(Default)]
pub(super) struct Looks {
    panes: std::collections::HashMap<PaneId, Way>,
    moving: bool,
    /// The window was not in front at the last frame, and no script drives it. It is its own word and not the fade's: the line round the pane that has the keyboard asks it
    /// whatever the fade is set to.
    away: bool,
}

/// How much of its strength the line round the pane that has the keyboard keeps in a window that is not in front: Rex Beta draws it at 0.35 of what it draws in front.
pub(super) const AWAY_LINE: f32 = 0.35;

/// Whether a script drives this window (`CURSIO_SCRIPT`): the e2e suite and the golden check, which draw offscreen windows that never get the keyboard. It asks with
/// the imported `var`: the words test reads the argument of that as the name of a variable, and the argument of `env::var_os` as an English text of the window.
fn driven_by_a_script() -> bool {
    use std::env::var;
    static DRIVEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DRIVEN.get_or_init(|| var("CURSIO_SCRIPT").is_ok())
}

/// Whether the line takes the window as in front for want of a word: a script drives it and has not said how it stands (`told` is `notify::pretended_active`). A scene that says `active no`
/// is believed, and its pictures show the quiet line; one that says nothing keeps the whole one, as every picture of a split tab did before the line had a quiet state.
pub(super) fn driven(script: bool, told: Option<bool>) -> bool {
    script && told.is_none()
}

impl Looks {
    /// Looks at the panes of the tab in front once a frame: `wanted` is what each is to be now, `now` is the motion clock and `moves` whether the window
    /// has motion at all (it has not for reduced motion and in a scripted run, where a pane is at what it is to be at once).
    pub(super) fn look(&mut self, wanted: &[(PaneId, Fade)], now: Instant, moves: bool) {
        self.panes.retain(|id, _| wanted.iter().any(|(pane, _)| pane == id));
        self.moving = false;
        for (id, to) in wanted {
            let way = self.panes.entry(*id).or_insert_with(|| Way::resting_at(*to, now));
            if way.to != *to {
                let from = way.shown(now);
                *way = if moves { Way { from, to: *to, at: now } } else { Way::resting_at(*to, now) };
            }
            self.moving |= !way.is_over(now);
        }
    }

    /// What a pane is at now. A pane that is not known is not faded.
    pub(super) fn of(&self, id: PaneId, now: Instant) -> Fade {
        self.panes.get(&id).map_or(Fade::NONE, |way| way.shown(now))
    }

    /// Whether a pane is still on its way, so that the window asks for another frame; at rest it asks for none.
    pub(super) fn moving(&self) -> bool {
        self.moving
    }

    /// Tells it whether the window is in front now: once a frame, before any pane or line is drawn. `driven` is whether a script drives the window and has not said how it stands (the function `driven`): its
    /// offscreen window never has the keyboard, so for the line it is in front, as it was before the line had a quiet state, and the pictures of every split tab keep it whole.
    pub(super) fn window_is_in_front(&mut self, in_front: bool, driven: bool) {
        self.away = !in_front && !driven;
    }

    /// How much of its strength the line round the pane that has the keyboard has now: all of it in front, `AWAY_LINE` of it in a window that is not.
    pub(super) fn line_strength(&self) -> f32 {
        if self.away { AWAY_LINE } else { 1.0 }
    }

    /// Forgets every pane: the settings say that nothing fades, and a pane that is looked at again when they change begins where it is to be.
    pub(super) fn clear(&mut self) {
        self.panes.clear();
        self.moving = false;
    }
}

/// The shadow under a pane, as faint as its frame is: a pane whose surface is faded does not keep a dark halo that it has no frame for. With none of
/// the surface taken away it is the pane's own shadow, untouched. A card of the Glass has none, on a Mac and on Windows (build324): Rex Beta's has no shadow and no line, and in Light the point of lift
/// reads as an outline round a card that has none (`one_surface.rs`, `design33_glass_like_rex`).
pub(super) fn lift(theme: &Theme, surface: f32) -> Vec<gpui_kit::BoxShadow> {
    if theme.glass {
        return Vec::new();
    }
    let mut shadows = controls::card_lift(theme);
    if surface > 0.0 {
        for shadow in &mut shadows {
            shadow.color = shadow.color.opacity(1.0 - surface);
        }
    }
    shadows
}

/// What a pane that is not in front loses in the look the window has: the amount that the file says (`fade_amount_of`), and for the amounts that Settings offers (`FADE_STEPS`, so the default is one) that
/// much of it as the look takes (`Theme::fade_reach`: all of it in a dark look, six tenths in a light one, where the same alpha of the same ink over a white page is a far greater loss of reading). A number that
/// the person wrote in the file himself and that is not one of the steps stays exactly what he wrote.
pub(super) fn amount_in(theme: &Theme, said: f32) -> f32 {
    let amount = crate::config::fade_amount_of(said);
    if crate::config::FADE_STEPS.iter().any(|(_, step)| (step - amount).abs() < 1e-4) { amount * theme.fade_reach() } else { amount }
}

impl Workspace {
    /// Whether a pane asks the person for something, which keeps it clear whatever else is set: the queue of asks says it needs him, or the pane holds an
    /// ask of its own (a program that speaks the Surface Protocol and has a question open).
    pub(super) fn pane_asks_the_person(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.queue_view.get(&id).is_some_and(|standing| standing.needs_you()) || self.pane_ask(id, cx).is_some()
    }

    /// Once a frame, for the panes that the tab in front draws: what each is to be now (`wanted`), and a frame for as long as one is on its way. With the
    /// settings at what they are by default nothing is looked at, and what was remembered is let go.
    pub(super) fn look_at_the_panes(&mut self, focused: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let rule = Rule {
            mode: self.config.fade_inactive,
            amount: amount_in(&self.theme, self.config.fade_amount),
            window: self.config.fade_window_inactive,
        };
        let in_front = crate::notify::window_active(window);
        self.fades.window_is_in_front(in_front, driven(driven_by_a_script(), crate::notify::pretended_active()));
        if rule.is_off() {
            self.fades.clear();
            return;
        }
        let wanted_now: Vec<(PaneId, Fade)> = self
            .layout
            .panes
            .iter()
            .map(|(id, _)| (*id, wanted(rule, Facts { in_front: *id == focused, asks: self.pane_asks_the_person(*id, cx) }, in_front)))
            .collect();
        self.fades.look(&wanted_now, widgets::now(), widgets::moves());
        if self.fades.moving() {
            window.request_animation_frame();
        }
    }

    /// What the fade does to each pane now, for `describe` (a script cannot read a picture): one line for each pane that is not drawn whole, as
    /// `fade: pane 2 surface 0.50 content 0.00`, and no line while nothing is faded.
    pub(super) fn fade_report(&self) -> String {
        let now = widgets::now();
        let mut ids: Vec<PaneId> = self.layout.panes.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        ids.into_iter()
            .filter_map(|id| {
                let fade = self.fades.of(id, now);
                (!fade.is_none()).then(|| format!("fade: pane {id} surface {:.2} content {:.2}\n", fade.surface, fade.content))
            })
            .collect()
    }
}
