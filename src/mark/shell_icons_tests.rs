//! How a pane with no agent in it is drawn (`shell_icons`, `build117` t5): `drawn` is the picture of the program in front of it, as build101 made
//! it, and `plain` is the one quiet prompt of a shell for every such pane, on the tab and at the head of the pane alike (`head_tile` is asked by
//! both). What an agent or a person gave to a pane, and the mark at its corner, are the same either way. The window's part (the strip and the list)
//! is `workspace/shell_icons_tests.rs`.

use super::*;
use crate::config::ShellIcons;
use crate::rail::Look;
use crate::widgets::{Face, Tint};

/// Puts the setting back to what a window that has not been told anything has, whatever happens in the test.
struct Drawn;

impl Drop for Drawn {
    fn drop(&mut self) {
        set_shell_icons(ShellIcons::Drawn);
    }
}

fn badge(face: Face, tint: Tint, look: Look, unseen: bool) -> crate::workspace::Badge {
    crate::workspace::Badge { pane: 1, face, tint, look, unseen, limit: false, said: String::new() }
}

fn picture_of(face: &Face) -> String {
    match face {
        Face::Glyph(path) | Face::Logo(path) => path.to_string(),
        Face::Initials(letters) => format!("initials {letters}"),
    }
}

const GREY: Tint = Tint { rgb: crate::workspace::SHELL_GREY, chosen: false };

/// The programs that have a picture of their own, and a few that have not, with the picture each is told by when they are drawn.
const PROGRAMS: [(Option<&str>, &str); 10] = [
    (Some("cargo"), programs::CRATE),
    (Some("tmux"), programs::PANES),
    (Some("kubectl"), programs::HELM),
    (Some("make"), programs::HAMMER),
    (Some("node"), crate::assets::HEXAGON),
    (Some("nvim"), crate::assets::FILE_CODE),
    (Some("git"), crate::assets::GIT_BRANCH),
    (Some("zsh"), crate::assets::PROMPT),
    (Some("ls"), crate::assets::PROMPT),
    (None, crate::assets::PROMPT),
];

#[test]
fn a_window_that_has_been_told_nothing_draws_the_programs_as_it_always_did() {
    assert_eq!(shell_icons(), ShellIcons::Drawn);
    let shell = badge(Face::Glyph(crate::assets::PROMPT), GREY, Look::Idle, false);
    for (process, want) in PROGRAMS {
        assert_eq!(picture_of(&head_tile(Some(&shell), process).face), want, "{process:?}");
        assert_eq!(picture_of(&head_tile(None, process).face), want, "{process:?} with no badge");
    }
}

#[test]
fn plain_draws_the_one_prompt_for_every_pane_that_has_no_agent_whatever_runs_in_it() {
    let _back = Drawn;
    set_shell_icons(ShellIcons::Plain);
    assert_eq!(shell_icons(), ShellIcons::Plain);
    let coral = Tint { rgb: TINTS[0].1, chosen: true };
    let (shell, tinted) = (badge(Face::Glyph(crate::assets::PROMPT), GREY, Look::Idle, false), badge(Face::Glyph(crate::assets::PROMPT), coral, Look::Idle, false));
    for (process, _) in PROGRAMS {
        let tile = head_tile(Some(&shell), process);
        assert_eq!((picture_of(&tile.face), tile.tint), (crate::assets::PROMPT.to_string(), GREY), "{process:?}: the grey of a shell");
        let tile = head_tile(Some(&tinted), process);
        assert_eq!((picture_of(&tile.face), tile.tint), (crate::assets::PROMPT.to_string(), coral), "{process:?}: a colour that was chosen stays");
        let tile = head_tile(None, process);
        assert_eq!((picture_of(&tile.face), tile.tint, tile.status), (crate::assets::PROMPT.to_string(), GREY, None), "{process:?}: no badge");
    }
}

#[test]
fn plain_leaves_an_agents_icon_a_picture_that_was_chosen_and_the_mark_at_the_corner_as_they_are() {
    let _back = Drawn;
    set_shell_icons(ShellIcons::Plain);
    let claude = badge(Face::Logo("cursio/logo-claude.svg"), Tint { rgb: auto_rgb("Claude Code"), chosen: false }, Look::Working, false);
    let letters = badge(Face::Initials("AI".into()), Tint { rgb: auto_rgb("Aider"), chosen: false }, Look::Idle, false);
    let chosen = Tint { rgb: TINTS[0].1, chosen: true };
    let marked = badge(Face::Glyph(GLYPHS[6].1), chosen, Look::Idle, false);
    for (process, _) in PROGRAMS {
        assert_eq!(picture_of(&head_tile(Some(&claude), process).face), "cursio/logo-claude.svg", "{process:?}");
        assert_eq!(picture_of(&head_tile(Some(&letters), process).face), "initials AI", "{process:?}");
        let tile = head_tile(Some(&marked), process);
        assert_eq!((picture_of(&tile.face), tile.tint), (GLYPHS[6].1.to_string(), chosen), "{process:?}");
    }
    // How a pane stands is told by the mark at the corner either way: a shell that rang still asks.
    assert_eq!(head_tile(Some(&claude), Some("zsh")).status, Some(Status::Working));
    let rang = badge(Face::Glyph(crate::assets::PROMPT), GREY, Look::Waiting, true);
    assert_eq!(head_tile(Some(&rang), Some("cargo")).status, Some(Status::Needs));
    assert_eq!(picture_of(&head_tile(Some(&rang), Some("cargo")).face), crate::assets::PROMPT);
}

#[test]
fn going_back_to_drawn_draws_the_programs_again_and_a_test_thread_has_its_own_setting() {
    let shell = badge(Face::Glyph(crate::assets::PROMPT), GREY, Look::Idle, false);
    set_shell_icons(ShellIcons::Plain);
    assert_eq!(picture_of(&head_tile(Some(&shell), Some("cargo")).face), crate::assets::PROMPT);
    set_shell_icons(ShellIcons::Drawn);
    assert_eq!(picture_of(&head_tile(Some(&shell), Some("cargo")).face), programs::CRATE);
    // Another thread that sets it does not change what this one reads.
    std::thread::scope(|scope| {
        scope.spawn(|| {
            set_shell_icons(ShellIcons::Plain);
            assert_eq!(shell_icons(), ShellIcons::Plain);
        });
    });
    assert_eq!(shell_icons(), ShellIcons::Drawn);
}
