use super::*;
use crate::voice::turns::Call;

#[test]
fn queued_audio_after_the_start_deadline_is_discarded_before_opening_the_device() {
    let (send, receive) = mpsc::sync_channel(2);
    send.try_send(Chunk::Pcm(24_000, vec![1, 2])).unwrap();
    send.try_send(Chunk::End).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut reply = Reply {
        id: SpeechId::new(Call::next(), 1),
        began: None,
        receive,
        cancel: cancel.clone(),
        start: Instant::now() - FIRST,
        output: None,
        done: false,
    };
    assert!(matches!(reply.poll(), Some(Spoke::Failed(NoVoice::Failed(_)))));
    assert!(reply.began.is_none() && reply.output.is_none());
    assert!(matches!(send.try_send(Chunk::End), Err(mpsc::TrySendError::Full(_))));
    drop(reply);
    assert!(cancel.load(Ordering::Acquire));
}
