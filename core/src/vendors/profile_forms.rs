//! An agent whose two forms are two profiles of one program (a slice of the card, at the end of the list). dsh runs nothing bare: its Thread is `dsh --profile acp` and its screen is `dsh --profile tui`, a
//! folder in its home that the person makes first, so a dsh without it is a Thread only. What the window asks of that (which word of a start line belongs to a form and goes with it, what starts the screen, and
//! whether there is one) is read here, from the card, and never from the name of the agent.

/// The two profiles of an agent whose forms are profiles of one program.
#[derive(Clone, Copy, Debug)]
pub struct ProfileForms {
    /// The flag that names the profile on a line (`--profile`, alone before the name or as `--profile=NAME`).
    pub flag: &'static str,
    /// The profile that runs the Thread, and the one that runs the screen. Each is the form's own word and goes with the form: a line that goes from one form to the other has it taken out (a second `--profile`
    /// would follow the first), and the other form puts its own in.
    pub thread: &'static str,
    pub screen: &'static str,
    /// What starts the screen, in this one place: what goes back to a session is added after it (`Product::terminal`, `Product::resume`), and nothing types the program bare, which stops with an error.
    pub screen_command: fn() -> String,
    /// Whether the program of THIS computer has the profile of its screen, which the person makes (`Product::has_screen`): what is on another computer cannot be seen from here.
    pub has_screen: fn() -> bool,
}

impl ProfileForms {
    /// Whether `name` is the profile of one of the two forms, and not one that the person made for something else.
    pub fn is_a_form(&self, name: &str) -> bool {
        name == self.thread || name == self.screen
    }
}

impl PartialEq for ProfileForms {
    /// Two are one when they say the same words and are the same functions (the cards are compared as a whole: `VendorSpec` is `Eq`).
    fn eq(&self, other: &Self) -> bool {
        self.flag == other.flag
            && self.thread == other.thread
            && self.screen == other.screen
            && std::ptr::fn_addr_eq(self.screen_command, other.screen_command)
            && std::ptr::fn_addr_eq(self.has_screen, other.has_screen)
    }
}

impl Eq for ProfileForms {}
