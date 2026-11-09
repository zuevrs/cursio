//! What the computer that the window is on is called, where its owner has given it no name: `This Mac` on a Mac, and a PC's own word on Windows. The lists of tabs, the
//! Computers page, the palette and the sentence that says where no agent was found all say it through here, so that they say one thing (`os_words` has the two forms and
//! a test that reads them).

/// As the name of the computer in a list: `This Mac` on a Mac and in a test of the window, `This PC` on Windows.
pub fn in_a_list() -> &'static str {
    crate::os_words::system_words("This Mac")
}

/// Inside a sentence: `this Mac` on a Mac and in a test of the window, `this PC` on Windows.
pub fn in_a_sentence() -> &'static str {
    crate::os_words::system_words("this Mac")
}
