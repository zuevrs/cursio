//! The rows of a side's answer: the Thread's own row builders (`row`, `said_part_row`) over the side's log, in a list of their own. The view
//! that does this is a `ChatView` over the side's terminal that is never drawn as a Thread: its composer, its strips and its chips are not in
//! the card, only these rows are, so a side has no live line, no pills, no creature and nothing that the Thread's field would say.

use super::*;
use std::rc::Rc;

impl ChatView {
    /// The list of rows of this view, as the card draws it: from the first row that is built to the end of what the side said, scrolling
    /// inside the card and following the end while an answer is written. `line_up` is whether the line under the question is drawn in this frame:
    /// the thought that is being thought has no row while it is (`says::in_the_line`), for the line says it with its time and the card says a fact once.
    pub(super) fn side_list(&mut self, fit: &Rc<fit::Fit>, line_up: bool, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        // The answer that is being written comes into view by whole words, at the pace of the stream, as it does in the Thread.
        self.reveal_frame(cx);
        let view = cx.entity().downgrade();
        let (terminal, mono) = (self.terminal.clone(), self.mono.clone());
        let (built, earlier) = (self.from, chat_msgs::earlier(self.from));
        let row_of = move |at: usize, window: &mut Window, cx: &mut App| -> AnyElement {
            if built > 0 && at == 0 {
                return earlier_row(earlier, theme, &view);
            }
            let idx = at - usize::from(built > 0);
            let entry = view
                .read_with(cx, |this, _| this.rows.get(idx).copied())
                .ok()
                .flatten()
                .or_else(|| chat_msgs::item_at(at, built).map(|ix| RowEntry { ix, part: 0, parts_len: 1, sig: 0 }));
            let Some(entry) = entry else {
                return div().into_any_element();
            };
            if entry.parts_len > 1 {
                return said_part_row(entry.ix, entry.part, entry.parts_len, theme, &mono, &view, window, cx);
            }
            if line_up && terminal.read(cx).chat().is_some_and(|log| super::says::in_the_line(&log.items, entry.ix)) {
                return div().into_any_element();
            }
            let item = terminal.read(cx).chat().and_then(|log| log.items.get(entry.ix)).cloned();
            match item {
                Some(item) => row(&item, entry.ix, theme, &mono, &view, window, cx),
                None => div().into_any_element(),
            }
        };
        // Every row that is drawn tells how tall it is, so that the card can be as tall as its rows (`fit`).
        let fit = fit.clone();
        let row_at = move |at: usize, window: &mut Window, cx: &mut App| -> AnyElement { fit.measured(row_of(at, window, cx), at) };
        MessageScroller::new("chat-side-list", self.list.clone(), row_at)
            .with_reader_name(tr!("Ask on the side"))
            .jump_button(false)
            .with_row_style(StyleRefinement::default().pb(px(0.0)).pl(px(S3)).pr(px(S3)))
            .with_list_padding(px(S1), px(S3))
            .into_any_element()
    }
}
