//! The blocks of an answer that plugins draw, as the window asks for them (`plugin_host::blocks`, `chat_ui::visual::fence`). The Thread's cards ask while they are drawn, and nothing of the window may be
//! changed while a window is drawn: a card puts its ask on a channel (`Blocks::asks`), and a task of the window reads it here and sends it where the plugin is. A plugin of code is asked in the window's
//! own half (`luau_half`, `Order::Block`), which tells what it drew (`Said::Block`); a program is asked over the session (`Request::PluginFence`) and the server tells what it drew (`Reply::PluginFence`). Either way
//! the plugin has a little while (`Via::wait`), and a block that is not drawn by then stays the code that it was written as.
//!
//! Which plugin draws which language is decided when the list of plugins is another (`plugin_blocks_follow`): the plugins that are running, that name a language, and that are the one plugin that does.

use super::*;
use crate::chat_ui::visual::fence::{self, Via};
use crate::plugin_host::blocks::{self as rules, Way};
use crate::tsp;
use futures::channel::mpsc::{UnboundedSender, unbounded};

/// What the window keeps for the blocks that plugins draw.
#[derive(Default)]
pub(crate) struct Blocks {
    /// Where the cards put what they ask of a plugin while they are drawn.
    asks: Option<UnboundedSender<fence::Ask>>,
    /// The task that reads the asks.
    _hears: Option<Task<()>>,
}

/// How the plugin that draws a language is asked.
fn via_of(way: Way) -> Via {
    match way {
        Way::Code => Via::Code,
        Way::Program => Via::Program,
    }
}

impl Workspace {
    /// The list of plugins is another: the Thread is told which blocks plugins draw, and how each is asked. The cards that showed a block of a plugin that is gone are measured again, as the code that
    /// they are now.
    pub(super) fn plugin_blocks_follow(&mut self, cx: &mut Context<Self>) {
        let claims = rules::claims(&self.plugins);
        let providers = claims.drawn.iter().map(|claim| fence::Provider { lang: claim.lang.clone(), plugin: claim.plugin.clone(), via: via_of(claim.way) }).collect();
        let sender = self.plugin_blocks_sender(cx);
        let changed = fence::install(providers, sender);
        fence::remeasure(changed, cx);
    }

    /// The way the cards ask, made once: the cards are drawn on the window's thread and the asks are put on a channel that the window reads.
    fn plugin_blocks_sender(&mut self, cx: &mut Context<Self>) -> fence::Sender {
        if self.plugin_state.blocks.asks.is_none() {
            let (asks, mut heard) = unbounded::<fence::Ask>();
            self.plugin_state.blocks.asks = Some(asks);
            self.plugin_state.blocks._hears = Some(cx.spawn(async move |this, cx| {
                use futures::StreamExt as _;
                while let Some(ask) = heard.next().await {
                    if this.update(cx, |this, cx| this.plugin_block_ask(ask, cx)).is_err() {
                        break;
                    }
                }
            }));
        }
        let asks = self.plugin_state.blocks.asks.clone();
        Rc::new(move |ask| {
            if let Some(asks) = &asks {
                let _ = asks.unbounded_send(ask);
            }
        })
    }

    /// A card asked a plugin to draw a block: the ask goes where the plugin is, and the plugin has its little while.
    fn plugin_block_ask(&mut self, ask: fence::Ask, cx: &mut Context<Self>) {
        let (id, via) = (ask.id, ask.via);
        match via {
            Via::Program => self.session.request(&Request::PluginFence { plugin: ask.plugin, lang: ask.lang, code: ask.code, id }),
            Via::Code => {
                if !self.luau_block(id, &ask.plugin, &ask.lang, &ask.code) {
                    // The half is not there (this window shows another Computer, or it was not started): nobody will answer.
                    self.plugin_fence_answer(id, None, None, cx);
                    return;
                }
            }
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(via.wait()).await;
            this.update(cx, |this, cx| this.plugin_fence_due(id, cx)).ok();
        })
        .detach();
    }

    /// A plugin answered a block of the chat, or could not: the cards that waited for it are drawn again.
    pub(super) fn plugin_fence_answer(&mut self, id: u64, doc: Option<tsp::Native>, error: Option<String>, cx: &mut Context<Self>) {
        let watching = fence::answered(id, doc, error);
        fence::remeasure(watching, cx);
    }

    /// The little while that a plugin has to answer a block of the chat is over.
    fn plugin_fence_due(&mut self, id: u64, cx: &mut Context<Self>) {
        let watching = fence::expired(id);
        fence::remeasure(watching, cx);
    }
}
