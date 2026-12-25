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

    /// Downsamples buffered samples to at most `target_len` points using the LTTB algorithm.
    pub fn downsampled(&self, target_len: usize) -> Vec<Sample> {
        let all = self.to_vec();
        downsample_lttb(&all, target_len)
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

/// Largest-Triangle-Three-Buckets (LTTB) downsampling for preserving visual peaks on long charts.
pub fn downsample_lttb(samples: &[Sample], target_len: usize) -> Vec<Sample> {
    if target_len == 0 {
        return Vec::new();
    }
    if samples.len() <= target_len || target_len <= 2 {
        return if target_len == 1 {
            samples.first().copied().into_iter().collect()
        } else if target_len == 2 && samples.len() >= 2 {
            vec![samples[0], samples[samples.len() - 1]]
        } else {
            samples.to_vec()
        };
    }

    let mut out = Vec::with_capacity(target_len);
    out.push(samples[0]);

    let bucket_size = (samples.len() - 2) as f64 / (target_len - 2) as f64;
    let mut a = 0usize;

    for i in 0..(target_len - 2) {
        let range_start = ((i as f64 * bucket_size).floor() as usize) + 1;
        let range_end =
            ((((i + 1) as f64 * bucket_size).floor() as usize) + 1).min(samples.len() - 1);

        let avg_start = ((((i + 1) as f64 * bucket_size).floor() as usize) + 1).min(samples.len());
        let avg_end = ((((i + 2) as f64 * bucket_size).floor() as usize) + 1).min(samples.len());
        let (mut avg_x, mut avg_y) = (0.0, 0.0);
        let avg_count = avg_end.saturating_sub(avg_start);
        if avg_count > 0 {
            for s in &samples[avg_start..avg_end] {
                avg_x += s.timestamp_ms as f64;
                avg_y += s.value;
            }
            avg_x /= avg_count as f64;
            avg_y /= avg_count as f64;
        } else {
            let last = samples[samples.len() - 1];
            avg_x = last.timestamp_ms as f64;
            avg_y = last.value;
        }

        let point_a = samples[a];
        let ax = point_a.timestamp_ms as f64;
        let ay = point_a.value;
        let mut max_area = -1.0;
        let mut next_a = range_start;

        for (idx, point) in samples[range_start..range_end].iter().enumerate() {
            let area = ((ax - avg_x) * (point.value - ay)
                - (ax - point.timestamp_ms as f64) * (avg_y - ay))
                .abs()
                * 0.5;
            if area > max_area {
                max_area = area;
                next_a = range_start + idx;
            }
        }

        out.push(samples[next_a]);
        a = next_a;
    }

    out.push(samples[samples.len() - 1]);
    out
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

    #[test]
    fn lttb_preserves_endpoints_and_spike_peak() {
        let mut samples = Vec::new();
        for i in 0..100u64 {
            let val = if i == 47 { 250.0 } else { 10.0 };
            samples.push(Sample {
                timestamp_ms: i * 100,
                value: val,
            });
        }
        let down = downsample_lttb(&samples, 12);
        assert_eq!(down.len(), 12);
        assert_eq!(down.first().copied(), samples.first().copied());
        assert_eq!(down.last().copied(), samples.last().copied());
        assert!(down.iter().any(|s| (s.value - 250.0).abs() < 1e-9));
    }
}
