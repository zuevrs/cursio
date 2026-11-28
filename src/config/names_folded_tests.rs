//! The names that a file lists once (`font.fallback`, `acp_agents`, `own_screen_agents`, `tsp_agents`) are told apart by `fold::lower`, as every place that looks for a person's words tells them: a
//! name with a letter written as itself and the same name with the letter and its mark apart are one name, and a capital that is made small as a letter and a mark (`İ`) is the letter.

use super::*;

#[test]
fn a_name_listed_twice_with_a_letter_written_the_other_way_is_listed_once() {
    let config = Config::parse(
        "acp_agents = [\"caf\\u00e9 agent\", \"CAFE\\u0301 agent\", \"other\"]\n\
         own_screen_agents = [\"caf\\u00e9\", \"cafe\\u0301\"]\n\
         tsp_agents = [\"\\u0130stanbul\", \"istanbul\"]\n\
         [font]\n\
         fallback = [\"Caf\\u00e9 Sans\", \"cafe\\u0301 sans\"]\n",
    )
    .expect("a config");
    assert_eq!(config.acp_agents, ["caf\u{e9} agent", "other"], "the first of two names that are one is kept as it was written");
    assert_eq!(config.own_screen_agents, ["caf\u{e9}"]);
    assert_eq!(config.tsp_agents, ["\u{130}stanbul"]);
    assert_eq!(config.font.fallback.as_deref(), Some(&["Caf\u{e9} Sans".to_string()][..]));
}
