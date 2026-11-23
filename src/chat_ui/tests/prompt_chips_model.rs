//! What a chip inside the words of the field is (b3282), apart from the window: which offers stand as chips and which do not, the name each shows, the words each stands for, that
//! a token tells its chip again, and what a chip says when it is rested on. What the window does with them is `window_tests/chips_in_the_words.rs`.

use crate::chat_offer::{Context, GitKind, GitRef, HINTS, Offer, Symbol};
use crate::chat_ui::prompt_chips::{Chip, Kind, chip_of, tip_of};

fn git(kind: GitKind, rev: &str, name: &str) -> GitRef {
    GitRef { kind, rev: rev.into(), name: name.into(), subject: "Mend the login".into(), about: "Ada \u{b7} 1h ago".into(), current: false }
}

#[test]
fn a_chosen_file_or_folder_is_a_chip_named_by_its_last_name_and_standing_for_the_words_it_wrote() {
    let file = chip_of(&Offer::File("src/chat_ui/render.rs".into())).unwrap();
    assert_eq!((file.kind, file.label.as_str(), file.text.as_str(), file.key()), (Kind::File, "render.rs", "@src/chat_ui/render.rs ", "src/chat_ui/render.rs"));
    let folder = chip_of(&Offer::Folder("src/chat_ui/".into())).unwrap();
    assert_eq!((folder.kind, folder.label.as_str(), folder.text.as_str()), (Kind::Folder, "chat_ui", "@src/chat_ui/ "));
    // A path with a space is quoted in the words, and the chip says the name only.
    let spaced = chip_of(&Offer::File("my docs/read me.md".into())).unwrap();
    assert_eq!((spaced.label.as_str(), spaced.text.as_str()), ("read me.md", "@\"my docs/read me.md\" "));
}

#[test]
fn the_other_mentions_are_chips_by_what_they_are() {
    let diff = chip_of(&Offer::Context(Context::Diff)).unwrap();
    assert_eq!((diff.kind, diff.label.as_str(), diff.text.as_str()), (Kind::Diff, "diff", "@diff "));
    let branch_diff = chip_of(&Offer::Context(Context::BranchDiff)).unwrap();
    assert_eq!((branch_diff.kind, branch_diff.label.as_str(), branch_diff.text.as_str()), (Kind::Diff, "diff:branch", "@diff:branch "));
    let terminal = chip_of(&Offer::Context(Context::Terminal)).unwrap();
    assert_eq!((terminal.kind, terminal.label.as_str(), terminal.text.as_str()), (Kind::Terminal, "terminal", "@terminal "));
    let url = chip_of(&Offer::Url("https://example.com/docs/".into())).unwrap();
    assert_eq!((url.kind, url.label.as_str(), url.text.as_str()), (Kind::Url, "example.com/docs", "@url:https://example.com/docs/ "));
    let symbol = chip_of(&Offer::Symbol(Symbol { name: "offer_me".into(), kind: "fn", path: "src/lib.rs".into(), line: 2 })).unwrap();
    assert_eq!((symbol.kind, symbol.label.as_str(), symbol.text.as_str()), (Kind::Symbol, "offer_me", "@symbol:offer_me "));
    let commit = chip_of(&Offer::Git(git(GitKind::Commit, "abc1234def5678", "abc1234"))).unwrap();
    assert_eq!((commit.kind, commit.label.as_str(), commit.text.as_str()), (Kind::Commit, "abc1234", "@git:abc1234 "));
    let branch = chip_of(&Offer::Git(git(GitKind::Branch, "feature/room", "feature/room"))).unwrap();
    assert_eq!((branch.kind, branch.label.as_str(), branch.text.as_str()), (Kind::Branch, "feature/room", "@git:feature/room "));
}

#[test]
fn a_word_that_waits_for_its_end_or_is_no_mention_is_no_chip() {
    for hint in HINTS {
        assert!(chip_of(&Offer::Hint(hint)).is_none(), "{} waits for what follows it", hint.word);
    }
    assert!(chip_of(&Offer::Settings("omp")).is_none(), "the settings of an agent are a sheet, not words");
    // Nothing that has no name to show is made a chip.
    assert!(chip_of(&Offer::File(String::new())).is_none());
    assert!(chip_of(&Offer::Folder("/".into())).is_none());
}

#[test]
fn a_token_tells_its_chip_again_and_a_token_that_is_no_chip_of_ours_is_none() {
    let offers = [
        Offer::File("src/lib.rs".into()),
        Offer::Folder("src/".into()),
        Offer::Context(Context::BranchDiff),
        Offer::Context(Context::Terminal),
        Offer::Url("https://example.com".into()),
        Offer::Symbol(Symbol { name: "offer_me".into(), kind: "fn", path: "src/lib.rs".into(), line: 2 }),
        Offer::Git(git(GitKind::Commit, "abc1234def5678", "abc1234")),
        Offer::Git(git(GitKind::Branch, "feature/room", "feature/room")),
    ];
    for offer in &offers {
        let chip = chip_of(offer).unwrap_or_else(|| panic!("{offer:?} is a chip"));
        let token = chip.token();
        assert_eq!(token.text().to_string(), offer.text(), "the token holds the words that the offer wrote");
        assert_eq!(Chip::of_token(&token), Some(chip.clone()), "{offer:?} is told again from its token");
    }
    // Two files of one name in two folders are two chips: the id is the whole path.
    let (one, two) = (chip_of(&Offer::File("a/mod.rs".into())).unwrap(), chip_of(&Offer::File("b/mod.rs".into())).unwrap());
    assert_ne!(one.token().id(), two.token().id());
    // A token that another part of the window made, or a damaged id, is no chip.
    let other = gpui_kit::component::input::InlineToken::new("thread:abc", "@abc ");
    assert!(Chip::of_token(&other).is_none());
    assert!(Chip::of_token(&gpui_kit::component::input::InlineToken::new("nocolon", "@x ")).is_none());
}

#[test]
fn what_a_chip_says_when_it_is_rested_on_is_its_words_and_what_its_row_said_of_it() {
    // A file says its words and nothing more (its folder is in them).
    assert_eq!(tip_of(&Offer::File("src/lib.rs".into())), ["@src/lib.rs"]);
    // The others say what their row said under the name.
    let tip = tip_of(&Offer::Context(Context::Diff));
    assert_eq!(tip[0], "@diff");
    assert!(tip.len() == 2 && !tip[1].is_empty(), "{tip:?}");
    let tip = tip_of(&Offer::Url("https://example.com".into()));
    assert_eq!(tip, ["@url:https://example.com", "https://example.com"]);
}

#[test]
fn a_command_or_a_skill_is_a_chip_with_a_slash_and_its_tip_is_the_tip_of_its_row() {
    let command = Offer::Command(crate::chat::Command { name: "review".into(), about: "Review a change".into(), hint: Some("path".into()) });
    let chip = chip_of(&command).unwrap();
    assert_eq!((chip.kind, chip.label.as_str(), chip.text.as_str(), chip.key()), (Kind::Command, "/review", "/review ", "review"));
    let tip = tip_of(&command);
    assert_eq!(tip, command.tip_lines(false), "the chip says what its row said when it was rested on");
    assert_eq!(tip[0], "/review");
    assert!(tip.len() == 3 && tip[1].contains("Review a change"), "its name, what it does, and where it came from: {tip:?}");
    let skill = Offer::Skill(crate::chat_offer::Skill {
        name: "tidy".into(),
        about: "Tidy the folder".into(),
        badge: "Project".into(),
        path: std::path::PathBuf::from("/nowhere/tidy.md"),
        foreign: false,
    });
    let chip = chip_of(&skill).unwrap();
    assert_eq!((chip.kind, chip.label.as_str(), chip.text.as_str()), (Kind::Skill, "/tidy", "/tidy "));
    assert_eq!(tip_of(&skill), skill.tip_lines(false));
    // A command that has no name to show is no chip, and the window's own commands are none: they act at once.
    assert!(chip_of(&Offer::Command(crate::chat::Command { name: String::new(), about: String::new(), hint: None })).is_none());
    let token = chip_of(&skill).unwrap().token();
    assert_eq!(Chip::of_token(&token).map(|chip| chip.kind), Some(Kind::Skill));
}
