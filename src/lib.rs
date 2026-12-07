//! Sigil v2 validation spike: DESIGN.md v0.3 / OLOG.md v0.3 translated into plain Rust.
pub mod brief;
pub mod challenge;
pub mod config;
pub mod design;
pub mod evidence;
pub mod fmt;
pub mod kernel;
pub mod lock;
pub mod map;
pub mod store;
pub mod sync;
pub mod ts;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sev {
    Info,
    Warn,
    Err,
}

/// One diagnostic. `code` is the stable diagnostic name (e.g. `ForbiddenDependency`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diag {
    pub code: String,
    pub sev: Sev,
    pub at: String,
    pub msg: String,
}

impl Diag {
    pub fn new(code: &str, sev: Sev, at: impl Into<String>, msg: impl Into<String>) -> Diag {
        Diag { code: code.into(), sev, at: at.into(), msg: msg.into() }
    }
}

pub fn sha_hex(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            h.update([0u8]);
        }
        h.update(p.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Rough token estimate used for the `<4K-tok` pack budget (no tokenizer in the spike).
pub fn est_tokens(s: &str) -> usize {
    s.chars().count().div_ceil(4)
}
