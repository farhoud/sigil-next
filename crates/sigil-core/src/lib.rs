//! The deterministic Sigil workspace reader shared by the sigil command, the
//! language server and sigilc.
//!
//! Modified for Sigil v2: adds the isolated `v2` module (Apache-2.0 section 4).
pub mod language;
pub mod types;
pub mod v2;
