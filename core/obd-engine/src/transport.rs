use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    Disconnected,
    Timeout,
    Io(String),
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::Disconnected => write!(f, "transport is disconnected"),
            TransportError::Timeout => write!(f, "transport command timed out"),
            TransportError::Io(msg) => write!(f, "transport I/O error: {msg}"),
        }
    }
}

impl std::error::Error for TransportError {}

/// Synchronous command-response transport implemented by simulators or OS bridges.
pub trait Transport: Send {
    fn send_command(&mut self, cmd: &str) -> Result<String, TransportError>;
}
