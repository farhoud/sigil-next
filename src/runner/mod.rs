//! `sigil test`: run a test command, read its report, and record per-test proofs in `.sigil/cache/proofs.json` (Phase 2C).
//!
//! Reports are parsed into one neutral result list ([`ParsedReport`]); [`matcher`] ties each result to `TestedBy` ids
//! against the pre-run test index and fails closed on ambiguity; [`merge`] is the only code that writes `proofs.json`.
pub mod jsjson;
pub mod junit;
pub mod matcher;
pub mod merge;
pub mod plan;
pub mod pyjson;
pub mod run;
pub mod rust_out;

/// A report format a user can name in `--report <fmt>:<path>` or `--ingest <fmt>:<path>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fmt {
    Junit,
    PytestJson,
    VitestJson,
    JestJson,
    NextestJson,
}

impl Fmt {
    pub fn parse(name: &str) -> Option<Fmt> {
        Some(match name {
            "junit" => Fmt::Junit,
            "pytest-json" => Fmt::PytestJson,
            "vitest-json" => Fmt::VitestJson,
            "jest-json" => Fmt::JestJson,
            "nextest-json" => Fmt::NextestJson,
            _ => return None,
        })
    }

    pub const NAMES: &'static str = "junit, pytest-json, vitest-json, jest-json, nextest-json";
}

/// What one runner result says. Only the exact known pass statuses are `Pass`; anything a parser does not recognize is
/// `Skip`, so an unrecognized status can never prove a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
}

/// Where a result says it came from, in the terms its runner uses. The matcher turns this into candidate test ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Vitest and Jest: the reported file and `ancestorTitles` plus `title`.
    Js { file: String, titles: Vec<String> },
    /// `pytest-json-report`: the file and the class chain plus function name from the node id, parameter suffix removed.
    Py { file: String, chain: Vec<String>, case: bool },
    /// A JUnit test case whose producer is unknown: the raw attributes, read by every id strategy.
    Junit { classname: String, name: String, file: Option<String>, suite: String },
    /// `cargo test`: the section header's package-relative target path and binary stem, and the libtest name.
    Cargo { target: String, stem: String, name: String },
    /// `cargo nextest` (libtest JSON): the package, the target and the libtest name.
    Nextest { package: String, target: NextestTarget, name: String },
}

/// The target a nextest result belongs to, as far as its output says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextestTarget {
    /// A package's library (binary id `pkg`).
    Lib,
    /// An integration test file (binary id `pkg::name`).
    Test(String),
    /// A binary target (binary id `pkg::bin/name`).
    Bin(String),
    /// A target whose kind the output does not say (libtest JSON names `pkg::target$test`).
    Named(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseResult {
    /// The runner's own name for the result, for ambiguity messages.
    pub name: String,
    pub outcome: Outcome,
    pub source: Source,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedReport {
    pub results: Vec<CaseResult>,
    /// The workspace root a report states about itself (`pytest-json-report`), used to normalize its paths.
    pub root: Option<String>,
    /// For `cargo test` output: whether a section header or `running N tests` line was seen, i.e. the stream is a
    /// parseable `cargo test` run at all.
    pub recognized: bool,
}

/// Parse report `text` of format `fmt`. A report that cannot be read at all is an error, never a guess.
pub fn parse(fmt: Fmt, text: &str) -> Result<ParsedReport, String> {
    match fmt {
        Fmt::Junit => junit::parse(text),
        Fmt::PytestJson => pyjson::parse(text),
        Fmt::VitestJson | Fmt::JestJson => jsjson::parse(text),
        Fmt::NextestJson => rust_out::parse_libtest_json(text),
    }
}
