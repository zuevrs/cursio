//! The palette's "Install the cursio command" (build84, c1): the same act as the button of Settings, Terminal, Command line, said in the
//! window as one line when it is done. Linking is `command_link`'s: it never replaces a file that is not Cursio's own link and never
//! asks for a password, and where it cannot do what is asked the line gives the command for the person to run. The login shell is asked
//! what the PATH is, which takes a moment, so it runs out of the way of the window.

use super::*;
use crate::command_link::world::World;

impl Workspace {
    /// Links the `cursio` command for this Mac's shell and says what came of it. A computer's window has nothing to link on this Mac.
    pub(super) fn install_command_line(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let said = cx
                .background_executor()
                .spawn(async {
                    let world = World::current();
                    let home = world.home().to_path_buf();
                    world.install().map(|done| done.says(Some(&home)))
                })
                .await;
            let _ = this.update(cx, |this, cx| match said {
                Ok(words) => this.notice(words, false, cx),
                Err(words) => this.notice(words, true, cx),
            });
        })
        .detach();
    }

    /// The first run (`command_link::first_run`, `build115_new_tab_starts_calm`, t6): the first time that a Cursio which stands in Applications runs, the
    /// command is linked for the person's own terminals, quietly and once: no sheet, no notice, no question. What it did is kept in one small file of the
    /// data folder, so that Settings can say it and a person who removes the link is never given one again by Cursio itself. The window of this Mac only,
    /// and never where the Mac is a made-up one: a test, a script or a picture does not write to the machine that runs it, nor leave its mark there.
    /// The login shell is asked what the PATH is, which takes a moment, so it runs out of the way of the window.
    pub(super) fn link_command_at_first_run(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || crate::command_link::world::made_up_wanted().is_some() {
            return;
        }
        cx.background_executor()
            .spawn(async {
                let _ = World::real().at_first_run(&crate::config::data_dir());
            })
            .detach();
    }
}
