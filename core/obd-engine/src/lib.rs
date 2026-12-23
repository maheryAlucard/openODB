//! Transport abstraction, adaptive priority scheduler, and fixed-capacity ring buffers.

pub mod ring_buffer;
pub mod scheduler;
pub mod transport;

pub use ring_buffer::{RingStats, Sample, TelemetryRingBuffer};
pub use scheduler::{AdaptiveScheduler, PollPriority};
pub use transport::{Transport, TransportError};
