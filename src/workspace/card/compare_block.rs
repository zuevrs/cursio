//! The page of a comparison of two commits drawn (its plan is `compare_page`): in the panel's Branch scope, where it stands in place of the Branch view, and in the card of the popover
//! over the field of a Thread. The head has the way back and the swap of the two; under it stand the commit that the change is FROM and the one it is TO, each with its hash and its
//! subject, a line that says how the two stand to each other, a row for each file that differs (those of the page of one commit: in the panel a press looks at what separates the two
//! commits in the file, in the card the rows are only listed) and one line with what it came to. Every part has one height (`compare_page::height` is the height the block takes) and
//! every line is cut with an ellipsis, as the Branch view's are.

use super::*;
use crate::workspace::card::commit_block::Looks;
use crate::workspace::card::commit_page::{self, Body};
use crate::workspace::card::compare_page::{self, End, Page};

/// How wide the label of a row of the two commits is (`From commit`, `To commit`): the hashes and the subjects start at one place.
const LABEL: f32 = 84.0;

impl Workspace {
    /// One of the two commits: its label, its short hash and its subject, as one row of the height of the page's lines.
    fn compare_end_row(&self, label: &'static str, end: &End, edge: f32, name: &'static str) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .flex_none()
                .h(px(commit_page::META))
                .px(px(edge))
                .flex()
                .items_center()
                .gap(px(design::SM))
                .child(div().flex_none().w(px(LABEL)).text_size(px(11.5)).text_color(theme.text_faint).child(label))
                .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(end.short.clone())))
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(end.subject.clone()))),
            move || name.to_string(),
        )
        .into_any_element()
    }

    /// The page of a comparison as a block that stands where the Branch view's block stands. `in_popover` is for the room at the sides (the card has its own, the panel's block keeps
    /// the gap below) and for what a file's row can do.
    pub(in crate::workspace) fn compare_block(&self, page: &Page, root: &Path, in_popover: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let edge = if in_popover { 0.0 } else { design::SM };
        let back = {
            let root = root.to_path_buf();
            probe::named(
                controls::icon_button("compare-back", assets::ARROW_LEFT, theme)
                    .tooltip(widgets::tip(tr!("Back to the branch"), None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.branch_compare_close(&root, cx))),
                || "compare-back".to_string(),
            )
        };
        let swap = {
            let root = root.to_path_buf();
            probe::named(
                controls::icon_button("compare-swap", assets::SWAP, theme)
                    .tooltip(widgets::tip(tr!("Swap the two commits"), None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.branch_compare_swap(&root, window, cx))),
                || "compare-swap".to_string(),
            )
        };
        let head = div()
            .flex_none()
            .h(px(commit_page::HEAD))
            .px(px(edge))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(back)
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(tr!("Compare")))
            .child(swap);
        // A line of plain words, as tall as every such line of the page.
        let words = |text: String, size: f32, ink: gpui_kit::Hsla, inset: f32| {
            div().flex_none().h(px(commit_page::LINE)).px(px(inset)).flex().items_center().child(div().min_w_0().truncate().text_size(px(size)).text_color(ink).child(SharedString::from(text)))
        };
        let below = if in_popover { 0.0 } else { branch_view::GAP };
        let standing = page.standing.as_ref().map(|standing| compare_page::standing_words(standing).to_string()).unwrap_or_default();
        let mut block = div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .pb(px(below))
            .child(probe::named(head, || "compare-head".to_string()))
            .child(self.compare_end_row(tr!("From commit"), &page.from, edge, "compare-from"))
            .child(self.compare_end_row(tr!("To commit"), &page.to, edge, "compare-to"))
            .child(probe::named(words(standing, 11.5, theme.text_dim, edge), || "compare-standing".to_string()));
        match &page.body {
            Body::Reading => block = block.child(probe::named(words(tr!("Reading the commits\u{2026}").to_string(), 11.5, theme.text_dim, edge), || "compare-reading".to_string())),
            Body::Said(said) => block = block.child(probe::named(words(said.clone(), 11.5, theme.text_dim, edge), || "compare-said".to_string())),
            Body::Files { rows, left } => {
                for (ix, file) in rows.iter().enumerate() {
                    block = block.child(self.commit_file_row(ix, file, Looks::Compare(&page.from.oid, &page.to.oid), root, in_popover, cx));
                }
                if *left > 0 {
                    let text = tr_n!(*left, "{n} more file", "{n} more files");
                    block = block.child(probe::named(words(text, 11.0, theme.text_faint, edge + if in_popover { 0.0 } else { design::SM }), || "compare-left".to_string()));
                }
            }
        }
        if let Some(foot) = page.foot {
            let text = tr_n!(foot.files, "{n} file changed", "{n} files changed");
            let lines = foot.lines.map(|(added, removed)| diff::Count { added, removed, binary: false });
            block = block.child(probe::named(
                div()
                    .flex_none()
                    .h(px(commit_page::LINE))
                    .px(px(edge))
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(text)))
                    .children(counts_text(lines.as_ref(), theme)),
                || "compare-foot".to_string(),
            ));
        }
        probe::named(block, || "compare-page".to_string()).into_any_element()
    }
}
