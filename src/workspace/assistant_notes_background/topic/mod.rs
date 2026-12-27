//! A local watch for the one open projection. Only Memory's existing
//! review and commit path can turn an editor save into decisions.

mod observation;

use super::super::{Context, Workspace};
use crate::assistant_memory::topic_files::{Document, Snapshot};
use observation::{Action, Session};
use std::rc::Rc;
use std::time::Duration;

/// The panel owns the task. Replacing the topic drops it, including any
/// outstanding response. Never send the card or its store to the worker.
pub(in super::super) fn watch(
    file: Document,
    opened: &Rc<Document>,
    allowed: impl Fn() -> bool + Send + 'static,
    current: impl Fn(&Workspace) -> Option<(&Rc<Document>, Option<&Snapshot>)> + 'static,
    invalidate: impl Fn(&mut Workspace, std::io::ErrorKind, &mut Context<Workspace>) + 'static,
    cx: &mut Context<Workspace>,
) -> gpui_kit::Task<()> {
    let mut session = Session::new(opened);
    cx.spawn(async move |this, cx| {
        let mut inputs = (file, allowed);
        loop {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let (returned, reading) = cx.background_executor().spawn(async move {
                let (document, allowed) = inputs;
                let reading = if allowed() {
                    document.inspect()
                } else {
                    Err(std::io::ErrorKind::PermissionDenied.into())
                };
                ((document, allowed), reading)
            }).await;
            inputs = returned;
            let listening = this.update(cx, |workspace, cx| {
                let Some((active, reviewed)) = current(workspace) else { return false };
                match session.observe(Some(active), reviewed, reading, Document::verify) {
                    Action::Continue => true,
                    Action::Stop => false,
                    Action::Reload(reason) => {
                        invalidate(workspace, reason, cx);
                        false
                    }
                }
            });
            if !listening.unwrap_or(false) {
                break;
            }
        }
    })
}
