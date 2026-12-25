#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub timestamp_ms: u64,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingStats {
    pub count: usize,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
}

/// Fixed-capacity ring buffer with O(1) push and zero allocations after construction.
#[derive(Debug, Clone)]
pub struct TelemetryRingBuffer {
    buf: Vec<Sample>,
    capacity: usize,
    head: usize,
    len: usize,
}

impl TelemetryRingBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            buf: vec![
                Sample {
                    timestamp_ms: 0,
                    value: 0.0
                };
                cap
            ],
            capacity: cap,
            head: 0,
            len: 0,
        }
    }

    pub fn push(&mut self, sample: Sample) {
        self.buf[self.head] = sample;
        self.head = (self.head + 1) % self.capacity;
        if self.len < self.capacity {
            self.len += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn latest(&self) -> Option<Sample> {
        if self.len == 0 {
            return None;
        }
        let idx = if self.head == 0 {
            self.capacity - 1
        } else {
            self.head - 1
        };
        Some(self.buf[idx])
    }

    /// Iterates stored samples from oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = Sample> + '_ {
        let start = if self.len < self.capacity {
            0
        } else {
            self.head
        };
        (0..self.len).map(move |offset| self.buf[(start + offset) % self.capacity])
    }

    pub fn to_vec(&self) -> Vec<Sample> {
        self.iter().collect()
    }

    pub fn stats(&self) -> Option<RingStats> {
        if self.len == 0 {
            return None;
        }
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut sum = 0.0;
        for s in self.iter() {
            if s.value < min {
                min = s.value;
            }
            if s.value > max {
                max = s.value;
            }
            sum += s.value;
        }
        Some(RingStats {
            count: self.len,
            min,
            max,
            avg: sum / self.len as f64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_computes_stats() {
        let mut rb = TelemetryRingBuffer::new(3);
        rb.push(Sample {
            timestamp_ms: 1,
            value: 10.0,
        });
        rb.push(Sample {
            timestamp_ms: 2,
            value: 20.0,
        });
        rb.push(Sample {
            timestamp_ms: 3,
            value: 30.0,
        });
        rb.push(Sample {
            timestamp_ms: 4,
            value: 40.0,
        });

        assert_eq!(rb.len(), 3);
        assert_eq!(
            rb.to_vec().iter().map(|s| s.value).collect::<Vec<_>>(),
            vec![20.0, 30.0, 40.0]
        );
        assert_eq!(rb.latest().unwrap().value, 40.0);

        let st = rb.stats().unwrap();
        assert_eq!(st.count, 3);
        assert_eq!(st.min, 20.0);
        assert_eq!(st.max, 40.0);
        assert!((st.avg - 30.0).abs() < 1e-9);
    }
}
