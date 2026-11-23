//! The folders and files that the system hands to the app (build84, c4): Finder's Open in Cursio, a folder dropped on the Dock icon, and
//! `open -a Cursio FOLDER`. They arrive on the main thread, out of the system's own calls, at a moment when there may be no window yet to
//! give them to, so they are queued here and the app's task carries them to the window (`Shell::open_path_asked`), which opens them as
//! `cursio PATH` does. What came before the window listened is kept and given when it does, so that a folder that STARTED the app opens as
//! its first tab. The `cursio://` links that the system hands over the same way (`deeplink`) have a queue of their own, with the same
//! rule, and the window reads them one by one (`Shell::link_handed_over`).

use crate::deeplink::Handed;
use crate::open_door::path_of_url;
use futures::channel::mpsc::UnboundedSender;
use std::path::PathBuf;
use std::sync::Mutex;

struct Queue {
    to_the_window: Option<UnboundedSender<PathBuf>>,
    waiting: Vec<PathBuf>,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue { to_the_window: None, waiting: Vec::new() });

fn queue() -> std::sync::MutexGuard<'static, Queue> {
    QUEUE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The window begins to listen: what was handed over before is given to it now.
pub fn listen(to_the_window: UnboundedSender<PathBuf>) {
    let mut queue = queue();
    for path in queue.waiting.drain(..) {
        let _ = to_the_window.unbounded_send(path);
    }
    queue.to_the_window = Some(to_the_window);
}

/// Paths that the system handed over.
pub fn hand_over(paths: impl IntoIterator<Item = PathBuf>) {
    let mut queue = queue();
    for path in paths {
        match &queue.to_the_window {
            Some(window) => {
                let _ = window.unbounded_send(path);
            }
            None => queue.waiting.push(path),
        }
    }
}

/// How many links are kept for a window that is not listening yet. A few are a person who pressed a link while Cursio was starting; more is noise.
pub const MOST_LINKS_WAITING: usize = 8;

struct LinkQueue {
    to_the_window: Option<UnboundedSender<Handed>>,
    waiting: Vec<Handed>,
}

static LINKS: Mutex<LinkQueue> = Mutex::new(LinkQueue { to_the_window: None, waiting: Vec::new() });

fn links() -> std::sync::MutexGuard<'static, LinkQueue> {
    LINKS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The window begins to listen for links: what was handed over before is given to it now, in order.
pub fn listen_links(to_the_window: UnboundedSender<Handed>) {
    let mut queue = links();
    for handed in queue.waiting.drain(..) {
        let _ = to_the_window.unbounded_send(handed);
    }
    queue.to_the_window = Some(to_the_window);
}

/// Links that the system handed over, each read already (`deeplink::parse`): the link, or why it was refused, for the window to say.
pub fn hand_over_links(handed: impl IntoIterator<Item = Handed>) {
    let mut queue = links();
    for each in handed {
        if let Some(window) = &queue.to_the_window {
            let _ = window.unbounded_send(each);
        } else if queue.waiting.len() < MOST_LINKS_WAITING {
            queue.waiting.push(each);
        }
    }
}

/// Addresses that the system handed over (`file:///Users/me/My%20App/`): the ones that name a file or a folder of this Mac are paths, the
/// ones of the scheme `cursio` are links (`deeplink`), and the others are none of ours.
pub fn hand_over_urls(urls: &[String]) {
    hand_over(urls.iter().filter_map(|url| path_of_url(url)));
    hand_over_links(urls.iter().filter_map(|url| crate::deeplink::parse(url)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::channel::mpsc::unbounded;

    /// The queue is one for the whole process, so the tests that use it are one test.
    #[test]
    fn what_is_handed_over_before_the_window_listens_is_given_when_it_does_and_in_order() {
        hand_over_urls(&["file:///tmp/first".to_string(), "https://example.com/not-ours".to_string(), "file:///tmp/My%20App/".to_string()]);
        let (to_the_window, mut heard) = unbounded();
        listen(to_the_window);
        // After that, paths go straight through.
        hand_over([PathBuf::from("/tmp/third")]);
        let mut paths = Vec::new();
        while let Ok(path) = heard.try_recv() {
            paths.push(path);
        }
        assert_eq!(paths, vec![PathBuf::from("/tmp/first"), PathBuf::from("/tmp/My App"), PathBuf::from("/tmp/third")]);
    }
}
