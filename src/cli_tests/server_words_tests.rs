//! What `cursio server --help` says of the verb and what `cursio --help` says of its older word: the usage text is the root's, and the verb's own tests (`server_cmd`)
//! hold only what the engine says.

#[test]
fn the_usage_text_and_the_help_of_the_verb_name_its_words_and_options() {
    let help = crate::verb_help("server").expect("`cursio server --help` has the lines of the usage text for it");
    for word in ["status", "start", "stop", "logs", "-n N", "--lines N", "--follow", "Ctrl+C"] {
        assert!(help.contains(word), "no `{word}` in:\n{help}");
    }
    assert!(help.lines().next().is_some_and(|line| line.starts_with("       cursio server status|start|stop|logs")), "{help}");
    // The old word says where the new one is, and the completions offer all of them after the verb.
    assert!(crate::help().contains("cursio --kill-server   end the session server and everything it runs (`cursio server stop` is the same)"));
    let verb = crate::completions::VERBS.iter().find(|verb| verb.name == "server").expect("`server` is in the completions");
    assert_eq!(verb.then, ["status", "start", "stop", "logs"]);
    assert_eq!(verb.flags, ["-n", "--lines", "--follow", "--help"]);
}
