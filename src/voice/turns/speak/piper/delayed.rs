use super::*;
use crate::voice::turns::Call;

#[test]
fn queued_audio_after_the_start_deadline_is_discarded_before_opening_the_device() {
    let (send, receive) = mpsc::sync_channel(2);
    send.try_send(Chunk::Pcm(24_000, vec![1, 2])).unwrap();
    send.try_send(Chunk::End).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut reply = Reply {
        destination: super::super::destination::Destination::stable(),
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

#[test]
fn moving_before_the_first_frame_cancels_the_producer_and_discards_the_queue() {
    let (send, receive) = mpsc::sync_channel(2);
    let cancel = Arc::new(AtomicBool::new(false));
    let mut reply = Reply {
        destination: super::super::destination::Destination::switched(),
        id: SpeechId::new(Call::next(), 1),
        began: None,
        receive,
        cancel: cancel.clone(),
        start: Instant::now(),
        output: None,
        done: false,
    };
    send.try_send(Chunk::Pcm(16_000, vec![7, 9])).unwrap();
    assert_eq!(reply.poll(), Some(Spoke::Cut));
    assert!(reply.output.is_none() && reply.began.is_none());
    drop(reply);
    assert!(cancel.load(Ordering::Acquire));
    assert!(matches!(send.try_send(Chunk::End), Err(mpsc::TrySendError::Disconnected(_))));
}
