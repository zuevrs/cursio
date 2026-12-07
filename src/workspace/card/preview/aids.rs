//! What the viewer of a file keeps for the helpers that open over it, each for as long as the file it was opened over is looked at: a file that is opened afresh has none.

use super::blame::Blame;
use super::changed::Changed;
use super::crumbs::Crumbs;
use super::go_to::GoTo;
use super::page_find::PageFind;

/// The helpers of the file that is looked at.
#[derive(Default)]
pub(super) struct Aids {
    /// The bar under the head that asks for a line.
    pub(super) go: Option<GoTo>,
    /// The find of a Markdown page, once it has been asked for.
    pub(super) find: Option<PageFind>,
    /// The column that says who wrote each line (`Show git blame`), while it is on.
    pub(super) blame: Option<Blame>,
    /// The bar along the lines that changed since the last commit, once git has been asked (`changed.rs`): it is drawn with no switch, for any file that has changes.
    pub(super) changed: Option<Changed>,
    /// The list of the files beside a crumb of the head, while one is open.
    pub(super) crumbs: Option<Crumbs>,
}
