//! What a row of the `@` and `/` lists says after its name (his A1146: the list is a small popover at the field, as Cursor's typeahead is, and not a form of eight sentences): the facts
//! of a row stand on every row (the folder of a file, whose Thread it is and when, what a commit is, the word that a command waits for), and the sentence that says what a command, a
//! skill or a way to name something does is said by the picked row alone.

use super::*;
use crate::chat::Command as AgentCommand;
use crate::sessions::Product;
use std::path::PathBuf;

fn command(about: &str, hint: Option<&str>) -> Offer {
    Offer::Command(AgentCommand { name: "review".to_string(), about: about.to_string(), hint: hint.map(str::to_string) })
}

fn skill(about: &str) -> Offer {
    Offer::Skill(Skill { name: "tidy".to_string(), about: about.to_string(), badge: "Claude".to_string(), path: PathBuf::from("/work/tidy/SKILL.md"), foreign: false })
}

#[test]
fn the_sentence_of_a_command_a_skill_or_a_way_to_name_something_is_said_by_the_picked_row_alone() {
    let rows = [
        command("Review the changes of this branch", None),
        skill("Put the folder in order"),
        Offer::Hint(THREAD_HINT),
        Offer::Context(Context::Diff),
        Offer::Context(Context::Terminal),
        Offer::Window(Sheet::Resume),
    ];
    for offer in &rows {
        assert!(offer.note_is_sentence(), "{offer:?} has a sentence for its note");
        assert_eq!(offer.note_shown(false), "", "{offer:?} is not picked and says nothing after its name");
        assert_eq!(offer.note_shown(true), offer.note(), "{offer:?} is picked and says what it says");
        assert!(!offer.note().is_empty(), "{offer:?} has something to say when it is picked");
    }
}

#[test]
fn the_word_that_a_command_waits_for_stays_on_every_row_and_its_sentence_comes_with_the_pick() {
    let offer = command("Review a pull request", Some("number"));
    assert_eq!(offer.note_shown(false), "<number>");
    assert_eq!(offer.note_shown(true), "<number>  Review a pull request");
    // A command that waits for nothing and has said nothing of itself has nothing to say, picked or not.
    let bare = command("", None);
    assert_eq!(bare.note_shown(false), "");
    assert_eq!(bare.note_shown(true), "");
    // One that waits for a word and has said nothing of itself has the word alone.
    assert_eq!(command("", Some("name")).note_shown(true), "<name>");
}

#[test]
fn the_facts_of_a_row_are_said_by_every_row() {
    let thread = Offer::Thread(Earlier { product: Product::Claude, id: "s1".to_string(), name: "Fix the parser".to_string(), ago: "2d ago".to_string(), said_only: false });
    let git = Offer::Git(GitRef {
        kind: GitKind::Commit,
        rev: "0123456789abcdef".to_string(),
        name: "0123456".to_string(),
        subject: "Mend the parser".to_string(),
        about: "Ada \u{b7} 1h ago".to_string(),
        current: false,
    });
    let symbol = Offer::Symbol(Symbol { name: "parse".to_string(), kind: "fn", path: "src/parser.rs".to_string(), line: 12 });
    let rows = [Offer::File("src/very/long/path/parser.rs".to_string()), Offer::Folder("src/very/long".to_string()), thread, git, symbol, Offer::Url("https://example.com/a".to_string())];
    for offer in &rows {
        assert!(!offer.note_is_sentence(), "{offer:?} says a fact of itself");
        assert_eq!(offer.note_shown(false), offer.note(), "{offer:?} says it unpicked");
        assert_eq!(offer.note_shown(true), offer.note(), "{offer:?} says the same picked");
    }
    // The folder of a file is what tells two files of one name apart: a file in the root has none to tell.
    assert_eq!(Offer::File("src/very/long/path/parser.rs".to_string()).note_shown(false), "src/very/long/path");
    assert_eq!(Offer::File("README.md".to_string()).note_shown(false), "");
}

#[test]
fn the_picked_row_of_a_command_of_the_windows_own_says_what_it_does_where_the_tag_of_its_value_was() {
    let model = Offer::Builtin(Own { which: Builtin::Model, name: "model", now: Some("claude-opus-4.5 \u{b7} Extra high".to_string()) });
    assert_eq!(model.badge_shown(false), Some("claude-opus-4.5 \u{b7} Extra high"), "where it stands is the tag of the row while the row is not picked");
    assert_eq!(model.badge_shown(true), None, "and the sentence has the room of the tag on the picked row");
    assert!(!model.note_shown(true).is_empty(), "which is the sentence that the picked row says");
    // What is not a command of the window's own keeps the tag it has, picked or not.
    let tidy = skill("Put the folder in order");
    assert_eq!((tidy.badge_shown(false), tidy.badge_shown(true)), (Some("Claude"), Some("Claude")));
    let current = Offer::Pick(Pick { id: "model".to_string(), value: "m1".to_string(), title: "M1".to_string(), note: String::new(), current: true, what: "Model", route: String::new() });
    assert_eq!(current.badge_shown(true), current.badge(), "the value that is on says so whether it is picked or not");
}

fn pick_of(what: &'static str, note: &str) -> Offer {
    Offer::Pick(Pick { id: "setting".to_string(), value: "v".to_string(), title: "Title".to_string(), note: note.to_string(), current: false, what, route: String::new() })
}

#[test]
fn what_a_model_or_a_mode_is_for_is_said_by_the_picked_row_alone_and_the_levels_of_thinking_keep_theirs() {
    for what in [setting_notes::WHAT_MODEL, setting_notes::WHAT_MODE] {
        let row = pick_of(what, "Best for the hardest problems");
        assert!(row.note_is_sentence(), "{what}: what a value is for is a sentence");
        assert_eq!(row.note_shown(false), "", "{what}: a column of them says nothing, so a row that is not picked is its name");
        assert_eq!(row.note_shown(true), row.note(), "{what}: and the picked row says what it is for");
    }
    let level = pick_of(setting_notes::WHAT_THINKING, "Longer");
    assert!(!level.note_is_sentence(), "a level of thinking is a word");
    assert_eq!((level.note_shown(false), level.note_shown(true)), (level.note(), level.note()), "and it is said on every row");
}

#[test]
fn where_a_model_comes_from_is_said_on_every_row_that_has_a_twin_and_its_sentence_only_on_the_picked_one() {
    let routed = |note: &str| match pick_of(setting_notes::WHAT_MODEL, note) {
        Offer::Pick(pick) => Offer::Pick(Pick { route: "Azure OpenAI".to_string(), ..pick }),
        other => other,
    };
    let row = routed("Best for the hardest problems");
    assert_eq!(row.note_shown(false), "Azure OpenAI", "a fact of the row stands on every row, so that two models of one name read as two");
    let picked = row.note_shown(true);
    assert!(picked.starts_with("Azure OpenAI") && picked.ends_with("Best for the hardest problems"), "the picked row adds the sentence after it: {picked:?}");
    assert_eq!(routed("").note_shown(true), "Azure OpenAI", "a model that says nothing of itself has the route alone");
    assert_eq!(pick_of(setting_notes::WHAT_MODEL, "A sentence").note_shown(false), "", "a model with no twin is its name, as it was");
    assert_eq!(row.note(), "Best for the hardest problems", "the note itself is the agent's words, whole");
}
