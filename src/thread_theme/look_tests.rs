//! Looking at a theme file before it is added: which files are taken for Thread themes, what a look says of a file that is not taken, and what is not in a theme kept apart from the rest, so that the
//! window that asks and the command that asks say the same, and neither writes a byte until it is told yes.

use super::*;
use crate::thread_theme::refusal::Reason;
use crate::thread_theme::support::{home, small_file, small_file_with, snapshot};

fn written(folder: &Path, name: &str, text: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, text).expect("the file is written");
    path
}

#[test]
fn a_file_is_taken_for_a_thread_theme_by_its_ending_or_by_the_format_it_names_up_front() {
    let home = home("theme-claims");
    let folder = home.root();
    assert!(claims(&written(folder, "a.cursio-theme", "anything at all")));
    assert!(claims(&written(folder, "b.CURSIO-THEME", "")));
    assert!(claims(&written(folder, "c.toml", &small_file())));
    // A colour theme of another program is read for its colours.
    assert!(!claims(&written(folder, "d.conf", "background = #101010\nforeground = #eeeeee\n")));
    assert!(!claims(&written(folder, "e.json", "{\"name\": \"Night\", \"type\": \"dark\", \"colors\": {}}")));
    // The format is looked for at the start of a file only: far down a long file it is a word like any other.
    let far = format!("{}format = \"cursio-thread-theme\"\n", "# a long note\n".repeat(HEAD_BYTES as usize));
    assert!(!claims(&written(folder, "f.txt", &far)));
    // A path that is not there is not one, and nor is a folder that is named like a theme file.
    assert!(!claims(&folder.join("missing.cursio-theme")));
    fs::create_dir_all(folder.join("g.cursio-theme")).expect("a folder");
    assert!(!claims(&folder.join("g.cursio-theme")));
}

#[test]
fn a_look_plans_what_adding_would_do_and_writes_nothing() {
    let home = home("theme-look-plan");
    let good = written(home.root(), "good.cursio-theme", &small_file());
    let before = snapshot(home.root());
    let plan = look_into(&good, "good.cursio-theme", &home.places).expect("the file is looked at");
    assert_eq!((plan.id.as_str(), plan.name.as_str(), plan.scenes.len(), plan.pictures), ("demo-theme", "Demo theme", 1, 1));
    assert_eq!(snapshot(home.root()), before, "a look writes nothing");
    assert_eq!(look(&good, "good.cursio-theme", &home.places).expect("the same look for a command").id, plan.id);
}

#[test]
fn a_file_that_is_not_taken_says_why_by_its_name_and_never_by_where_it_lies() {
    let home = home("theme-look-refused");
    let wrong = written(home.root(), "wrong.cursio-theme", "format = \"something-else\"\nversion = 1\n");
    let code = written(home.root(), "code.cursio-theme", &small_file_with("kind = \"luau\"\n"));
    let before = snapshot(home.root());
    let refused = |path: &Path| match look_into(path, "wrong.cursio-theme", &home.places) {
        Err(Why::Refused(refusal)) => refusal,
        other => panic!("the file is refused as a theme: {other:?}"),
    };
    assert_eq!(refused(&wrong).reason, Reason::NotATheme);
    // A theme that carries code is refused whole: no part of it is taken, and the words say it asked to run something.
    let said = refused(&code);
    assert_eq!(said.reason, Reason::Code);
    assert!(said.to_string().contains(&said.headline()), "{said}");
    // What a command says puts the name in front of the refusal; what the window says leaves it to the sheet, which shows the name above.
    let text = look(&wrong, "wrong.cursio-theme", &home.places).expect_err("the command refuses it");
    assert!(text.starts_with("wrong.cursio-theme was not taken. "), "{text}");
    // A file that cannot be read and a folder in its place are told by the name that the person gave, with no folder in the words.
    let missing = home.root().join("missing.cursio-theme");
    match look_into(&missing, "missing.cursio-theme", &home.places) {
        Err(Why::Said(words)) => assert!(words.starts_with("missing.cursio-theme") && !words.contains(&home.root().display().to_string()), "{words}"),
        other => panic!("a file that is not there is said so: {other:?}"),
    }
    match look_into(home.root(), "plugins", &home.places) {
        Err(Why::Said(words)) => assert_eq!(words, "plugins is not a file"),
        other => panic!("a folder is no theme file: {other:?}"),
    }
    assert_eq!(snapshot(home.root()), before, "a file that is not taken leaves everything as it was");
}

#[test]
fn what_is_not_in_a_theme_is_kept_apart_from_the_lines_that_say_what_it_holds() {
    let home = home("theme-look-preview");
    let text = small_file().replace("name = \"Demo theme\"\n", "name = \"Demo theme\"\nleft_out = [\"code\", \"chip\"]\n");
    let plan = look_into(&written(home.root(), "left.cursio-theme", &text), "left.cursio-theme", &home.places).expect("a plan");
    let said = preview(&plan);
    let (heading, items) = said.lost.clone().expect("what is lost is said");
    assert_eq!((heading, items), (lost::heading(), vec![lost::words("code"), lost::words("chip")]));
    assert!(said.lines.iter().all(|line| !line.contains(&lost::words("code"))), "the lines hold none of what is lost: {:?}", said.lines);
    // The summary of a command is the same words in one list: the lines, the heading, and each thing under it.
    let all = summary(&plan);
    assert_eq!(all.len(), said.lines.len() + 1 + 2);
    assert_eq!(&all[..said.lines.len()], said.lines.as_slice());
    assert_eq!(all[said.lines.len() + 1], format!("  {}", lost::words("code")));
    // A theme that left nothing out says nothing about it.
    let whole = look_into(&written(home.root(), "whole.cursio-theme", &small_file()), "whole.cursio-theme", &home.places).expect("a plan");
    assert!(preview(&whole).lost.is_none());
}
