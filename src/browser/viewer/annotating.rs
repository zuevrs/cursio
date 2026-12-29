//! The host's side of the Annotate button of the window: what is under a point of the picture, read through the page's protocol by
//! `browser::annotate`, and the boxes of what was picked, asked for again after the page moved. The window points; nothing here is the agent's
//! (`run_unchecked` refuses the commands), and what a page answers is data that `annotate` bounds before any of it leaves the host.

use super::*;
use crate::browser_protocol::annotate::{self, Annotation, Outline, Rect};

/// The page's protocol as `annotate` asks it: the session of the tab in use.
struct Session<'a> {
    cdp: &'a Cdp,
    id: &'a str,
}

impl annotate::Page for Session<'_> {
    fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        self.cdp.call(Some(self.id), method, params)
    }
}

std::thread_local! {
    /// What the last look under the pointer found. The worker of a view is one thread, and the pointer moving inside one element asks the page
    /// for its box and for nothing else.
    static MEMO: std::cell::RefCell<annotate::Memo> = Default::default();
}

impl Host {
    /// Reads the element at a point of the page (its own CSS pixels) as an annotation, with the outline that the window draws for it.
    pub(super) fn annotate_at(&self, x: f64, y: f64) -> Result<(Annotation, Outline), String> {
        let id = self.session_in_use()?;
        let standing = self.annotate_standing(&id);
        let page = Session { cdp: &self.cdp, id: &id };
        annotate::pick(&page, x, y, &standing).map_err(|miss| miss.words())
    }

    /// The outline of the element under the pointer: none where nothing is, or where the page did not answer.
    pub(super) fn annotate_hover(&self, x: f64, y: f64) -> Option<Outline> {
        let id = self.session_in_use().ok()?;
        let page = Session { cdp: &self.cdp, id: &id };
        MEMO.with(|memo| annotate::hover(&page, x, y, &mut memo.borrow_mut()))
    }

    /// The box of each element that was picked, in the order they were asked for: none for one that the page has taken away. The window may ask
    /// for any number; no more than the most that go along with a message are looked at.
    pub(super) fn annotate_boxes(&self, nodes: &[i64]) -> Vec<Option<Rect>> {
        let Ok(id) = self.session_in_use() else { return vec![None; nodes.len().min(annotate::MOST_PICKS)] };
        let page = Session { cdp: &self.cdp, id: &id };
        annotate::boxes(&page, nodes)
    }

    /// Where the page is: its address and its title as the browser lists them, and the size of its window in CSS pixels (nothing, as `0`, where
    /// the page does not say). The address is cut of what a sign-in leaves in it by `annotate`, not here.
    fn annotate_standing(&self, session: &str) -> annotate::Standing {
        let current = lock(&self.state).tab.as_ref().map(|tab| tab.target.clone());
        let (url, title) = self
            .pages()
            .ok()
            .and_then(|pages| {
                pages.into_iter().find(|page| page.get("targetId").and_then(Value::as_str) == current.as_deref()).map(|page| {
                    let field = |name: &str| page.get(name).and_then(Value::as_str).unwrap_or("").to_string();
                    (field("url"), field("title"))
                })
            })
            .unwrap_or_default();
        let viewport = self
            .cdp
            .call(Some(session), "Page.getLayoutMetrics", json!({}))
            .ok()
            .and_then(|metrics| {
                let view = metrics.get("cssVisualViewport").or_else(|| metrics.get("visualViewport"))?;
                let side = |name: &str| view.get(name).and_then(Value::as_f64).filter(|side| side.is_finite() && *side >= 0.0).map(|side| side.round() as u32);
                Some((side("clientWidth")?, side("clientHeight")?))
            })
            .unwrap_or((0, 0));
        annotate::Standing { url: address_of(&url), title: squash(&title), viewport }
    }
}
