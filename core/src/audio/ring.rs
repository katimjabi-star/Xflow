use super::AudioFrame;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub const RING_CAPACITY_FRAMES: usize = 38;

pub struct FrameProducer {
    inner: rtrb::Producer<AudioFrame>,
    dropped: Arc<AtomicU64>,
}

pub struct FrameConsumer {
    inner: rtrb::Consumer<AudioFrame>,
    dropped: Arc<AtomicU64>,
}

pub fn frame_ring() -> (FrameProducer, FrameConsumer) {
    let (producer, consumer) = rtrb::RingBuffer::new(RING_CAPACITY_FRAMES);
    let dropped = Arc::new(AtomicU64::new(0));
    (
        FrameProducer {
            inner: producer,
            dropped: dropped.clone(),
        },
        FrameConsumer {
            inner: consumer,
            dropped,
        },
    )
}

impl FrameProducer {
    pub fn push(&mut self, frame: AudioFrame) {
        if self.inner.push(frame).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn push_blocking(&mut self, frame: AudioFrame) {
        let mut pending = frame;
        loop {
            match self.inner.push(pending) {
                Ok(()) => return,
                Err(rtrb::PushError::Full(returned)) => {
                    pending = returned;
                    if self.inner.is_abandoned() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    }

    pub fn frames_dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl FrameConsumer {
    pub fn try_pop(&mut self) -> Option<AudioFrame> {
        self.inner.pop().ok()
    }

    pub fn pop_blocking(&mut self, timeout: Duration) -> Option<AudioFrame> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if let Ok(frame) = self.inner.pop() {
                return Some(frame);
            }
            if std::time::Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn is_source_done(&self) -> bool {
        self.inner.is_abandoned()
    }

    pub fn frames_dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}
