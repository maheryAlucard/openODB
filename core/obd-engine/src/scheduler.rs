use std::collections::HashMap;

const LATENCY_WINDOW_SIZE: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PollPriority {
    Fast,
    Medium,
    Slow,
    OnDemand,
}

impl PollPriority {
    pub fn interval_ms(self) -> Option<u64> {
        match self {
            PollPriority::Fast => Some(50),
            PollPriority::Medium => Some(250),
            PollPriority::Slow => Some(2000),
            PollPriority::OnDemand => None,
        }
    }
}

/// Fixed-capacity rolling RTT tracker (zero heap allocations).
#[derive(Debug, Clone, Copy)]
pub struct LatencyStats {
    samples_ms: [u64; LATENCY_WINDOW_SIZE],
    cursor: usize,
    count: usize,
}

impl Default for LatencyStats {
    fn default() -> Self {
        Self {
            samples_ms: [0; LATENCY_WINDOW_SIZE],
            cursor: 0,
            count: 0,
        }
    }
}

impl LatencyStats {
    pub fn record(&mut self, rtt_ms: u64) {
        self.samples_ms[self.cursor] = rtt_ms;
        self.cursor = (self.cursor + 1) % LATENCY_WINDOW_SIZE;
        if self.count < LATENCY_WINDOW_SIZE {
            self.count += 1;
        }
    }

    pub fn sample_count(&self) -> usize {
        self.count
    }

    pub fn avg_ms(&self) -> Option<f64> {
        if self.count == 0 {
            return None;
        }
        let sum: u64 = self.samples_ms[..self.count].iter().sum();
        Some(sum as f64 / self.count as f64)
    }

    pub fn max_ms(&self) -> Option<u64> {
        if self.count == 0 {
            return None;
        }
        self.samples_ms[..self.count].iter().copied().max()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveTuningSnapshot {
    pub sample_count: usize,
    pub avg_rtt_ms: Option<f64>,
    pub max_rtt_ms: Option<u64>,
    pub fast_interval_ms: u64,
    pub medium_interval_ms: u64,
    pub slow_interval_ms: u64,
    pub recommended_batch_size: usize,
}

#[derive(Debug, Clone, Copy)]
struct Subscription {
    priority: PollPriority,
    last_polled_ms: Option<u64>,
}

/// Priority-tiered scheduler that batches due Mode 01 PIDs and adapts intervals/batching
/// to rolling per-adapter response-time stats without starving slow sensors.
#[derive(Debug, Default)]
pub struct AdaptiveScheduler {
    subs: HashMap<u8, Subscription>,
    latency: LatencyStats,
}

impl AdaptiveScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&mut self, pid: u8, priority: PollPriority) {
        self.subs
            .entry(pid)
            .and_modify(|s| s.priority = priority)
            .or_insert(Subscription {
                priority,
                last_polled_ms: None,
            });
    }

    pub fn unsubscribe(&mut self, pid: u8) {
        self.subs.remove(&pid);
    }

    pub fn clear(&mut self) {
        self.subs.clear();
    }

    pub fn record_poll_latency(&mut self, rtt_ms: u64) {
        self.latency.record(rtt_ms);
    }

    pub fn latency_stats(&self) -> LatencyStats {
        self.latency
    }

    /// Returns the latency-adjusted polling interval for `priority`.
    /// When no RTT samples are recorded yet, returns the exact default tier interval.
    pub fn effective_interval_ms(&self, priority: PollPriority) -> Option<u64> {
        let base = priority.interval_ms()?;
        let Some(avg) = self.latency.avg_ms() else {
            return Some(base);
        };
        if avg <= 25.0 {
            Some(base)
        } else if avg <= 80.0 {
            Some(match priority {
                PollPriority::Fast => (avg * 1.5).round().max(base as f64) as u64,
                PollPriority::Medium => (avg * 4.0).round().max(base as f64) as u64,
                PollPriority::Slow => base.max(2000),
                PollPriority::OnDemand => unreachable!(),
            })
        } else {
            Some(match priority {
                PollPriority::Fast => (avg * 2.0).round().max(160.0) as u64,
                PollPriority::Medium => (avg * 5.0).round().max(500.0) as u64,
                PollPriority::Slow => base.max(3000),
                PollPriority::OnDemand => unreachable!(),
            })
        }
    }

    /// Recommends a CAN multi-PID batch size capped at `max_cap` based on rolling RTT.
    /// Returns `max_cap` before latency samples exist.
    pub fn recommended_batch_size(&self, max_cap: usize) -> usize {
        if max_cap <= 1 {
            return max_cap;
        }
        let Some(avg) = self.latency.avg_ms() else {
            return max_cap;
        };
        let target = if avg <= 25.0 {
            max_cap
        } else if avg <= 80.0 {
            4
        } else {
            2
        };
        target.min(max_cap)
    }

    pub fn tuning_snapshot(&self, max_cap: usize) -> AdaptiveTuningSnapshot {
        AdaptiveTuningSnapshot {
            sample_count: self.latency.sample_count(),
            avg_rtt_ms: self.latency.avg_ms(),
            max_rtt_ms: self.latency.max_ms(),
            fast_interval_ms: self.effective_interval_ms(PollPriority::Fast).unwrap_or(50),
            medium_interval_ms: self
                .effective_interval_ms(PollPriority::Medium)
                .unwrap_or(250),
            slow_interval_ms: self
                .effective_interval_ms(PollPriority::Slow)
                .unwrap_or(2000),
            recommended_batch_size: self.recommended_batch_size(max_cap),
        }
    }

    pub fn mark_polled(&mut self, pids: &[u8], now_ms: u64) {
        for pid in pids {
            if let Some(sub) = self.subs.get_mut(pid) {
                sub.last_polled_ms = Some(now_ms);
            }
        }
    }

    /// Returns up to `max_batch` due PIDs ordered by priority first, then staleness.
    pub fn next_due_batch(&self, now_ms: u64, max_batch: usize) -> Vec<u8> {
        if max_batch == 0 {
            return Vec::new();
        }
        let mut due: Vec<(u8, PollPriority, u64)> = Vec::new();
        for (&pid, sub) in &self.subs {
            let Some(interval) = self.effective_interval_ms(sub.priority) else {
                continue;
            };
            let elapsed = match sub.last_polled_ms {
                None => u64::MAX,
                Some(last) => now_ms.saturating_sub(last),
            };
            if sub.last_polled_ms.is_none() || elapsed >= interval {
                due.push((pid, sub.priority, elapsed));
            }
        }

        due.sort_by(|a, b| {
            a.1.cmp(&b.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.0.cmp(&b.0))
        });
        due.into_iter()
            .take(max_batch)
            .map(|(pid, _, _)| pid)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prioritizes_fast_then_stale_and_respects_batch_cap() {
        let mut sched = AdaptiveScheduler::new();
        sched.subscribe(0x05, PollPriority::Slow);
        sched.subscribe(0x0C, PollPriority::Fast);
        sched.subscribe(0x0D, PollPriority::Fast);
        sched.subscribe(0x10, PollPriority::Medium);
        sched.subscribe(0x42, PollPriority::OnDemand);

        let batch = sched.next_due_batch(0, 3);
        assert_eq!(batch, vec![0x0C, 0x0D, 0x10]);

        sched.mark_polled(&batch, 0);
        // At t = 20ms, only unpolled Slow PID (0x05) is due; OnDemand (0x42) is excluded.
        assert_eq!(sched.next_due_batch(20, 3), vec![0x05]);
        sched.mark_polled(&[0x05], 20);
        // At t = 60ms, Fast PIDs are due again.
        assert_eq!(sched.next_due_batch(60, 3), vec![0x0C, 0x0D]);
    }

    #[test]
    fn adapts_intervals_and_batch_size_from_rolling_rtt() {
        let mut sched = AdaptiveScheduler::new();
        // Fast USB/STN profile (10 ms)
        for _ in 0..8 {
            sched.record_poll_latency(10);
        }
        let fast = sched.tuning_snapshot(6);
        assert_eq!(fast.fast_interval_ms, 50);
        assert_eq!(fast.medium_interval_ms, 250);
        assert_eq!(fast.slow_interval_ms, 2000);
        assert_eq!(fast.recommended_batch_size, 6);

        // Moderate BT Classic profile (50 ms)
        let mut bt = AdaptiveScheduler::new();
        for _ in 0..8 {
            bt.record_poll_latency(50);
        }
        let mod_snap = bt.tuning_snapshot(6);
        assert_eq!(mod_snap.fast_interval_ms, 75);
        assert_eq!(mod_snap.medium_interval_ms, 250);
        assert_eq!(mod_snap.recommended_batch_size, 4);

        // Slow BLE profile (120 ms)
        let mut ble = AdaptiveScheduler::new();
        for _ in 0..8 {
            ble.record_poll_latency(120);
        }
        let slow_snap = ble.tuning_snapshot(6);
        assert_eq!(slow_snap.fast_interval_ms, 240);
        assert_eq!(slow_snap.medium_interval_ms, 600);
        assert_eq!(slow_snap.slow_interval_ms, 3000);
        assert_eq!(slow_snap.recommended_batch_size, 2);
    }
}
