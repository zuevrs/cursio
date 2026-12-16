//! What a card of the rail does with the words that were typed on it (`rail::words` says what they are): a message to the agent, or the answer that it asks for in words. Words are never
//! a choice. The reply that had a digit or a yes in it used to pick the option of a dialog that it matched (`menu_choice_of`), and a person who wrote "yes" to a question about something else
//! gave leave; here an agent that asks the person to choose is not sent words at all, and the card says so.

use super::*;
use crate::quick_entry::Carry;
use crate::rail::words::Typed;

impl Workspace {
    /// The words `text` that were typed on the card of the agent in pane `id` are sent, as `typed` says they are for. `asked` is the question of a Thread that the card showed when they were
    /// written, where it is known: words are the answer to that one, and to no other. Nothing is changed where they are not sent, and why comes back as one line, for whoever sent them to
    /// give them back to the person.
    pub fn say_card_words(&mut self, id: PaneId, text: &str, typed: Typed, asked: Option<u64>, cx: &mut Context<Self>) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Err(tr!("Nothing to say").to_string());
        }
        match typed {
            Typed::Choose => Err(tr!("It asks you to choose: pick one of its answers, or open its Thread").to_string()),
            Typed::Message => self.say_to_agent(id, text, &Carry::default(), cx),
            Typed::Answer => self.answer_in_words(id, text, asked, cx),
        }
    }

    /// The answer in words to the question that the agent asks now: a Thread answers its own question as its field does (and a question that is not asked now, or is another than the one
    /// the card showed, is not answered: the words would be a message that nobody asked for); a program in a terminal that asks for words is typed them, as a paste. Nothing here reads the
    /// words for an option.
    fn answer_in_words(&mut self, id: PaneId, text: &str, asked: Option<u64>, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return Err(tr!("That agent is not there any more").to_string());
        };
        if let Some(now) = terminal.read(cx).chat().map(|log| log.asked().map(|ask| ask.id)) {
            if asked.is_some_and(|shown| now != Some(shown)) {
                return Err(tr!("That question is not asked any more").to_string());
            }
            return self.answer_chat_with_words(id, text, cx);
        }
        // The value of an ask of its own (`tsp`) is the first thing `reply_to` takes the words for, before anything is read from the screen.
        if terminal.read(cx).ask.as_ref().is_some_and(|ask| ask.id.is_some()) {
            self.reply_to(id, text, cx);
            return Ok(());
        }
        self.type_reply(id, text, cx);
        Ok(())
    }
}
