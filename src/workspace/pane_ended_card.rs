//! The card under a Terminal pane that has nothing running in it any more: its program ended and the window kept it (a shell that dies at once has something to say, `pane_exited`), or the
//! background server it lived in went away. The head of such a pane already says why in a quiet line (`pane_view::ended_words`: the code, the server) and by the dot of its tile, so the card
//! does not say it twice: it says what the pane is now and what stays, and its one button puts it away. It is the same family as the card a computer's pane has when the link to it drops
//! (`link_banner`). It lies under the screen and takes its room, so that the last lines of what the program printed, which are the ones that say why it ended, are never under it.

use super::*;
use crate::design::{Form, Shaped};

/// What the card says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Words {
    /// What became of the pane, in the words a Terminal pane's state has (`Terminal failed`).
    pub headline: String,
    /// For a lost pane that nothing typed in it is sent (why it is so is in the head's line), and nothing for a program that ended: its last lines are in plain sight.
    pub rest: String,
    /// Whether it is a failure (a program that ended with a code, a server that is gone) and is told in the colour of one; a program that ended well is only told.
    pub failed: bool,
}

/// The words of the card of a pane whose program ended with `exited` or which `lost` its server, and none for a pane that is well. A lost pane is lost whatever its code was.
pub(super) fn words(exited: Option<i32>, lost: bool) -> Option<Words> {
    if lost {
        return Some(Words {
            headline: tr!("Terminal lost").to_string(),
            rest: tr!("Nothing you type here is sent.").to_string(),
            failed: true,
        });
    }
    exited.map(|code| Words {
        headline: if code == 0 { tr!("Terminal ended").to_string() } else { tr!("Terminal failed").to_string() },
        rest: String::new(),
        failed: code != 0,
    })
}

impl Workspace {
    /// The card under the screen of the Terminal pane `id`, where its program ended or its server went away. It is a part of the pane under its body, as the replay bar is.
    pub(super) fn ended_card(&self, id: PaneId, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let (exited, lost) = {
            let terminal = self.panes.get(&id)?.terminal.read(cx);
            (terminal.exited, terminal.lost)
        };
        let words = words(exited, lost)?;
        let theme = self.theme;
        let colour = if words.failed { theme.danger } else { theme.text_dim };
        let sign = if words.failed { assets::ALERT } else { assets::INFORMATION_CIRCLE };
        let close = crate::machines::again_button(("pane-ended-close", id), tr!("Close pane"), colour, 22.0, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.close_pane_by_id(id, window, cx);
        }));
        let card = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(12.0))
            .py(px(8.0))
            .shaped(Form::Card)
            .bg(theme.overlay)
            .border_1()
            .border_color(colour.opacity(0.6))
            .child(glyph(sign, controls::ICON, colour))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(words.headline)))
                    .children((!words.rest.is_empty()).then(|| div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(words.rest)))),
            )
            .child(probe::named(close, move || format!("pane-ended-close-{id}")));
        Some(probe::named(div().flex_none().w_full().px(px(12.0)).pb(px(10.0)).child(card), move || format!("pane-ended-{id}")).into_any_element())
    }
}
