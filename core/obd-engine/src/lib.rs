//! Transport abstraction, adaptive priority scheduler, reconnect backoff, signal filtering,
//! CSV replay transport, and fixed-capacity ring buffers with LTTB downsampling.

pub mod reconnect;
pub mod replay;
pub mod ring_buffer;
pub mod scheduler;
pub mod signal;
pub mod transport;

pub use reconnect::{ReconnectPolicy, ReconnectState, ReconnectStateMachine};
pub use replay::ReplayTransport;
pub use ring_buffer::{downsample_lttb, RingStats, Sample, TelemetryRingBuffer};
pub use scheduler::{AdaptiveScheduler, PollPriority};
pub use signal::{SignalFilter, SignalFilterConfig, SignalUpdate};
pub use transport::{Transport, TransportError};
