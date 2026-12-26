//! The strip keeps the controls and the draft. The middle shows the other end of the call and the reply being read.

use super::*;
use crate::voice::turns::Phase;

pub(super) fn takes_middle(phase: Phase, ask_waits: bool, reading: bool) -> bool {
    !ask_waits && !reading && !matches!(phase, Phase::Ended(_) | Phase::Paused(_) | Phase::Editing)
}

impl ChatView {
    /// The caller gives a live window its own middle first. Only the render context knows the share owner's entity id.
    pub(in crate::chat_ui) fn call_stage(&self, cx: &App) -> Option<AnyElement> {
        forget_named("chat-call-stage");
        forget_named("chat-call-wave");
        forget_named("chat-call-status");
        let model = self.call.as_ref()?;
        let reading = self.call_transcript_open() || self.find.is_open();
        let mut levels: &[f32] = &[];
        let status;
        let mut caption = None;
        match &model.what {
            What::Call { snapshot } => {
                if !takes_middle(snapshot.phase, snapshot.ask_waits, reading || self.call_shown.contains(&snapshot.call.0)) {
                    return None;
                }
                status = if snapshot.phase == Phase::Listening && !snapshot.listening && !snapshot.muted {
                    tr!("Not listening")
                } else {
                    crate::call_panel::stage_word(snapshot)
                };
                if snapshot.listening && !snapshot.muted {
                    levels = &snapshot.levels;
                }
                // The strip leaves spoken replies to the Thread. Keep the current one visible while its rows are away.
                if snapshot.phase == Phase::Speaking && snapshot.last.as_ref().is_some_and(|last| last.voicing) {
                    caption = snapshot.saying.as_deref();
                }
            }
            #[cfg(target_os = "macos")]
            What::Direct { stage: crate::codex_bridge::subscription::Stage::Listening, mic, .. } if !reading => {
                status = if mic.requested != mic.applied {
                    tr!("Updating microphone…")
                } else if mic.applied {
                    tr!("Mic off")
                } else {
                    tr!("Voice call")
                };
            }
            _ => return None,
        }
        if self.link_ask.is_some() || self.terminal.read(cx).chat().is_none_or(|log| log.asked().is_some()) {
            return None;
        }

        // The strip already carries the status. Give the Thread the remaining
        // space when even the name and status would be clipped.
        if self.foot_width() < 260.0 || self.rest.marks.pane_height().map(crate::scale::design).is_some_and(|height| height < 400.0) {
            return None;
        }
        let theme = self.theme;
        let wave = if levels.is_empty() {
            glyph(assets::AUDIO_LINES, THREAD_META * 2.0, dim(theme)).into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(dictation_bar::BAR_GAP))
                .children(dictation_bar::chart(levels).into_iter().map(|height| {
                    div().flex_none().w(px(dictation_bar::BAR_WIDTH)).h(px(height)).bg(theme.text_dim)
                }))
                .into_any_element()
        };
        let recipient = self.addressee(cx).filter(|one| !one.name.trim().is_empty())
            .map_or_else(|| model.agent.clone(), |one| one.name);
        let name = div()
            .max_w_full()
            .truncate()
            .font_weight(crate::theme::medium())
            .child(SharedString::from(recipient));
        let mut middle = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .px(px(S3))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(S3))
            .overflow_hidden()
            .text_color(theme.text)
            .child(named(div().flex().items_center().child(wave), || "chat-call-wave".to_string()))
            .child(name)
            .child(named(
                div().max_w_full().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(status),
                || "chat-call-status".to_string(),
            ));
        if let Some(words) = caption.filter(|words| !words.trim().is_empty()) {
            middle = middle.child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(px(THREAD_META))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(words.to_owned())),
            );
        }
        Some(named(middle, || "chat-call-stage".to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::turns::{End, Pause};

    #[test]
    fn the_thread_stays_visible_for_an_answer_or_the_transcript() {
        assert!(!takes_middle(Phase::Waiting, true, false));
        assert!(!takes_middle(Phase::Speaking, false, true));
        assert!(takes_middle(Phase::Speaking, false, false));
    }

    #[test]
    fn a_lost_target_and_an_ended_call_leave_recovery_in_the_thread() {
        assert!(!takes_middle(Phase::Paused(Pause::Target), false, false));
        assert!(!takes_middle(Phase::Editing, false, false));
        assert!(takes_middle(Phase::Idle, false, false));
        assert!(!takes_middle(Phase::Ended(End::Person), false, false));
    }
}
