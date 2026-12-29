//! A model that reads text only, found out by what it answers to a picture (b797; C73 of the matrix of real checks: real omp, a picture, and the
//! whole turn failed with `400 messages.content.type is invalid, allowed values: ['text'] (type=1210) raw-http-request=/Users/.../http-400-requests/...`).
//!
//! omp lists `input: [text, image]` for the models of a router and says in `initialize` that it takes pictures; what is behind the router takes
//! text, so the picture goes (`Shape::Image`) and the provider refuses the request. Nothing says it before the first try, so it is learned from
//! the failure, and only where a card's own words say it (`VendorAcpQuirks::text_only_failure_words`: a phrase that was seen in a real failure,
//! never a guess and never a bare number like 400, which is every other bad request too) AND the send carried a picture as a picture. The same
//! words after a send of words alone, or of a file that went as a link or as text, are the agent's own words and the turn fails as it did.
//!
//! What a Thread does then:
//! 1. the footer says in ONE plain line, in the agent's name, that the model reads text only and the picture did not go (no word of the provider's,
//!    no path of the agent's log: the line is made here, and passes `error_line::plain` as every failure's words do);
//! 2. the person's words and files go back to the field, as a Stop gives back what waited (`QueueDropped`), so that he presses Send again;
//! 3. the Thread remembers the MODEL, not the agent: while the model setting has the same value a picture is left out before the message goes,
//!    as one for an agent that takes none is (`sendable`), and the words go alone. Another model is given pictures as before, and the first one
//!    again if it comes back. The window is NOT told `Takes { image: false }`: it would refuse the picture as it comes back, and say that the
//!    agent takes none, which is not so.

use super::*;

/// How many models a Thread remembers as readers of text only: it is on one model at a time, and a person who tries more than a few has no use for
/// a longer list. The oldest is forgotten first.
const MOST_MODELS: usize = 16;

/// What the engine keeps of it.
#[derive(Default)]
pub(super) struct TextOnly {
    /// The message of the send that is at work when it carried a picture as a picture (an `image` block), as it was said: its words and the files
    /// that went along with them. None for a send of any other kind, so a failure that follows one is never read for the phrases below.
    sent_with_picture: Option<Saying>,
    /// The models, as the model setting words them, that answered a picture as a reader of text only. An empty word is the agent that has no
    /// model setting at all (its one model, which a person cannot change).
    models: Vec<String>,
}

/// What a person is told of a picture that is left out for a model that reads text only: the words of `dialect::left_words`, for the model.
fn left_words(name: &str) -> String {
    tr_f!("{name} was not sent: this model takes no pictures", name = name)
}

impl Engine {
    /// The model that the agent is on, as its setting words it; empty where there is none.
    fn model_now(&self) -> &str {
        self.settings.iter().find(|setting| setting.id == "model" || setting.category == "model").map_or("", |setting| setting.current.as_str())
    }

    /// Whether the model that the agent is on was found to read text only.
    fn model_reads_text_only(&self) -> bool {
        let now = self.model_now();
        self.text_only.models.iter().any(|model| model == now)
    }

    /// The words that say a picture is left out of a message for the model, or None where the model takes them as far as is known. Asked for a
    /// picture that would go as one; any other file goes as it did.
    pub(super) fn text_only_left(&self, name: &str) -> Option<String> {
        self.model_reads_text_only().then(|| left_words(name))
    }

    /// The prompt goes to the agent: what it carries is kept for the end of the turn. Called where the content is made (`prompt_goes`); a send that is
    /// made again as it was (`send_again`) is the same one.
    pub(super) fn text_only_sent(&mut self, saying: &Saying, content: &Value) {
        let picture = content.as_array().is_some_and(|blocks| blocks.iter().any(|block| text(block, "type") == Some("image")));
        self.text_only.sent_with_picture = picture.then(|| saying.clone());
    }

    /// The turn ended in a failure with these words, and `carried` is what it was sent as when that carried a picture. When the card of this agent
    /// says the words are a model's that reads text only: the model is remembered, the person's words and files are given back to the field, and
    /// the line that the footer says is returned. None for any other failure, which stays as the agent said it.
    pub(super) fn text_only_refusal(&mut self, said: &str, carried: Option<Saying>, out: &mut Vec<Out>) -> Option<String> {
        let sent = carried.filter(|sent| !sent.wake)?;
        let card = self.vendor()?;
        let said = said.to_ascii_lowercase();
        if !card.acp_quirks.text_only_failure_words().iter().any(|phrase| said.contains(&phrase.to_ascii_lowercase())) {
            return None;
        }
        let model = self.model_now().to_string();
        if !self.text_only.models.contains(&model) {
            if self.text_only.models.len() >= MOST_MODELS {
                self.text_only.models.remove(0);
            }
            self.text_only.models.push(model);
        }
        let files = if sent.files.is_empty() { Vec::new() } else { vec![sent.files] };
        self.window(out, chat::Event::QueueDropped { part: None, texts: vec![sent.text], files });
        Some(crate::error_line::plain(&format!("The model {} is using reads text only, so the picture did not go", self.who)))
    }

    /// The end of a turn, whatever it ended with: what it was sent as is not read again.
    pub(super) fn text_only_took(&mut self) -> Option<Saying> {
        self.text_only.sent_with_picture.take()
    }
}
