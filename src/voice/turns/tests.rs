//! The tests of the conversation, with stand-ins for every device: the order of a talk (`machine`), what each agent says back that is read aloud
//! (`reply`), and the two together (`driver`). The stand-ins (`fixtures`) are for whatever tests the conversation where it is taken up. The microphone is not opened while the voice can be
//! heard (`playback`), and the Windows input and voice are tried with the conversation, end to end and over stand-ins for the PC (`windows_talk`, and `windows_limits` for what is said before
//! anyone speaks). That what a Thread reads of a PC is what its microphone then gets is `windows_seam`, and what a person who chose the recognizer on this computer is told is `local_choice`.
//! Where a word can be lost between the person and the engine is tried over the real adapter of the microphone and a recognizer that is a script (`capture`), and that adapter when it is opened for
//! its level alone and handed on to a talk is `watch_mic`. The order of a talk that the key still holds when its recognizer is over is `held`. What an open microphone makes of the sentence that the voice is tried by when the room gives it back is `sample_echo`. A second
//! spoken turn with each of the three agents, and what must not disturb it (a late end of the first reading, a stopped turn, an agent that is started again), is `second_turn`.
//! What a conversation that lets a person speak over the voice does where it ends, when the system says nothing of the route, for a short word and for the button is `cut_in_ends`.
//! What a hands-free talk does with a phrase that was said in full and waits to go, while the person goes on speaking over its end, is `next_phrase`, and what it does with the same phrase when the
//! microphone, or the leave to listen, is lost while it waits is `kept_in_a_loss`. What a talk by the key does with the words that were said in full when the microphone is lost under it before the key
//! is let go is `held_in_a_loss`. What it does with the first words of a talk that no recognizer had said in full when the microphone was lost (kept as text to write over by hand, never sent, and
//! never put beside words that were said in full) is `heard_in_a_loss`. What a hands-free talk keeps when the call stands still for any other reason (a Thread that is moved or whose link is down) or
//! after first words that came to nothing, and what a recognizer that fails after its own last words takes back, is `kept_over_a_pause`.
//! What reaches the Thread when a recognizer ends a request by itself at a pause and the talk goes on over the next, with two phrases made in memory for a voice, is `synthetic_talk`.
//! What the conversation keeps in sight of the turn that the Thread took last, for the strip to show beside what is being said now, is `last_turn`.
//! How long a spoken turn takes, counted from the person's last words to the message, the reply, the ask for the voice and its first sound, with numbers and no words, is `pace`.

mod acoustic;
mod spoken_scope;
mod adapters;
mod attended;
mod barge;
mod boundaries;
mod capture;
mod client_listing;
mod cut_in;
mod cut_in_ends;
mod cut_over;
mod driver;
mod early_reply;
mod early_voice;
mod editing;
mod evidence;
pub(crate) mod fixtures;
mod conversation;
mod grace;
mod live;
mod hands_free_call;
mod hang_up_with_words_kept;
mod input_lost;
mod interplay;
mod kept_in_a_loss;
mod kept_over_a_pause;
mod last_turn;
mod follow_up;
mod heard_in_a_loss;
mod heard_without_a_last_word;
mod held;
mod held_in_a_loss;
mod news;
mod next_phrase;
mod local_choice;
mod machine;
mod overhear;
mod pace;
mod playback;
mod press_by_voice;
mod quick_orders;
mod reply;
mod sample;
mod sample_echo;
mod sample_interrupted;
mod second_turn;
mod speech_kinds;
mod synthetic_talk;
mod watch_mic;
mod windows_limits;
mod windows_seam;
#[cfg(feature = "offscreen")]
mod windows_talk;
