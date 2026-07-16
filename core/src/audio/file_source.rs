use super::ring::{FrameConsumer, FrameProducer, frame_ring};
use super::{AudioFrame, AudioSource};
use crate::events::{FRAME_MS, FRAME_SAMPLES};
use crate::wav;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub struct FileSource {
    path: PathBuf,
    realtime: bool,
    producer: Option<FrameProducer>,
    consumer: Option<FrameConsumer>,
    worker: Option<JoinHandle<()>>,
}

impl FileSource {
    pub fn new(path: PathBuf, realtime: bool) -> Self {
        let (producer, consumer) = frame_ring();
        Self {
            path,
            realtime,
            producer: Some(producer),
            consumer: Some(consumer),
            worker: None,
        }
    }
}

impl AudioSource for FileSource {
    fn start(&mut self) -> Result<(), String> {
        let samples = match wav::read_mono_f32(&self.path) {
            Ok(s) => s,
            Err(wav::WavError::Unreadable(m)) | Err(wav::WavError::Unsupported(m)) => {
                return Err(m);
            }
        };
        let mut producer = self.producer.take().ok_or("source already started")?;
        let realtime = self.realtime;
        self.worker = Some(std::thread::spawn(move || {
            let start = Instant::now();
            for (i, chunk) in samples.chunks(FRAME_SAMPLES).enumerate() {
                if realtime {
                    let target = Duration::from_millis(i as u64 * FRAME_MS);
                    let elapsed = start.elapsed();
                    if target > elapsed {
                        std::thread::sleep(target - elapsed);
                    }
                    producer.push(AudioFrame::from_slice(chunk));
                } else {
                    producer.push_blocking(AudioFrame::from_slice(chunk));
                }
            }
        }));
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.join().ok();
        }
    }

    fn frames(&mut self) -> FrameConsumer {
        self.consumer
            .take()
            .expect("frames() may only be called once")
    }
}
