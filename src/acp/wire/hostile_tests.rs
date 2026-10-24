//! Text that is not ASCII, put through what reads the commands an agent offers (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line, cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_a_command_says_it_does_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, 240)] {
            let update = json!({"availableCommands": [{"name": "plan", "description": said, "input": {"hint": said}}]});
            let commands = commands_of(&update);
            assert_eq!(commands.len(), 1);
            let line = said.split_whitespace().collect::<Vec<_>>().join(" ");
            hostile::assert_cut_whole(&line, 240, &commands[0].about);
            if let Some(hint) = &commands[0].hint {
                hostile::assert_cut_whole(&line, 120, hint);
            }
        }
    });
}
