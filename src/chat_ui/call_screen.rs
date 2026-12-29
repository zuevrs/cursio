//! The screen as a way of the strip of a spoken conversation: the picture of a monitor beside the microphone, which does what the screen button of the field's bar does (`screen_share.rs`).
//!
//! What is shown to the agent, and who may do what in it, is the screen control's and its cards' (`screen_card.rs`, `screen_choose.rs`): this only stands where a person who talks has a hand on it,
//! and holds none of it. Where nothing is shown it opens the list of what to show; where this Thread shows something it is lit and a press takes the share back (a question that is asked is cancelled, a
//! share that goes on is stopped). Nothing is chosen, given or allowed here: a row of the list only asks, and the card that says who gets what is where the person says yes.

use super::foot_card::{FootCard, Sign, Way};
use crate::screen::attended_ui::hud::Badge;
use super::screen_choose;
use super::screen_share::{Stand, stand};
use super::*;
use crate::call_panel::What;
use crate::screen::attended_ui as share;
use crate::voice::turns::Phase;

/// The name that a script knows the list by; its rows are the list's own (`chat-screen-window`, `chat-screen-display-1`).
const MENU: &str = "chat-call-screen";
/// How far the list stands from where the way was pressed, in points.
const GAP: f32 = 12.0;

/// What the way says and does for how this Thread stands to the share.
#[derive(Debug, PartialEq)]
pub(super) struct Press {
    /// What it says when it is rested on.
    pub(super) tip: &'static str,
    /// It is lit while this Thread shows something, or asks about it.
    pub(super) lit: bool,
    /// What a press takes back where this Thread holds the share, and none where it opens the list of what to show instead.
    pub(super) takes_back: Option<share::Intent>,
}

/// What the way is for a Thread that stands to the share as `stand` says, with a question about it asked (`asking`) or not: the same press as the button of the bar's, and the same words.
pub(super) fn press_of(stand: Stand, asking: bool) -> Press {
    match stand {
        Stand::Mine if asking => Press { tip: tr!("Cancel"), lit: true, takes_back: Some(share::Intent::Cancel) },
        Stand::Mine => Press { tip: tr!("Stop showing"), lit: true, takes_back: Some(share::Intent::Stop) },
        // Where another Thread holds the share the list says so, in its own line, and offers nothing.
        Stand::Free | Stand::Taken => Press { tip: tr!("Show a window"), lit: false, takes_back: None },
    }
}

/// A short-lived rendering of one share. Never put review text into the
/// voice model, transcript, tooltip or a retained window snapshot.
pub(super) struct ScreenHud {
    pub(super) status: String,
    pub(super) hint: &'static str,
    pub(super) warn: bool,
    pub(super) settling: bool,
}

fn single_line(text: &str) -> String {
    let short = crate::graphemes::head(text, 48);
    let mut line = short.replace(['\r', '\n', '\t'], " ");
    if short.len() < text.len() { line.push('…'); }
    line
}

pub(super) fn visual_title(action: &crate::screen::attended_visual::plan::VisualAction) -> &'static str {
    use crate::screen::attended_visual::plan::VisualAction;
    match action {
        VisualAction::Click { .. } => tr!("Visual click review"),
        VisualAction::DoubleClick { .. } => tr!("Visual double-click review"),
        VisualAction::Drag { .. } => tr!("Visual drag review"),
        VisualAction::TypeText { .. } => tr!("Insert text"),
        VisualAction::Key { .. } => tr!("Keys"),
        VisualAction::Scroll { .. } => tr!("Visual scroll review"),
        VisualAction::Hover { .. } => tr!("Hover"),
        VisualAction::Wait { .. } | VisualAction::Batch(_) => tr!("Approve visual action"),
    }
}

fn review_action(review: &crate::screen::attended::Review) -> Option<String> {
    match (review.kind, review.preview.as_deref()) {
        ("type", Some(text)) => Some(tr_f!("Type “{text}”", text = single_line(text))),
        ("key", Some(keys)) => Some(tr_f!("Press {keys}", keys = keys)),
        ("scroll", Some("-1")) => Some(tr!("scroll up").to_string()),
        ("scroll", Some("1")) => Some(tr!("scroll down").to_string()),
        ("wait", Some(time)) => Some(tr_f!("Wait {time}", time = time)),
        ("click", _) => Some(tr!("Press button").to_string()),
        _ => None,
    }
}

pub(super) fn floating_hud(ui: &share::Ui) -> Option<ScreenHud> {
    let hud = ui.hud()?;
    let live = ui.live()?;
    let unverified = ui.unverified();
    let badge = match hud.badge {
        Badge::Ready if unverified => tr!("Result unverified"),
        Badge::Ready if hud.step.is_some() => tr!("Working"),
        Badge::Ready if !hud.escape_twice => tr!("View only"),
        Badge::Ready => tr!("Control allowed"),
        Badge::Review => tr!("Review"),
        Badge::Settling => tr!("Settling"),
        Badge::Covered => tr!("Covered"),
        Badge::Takeover => tr!("You have control"),
        Badge::Paused(_) => tr!("Paused"),
    };
    let mut status = badge.to_owned();
    if let Some((step, total)) = hud.step {
        status.push_str(&format!(" {step}/{total}"));
    }
    let mut detail = |text: &str| {
        if !text.trim().is_empty() {
            status.push_str(" · ");
            status.push_str(text);
        }
    };
    if unverified && hud.badge != Badge::Ready { detail(tr!("Result unverified")); }
    if let Some(turned) = &live.turned {
        detail(&super::screen_strip::turned_words(turned, &hud.scope));
    } else if let Badge::Paused(why) = hud.badge {
        detail(&super::screen_strip::pause_words(why, &live.agent));
    } else if hud.badge == Badge::Covered {
        detail(tr!("Uncover the button and ask in the Thread"));
    } else if !live.covered && matches!(hud.review, Some(share::AskKind::Target | share::AskKind::Risky(_))) {
        if let Some(action) = ui.pending_review().and_then(review_action) { detail(&action); }
        if let Some(ask) = &live.asking { detail(&single_line(&ask.target.label)); }
    } else if let Some((label, _)) = hud.control {
        detail(&single_line(&label));
    }
    let hint = if hud.escape_twice { tr!("Esc twice to stop · Mouse or keyboard to pause") } else { "" };
    Some(ScreenHud {
        status, hint,
        warn: unverified || live.turned.is_some() || matches!(hud.badge, Badge::Covered | Badge::Paused(_) | Badge::Takeover),
        settling: hud.badge == Badge::Settling,
    })
}

pub(super) fn thread_hud(ui: &share::Ui, owner: &str, call: Option<u64>) -> Option<ScreenHud> {
    if !ui.is_of(owner) || ui.call_of(owner).is_some_and(|id| Some(id) != call) { return None }
    floating_hud(ui)
}

impl ChatView {
    pub(super) fn has_live_share(&self, cx: &Context<Self>) -> bool {
        if !self.local || !share::connected() { return false }
        let owner = self.share_owner(cx);
        share::with(|ui| ui.is_of(&owner) && ui.live().is_some())
    }

    pub(super) fn screen_hud_card(&self, cx: &Context<Self>) -> Option<FootCard> {
        if !self.local || !share::connected() { return None }
        let owner = self.share_owner(cx);
        let call = self.screen_call();
        // A live share already has a header control and a floating strip. Only
        // attach review details to a decision actually shown here in the foot.
        let hud = share::with(|ui| {
            ui.live()?.asking.as_ref()?;
            thread_hud(ui, &owner, call)
        })?;
        if self.voice_middle_state(cx).is_some() { return None }
        let sign = if hud.warn { Sign::Warn } else { Sign::Info };
        let mut card = FootCard::new(self.theme, "chat-screen-hud", sign, hud.status)
            .width(self.foot_width()).one_line().also_named("chat-screen-card-strip");
        if !hud.hint.is_empty() { card = card.note(hud.hint); }
        Some(card)
    }


    pub(super) fn screen_call(&self) -> Option<u64> {
        match self.call.as_ref().map(|model| &model.what) {
            Some(What::Call { snapshot }) if !matches!(snapshot.phase, Phase::Ended(_)) => Some(snapshot.call.0),
            #[cfg(target_os = "macos")]
            Some(What::Direct { call, stage: crate::codex_bridge::subscription::Stage::Listening, .. }) => Some(*call),
            _ => None,
        }
    }

    /// The call's picker lends the screen for that call only. An independent share is left alone.
    pub(super) fn release_call_screen(&self, call: u64, cx: &mut Context<Self>) {
        let owner = self.share_owner(cx);
        if let Some(request) = share::with(|ui| ui.finish_call_share(&owner, call)) {
            share::send(request);
        }
        super::screen_share::changed(cx);
    }

    /// The screen as a way of the strip, a picture beside the microphone, while a conversation goes on: where the bar has its button (a Thread of this computer, a controller that holds the lease on the
    /// desktop, an agent that is known by name) and nowhere else. It is a stop of the Tab key like the gear beside it.
    pub(super) fn call_screen_way(&self, cx: &mut Context<Self>) -> Option<Way> {
        self.screen_call()?;
        if !self.local || !share::connected() {
            return None;
        }
        let agent = self.share_agent(cx)?;
        let owner = self.share_owner(cx);
        let (how, asking) = share::with(|ui| (stand(ui, &owner), matches!(ui.step(), share::Step::Preview(_))));
        let Press { tip, lit, takes_back } = press_of(how, asking);
        let view = cx.entity().downgrade();
        let open = self.small_menu.as_ref().is_some_and(|menu| menu.is(MENU));
        let way = Way::icon("call-screen", assets::DESKTOP, tip, move |event: &ClickEvent, window, cx| {
            let at = event.position();
            view.update(cx, |this, cx| match takes_back {
                Some(intent) => this.press_share(intent, window, cx),
                None => this.call_screen_open(agent.clone(), how, at, window, cx),
            })
            .ok();
        });
        let way = way.stop(self.stop_handle("call-screen", cx)).lit(lit);
        Some(if takes_back.is_none() { way.opens_list(open) } else { way })
    }

    /// The list of what to show opens at the way, over the strip where the strip stands in the lower half of the window and under it where it stands in the upper, as the gear's menu does. The keyboard is
    /// where it was before the press and comes back there when the list goes (`open_popup_with`).
    pub(super) fn call_screen_open(&mut self, agent: String, how: Stand, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let picker = self.screen_picker(agent, cx);
        if picker.call.is_none() { return }
        let high = f32::from(window.viewport_size().height);
        let (corner, at) = if f32::from(at.y) > high / 2.0 {
            (gpui_kit::Anchor::BottomRight, gpui_kit::point(at.x + px(GAP), at.y - px(GAP)))
        } else {
            (gpui_kit::Anchor::TopRight, gpui_kit::point(at.x + px(GAP), at.y + px(GAP)))
        };
        self.open_popup_with(MENU, at, corner, move |menu, view, theme, window, cx| screen_choose::list(view, picker, theme, how)(menu, window, cx), window, cx);
    }
}

#[cfg(test)]
mod tests;
