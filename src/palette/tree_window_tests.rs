//! The list that a `#` opens is a tree of the projects, the tabs in each and the panes of a tab: what it lists at rest, how Left and Right fold and unfold it, and that words typed list what they
//! found with what it hangs from and never leave a match out because something above it is folded. What the rows look like (the lines, the signs) is not pinned here; the rules are.

use super::*;

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::testkit::steps::settle;
    use crate::theme::Appearance;
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    /// Three tabs and two panes of the first, as the window lists them, and the project `alpha` that the first two tabs are in, with another project that has no tab.
    fn the_window() -> (Vec<Entry>, Shape) {
        let alpha = Path::new("/work/alpha");
        let entries = vec![
            Entry::tab(0, "build", Some("api")),
            Entry::tab(1, "tests", Some("api")),
            Entry::tab(2, "notes", Some("docs")),
            Entry::pane(10, "claude", Some("build")),
            Entry::pane(11, "zsh", Some("build")),
            // The project of the first two tabs, as the list of projects has it: the row of the tree takes its place.
            Entry::project(alpha, "alpha", Some("main"), crate::projects::Kind::Git, None, true),
            Entry::project(Path::new("/work/beta"), "beta", None, crate::projects::Kind::Git, None, false),
        ];
        let mut shape = Shape::new();
        shape.group(Entry::project(alpha, "alpha", Some("main"), crate::projects::Kind::Git, None, false));
        shape.hang(&Choice::Tab(0), &Choice::Project(alpha.to_path_buf()));
        shape.hang(&Choice::Tab(1), &Choice::Project(alpha.to_path_buf()));
        shape.hang(&Choice::Pane(10), &Choice::Tab(0));
        shape.hang(&Choice::Pane(11), &Choice::Tab(0));
        (entries, shape)
    }

    fn open(query: &str, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Palette>) {
        let (entries, shape) = the_window();
        open_in(entries, shape, query, cx)
    }

    fn open_in(entries: Vec<Entry>, shape: Shape, query: &str, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Palette>) {
        let _guard = crate::probe::lock_window();
        let query = query.to_string();
        let (handle, palette) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let go = Go { entries, sources: Sources::default(), recent: Vec::new(), query, mono: "Menlo".into() };
                cx.new(|cx| Palette::new(go, Theme::new(Appearance::Dark), window, cx))
            })
            .expect("a window")
        });
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.restored(window, cx))).expect("the window is open");
        cx.update(|cx| palette.update(cx, |palette, cx| palette.set_tree(shape, true, cx)));
        settle(cx, handle);
        (handle, palette)
    }

    /// The rows of the list as `describe` says them: a `>` where the row is lit and a space where it is not, and then the row with the indent and the fold sign that it stands with.
    fn listed(palette: &Entity<Palette>, cx: &mut TestAppContext) -> Vec<String> {
        let said = cx.update(|cx| palette.read(cx).describe(cx));
        said.lines()
            .filter(|line| line.starts_with("  ") && line.len() > 4 && matches!(line.as_bytes()[2], b'>' | b' '))
            .map(|line| format!("{}{}", &line[2..3], &line[4..]))
            .collect()
    }

    fn press(palette: &Entity<Palette>, right: bool, handle: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
        let taken = cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.tree_taken(right, window, cx))).expect("the window is open");
        settle(cx, handle);
        taken
    }

    #[gpui_kit::test]
    fn a_hash_lists_the_projects_with_their_tabs_and_keeps_the_panes_folded_in_their_tab(cx: &mut TestAppContext) {
        let (_, palette) = open("#", cx);
        assert_eq!(
            listed(&palette, cx),
            [">- alpha", "   + build  [api]", "   tests  [api]", " notes  [docs]", " beta"],
            "the project that holds the first two tabs is one row, and open; the tab with panes is folded; the loose tab and the project with no tab stand at the top"
        );
    }

    #[gpui_kit::test]
    fn right_unfolds_what_is_folded_and_goes_into_what_is_open_and_left_goes_back_out(cx: &mut TestAppContext) {
        let (handle, palette) = open("#", cx);
        // Right on the open project goes to its first tab; Right on that, which is folded, lists its panes; Right on it, open now, goes to the first of them; Left goes up to the tab, folds it, and goes up to the project.
        assert!(press(&palette, true, handle, cx));
        assert!(listed(&palette, cx)[1].starts_with('>'), "the light went into the project: {:?}", listed(&palette, cx));
        assert!(press(&palette, true, handle, cx));
        assert_eq!(listed(&palette, cx).len(), 7, "the two panes of the tab are listed under it: {:?}", listed(&palette, cx));
        assert!(press(&palette, true, handle, cx));
        assert!(listed(&palette, cx)[2].starts_with('>'), "and Right on the open tab goes to the first of them: {:?}", listed(&palette, cx));
        assert!(press(&palette, false, handle, cx));
        assert!(listed(&palette, cx)[1].starts_with('>'), "Left on a pane goes up to its tab: {:?}", listed(&palette, cx));
        assert!(press(&palette, false, handle, cx));
        assert_eq!(listed(&palette, cx).len(), 5, "Left on the open tab folds it: {:?}", listed(&palette, cx));
        assert!(press(&palette, false, handle, cx));
        assert!(listed(&palette, cx)[0].starts_with('>'), "and on the folded tab it goes up to its project: {:?}", listed(&palette, cx));
        assert!(press(&palette, false, handle, cx), "Left on the open project folds it");
        assert_eq!(listed(&palette, cx).len(), 3, "the project's tabs are out of the list: {:?}", listed(&palette, cx));
        assert!(!press(&palette, false, handle, cx), "a row at the top that is folded has nowhere to go: the key is the field's");
    }

    #[gpui_kit::test]
    fn words_list_what_they_found_with_what_it_hangs_from_though_it_is_folded(cx: &mut TestAppContext) {
        let (_, palette) = open("#zsh", cx);
        let rows = listed(&palette, cx);
        assert_eq!(rows.len(), 3, "the pane, its tab and its project, and nothing that the words did not find: {rows:?}");
        assert!(rows[0].contains("alpha") && rows[1].contains("build") && rows[2].contains("zsh"), "in the order of the tree: {rows:?}");
        assert!(rows[2].starts_with('>'), "the light is on the match and not on the project above it: {rows:?}");
    }

    #[gpui_kit::test]
    fn a_tab_found_alone_does_not_bring_its_panes_and_a_project_found_does_not_bring_its_tabs(cx: &mut TestAppContext) {
        let (_, palette) = open("#tests", cx);
        let rows = listed(&palette, cx);
        assert_eq!(rows.len(), 2, "the tab and its project: {rows:?}");
        let (_, palette) = open("#alpha", cx);
        let rows = listed(&palette, cx);
        assert_eq!(rows.len(), 1, "only the project: its tabs did not say the words: {rows:?}");
    }

    #[gpui_kit::test]
    fn where_nothing_found_hangs_from_anything_the_words_list_the_best_match_first(cx: &mut TestAppContext) {
        let entries = vec![Entry::tab(0, "my notes list", None), Entry::tab(1, "notes", None)];
        let mut shape = Shape::new();
        shape.group(Entry::project(Path::new("/work/alpha"), "alpha", None, crate::projects::Kind::Git, None, false));
        let (_, palette) = open_in(entries, shape, "#notes", cx);
        assert_eq!(listed(&palette, cx), [">notes", " my notes list"], "a list of the things that stand at the top is the plain list: the best first, and the light on it");
    }

    #[gpui_kit::test]
    fn the_keys_are_the_fields_when_words_are_typed(cx: &mut TestAppContext) {
        let (handle, palette) = open("#zsh", cx);
        assert!(!press(&palette, true, handle, cx), "with words typed Right and Left are for the caret");
        assert!(!press(&palette, false, handle, cx));
    }
}
