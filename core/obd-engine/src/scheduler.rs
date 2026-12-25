use std::collections::HashMap;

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

#[derive(Debug, Clone, Copy)]
struct Subscription {
    priority: PollPriority,
    last_polled_ms: Option<u64>,
}

/// Priority-tiered scheduler that batches due Mode 01 PIDs without starving slow sensors.
#[derive(Debug, Default)]
pub struct AdaptiveScheduler {
    subs: HashMap<u8, Subscription>,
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
            let Some(interval) = sub.priority.interval_ms() else {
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
}
