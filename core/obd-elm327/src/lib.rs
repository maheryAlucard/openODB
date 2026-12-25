//! ELM327 AT command generation, CAN multi-PID batching, and adapter state machine.

pub mod commands;
pub mod state_machine;

pub use commands::{
    build_mode01_batch_command, AT_ADAPTIVE_TIMING_OFF, AT_AUTO_PROTOCOL, AT_ECHO_OFF,
    AT_HEADERS_OFF, AT_LINEFEEDS_OFF, AT_PROTOCOL_NUMBER, AT_RESET, AT_SPACES_OFF, AT_VOLTAGE,
    MAX_MODE01_BATCH_SIZE,
};
pub use state_machine::{Elm327Driver, ElmCapabilities, ElmError, ElmState};
