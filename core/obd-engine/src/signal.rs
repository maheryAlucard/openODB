//! Per-PID exponential moving average (EMA) smoothing and rate-of-change / spike detection.

use crate::ring_buffer::Sample;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalFilterConfig {
    /// Smoothing factor in `(0.0, 1.0]`; higher values react faster to new samples.
    pub alpha: f64,
    /// Absolute delta from previous raw reading that triggers a spike alert.
    pub spike_delta: f64,
    /// Optional absolute rate-of-change threshold (units per second) triggering a spike alert.
    pub max_rate_per_sec: Option<f64>,
}

impl Default for SignalFilterConfig {
    fn default() -> Self {
        Self {
            alpha: 0.3,
            spike_delta: f64::INFINITY,
            max_rate_per_sec: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalUpdate {
    pub raw: f64,
    pub ema: f64,
    pub rate_per_sec: f64,
    pub is_spike: bool,
}

#[derive(Debug, Clone)]
pub struct SignalFilter {
    config: SignalFilterConfig,
    last: Option<(Sample, f64)>, // (last raw sample, last ema)
}

impl SignalFilter {
    pub fn new(config: SignalFilterConfig) -> Self {
        Self {
            config: SignalFilterConfig {
                alpha: config.alpha.clamp(0.01, 1.0),
                spike_delta: config.spike_delta.max(0.0),
                max_rate_per_sec: config.max_rate_per_sec.map(|v| v.max(0.0)),
            },
            last: None,
        }
    }

    pub fn reset(&mut self) {
        self.last = None;
    }

    pub fn update(&mut self, sample: Sample) -> SignalUpdate {
        let Some((prev, prev_ema)) = self.last else {
            self.last = Some((sample, sample.value));
            return SignalUpdate {
                raw: sample.value,
                ema: sample.value,
                rate_per_sec: 0.0,
                is_spike: false,
            };
        };

        let ema = self.config.alpha * sample.value + (1.0 - self.config.alpha) * prev_ema;
        let delta = sample.value - prev.value;
        let dt_ms = sample.timestamp_ms.saturating_sub(prev.timestamp_ms);
        let rate_per_sec = if dt_ms > 0 {
            delta / (dt_ms as f64 / 1000.0)
        } else {
            0.0
        };

        let delta_spike = delta.abs() > self.config.spike_delta;
        let rate_spike = self
            .config
            .max_rate_per_sec
            .is_some_and(|limit| dt_ms > 0 && rate_per_sec.abs() > limit);

        self.last = Some((sample, ema));
        SignalUpdate {
            raw: sample.value,
            ema,
            rate_per_sec,
            is_spike: delta_spike || rate_spike,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ema_smooths_step_change() {
        let mut filter = SignalFilter::new(SignalFilterConfig {
            alpha: 0.5,
            spike_delta: 100.0,
            max_rate_per_sec: None,
        });
        let u0 = filter.update(Sample {
            timestamp_ms: 0,
            value: 10.0,
        });
        assert_eq!(u0.ema, 10.0);
        assert!(!u0.is_spike);

        let u1 = filter.update(Sample {
            timestamp_ms: 100,
            value: 20.0,
        });
        assert!((u1.ema - 15.0).abs() < 1e-9);
        assert!((u1.rate_per_sec - 100.0).abs() < 1e-9);
        assert!(!u1.is_spike);
    }

    #[test]
    fn detects_delta_and_rate_spikes() {
        let mut delta_filter = SignalFilter::new(SignalFilterConfig {
            alpha: 0.3,
            spike_delta: 15.0,
            max_rate_per_sec: None,
        });
        delta_filter.update(Sample {
            timestamp_ms: 0,
            value: 90.0,
        });
        assert!(
            delta_filter
                .update(Sample {
                    timestamp_ms: 1000,
                    value: 110.0,
                })
                .is_spike
        );

        let mut rate_filter = SignalFilter::new(SignalFilterConfig {
            alpha: 0.3,
            spike_delta: 100.0,
            max_rate_per_sec: Some(25.0),
        });
        rate_filter.update(Sample {
            timestamp_ms: 0,
            value: 90.0,
        });
        assert!(
            rate_filter
                .update(Sample {
                    timestamp_ms: 200,
                    value: 100.0, // 50 units/s > 25 units/s
                })
                .is_spike
        );
    }
}
