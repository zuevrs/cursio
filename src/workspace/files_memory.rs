//! What the panel keeps of the trees it has left, for the Tab that comes back to them (b5193, Cursor's `getRememberedScrollTop`): the tree of each folder that was left as it stood, with the
//! folders it had open and what each of them had, and how far the list was scrolled when the folder that the panel followed was left. A tree that is made again from nothing has its open
//! folders shut and its list at the top (or at the pane's own folder), and the Tab that was looked at a moment ago is not as it was.

use super::*;

/// How many trees are kept: the trees of the folders that were left last. A tree is the listings of the folders that were open in it, which is small, but a window that is used for a day passes
/// through many folders.
const TREES_KEPT: usize = 6;

/// How many scrolls are kept, one for each folder that the panel followed.
const SCROLLS_KEPT: usize = 32;

#[derive(Default)]
pub(super) struct TreeMemory {
    /// The trees of the folders that were left, the oldest first.
    trees: Vec<files::Tree>,
    /// How far the list was scrolled (an offset of the scroll handle: zero at the top, and less than zero as the list goes down) when the folder that the panel followed was left, the oldest first.
    scrolls: Vec<(PathBuf, f32)>,
}

impl TreeMemory {
    /// A tree that is left: kept in place of one of the same root.
    pub(super) fn keep_tree(&mut self, tree: files::Tree) {
        self.trees.retain(|kept| kept.root() != tree.root());
        self.trees.push(tree);
        if self.trees.len() > TREES_KEPT {
            self.trees.remove(0);
        }
    }

    /// The tree of a root that was left, taken out of the memory, when there is one that was made with the same choice of listing what the ignore files leave out (a tree that was
    /// made with the other would show the other list of files).
    pub(super) fn take_tree(&mut self, root: &Path, show_ignored: bool) -> Option<files::Tree> {
        let at = self.trees.iter().position(|kept| kept.root() == root)?;
        let tree = self.trees.remove(at);
        (tree.show_ignored() == show_ignored).then_some(tree)
    }

    /// How far the list was scrolled for a folder, as it was when the panel left it.
    pub(super) fn keep_scroll(&mut self, folder: PathBuf, offset: f32) {
        self.scrolls.retain(|(kept, _)| *kept != folder);
        self.scrolls.push((folder, offset));
        if self.scrolls.len() > SCROLLS_KEPT {
            self.scrolls.remove(0);
        }
    }

    /// How far the list was scrolled the last time the panel left this folder, if it did.
    pub(super) fn scroll_of(&self, folder: &Path) -> Option<f32> {
        self.scrolls.iter().find(|(kept, _)| kept == folder).map(|(_, offset)| *offset)
    }
}

impl Workspace {
    /// The list of the files is scrolled as far as the folder that the panel left had it, which is put away for the Tab that comes back.
    pub(super) fn remember_files_scroll(&mut self, cx: &mut Context<Self>) {
        let (Some(list), Some(folder)) = (self.files.list.as_ref(), self.files.following.clone()) else { return };
        let offset = list.read(cx).scroll_handle().0.borrow().base_handle.offset().y;
        self.files.tree_memory.keep_scroll(folder, f32::from(offset));
    }

    /// The list of the files is scrolled to where the person left it for this folder. It is taken as it is at the next frame, which stops it short of the end of the rows that the list has by then.
    pub(super) fn put_back_files_scroll(&mut self, offset: f32, cx: &mut Context<Self>) {
        let list = self.files_list(cx);
        list.update(cx, |list, _| list.scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(offset))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_with_nothing(name: &str) -> files::Tree {
        files::Tree::far(PathBuf::from(format!("/cursio/far/away/{name}")))
    }

    #[test]
    fn a_tree_that_was_left_comes_back_once_and_the_oldest_are_let_go() {
        let mut memory = TreeMemory::default();
        for ix in 0..TREES_KEPT + 2 {
            memory.keep_tree(root_with_nothing(&format!("app{ix}")));
        }
        assert!(memory.take_tree(Path::new("/cursio/far/away/app0"), false).is_none(), "the oldest two were let go");
        assert!(memory.take_tree(Path::new("/cursio/far/away/app1"), false).is_none());
        assert!(memory.take_tree(Path::new("/cursio/far/away/app7"), false).is_some());
        assert!(memory.take_tree(Path::new("/cursio/far/away/app7"), false).is_none(), "it is taken out: the panel holds it now");
        // Kept again, it is the one tree of its root.
        memory.keep_tree(root_with_nothing("app3"));
        memory.keep_tree(root_with_nothing("app3"));
        assert_eq!(memory.trees.iter().filter(|kept| kept.root() == Path::new("/cursio/far/away/app3")).count(), 1);
    }

    #[test]
    fn a_tree_made_with_the_other_choice_of_what_the_ignore_files_leave_out_is_not_given_back() {
        let mut memory = TreeMemory::default();
        memory.keep_tree(root_with_nothing("app"));
        assert!(memory.take_tree(Path::new("/cursio/far/away/app"), true).is_none());
    }

    #[test]
    fn the_scroll_of_a_folder_is_the_last_one_put_away_and_the_oldest_are_let_go() {
        let mut memory = TreeMemory::default();
        memory.keep_scroll(PathBuf::from("/a"), -300.0);
        memory.keep_scroll(PathBuf::from("/a"), -520.0);
        assert_eq!(memory.scroll_of(Path::new("/a")), Some(-520.0));
        assert_eq!(memory.scroll_of(Path::new("/b")), None);
        for ix in 0..SCROLLS_KEPT {
            memory.keep_scroll(PathBuf::from(format!("/f{ix}")), -1.0);
        }
        assert_eq!(memory.scroll_of(Path::new("/a")), None, "it was the oldest");
        assert_eq!(memory.scroll_of(Path::new("/f31")), Some(-1.0));
    }
}
