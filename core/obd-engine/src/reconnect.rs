//! Adaptive exponential-backoff reconnect state machine for flaky wireless adapters.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconnectPolicy {
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub max_attempts: u32,
    pub failure_threshold: u32,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        Self {
            base_delay_ms: 1_000,
            max_delay_ms: 30_000,
            max_attempts: 8,
            failure_threshold: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectState {
    Connected,
    Degraded { consecutive_failures: u32 },
    BackoffWaiting { attempt: u32, next_retry_ms: u64 },
    Reconnecting { attempt: u32 },
    Exhausted,
}

#[derive(Debug, Clone)]
pub struct ReconnectStateMachine {
    policy: ReconnectPolicy,
    state: ReconnectState,
}

impl Default for ReconnectStateMachine {
    fn default() -> Self {
        Self::new(ReconnectPolicy::default())
    }
}

impl ReconnectStateMachine {
    pub fn new(policy: ReconnectPolicy) -> Self {
        Self {
            policy,
            state: ReconnectState::Connected,
        }
    }

    pub fn policy(&self) -> ReconnectPolicy {
        self.policy
    }

    pub fn state(&self) -> ReconnectState {
        self.state
    }

    /// Computes capped exponential backoff delay for a 1-indexed `attempt`.
    pub fn next_delay_ms(&self, attempt: u32) -> u64 {
        let shift = attempt.saturating_sub(1).min(30);
        let factor = 1u64 << shift;
        self.policy
            .base_delay_ms
            .saturating_mul(factor)
            .min(self.policy.max_delay_ms)
    }

    /// Records a healthy poll response and returns the machine to `Connected`.
    pub fn record_success(&mut self) -> ReconnectState {
        self.state = ReconnectState::Connected;
        self.state
    }

    /// Records a failed poll while connected/degraded; enters `BackoffWaiting` once
    /// `failure_threshold` consecutive failures occur.
    pub fn record_poll_failure(&mut self, now_ms: u64) -> ReconnectState {
        let threshold = self.policy.failure_threshold.max(1);
        match self.state {
            ReconnectState::Connected => {
                if threshold == 1 {
                    self.enter_backoff(1, now_ms)
                } else {
                    self.state = ReconnectState::Degraded {
                        consecutive_failures: 1,
                    };
                    self.state
                }
            }
            ReconnectState::Degraded {
                consecutive_failures,
            } => {
                let next = consecutive_failures.saturating_add(1);
                if next >= threshold {
                    self.enter_backoff(1, now_ms)
                } else {
                    self.state = ReconnectState::Degraded {
                        consecutive_failures: next,
                    };
                    self.state
                }
            }
            other => other,
        }
    }

    /// Returns true if the backoff window has elapsed and a reconnect attempt should start.
    pub fn should_attempt_reconnect(&self, now_ms: u64) -> bool {
        matches!(
            self.state,
            ReconnectState::BackoffWaiting { next_retry_ms, .. } if now_ms >= next_retry_ms
        )
    }

    /// Transitions from `BackoffWaiting` into `Reconnecting`, returning the 1-indexed attempt.
    pub fn begin_reconnect(&mut self) -> Option<u32> {
        if let ReconnectState::BackoffWaiting { attempt, .. } = self.state {
            self.state = ReconnectState::Reconnecting { attempt };
            Some(attempt)
        } else {
            None
        }
    }

    /// Records a failed reconnect attempt, scheduling the next backoff or exhausting retries.
    pub fn record_reconnect_failure(&mut self, now_ms: u64) -> ReconnectState {
        let current_attempt = match self.state {
            ReconnectState::Reconnecting { attempt }
            | ReconnectState::BackoffWaiting { attempt, .. } => attempt,
            _ => 0,
        };
        if current_attempt >= self.policy.max_attempts {
            self.state = ReconnectState::Exhausted;
            self.state
        } else {
            self.enter_backoff(current_attempt.saturating_add(1), now_ms)
        }
    }

    /// Resets the state machine back to `Connected` (e.g. on manual disconnect or fresh connect).
    pub fn reset(&mut self) {
        self.state = ReconnectState::Connected;
    }

    fn enter_backoff(&mut self, attempt: u32, now_ms: u64) -> ReconnectState {
        if self.policy.max_attempts == 0 {
            self.state = ReconnectState::Exhausted;
            return self.state;
        }
        let delay = self.next_delay_ms(attempt);
        self.state = ReconnectState::BackoffWaiting {
            attempt,
            next_retry_ms: now_ms.saturating_add(delay),
        };
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enters_backoff_only_after_failure_threshold() {
        let mut sm = ReconnectStateMachine::new(ReconnectPolicy {
            base_delay_ms: 1_000,
            max_delay_ms: 8_000,
            max_attempts: 4,
            failure_threshold: 3,
        });

        assert_eq!(
            sm.record_poll_failure(100),
            ReconnectState::Degraded {
                consecutive_failures: 1
            }
        );
        assert_eq!(
            sm.record_poll_failure(200),
            ReconnectState::Degraded {
                consecutive_failures: 2
            }
        );
        assert_eq!(
            sm.record_poll_failure(300),
            ReconnectState::BackoffWaiting {
                attempt: 1,
                next_retry_ms: 1_300
            }
        );
        assert!(!sm.should_attempt_reconnect(1_299));
        assert!(sm.should_attempt_reconnect(1_300));
    }

    #[test]
    fn exponential_backoff_caps_and_exhausts() {
        let mut sm = ReconnectStateMachine::new(ReconnectPolicy {
            base_delay_ms: 1_000,
            max_delay_ms: 3_000,
            max_attempts: 4,
            failure_threshold: 1,
        });

        assert_eq!(sm.next_delay_ms(1), 1_000);
        assert_eq!(sm.next_delay_ms(2), 2_000);
        assert_eq!(sm.next_delay_ms(3), 3_000);
        assert_eq!(sm.next_delay_ms(4), 3_000);
        assert_eq!(sm.next_delay_ms(100), 3_000);

        assert_eq!(
            sm.record_poll_failure(0),
            ReconnectState::BackoffWaiting {
                attempt: 1,
                next_retry_ms: 1_000
            }
        );
        assert_eq!(sm.begin_reconnect(), Some(1));
        assert_eq!(
            sm.record_reconnect_failure(1_000),
            ReconnectState::BackoffWaiting {
                attempt: 2,
                next_retry_ms: 3_000
            }
        );
        assert_eq!(sm.begin_reconnect(), Some(2));
        assert_eq!(
            sm.record_reconnect_failure(3_000),
            ReconnectState::BackoffWaiting {
                attempt: 3,
                next_retry_ms: 6_000
            }
        );
        assert_eq!(sm.begin_reconnect(), Some(3));
        assert_eq!(
            sm.record_reconnect_failure(6_000),
            ReconnectState::BackoffWaiting {
                attempt: 4,
                next_retry_ms: 9_000
            }
        );
        assert_eq!(sm.begin_reconnect(), Some(4));
        assert_eq!(
            sm.record_reconnect_failure(9_000),
            ReconnectState::Exhausted
        );
    }

    #[test]
    fn success_resets_degraded_or_reconnecting_state() {
        let mut sm = ReconnectStateMachine::new(ReconnectPolicy::default());
        sm.record_poll_failure(0);
        sm.record_poll_failure(100);
        assert_eq!(sm.record_success(), ReconnectState::Connected);

        sm.record_poll_failure(200);
        sm.record_poll_failure(300);
        sm.record_poll_failure(400);
        assert_eq!(sm.begin_reconnect(), Some(1));
        assert_eq!(sm.record_success(), ReconnectState::Connected);
    }
}
