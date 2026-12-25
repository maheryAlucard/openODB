//! Transport abstraction, adaptive priority scheduler, reconnect backoff, and fixed-capacity ring buffers.

pub mod reconnect;
pub mod ring_buffer;
pub mod scheduler;
pub mod transport;

pub use reconnect::{ReconnectPolicy, ReconnectState, ReconnectStateMachine};
pub use ring_buffer::{RingStats, Sample, TelemetryRingBuffer};
pub use scheduler::{AdaptiveScheduler, PollPriority};
pub use transport::{Transport, TransportError};
