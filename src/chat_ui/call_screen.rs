//! The screen as a way of the strip of a spoken conversation: the picture of a monitor beside the microphone, which does what the screen button of the field's bar does (`screen_share.rs`).
//!
//! What is shown to the agent, and who may do what in it, is the screen control's and its cards' (`screen_card.rs`, `screen_choose.rs`): this only stands where a person who talks has a hand on it,
//! and holds none of it. Where nothing is shown it opens the list of what to show; where this Thread shows something it is lit and a press takes the share back (a question that is asked is cancelled, a
//! share that goes on is stopped). Nothing is chosen, given or allowed here: a row of the list only asks, and the card that says who gets what is where the person says yes.

use super::foot_card::Way;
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

impl ChatView {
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
