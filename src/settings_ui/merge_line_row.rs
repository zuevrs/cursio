//! The switch "Remove agent Co-Authored-By line" of the Projects page (`merge_drop_agent_line`, pack_wv_set_links item 9): whether a merge leaves the line that names an agent as a co-author out of the message
//! of the commit it makes. It is off until the file says it is on, which is what a merge always did: the message is what GitHub makes of the commits. The row stands under the head `After a merge`, after the
//! clean-up of merged Tasks, which is the other thing that a merge brings (it stood under `Clean up` with the rules that clean Worktrees away, and is none of them: b4532). What the key does to a merge is `gitops::MergeAs` and `gitops::gh::merge_line`; the window asks for it when a Task is merged
//! (`workspace/tasks/sheet/merge.rs`) and when the loop of a pull request merges (`workspace/pr_loop/run.rs`).

use super::*;

/// The title of the row, what stands under it and the words that find it besides.
pub(super) const LINE_TITLE: &str = tr_const!("Remove agent Co-Authored-By line");
pub(super) const LINE_ABOUT: &str = tr_const!("A merge leaves it out of the message of the commit it makes");
pub(super) const LINE_WORDS: &str = "co-authored-by coauthored co author trailer agent claude merge merged squash commit message line remove drop leave out credit github pull request";

impl SettingsView {
    /// The switch's row.
    pub(super) fn merge_line_row(&self, cx: &mut Context<Self>) -> Item {
        let on = self.switch("settings-merge-drop-agent-line", self.config.merge_drop_agent_line, Pick::MergeDropAgentLine, cx);
        self.row(tr!(LINE_TITLE), tr!(LINE_ABOUT), LINE_WORDS, on)
    }

    /// The row as the search reads it, in the order of `clean_items`.
    pub(super) fn merge_line_searchable(&self) -> (&'static str, String, &'static str, Option<&'static str>) {
        (tr!(LINE_TITLE), tr!(LINE_ABOUT).to_string(), LINE_WORDS, None)
    }

    /// The line a script reads: whether a merge removes the agent's line or keeps it.
    pub(super) fn merge_line_describe(&self) -> String {
        format!("  worktrees: merge {} the agent line\n", if self.config.merge_drop_agent_line { "removes" } else { "keeps" })
    }
}
