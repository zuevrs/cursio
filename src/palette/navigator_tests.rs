//! The navigator of the panes (`Palette::navigator`): the tree that the list of a `#` shows, listed whole and open to its panes whatever is typed, with the computers that need a new try under it and
//! `New tab` pinned at its foot. What it looks like is not pinned here; what it lists, where the light stands and what the keys do to it are.

use super::*;

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::testkit::steps::settle;
    use crate::theme::Appearance;
    use gpui_kit::{AnyWindowHandle, TestAppContext};

    /// Three tabs and two panes of the first, the project `alpha` that the first two tabs are in, a computer that dropped and the `New tab` that the page pins, as the window gives them.
    fn the_window() -> (Vec<Entry>, Shape) {
        let alpha = Path::new("/work/alpha");
        let entries = vec![
            Entry::tab(0, "build", Some("api")),
            Entry::tab(1, "tests", Some("api")),
            Entry::tab(2, "notes", Some("docs")),
            Entry::pane(10, "claude", Some("build")),
            Entry::pane(11, "zsh", Some("build")),
            Entry::reconnect("devbox", "Reconnecting (try 2)"),
            Entry::command(Command::NewTab),
        ];
        let mut shape = Shape::new();
        shape.group(Entry::project(alpha, "alpha", Some("main"), crate::projects::Kind::Git, None, false));
        shape.hang(&Choice::Tab(0), &Choice::Project(alpha.to_path_buf()));
        shape.hang(&Choice::Tab(1), &Choice::Project(alpha.to_path_buf()));
        shape.hang(&Choice::Pane(10), &Choice::Tab(0));
        shape.hang(&Choice::Pane(11), &Choice::Tab(0));
        shape.in_front(&Choice::Pane(11));
        (entries, shape)
    }

    fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Palette>) {
        let (entries, shape) = the_window();
        open_in(entries, shape, cx)
    }

    fn open_in(entries: Vec<Entry>, shape: Shape, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Palette>) {
        let _guard = crate::probe::lock_window();
        let (handle, palette) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| Palette::navigator(entries, shape, Theme::new(Appearance::Dark), window, cx))
            })
            .expect("a window")
        });
        settle(cx, handle);
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.restored(window, cx))).expect("the window is open");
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

    fn type_words(palette: &Entity<Palette>, words: &str, handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text(words, window, cx))).expect("the window is open");
        settle(cx, handle);
    }

    #[gpui_kit::test]
    fn the_navigator_lists_every_level_open_and_lights_the_pane_in_front(cx: &mut TestAppContext) {
        let (_, palette) = open(cx);
        assert_eq!(
            listed(&palette, cx),
            [
                " - alpha",
                "   - build  [api]",
                "     claude  [build]",
                ">    zsh  [build]",
                "   tests  [api]",
                " notes  [docs]",
                " Reconnect devbox  [Reconnecting (try 2)]",
                " New tab",
            ],
            "the project, its tabs and the panes of the tab that has two, all in sight; the computer that dropped; `New tab` pinned at the foot"
        );
    }

    #[gpui_kit::test]
    fn left_folds_a_tab_of_the_navigator_and_right_opens_it_again(cx: &mut TestAppContext) {
        let (handle, palette) = open(cx);
        assert!(press(&palette, false, handle, cx), "Left on a pane goes up to its tab");
        assert!(listed(&palette, cx)[1].starts_with('>'), "{:?}", listed(&palette, cx));
        assert!(press(&palette, false, handle, cx), "Left on the open tab folds it");
        assert_eq!(listed(&palette, cx).len(), 6, "the two panes are out of the list: {:?}", listed(&palette, cx));
        assert!(press(&palette, true, handle, cx), "Right on the folded tab opens it");
        assert_eq!(listed(&palette, cx).len(), 8, "{:?}", listed(&palette, cx));
    }

    #[gpui_kit::test]
    fn words_narrow_the_navigator_to_what_they_found_with_what_it_hangs_from_and_keep_new_tab_at_the_foot(cx: &mut TestAppContext) {
        let (handle, palette) = open(cx);
        type_words(&palette, "zsh", handle, cx);
        assert_eq!(listed(&palette, cx), [" - alpha", "   - build  [api]", ">    zsh  [build]", " New tab"], "the pane, its tab and its project, the light on the match; nothing else");
    }

    #[gpui_kit::test]
    fn the_computer_that_dropped_is_found_by_the_word_reconnect_and_by_its_name(cx: &mut TestAppContext) {
        let (handle, palette) = open(cx);
        type_words(&palette, "reconnect", handle, cx);
        assert_eq!(listed(&palette, cx), [">Reconnect devbox  [Reconnecting (try 2)]", " New tab"]);
        type_words(&palette, " dev", handle, cx);
        assert_eq!(listed(&palette, cx).len(), 2, "its name narrows the row as it does any other: {:?}", listed(&palette, cx));
    }

    #[gpui_kit::test]
    fn a_window_that_has_none_of_the_computers_and_one_tab_lists_the_tab_and_its_panes(cx: &mut TestAppContext) {
        let entries = vec![Entry::tab(0, "build", None), Entry::pane(10, "claude", Some("build")), Entry::pane(11, "zsh", Some("build")), Entry::command(Command::NewTab)];
        let mut shape = Shape::new();
        shape.hang(&Choice::Pane(10), &Choice::Tab(0));
        shape.hang(&Choice::Pane(11), &Choice::Tab(0));
        shape.in_front(&Choice::Tab(0));
        let (_, palette) = open_in(entries, shape, cx);
        assert_eq!(listed(&palette, cx), [">- build", "   claude  [build]", "   zsh  [build]", " New tab"], "a tab of several panes is a row with its panes under it, and the light is on the tab in front");
    }
}
