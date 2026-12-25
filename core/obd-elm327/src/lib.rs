//! ELM327 AT command generation, CAN multi-PID batching, and adapter state machine.

pub mod commands;
pub mod state_machine;

pub use commands::{
    build_at_set_timeout, build_mode01_batch_command, build_stn_stpx_command,
    build_stn_stpx_pid_command, AT_ADAPTIVE_TIMING_AUTO1, AT_ADAPTIVE_TIMING_AUTO2,
    AT_ADAPTIVE_TIMING_OFF, AT_AUTO_PROTOCOL, AT_CAN_AUTO_FORMATTING_ON, AT_ECHO_OFF,
    AT_HEADERS_OFF, AT_LINEFEEDS_OFF, AT_PROTOCOL_NUMBER, AT_RESET, AT_SPACES_OFF, AT_VOLTAGE,
    MAX_MODE01_BATCH_SIZE, ST_BAUD_RATE_115200, ST_EXTENDED_TIMEOUT, ST_IDENTIFY, ST_PROTOCOL_TX,
};
pub use state_machine::{
    qualify_adapter_for_flashing, AdapterQualification, Elm327Driver, ElmCapabilities, ElmError,
    ElmState, FlashAdapterTier, TransportMedium,
};
