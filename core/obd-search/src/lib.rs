//! Sub-millisecond Universal Smart Finder spanning PIDs, DTCs, symptoms, and guided checks.

pub mod engine;

pub use engine::{SearchHit, SearchKind, SmartFinder};
