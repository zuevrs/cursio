//! The slash that an absolute path begins with stays where a path is cut for a card (b3127). `Users/me/app` is a folder below the one that a program runs in and `/Users/me/app` is another place,
//! so a cut goes from the left of the folders with the ellipsis and leaves the root as the path has it.

use super::*;

const NAME: &str = "lexer.rs";
const UNIX: &str = "/Users/demo/work/project/crates/very_long_name/src/parser/expression/statements/blocks/lexer.rs";
const SHARE: &str = "//server/share/projects/atlas/crates/parser/src/parser/expression/statements/blocks/lexer.rs";
const RELATIVE: &str = "projects/atlas/crates/parser/src/parser/expression/statements/blocks/lexer.rs";

/// The text before the ellipsis and the text after it.
fn ends_of(cut: &str) -> (&str, &str) {
    cut.split_once('\u{2026}').unwrap_or_else(|| panic!("{cut:?} has no ellipsis"))
}

#[test]
fn a_cut_leaves_out_the_middle_of_a_path_and_keeps_its_head_and_its_tail_as_they_were() {
    for path in [UNIX, SHARE, RELATIVE] {
        for most in NAME.len() + 2..path.chars().count() {
            let cut = cut_path(path, most);
            assert!(cut.chars().count() <= most, "{cut:?} is longer than {most}");
            let (head, tail) = ends_of(&cut);
            assert!(path.starts_with(head), "{cut:?} does not begin as {path:?} does (most {most})");
            assert!(path.ends_with(tail) && tail.ends_with(NAME), "{cut:?} does not end as {path:?} does, with the name whole (most {most})");
        }
    }
}

#[test]
fn the_root_of_an_absolute_path_stays_wherever_it_fits_beside_the_ellipsis_and_the_name() {
    for (path, root) in [(UNIX, "/"), (SHARE, "//")] {
        for most in root.len() + NAME.len() + 2..path.chars().count() {
            let cut = cut_path(path, most);
            assert!(cut.starts_with(root), "{cut:?} lost the root of {path:?} (most {most})");
        }
    }
}

#[test]
fn the_root_gives_way_to_the_name_where_both_cannot_fit() {
    // The name with its ellipsis is what a cut never gives up; a root that has no room beside them is left out.
    let most = NAME.len() + 2;
    for path in [UNIX, SHARE] {
        let cut = cut_path(path, most);
        assert!(cut.chars().count() <= most && cut.ends_with(NAME), "{cut:?}");
    }
}

/// What a card says of an agent that is at work on `what`: the line of the rail and the head of the card.
fn at_work_on(verb: Verb, what: &str) -> (String, String) {
    let doing = Doing { now: Some(Now::At { act: Act::new(verb, what), same: 1 }), ..Doing::default() };
    let view = View { state: Some(AgentState::Working), doing: Some(&doing), message: None, quiet: Duration::ZERO };
    (view.line(), view.card().head)
}

#[test]
fn what_an_agent_works_on_keeps_the_slash_of_its_path_in_the_line_and_in_the_head_of_the_card() {
    for verb in [Verb::Read, Verb::Edit] {
        let going = verb.going();
        let (line, head) = at_work_on(verb, UNIX);
        for said in [&line, &head] {
            assert!(said.contains('\u{2026}'), "{said:?} is cut");
            assert!(said.starts_with(&format!("{going} /")), "{said:?}: the path begins with a slash, as {UNIX:?} does");
            assert!(said.ends_with(NAME), "{said:?}");
        }
    }
}

#[test]
fn the_folder_of_a_program_in_the_list_of_a_card_keeps_the_slash_it_begins_with() {
    let deep = "/opt/work/projects/some/very/deeply/nested/place/of/a/worktree-name";
    let shell = |pane: u32, folder: &str| crate::facts::PaneLine {
        pane,
        mark: pane,
        program: Some("pwsh".to_string()),
        agent: None,
        folder: Some(folder.to_string()),
        exited: None,
        parent: None,
        called: None,
    };
    let rows = crate::facts::pane_rows_at(&[shell(1, deep), shell(2, "/tmp")], &[1, 2], Some(std::path::Path::new("/Users/me")));
    let folder = rows[0].folder.as_deref().expect("the row has a folder");
    assert!(folder.chars().count() < deep.chars().count() && folder.contains('\u{2026}'), "{folder:?} is cut");
    assert!(folder.starts_with('/') && folder.ends_with("worktree-name"), "{folder:?}");
}
