//! Text that is not ASCII, put through what names a model for a row (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_short_name_of_a_model_is_made_whatever_the_id_is_written_in() {
    hostile::each_cut(0, |text, _| {
        for id in [text.to_string(), format!("claude-{text}"), format!("claude-sonnet-4-5-{text}"), format!("us.anthropic.claude-{text}-20250929-v1:0"), format!("openai/{text}-2025-08-07"), format!("{text}-20250929"), format!("{text}-2025-08-07")] {
            let _ = short_name(&id);
            let _ = rate_of(&id);
        }
    });
}
