use std::collections::VecDeque;

pub const PREROLL_MS: usize = 400;

pub struct PrerollBuffer {
    samples: VecDeque<f32>,
    capacity: usize,
}

impl PrerollBuffer {
    pub fn new(sample_rate: u32) -> Self {
        let capacity = sample_rate as usize * PREROLL_MS / 1000;
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    pub fn push(&mut self, samples: &[f32]) {
        for &s in samples {
            if self.samples.len() == self.capacity {
                self.samples.pop_front();
            }
            self.samples.push_back(s);
        }
    }

    pub fn drain(&mut self) -> Vec<f32> {
        self.samples.drain(..).collect()
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }
}
