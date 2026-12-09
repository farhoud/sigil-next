//! The proofs merge (2C KTD16): the only code that decides what `proofs.json` holds after a run. Pure: the file as read
//! under the lock, this run's per-id decisions, the pre-run test index and the pre-run hashes in; the new file out.
use super::matcher::Decision;
use crate::store::{Proof, ProofsFile};
use std::collections::{BTreeMap, BTreeSet};

/// What a run does to one id (the table in the plan's design section):
///
/// | observation for the id | recorded proof | ambiguity entry |
/// |---|---|---|
/// | passed, or a parameterized group all passed | `Pass` with the pre-run hash | cleared |
/// | failed | `Fail` with the pre-run hash | cleared |
/// | skipped, ignored, todo, flaky, partly skipped | removed | cleared |
/// | several results, or a result matching several ids | removed | set |
/// | not observed | unchanged | unchanged |
/// | not in the pre-run index | removed | removed |
///
/// `hash_of` gives the pre-run `dep_closure_hash` of a test id's file. Unknown top-level keys survive.
pub fn merge(existing: ProofsFile, decisions: &BTreeMap<String, Decision>, index: &BTreeSet<String>, hash_of: &dyn Fn(&str) -> Option<String>) -> ProofsFile {
    let mut out = existing;
    for (id, d) in decisions {
        match d {
            Decision::Pass | Decision::Fail => match hash_of(id) {
                Some(h) => {
                    let outcome = if *d == Decision::Pass { "Pass" } else { "Fail" };
                    out.tests.insert(id.clone(), Proof { outcome: outcome.into(), dep_closure_hash: h });
                    out.ambiguous.remove(id);
                }
                // no hash, no proof: never record an outcome that cannot go stale
                None => {
                    out.tests.remove(id);
                }
            },
            Decision::NoProof => {
                out.tests.remove(id);
                out.ambiguous.remove(id);
            }
            Decision::Ambiguous(a) => {
                out.tests.remove(id);
                out.ambiguous.insert(id.clone(), a.clone());
            }
        }
    }
    out.tests.retain(|id, _| index.contains(id));
    out.ambiguous.retain(|id, _| index.contains(id));
    out
}
