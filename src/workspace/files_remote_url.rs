//! Copy remote URL in the menu of a file of the Files tree (`b3385`): the address of the file on the site of its project's remote goes to the clipboard, built by
//! `gitops::remote_url_of` from the remote, the branch and the path that git keeps it under. Nothing is guessed: a file that git does not keep, a project with no remote and a
//! remote that is not on a site whose addresses are known each say so in a sentence, and the clipboard is left as it was.

use super::files_ops::shown;
use super::*;

impl Workspace {
    /// Copy remote URL: the address of the file on the site of its project goes to the clipboard, or the reason that it cannot is said. Git is asked off the window's thread.
    pub(super) fn files_remote_url(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let named = shown(&path);
            let done = cx.background_executor().spawn(async move { crate::gitops::remote_url_of(&path) }).await;
            let _ = this.update(cx, |this, cx| this.files_remote_url_told(&named, done, cx));
        })
        .detach();
    }

    fn files_remote_url_told(&mut self, name: &str, done: Result<String, crate::gitops::NoUrl>, cx: &mut Context<Self>) {
        match done {
            Ok(url) => {
                cx.write_to_clipboard(ClipboardItem::new_string(url));
                self.say_here(tr_f!("Copied the remote URL of {name}.", name = name), false, cx);
            }
            Err(no) => self.say_here(no_url_words(name, &no), true, cx),
        }
    }
}

/// Why there is no address to copy, in a sentence.
fn no_url_words(name: &str, no: &crate::gitops::NoUrl) -> String {
    use crate::gitops::{Error, NoUrl};
    match no {
        NoUrl::NotKept => tr_f!("{name} is not in git yet, so it has no page on the remote.", name = name),
        NoUrl::UnknownSite => tr!("The remote of this project is not on GitHub, GitLab or Bitbucket: Cursio does not know its web addresses.").to_string(),
        NoUrl::Git(Error::NotARepo) => tr!("This file is not in a project that git keeps.").to_string(),
        NoUrl::Git(Error::NoRemote) => tr!("This project has no remote yet.").to_string(),
        NoUrl::Git(error) => tr_f!("The remote URL was not copied: {why}.", why = error),
    }
}
