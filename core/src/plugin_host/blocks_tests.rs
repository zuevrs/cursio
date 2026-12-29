//! `[[blocks]]` of `plugin.toml`: the table is read and refused in words, a language is drawn by one plugin and by none when two name it, and what a plugin is given for a block is the language, the source and
//! the status. Nothing here runs a plugin: manifests are read and lists of plugins are asked who draws what.

use super::*;
use crate::plugin_proto::{BLOCKS_SINCE, PluginFenceSpec, PluginSummary};

fn text(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\n{extra}")
}

/// A manifest of Luau code that declares the word and names the Cursio that reads the table, then `extra` (tables go last).
fn blocks(extra: &str) -> String {
    text(&format!("kind = \"luau\"\ncapabilities = [\"{PERMISSION}\"]\nengines = {{ cursio = \"{BLOCKS_SINCE}\" }}\n{extra}"))
}

fn plugin(id: &str, kind: PluginKind, status: PluginStatus, words: &[&str]) -> PluginSummary {
    let blocks = if kind == PluginKind::Luau { words.iter().map(|lang| PluginBlockSpec { lang: lang.to_string(), call: None }).collect() } else { Vec::new() };
    let fences = if kind == PluginKind::Luau { Vec::new() } else { words.iter().map(|lang| PluginFenceSpec { lang: lang.to_string() }).collect() };
    PluginSummary { id: id.into(), kind, status, blocks, fences, capabilities: vec![PERMISSION.to_string()], ..PluginSummary::default() }
}

fn code(id: &str, words: &[&str]) -> PluginSummary {
    plugin(id, PluginKind::Luau, PluginStatus::Running, words)
}

fn program(id: &str, words: &[&str]) -> PluginSummary {
    plugin(id, PluginKind::Process, PluginStatus::Running, words)
}

#[test]
fn a_plugin_of_code_that_declares_the_word_and_names_this_cursio_draws_the_blocks_it_names() {
    let manifest = parse_manifest(&blocks("[[blocks]]\nlang = \"metrics\"\n\n[[blocks]]\nlang = \"vega-lite\"\ncall = \"draw\"\n"), "demo").expect("the table reads");
    assert_eq!(manifest.blocks.len(), 2);
    assert_eq!(manifest.blocks[0], PluginBlockSpec { lang: "metrics".into(), call: None });
    assert_eq!(manifest.blocks[1].call.as_deref(), Some("draw"));
    assert!(manifest.unknown.is_empty(), "`blocks` is a table that this Cursio knows: {:?}", manifest.unknown);
    assert_eq!(call_of(&manifest.blocks[0]), "block_metrics", "the function of a block is `block_` and its language");
    assert_eq!(call_of(&PluginBlockSpec { lang: "vega-lite".into(), call: None }), "block_vega_lite", "a letter that a name cannot hold is `_`, as a command's `-` is");
    assert_eq!(call_of(&PluginBlockSpec { lang: "c++".into(), call: None }), "block_c__");
    assert_eq!(call_of(&manifest.blocks[1]), "draw", "the manifest may name the function");
    assert_eq!(line(&manifest).as_deref(), Some("Blocks: metrics, vega-lite"));
    // A manifest with no table has no line, and so has a table whose word the plugin did not declare (it is refused, see below).
    assert_eq!(line(&parse_manifest(&blocks(""), "demo").unwrap()), None);
}

#[test]
fn the_table_is_refused_in_words_without_the_word_without_the_cursio_and_for_a_program() {
    let table = "[[blocks]]\nlang = \"metrics\"\n";
    // No word: the person who turns the plugin on is not told that it draws, so it may not.
    let no_word = parse_manifest(&text(&format!("kind = \"luau\"\nengines = {{ cursio = \"{BLOCKS_SINCE}\" }}\n{table}")), "demo").unwrap_err();
    assert!(no_word.starts_with("line 6:") && no_word.contains("capabilities") && no_word.contains(PERMISSION), "{no_word}");
    let other_word = parse_manifest(&text(&format!("kind = \"luau\"\ncapabilities = [\"places\"]\nengines = {{ cursio = \"{BLOCKS_SINCE}\" }}\n{table}")), "demo").unwrap_err();
    assert!(other_word.contains(PERMISSION), "another word is not this one: {other_word}");
    // No Cursio, or an older one: a Cursio that does not know the table would show the blocks as code and say nothing. A plugin of code that names none is refused first by its kind, in words of the same kind.
    let none = parse_manifest(&text(&format!("kind = \"luau\"\ncapabilities = [\"{PERMISSION}\"]\n{table}")), "demo").unwrap_err();
    assert!(none.contains("engines.cursio"), "{none}");
    let older = parse_manifest(&text(&format!("kind = \"luau\"\ncapabilities = [\"{PERMISSION}\"]\nengines = {{ cursio = \"0.1.0-alpha.6\" }}\n{table}")), "demo").unwrap_err();
    assert!(older.contains("0.1.0-alpha.6") && older.contains(BLOCKS_SINCE), "the words say what it named and what it needs: {older}");
    let newer = parse_manifest(&text(&format!("kind = \"luau\"\ncapabilities = [\"{PERMISSION}\"]\nengines = {{ cursio = \"9.0.0\" }}\n{table}")), "demo");
    assert!(newer.is_ok(), "a plugin that needs a newer Cursio still reads; the turn-on refuses it by the version: {newer:?}");
    // A program draws with `[[fences]]`.
    let program = parse_manifest(&text(&format!("run = [\"sh\", \"run.sh\"]\ncapabilities = [\"{PERMISSION}\"]\nengines = {{ cursio = \"{BLOCKS_SINCE}\" }}\n{table}")), "demo").unwrap_err();
    assert!(program.contains("kind `luau`") && program.contains("[[fences]]"), "{program}");
}

#[test]
fn a_language_is_a_plain_word_that_cursio_does_not_draw_itself_and_is_named_once() {
    let word = |lang: &str| parse_manifest(&blocks(&format!("[[blocks]]\nlang = \"{lang}\"\n")), "demo");
    for good in ["metrics", "c++", "vega-lite", "x.y_z", "9patch"] {
        assert!(word(good).is_ok(), "{good}");
    }
    for own in OWN {
        let refused = word(own).unwrap_err();
        assert!(refused.contains("drawn by Cursio itself") && refused.contains(own), "a word that Cursio draws is nobody's: {refused}");
    }
    for bad in ["", "Metrics", "two words", "-lead", "tab\\t", "\u{43a}\u{43b}", &"x".repeat(LANG_LONGEST + 1)] {
        let refused = word(bad).unwrap_err();
        assert!(refused.contains("not a word of a fence"), "{bad:?}: {refused}");
    }
    let twice = parse_manifest(&blocks("[[blocks]]\nlang = \"nodes\"\n[[blocks]]\nlang = \"nodes\"\n"), "demo").unwrap_err();
    assert!(twice.contains("duplicate") && twice.starts_with("line "), "{twice}");
    let both = parse_manifest(&blocks("[[blocks]]\nlang = \"nodes\"\n[[fences]]\nlang = \"nodes\"\n"), "demo").unwrap_err();
    assert!(both.contains("[[fences]]"), "a language has one way to be drawn: {both}");
    let many: String = (0..=MAX_BLOCKS).map(|at| format!("[[blocks]]\nlang = \"l{at}\"\n")).collect();
    assert!(parse_manifest(&blocks(&many), "demo").unwrap_err().contains(&format!("at most {MAX_BLOCKS}")));
    for call in ["", "1x", "has space", "a-b", &"f".repeat(CALL_LONGEST + 1)] {
        let refused = parse_manifest(&blocks(&format!("[[blocks]]\nlang = \"a\"\ncall = \"{call}\"\n")), "demo").unwrap_err();
        assert!(refused.contains("not the name of a function"), "{call:?}: {refused}");
    }
}

#[test]
fn one_plugin_draws_a_language_and_when_two_name_it_none_does() {
    let list = vec![code("alpha", &["metrics", "nodes"]), code("beta", &["nodes"]), program("gamma", &["kanban"]), program("delta", &["metrics"])];
    let claims = claims(&list);
    assert_eq!(claims.of("kanban").map(|claim| (claim.plugin.as_str(), claim.way)), Some(("gamma", Way::Program)), "a program's fence is drawn as it was");
    assert_eq!(claims.of(" KANBAN ").map(|claim| claim.plugin.as_str()), Some("gamma"), "a fence is matched by its word with the blanks off and in lower case");
    assert!(claims.of("metrics").is_none() && claims.of("nodes").is_none(), "two plugins name each: none draws it");
    assert_eq!(claims.contested, vec![("metrics".to_string(), vec!["alpha".to_string(), "delta".to_string()]), ("nodes".to_string(), vec!["alpha".to_string(), "beta".to_string()])]);
    assert_eq!(claims.others("nodes", "alpha"), Some(vec!["beta"]), "the card of a plugin says who else names the word");
    assert_eq!(claims.others("kanban", "gamma"), None, "a language that is drawn has nobody else");
    assert_eq!(claims.others("rust", "gamma"), None);
    // Turning one of the two off makes the other the one that draws.
    let one = vec![code("alpha", &["metrics", "nodes"]), program("delta", &["metrics"])];
    assert_eq!(super::claims(&one).of("nodes").map(|claim| claim.plugin.as_str()), Some("alpha"));
    let off = vec![code("alpha", &["metrics", "nodes"]), PluginSummary { status: PluginStatus::Off, ..program("delta", &["metrics"]) }];
    assert_eq!(super::claims(&off).of("metrics").map(|claim| (claim.plugin.as_str(), claim.way)), Some(("alpha", Way::Code)));
    assert!(super::claims(&off).contested.is_empty());
}

#[test]
fn a_plugin_that_does_not_run_or_has_not_the_word_or_names_what_cursio_draws_draws_nothing() {
    let failed = PluginSummary { status: PluginStatus::Failed("it fell".into()), ..code("failed", &["a"]) };
    let off = PluginSummary { status: PluginStatus::Off, ..code("off", &["b"]) };
    let wordless = PluginSummary { capabilities: Vec::new(), ..code("wordless", &["c"]) };
    let other_word = PluginSummary { capabilities: vec!["places".into()], ..code("other", &["d"]) };
    let own = code("own", &["mermaid", "svg", "table", "visual", "csv"]);
    let bad = code("bad", &["Not A Word", "", "x y"]);
    let claims = claims(&[failed, off, wordless, other_word, own, bad]);
    assert_eq!(claims, Claims::default(), "nothing is drawn by a plugin that is down, that did not say it draws, or that names what Cursio draws itself: {claims:?}");
    // A program that declares a word of Cursio's own is not given it either: it was never.
    assert!(super::claims(&[program("fenced", &["mermaid", "kanban"])]).of("mermaid").is_none());
}

#[test]
fn a_plugin_is_given_the_language_the_source_and_the_status_and_nothing_of_the_conversation() {
    let source = "{\"p50\": 12}\n  tab\there \u{1f600}\r\n\n";
    let given = request_of(" Metrics ", source).expect("a short block is given");
    assert_eq!(given, json!({ "lang": "metrics", "source": source, "status": "closed" }), "the source is the text between the fences, exactly as it was written");
    let keys: Vec<&String> = given.as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 3, "no key but the three: {keys:?}");
    assert_eq!(request_of("a", &"x".repeat(SOURCE_MOST)).map(|_| ()), Ok(()), "the longest source is given");
    assert_eq!(request_of("a", &"x".repeat(SOURCE_MOST + 1)), Err(Refusal::TooLong), "a source that is longer is given to nobody");
    assert_eq!(Refusal::TooLong.words(), "the block is too long to draw");
}

#[test]
fn the_words_of_cursio_are_held_to_what_the_thread_draws_itself() {
    for word in OWN {
        assert!(!is_lang(word), "{word}");
    }
    assert!(is_call("block_metrics") && is_call("_x1") && !is_call("") && !is_call("9") && !is_call("a b"));
    assert!(declares(&["places".to_string(), PERMISSION.to_string()]) && !declares(&["places".to_string()]));
}
