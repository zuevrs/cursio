//! A tool of pi that nothing here has heard of (an extension's, or one that a later pi has): its call is told with its own name, with what it was given and with what it printed, as the calls
//! of pi's own tools are, and a picture that it gives back is kept.

use super::*;

#[test]
fn a_tool_that_nothing_knows_is_told_with_its_own_name_its_arguments_and_its_words() {
    let args = json!({"flux": 3, "mode": "fast"});
    let call = tool_call_row("t1", "zork_flux", &args);
    assert_eq!((call["title"].as_str(), call["kind"].as_str()), (Some("zork_flux"), Some("other")), "{call}");
    assert_eq!(call["rawInput"], args, "what it was given stands as it came");

    let returned = json!({"content": [{"type": "text", "text": "zorked 3 fluxes"}, {"type": "image", "data": "AAAA", "mimeType": "image/png"}], "details": {"fluxes": 3}});
    let end = tool_result_row("t1", "zork_flux", &returned, false);
    assert_eq!(end["status"], "completed");
    assert_eq!(end["rawOutput"], returned, "what it gave back stands as it came, with its details");
    let shown = end["content"].to_string();
    assert!(shown.contains("zorked 3 fluxes") && shown.contains("image/png"), "its words and its picture are what the row shows: {shown}");
}

#[test]
fn a_call_of_such_a_tool_that_failed_says_so_and_keeps_what_it_said() {
    let end = tool_result_row("t2", "zork_flux", &json!({"content": [{"type": "text", "text": "the flux is not there"}]}), true);
    assert_eq!(end["status"], "failed");
    assert!(end["content"].to_string().contains("the flux is not there"), "{end}");
}
