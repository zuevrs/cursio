//! The words the foot line says once the picture of a part of the screen (`Point at the screen`) has been put somewhere. The pointer
//! sends nothing: the picture lands on a prompt, and the person says what is to be done with it. So the notice says it was added, and
//! never that it was sent (`sent` is for a message that has left).

/// The picture is on the line of the pane in front, as a path is: there was no agent to take it. `size` is the picture's.
pub(super) fn picture_on_the_line(size: &str) -> String {
    tr_f!("Picture put on the line \u{b7} {size}", size = size)
}

/// The picture is on the prompt of the agent of that name. The same turn of words as the tip of every door that adds to a prompt
/// (`Add this piece to Claude's prompt`).
pub(super) fn picture_added_to(name: &str, size: &str) -> String {
    tr_f!("Picture added to {name}\u{2019}s prompt \u{b7} {size}", name = name, size = size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_waits_on_a_prompt_is_said_to_be_added_there_and_not_to_be_sent() {
        let size = "1280\u{d7}720";
        assert_eq!(picture_added_to("Claude Code", size), "Picture added to Claude Code\u{2019}s prompt \u{b7} 1280\u{d7}720");
        assert_eq!(picture_on_the_line(size), "Picture put on the line \u{b7} 1280\u{d7}720");
        // The old words said `Picture sent to Claude Code` and `Picture sent`: nothing had left.
        for said in [picture_added_to("Claude Code", size), picture_on_the_line(size)] {
            assert!(!said.to_lowercase().contains("sent"), "{said}");
        }
    }
}
