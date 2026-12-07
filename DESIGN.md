# Sigil v2 Design Specification

**Status:** Validated Architecture v0.5 (Empirical Core Spike + Spikes A–E + Vendored `sigil-core` Frontend Spec)  
**Grounded in:** [PROBLEM.md](./PROBLEM.md) · [OLOG.md](./OLOG.md) · [VALIDATION_REPORT.md](./VALIDATION_REPORT.md) · [PROGRESS.md](./PROGRESS.md)  
**Language Compatibility:** Sigil 0.9.0 Grammar + v2 Tag-Resolution & Formatting Semantics (`crates/sigil-core` vendored from upstream Apache-2.0 `packages/core` + isolated `src/v2/` module; single always-on code path)  
**Scope:** v0.1 Core Specification

---

## 1. Purpose, Framing & First Principles

AI coding agents generate hundreds of lines of working code in seconds, but humans lose rationale, ownership, and system comprehension when diffs outpace review ([PROBLEM.md](./PROBLEM.md) §§2–4).

**What Sigil v2 actually verifies (honest scope):**
Empirical validation against the real 7-file `slotted` design showed that ~9% of compiled facets formalize into machine-checkable relational architecture facts (`Forbids`, `Allows`, `OnlyImporter`, `Acyclic`, `Exposes`), while the remaining ~91% (`logic`, `cases`, `state`) represent domain behavior verified through executable tests and human review. Sigil v2 is therefore an **architecture, test-linkage, and human-ownership verification engine** — *not* a formal prover of arbitrary English prose:

1. **Day-1 Brownfield Comprehension (`sigil map` + `sigil ratchet`):** Delivers immediate architectural X-Ray (inputs, outputs, dependency SCCs, fan-in/out) and a one-way coupling/export ratchet in seconds with **zero `.sigil` files and zero LLM calls**.
2. **Human → Machine (Greenfield Blueprint):** Humans write readable domain intent, constraints, cases, and rationale in Sigil `.sigil` files (Sigil 0.9.0 grammar with v2 tag-resolution and formatting semantics) — even **before any code exists** — and verify architectural boundaries deterministically.
3. **Machine → Human (Explanation & Human Ownership):** When an agent writes or edits code, a single-shot `sigil sync` updates compiled intent/bindings, executable tests prove linked rules (`sigil test --`), and a **Risk-First `sigil brief`** surfaces spec erosion, blast radius, tag-linked `decisions`, and **≤3 human-answered Ownership Challenges**.

### Hard Architectural Laws

- **Sigil 0.9.0 Grammar + v2 Tag Semantics (`crates/sigil-core`):** Zero invented block, contract, or `@import` syntax inside `.sigil`. Built by vendoring upstream Apache-2.0 `sigil-core` (3 deps: `serde`, `serde_json`, `regex`, zero kernel/tree-sitter logic) and attaching 4 intentional tag-resolution/formatting upgrades in an isolated `src/v2/` module (single always-on path; see §3). Note that files valid under 0.9.0 can gain tag references or case-folded duplicate/delimiter collision errors under v2. Case-sensitive component names, `@import` cycles allowed unless `Acyclic` is claimed, unused `@import` errors, Interface evidence, and `tools.sigil` sibling coexistence with `tools.sigilc` per `sigil-config.md:34` are preserved.
- **Plain Deterministic Rust Kernel (`1A` — Zero `egglog` in v0.1):** All structural, boundary, binding, probe, and Belnap polarity checks run in plain Rust (~570 LOC core validated in the spike; ~900 LOC full v0.1). No `0/1` negation hacks, no S-expr emission, no custom law sandbox in v0.1.
- **No Fake LLM Green Badges (`2B`):** LLMs never mint green `Inferred` or `CleanRoom` compliance badges. Automated green `Proven` status comes **exclusively from fresh executable tests** (requiring **every** linked test of a rule to pass).
- **No English-Prose Regexes:** Free human language is never classified into formal logic by keyword regexes. Prose is compiled at author time by the host agent via `sigil sync --pack/--apply` into typed JSONL facts and verified **100% deterministically** thereafter.
- **LLM Never Reads `.jsonl` State + Honest Trust Boundary:** Skills strictly forbid coding agents from opening, reading, or hand-editing `.sigil/{ir,bindings,answers,cache}/*` (preserving zero context bloat). `sigil check` independently re-validates every stored row's **structure and invariants** as untrusted. **Trust-boundary reality:** An agent with unrestricted shell write access can technically forge local `proofs.json` or `answers/*.jsonl`; tamper-resistant enforcement lives in **CI** (where CI runs `sigil test --` fresh and human reviewers inspect `answers/*.jsonl` in PR review, while the CLI's TTY check guards normal interactive sessions).
- **VCS- & CI-Agnostic Filesystem CLI:** `sigil check` is 100% offline, embeds zero API keys or HTTP clients, and works identically in terminals, `pre-commit` hooks, CI jobs, or non-Git directories.
- **Zero Ceremony for Rationale:** Editing `goal` or `decisions` prose never triggers `IrStale` and never requires `ack` rituals.
- **Zero Composite Scores:** Reports show raw verification facts, erosion counters, and citations — never opaque health percentages.

---

## 2. System Architecture Overview

```mermaid
flowchart LR
    S[".sigil<br/>(Sigil 0.9.0 grammar + v2 tag semantics · crates/sigil-core + sigil fmt)"] -->|sigil sync<br/>(Auto-Heal + Single-Shot <4K-tok Delta)| IR[".sigil/ir/*.jsonl<br/>(Content-Addressed Design Facts)"]
    C["Source Code + Tests<br/>(Rust / TS / Python)"] -->|Tree-sitter AST| I["Observed Code Facts<br/>(exports, imports, anchors, tests)"]
    C -->|Zero-LLM Day 1| MAP["sigil map / sigil ratchet<br/>(X-Ray + One-Way Baseline)"]
    B[".sigil/bindings/*.jsonl<br/>(Implements, TestedBy, Anchors, Probes)"] --> K
    T["sigil test -- <cmd>"] -->|Runner Output| P[".sigil/cache/proofs.json<br/>(dep_closure_hash)"]
    A[".sigil/answers/*.jsonl<br/>(TTY Human Ownership Answers)"] --> K
    IR --> K["Deterministic Rust Kernel<br/>(9 Relations, Belnap Polarity, 18 Diags)"]
    I --> K
    P --> K
    K --> CHK["sigil check [--gate --base <ref>]"]
    K --> BR["sigil brief<br/>(Red Box + Blast Radius + Challenges + Decisions)"]
```

### Planning Before Code Exists (Greenfield Mode)

When a component's configured `scope` matches zero files on disk (or `--design-only` is passed):
- Only normative intent facts (`ir/*.jsonl` + `@import`-derived `uses`) enter the Rust kernel.
- Catches `ForbiddenDependency` (transitive, including cross-component `Forbids { subject, target, declared_in }`), `ClosedWorldViolation`, `VisibilityBreach` (`OnlyImporter`), `DependencyCycle` (`Warn`, or `Err` if `Acyclic { over }` covers the cycle), `DanglingRef`, `AnchorLost`, `IrStale`, and `FactsHollowed` **before a single line of code is written**.
- `check --design-only` prints exact rule counts (`rules: N open`) so paraphrased/unbound rules are never invisible.

---

## 3. Authored Language (Sigil 0.9.0 Grammar + v2 Tag Semantics via `crates/sigil-core`) & Workspace Config

### Pure Frontend Crate Boundary (`crates/sigil-core`)

Rather than maintaining a hand-rolled regex parser alongside upstream Sigil, `sigil-v2` vendors upstream Apache-2.0 `packages/core` as a workspace crate (`crates/sigil-core/`, keeping its `LICENSE` intact and leaving `/Users/farhoud/Workspace/sigil/` untouched).
- **Strict Boundary:** `crates/sigil-core` owns `.sigil` lexing/parsing, tokenized tag resolution, formatting (`sigil fmt`), upstream `SIGIL_*` diagnostics, and `.sigil/config.json` loading — with **zero** v2 kernel, IR, or tree-sitter dependencies (`serde`, `serde_json`, `regex` only), keeping compilation fast and preserving clean reuse for a future LSP.

### `.sigil` Syntax (Sigil 0.9.0 Block Grammar)

- **Imports:** `@path/to/file.sigil from ComponentName import { tag one, tag two }` (workspace-root resolved, file-scoped; unused selections are static errors; cycles are permitted unless an `Acyclic { over }` claim exists).
- **Components:** `component Name { ... }` (case-sensitive uniqueness in `.sigil` per `sigil-reference.md`; the case-insensitive-filename safeguard for component names is deferred and belongs to the store, which first writes per-component files, not to the parser).
- **Contracts:** Required non-empty `goal` and `interface`; optional `state`, `logic`, `constraints`, `cases`, `decisions` (ordered per `sigil-reference.md`, each at most once per component).
- **Facets:** Blank-line-separated prose paragraphs with optional attached fenced payload (` ```[type] ... ``` `, 3+ backticks) and CommonMark `[label](dest)` inline links / `![alt](dest)` images (relative links resolve from the `.sigil` file's directory). Inline backticks in prose are ordinary text.
- **Tags (`*tag name*`) & Concept Tag Grouping (`tag name { ... }`):** Non-Interface Tags need Interface evidence to be imported; grouping blocks valid in all 7 contracts. *(Sigil 0.9.0 still forbids defining a local Tag with the same canonical spelling as an imported Tag; design prose should name them distinctly or target `Comp`.)*

### Tokenized Tag Matcher & Tag-Safe Formatter (4 Ergonomic Fixes Over Upstream 0.9.0)

Upstream `sigil-core` scanned prose per physical line with literal substring matching, causing multi-word tags broken across lines, plural/possessive references (e.g., `renter's`, `room owner's`, `confirmed\nbookings` in upstream `slotted/booking.sigil:25-27`), and sentence-initial capitalization to fail resolution and get split by the formatter. `crates/sigil-core` replaces line-by-line tag matching and wrapping with a **shared paragraph/tag tokenizer** (`(text, byte_span)` tokens keeping intra-word `-` and `.` glued so hyphenated tags like `*signed-in user*` and `*half-open range*` match cleanly while `*room*` never matches inside `my-room` or `user.room`):

| Upgrade | Behavior in `sigil-v2` (`crates/sigil-core`) | Guardrail |
|---|---|---|
| **1. Multi-line tags** | `*Tag*` definitions and bare multi-word tag references match across line breaks; internal whitespace normalizes to single spaces in canonical tag identity. | `sigil fmt` heals wrapped tags back onto one line whenever they fit, preserving maximal compatibility with upstream Sigil 0.9.0. |
| **2. Final-token plural & possessive inflection** | Preceding tokens of a multi-word tag match exact; the final token allows `+s`, `+es` (after `s/x/z/ch/sh`), consonant+`y`→`ies`, `+'s`/`’s`, and `+s'`/`+s’` (e.g., `Booking Statuses`, `Retry Policies`, `room owners'`). | Whole-token only (never matches prefix of a longer word like `Book` in `Booking`); disabled for 1–2 char final tokens (`I` never matches `Is`). |
| **3. Case-insensitive tag matching** | Bare tag references match case-insensitively (`*booking request*` matches `Booking request`, `Confirmed bookings`). | Pure ALL-CAPS single-word acronym tags (`*IT*`, `*AS*`, `*OR*`, `*IN*`, `*GET*`) stay case-sensitive; duplicate definitions differing only by case within one component are rejected (error); component names remain case-sensitive; **workspace-wide single-token component-name guard** suppresses single-token non-exact matches that exact-case equal any declared component name (`Rooms`↛`room`, while `rooms`/`Room`→`room` and multi-word `Booking requests`→`booking request`). Tie-breaker: longest token span → exact case → case-folded → inflected. |
| **4. Widened `*Tag*` definition delimiters & suffixes** | Outer delimiters allow prose punctuation `( ) [ ] : ; ! ? " ' , . — –` plus optional trailing `'s`/`s`/`es` after closing `*` (`(*room*)`, `*room*:`, `*renter*'s`, `*booking*s` → canonical names `room`, `renter`, `booking`). | Excludes `/` and `*` so path globs (`src/**/*.ts`) and math (`a*b*c`) stay immune. |

- **Tag-Safe Paragraph Formatter (`sigil fmt [--check]`):** Reflows paragraphs over **atomic layout units** — each `*Tag*` definition, matched bare tag reference (including plurals/possessives), and `[label](dest)` inline link is an unbreakable unit with internal tag whitespace normalized to single spaces. It is structurally impossible for `sigil fmt` to split a tag across lines. If a single unbreakable unit plus indentation exceeds 79 chars, it sits on its own line rather than failing with `SIGIL_UNFORMATTABLE_LINE`.
- **Width rule applies to `check` and `fmt`:** both exempt a lone overlong unit (a line whose only content is one definition, resolved reference or link, with its glued punctuation); an overlong line with other content keeps `SIGIL_LINE_TOO_LONG`, and an overlong plain word keeps `SIGIL_UNFORMATTABLE_LINE`. Width is measured in Unicode scalars after the indentation, link destinations excluded.
- **Import selections fold case:** an imported tag selection resolves to the provider's tag case-insensitively (`import { Room }` and `import { room }` are the same tag and hash identically); the imported component name stays case-sensitive, and `*IT*` plus `*it*` in one component is a duplicate definition.
- **A dialect with its own tag semantics:** the product is Sigil 0.9.0 grammar with v2 tag-resolution and formatting semantics, one always-on code path with no upstream-compatibility mode. A file valid under 0.9 can gain references (plural, possessive, case-folded, multi-line) or gain errors (duplicate-by-case, a widened `(*room*)` colliding with an imported `room`), and no banner announces it.
- **Formatter-to-IR Invariance Law:** Because `canon_prose` and canonical tag/provider identities normalize whitespace before hashing, running `sigil fmt` (even when healing wrapped tags) **never** alters any facet `sha` or `key` and produces **0 `IrStale`**.

### Section Semantics

| Contract | Role | Compiled to `.sigil/ir/`? | Can Trigger `IrStale`? |
|---|---|---|---|
| `goal` | Why the component exists (human context) | **No** | **Never** |
| `decisions` | Rationale — why X over Y (human/agent context) | **No** | **Never** |
| `state` | Key domain data/modes | Yes (`Claim`, or closed `unformalized` code) | Yes |
| `logic` | Behavioral rules | Yes (`Rule` for test-assertable constraints, or closed `unformalized` code) | Yes |
| `constraints` | Hard boundaries, deps, visibility & invariants | Yes (`Forbids`, `Allows`, `ClosedDeps`, `Kernel`, `OnlyImporter`, `Acyclic`, `Depends`, `Imports`, `Rule`, or closed `unformalized` code) | Yes |
| `cases` | Concrete observable scenarios | Yes (`Rule`/`Case`, or `unformalized: "illustrative_case"`) | Yes |
| `interface` | External promises & dependencies | Yes (`Exposes`, `Depends`, `Imports`, or closed `unformalized` code) | Yes |

### Workspace & Scope Configuration (`.sigil/config.json`)

Lives inside upstream Sigil 0.9.0's sanctioned `"tools"` object (`sigil-config.md:34`), preserving sibling `tools.sigilc` untouched:

```json
{
  "sigilVersion": "0.9.0",
  "workspace": { "name": "slotted", "members": [] },
  "files": { "include": ["**/*.sigil"], "exclude": [] },
  "tools": {
    "sigil": {
      "components": {
        "Booking": {
          "scope": ["src/booking/**"],
          "exclude": ["src/booking/test_helpers.ts"],
          "exports": "boundary",
          "entry": ["src/booking/index.ts"],
          "strict": "ratchet"
        },
        "Rooms": {
          "scope": ["src/rooms/**"],
          "strict": true
        }
      }
    }
  }
}
```

- **Three Enforcement Gears (`strict`):** `false` (warnings only), `"ratchet"` *(brownfield default — pre-existing debt frozen in `.sigil/ratchet.lock` produces 0 noise; any new unexplained export or undeclared import is `Err`)*, or `true` (strict).
- **Exact `exports: "boundary"` Definition:** Checks only symbols exported from configured component entrypoints (`entry: [...]`, defaulting to `index.*` / `mod.rs` / `lib.rs` / `__init__.py` inside `scope`) **OR** imported by any file outside the component's scope. `"all"` (default) checks all public exports in `scope`.
- **Nested Scope Resolution:** Matching globs rank deterministically by `(literal_prefix_segments DESC, wildcard_count ASC, pattern_len DESC)`; exact ties emit `ConfigAmbiguousScope (Err)`. Files outside all scopes are `Unmanaged`.

---

## 4. Conflict-Proof, VCS-Decoupled Storage Layout

```text
.sigil/
├── config.json                 # Sigil 0.9.0 config + tools.sigil
├── ratchet.lock                # Frozen brownfield baseline (one-way shrinkage)
├── ir/                         # Portable code-agnostic Design IR (1 sorted JSONL/component)
│   └── Booking.jsonl
├── bindings/                   # Portable Symbol, Test, Anchor, Probe & Waiver bindings
│   └── Booking.jsonl
├── answers/                    # Portable TTY-authored human Ownership Challenge answers
│   └── Booking.jsonl
└── cache/                      # Disposable, deterministically rebuildable machine cache
    ├── ast.json                # Two-stage racily-clean Tree-sitter syntax index
    ├── proofs.json             # Normalized test results (dep_closure_hash)
    └── packs/                  # Ephemeral HandleMap snapshots (<pack_id>.json)
```

- **1 Sorted JSONL File Per Component + Content-Addressed Keys:**
  - `key = contract:group|~:sha8` (first **8 hex** of canonical SHA-256), `sha` = first **16 hex** of `SHA256(canon_prose + "\0" + fence_type + "\0" + dedented_payload + "\0" + referenced_import_providers)`.
- **Conflict-Free Git Hygiene (Optional, VCS-Agnostic):** `sigil init` optionally writes `.gitattributes` entries (`merge=sigil` wired to `sigil merge-driver %O %A %B` + `linguist-generated=true` so PR diffs auto-collapse machine JSONL); emits `MergeDriverMissing (Warn)` in Git repos if `.gitattributes` references `merge=sigil` without local driver config.
- **Concurrency:** Every `.sigil/` writer (`sync --pack`, `sync --apply`, `answer`, `ratchet`, `waive`) acquires one workspace OS advisory lock at `.sigil/cache/.write.lock` (`std::fs::File::try_lock`, 10s bounded wait, then operational exit code `2` "workspace busy" with zero writes); read-only commands (`check`, `brief`, `map`, `fmt --check`) stay lock-free.

### 4.1 `.sigil/ir/<Component>.jsonl` (1 Line Per Compiled Facet)

```jsonl
{"key":"constraints:~:ac63cfb6","sha":"ac63cfb619e4a201","facts":[{"Forbids":{"subject":"Rooms","target":{"Comp":"Booking"},"declared_in":"Booking"}},{"Forbids":{"subject":"Availability","target":{"Comp":"Booking"},"declared_in":"Booking"}}]}
{"key":"constraints:~:37b25813","sha":"37b258138e01f2aa","facts":[{"Allows":{"subject":"Booking","target":{"Comp":"Availability"},"declared_in":"Slotted"}},{"Allows":{"subject":"Booking","target":{"Comp":"Rooms"},"declared_in":"Slotted"}},{"ClosedDeps":{"subject":"Booking","declared_in":"Slotted"}},{"Acyclic":{"over":["Identity","Rooms","Availability","Booking","Calendar"],"declared_in":"Slotted"}}]}
{"key":"constraints:~:90aa1102","sha":"90aa1102e5c1b800","facts":[{"Kernel":{"comp":"SharedKernel","declared_in":"Slotted"}}]}
{"key":"constraints:~:12bc4490","sha":"12bc449077de0112","facts":[{"OnlyImporter":{"of":{"Tag":{"comp":"Rooms","tag":"transactional entry"}},"allowed":["Booking"],"declared_in":"Slotted"}}]}
{"key":"cases:~:c784dfd8","sha":"c784dfd89021bc14","facts":[],"unformalized":"illustrative_case"}
```

- **New First-Class Relational Facts (Validated on Whole 7-File `slotted`):**
  - **`Forbids { subject, target, declared_in }`**, **`Allows { subject, target, declared_in }`**, **`ClosedDeps { subject, declared_in }`**, **`Acyclic { over: [Comp...], declared_in }`**, **`Kernel { comp, declared_in }`** *(shared-vocabulary/kernel exemption — any module may depend on a declared `Kernel` component without repeating `Allows` per module, eliminating Haiku's 3 baseline false positives)*, **`OnlyImporter { of: Tag { comp, tag } | Comp, allowed: [Comp...], declared_in }`**, and tag-granular **`Imports { comp, target: Tag { comp, tag } }`** *(distinct from vocabulary `@import` `uses`)*.
- **Target Fabrication Gate (From Spike E):** `sigil sync --apply` and `sigil check` reject any `Target::Pkg(p)` or `Target::Path(p)` whose literal string `p` does not appear verbatim in that facet's own prose or the file's imports (prevents LLMs inventing crate/npm names from another file's stack paragraph).
- **Hollow-Facet & Reword-Hollow Defense:**
  - Bare `"facts": []` is rejected (`MalformedStateRow` / `IrStale`). Zero-fact rows require a closed `"unformalized"` reason (`"background_prose" | "illustrative_case" | "non_import_ops"`).
  - A **component-name mention gate** rejects `unformalized` on any `constraints` facet naming another declared component without emitting a relational fact. *(Known limit: cannot prevent trivial `Rule` laundering — only `TestedBy` promotes a rule to `Proven`.)*
  - Under `--gate --base <ref>`, `FactsHollowed` detects **both** same-key downgrades (always `Err`, unwaivable) **and** component-level drops in relational/rule fact counts vs `--base` (`Warn` locally; `Err` under `--gate`, cleared only by a non-`STAMPED`, TTY-origin `DEFENDED`/`ACCEPTED-RISK` answer to `erosion:<Comp>` whose `code_fp` matches the 8-hex hash of `<Comp>`'s current sorted relational+rule fact set).
- **Orphan GC:** Deleted facets in `ir/` are silently garbage-collected on `sigil sync --apply`.

### 4.2 `.sigil/bindings/<Component>.jsonl` (Symbols, Tests, Anchors, Probes & Waivers)

```jsonl
{"kind":"Implements","comp":"Booking","tag":"booking workflow","sym":"src/booking.ts::approveBooking","h":"9c41f0ab"}
{"kind":"ImplementsRule","comp":"Booking","rule":"r_05cf9871","sym":"src/booking.ts::approveBooking","h":"9c41f0ab"}
{"kind":"TestedBy","comp":"Booking","rule":"r_05cf9871","test":"tests/booking.test.ts::Booking > rejects overlapping confirmed bookings"}
{"kind":"Anchor","comp":"Booking","rule":"r_05cf9871","file":"migrations/001_exclusion.sql","lines":[12,18],"fp":"7b19e04a"}
{"kind":"Probe","comp":"Booking","rule":"r_05cf9871","glob":"package.json","pattern":"drizzle-kit push","expect":"absent"}
{"kind":"Waives","comp":"Booking","sym":"src/booking.ts::legacyExport","group":"LegacyFallback"}
```

- **Binding Hash (`h`):** `Implements` and `ImplementsRule` store `h` (8-hex `norm_ast_hash` of the bound definition, with definition name masked) to enable 0-LLM AST-identical rename/move auto-heal. *(Limitation: a self-recursive function whose own name appears inside its body won't hash-match on rename and falls through cleanly to `sync --pack`.)*
- **Fail-Closed `Probe` & `Anchor`:** `Probe { glob, pattern, expect: "present" | "absent" }` **fails closed (`AnchorLost`, Err)** if `glob` matches **0 files** (renaming `package.json` never silently disables a ban!). Agents supply integer `lines: [a, b]` for `Anchor`; Rust reads disk and computes `fp`.

### 4.3 `.sigil/answers/<Component>.jsonl` (Human Ownership Challenge Ledger)

```jsonl
{"comp":"Booking","challenge":"rule:r_05cf9871","rule":"r_05cf9871","code_fp":"9d12ab04","kind":"REFUTED","by":"tty:alice","answer":"approveBooking checks durationDays > 7 in UTC instead of room-local calendar days across DST transitions."}
```

- **Schema:** Optional `"rule"` field links answers directly to Belnap `REFUTED` tombstones; `code_fp` is the combined `norm_ast_hash` of the rule's bound defs (tombstone expires automatically when the bound code changes; for unbound rules `code_fp` is constant and expires only on explicit human resolution).
- **Typed Answers:** `DEFENDED`, `FIXED`, `ACCEPTED-RISK`, `REFUTED`. Answers `<40` chars or citing zero identifiers from the challenged lines are flagged **`STAMPED`** and do not clear `ChallengeOpen` under `--gate`. `sigil answer` requires a real TTY (`stdin.is_terminal()`).

---

## 5. Plain Deterministic Rust Verification Kernel (`1A`)

> For the formal 6-object / 9-relation specification and exact Law 1–5 formulas, see [OLOG.md](./OLOG.md).

`sigil-engine` runs a **~570–900 LOC pure Rust verifier** (validated at 567 LOC core in the spike):
1. **Intra-component re-export union-find** merges same-component aliases (`comp(a) == comp(b)`) only; cross-component re-exports stay distinct.
2. **Vocabulary vs Code Dependency Separation (Validated on Real `slotted`):**
   - `uses` (from Sigil `@import`) feeds **exclusion** (Law 2.1) and **cycles** (Law 2.4) only.
   - `ClosedWorldViolation` (Law 2.2) and `VisibilityBreach` (Law 2.3) run strictly on explicit design `Depends` / `Imports { comp, tag }` facts + observed runtime `i_imports` (0 false positives on unmodified 7-file `slotted`!).
   - `Kernel` components are implicitly allowed under `ClosedDeps` for every module.
3. **Dual `TComp`/`TPath` BFS Closure:** `i_imports_tr` traverses managed components and demand-reached unmanaged local files, emitting both `TComp(c)` and matching `TPath(prefix)` so `TPath` bans survive unmanaged→managed promotion.
4. **Belnap 2-Bit Polarity `(t, f)` per Rule:**
   - `LinkedTestUnrun` if any linked test is absent from fresh `proofs.json` (never `Proven`).
   - `t = true` iff ≥1 linked test AND **every** linked test has a fresh `Pass` matching current `dep_closure_hash`.
   - `f = true` iff any linked test has a fresh `Fail` OR an active human `REFUTED` tombstone exists in `answers/`.
   - `(1,1)` → `RuleConflict (Err)` · `(0,1)` → `RuleRefuted (Err)` · `(1,0)` → `Proven` · `(0,0)` → `Open`.
   - **Known Limitation (from Spike C):** Automated `Proven` checks test freshness and existence, not assertion strength against sham happy-path tests.

### Complete Diagnostic Inventory (18 Kernel/Store Diagnostics + Upstream `SIGIL_*` Passthrough)

| Diagnostic | Default / `--strict` or `--gate` | Trigger |
|---|---|---|
| `ForbiddenDependency` | Err / Err | Design `d_dep⁺ ∩ forbids` or runtime `i_imp⁺ ∩ forbids` (`TComp`/`TPath`/`TPkg`) |
| `ClosedWorldViolation` | Warn / Err | `ClosedDeps(s)` component has `Depends`/`i_imports` to non-`Kernel` target outside `Allows(s)` |
| `VisibilityBreach` | Err / Err | Component violates `OnlyImporter` via `Imports`/`Depends` (design) or `i_imports` (code) |
| `DependencyCycle` | Warn / Err *(if `Acyclic` covers cycle)* | Design or runtime component cycle (`sigil-reference.md:631-637`) |
| `DanglingRef` | Err / Err | Reference to nonexistent `Comp` or nonexistent `decisions` group in `Waives` |
| `IrStale` | Err / Err | Compiled facet `sha` mismatches `ir/*.jsonl` |
| `MalformedStateRow` | Err / Err | Invalid/bare `facts:[]` or schema-corrupt row in `.sigil/{ir,bindings,answers}/*.jsonl` (untrusted validation) |
| `FactsHollowed` | Warn / Err (`--gate`) | Same-key downgrade OR component fact-count drop vs `--base`, or `constraints` naming a component left `unformalized` |
| `FabricatedTarget` | Err / Err | `Pkg`/`Path` literal in `ir/` not present in that facet's own prose or file imports |
| `BrokenBinding` | Err / Err | Bound `Sym` missing from `i_exports`/`i_defines`, or `TestedBy` missing on disk |
| `ObligationUnbindable` | Warn / Warn | Managed component `Exposes(tag)` has no `Implements` binding yet (owner question, never false `Err`) |
| `AnchorLost` | Err / Err | `Anchor` fingerprint drifted or `Probe` failed (**fail-closed** if glob matches 0 files) |
| `UnexplainedExport` | Warn / Err (`ratchet` new / `strict`) | Managed export not covered by active `Claim`, `Waives`, `exclude`, or `ratchet.lock` |
| `WaiverObsolete` | Warn / Warn | Frozen `ratchet.lock` export/import no longer exists (prune via `sigil ratchet --tighten`) |
| `RuleConflict` / `RuleRefuted` | Err / Err | Linked test failed, durable `REFUTED` tombstone, or Belnap `(1,1)` conflict |
| `LinkedTestUnrun` | Warn / Err (`--gate`) | Rule has valid `TestedBy` link(s) not present in fresh `proofs.json` |
| `ChallengeOpen` | Surface / Err (`--gate` seeds) | Unanswered/STAMPED Ownership Challenge |
| `ConfigAmbiguousScope` / `PackStale` / `MergeDriverMissing` / `AmbiguousTestMatch` | Operational | Scope tie (`Err`), TOCTOU stale handle (`sync --apply`), missing git driver (`Warn`), ambiguous test runner match (`Warn`, fails closed) |

*(Plus exact upstream `SIGIL_*` static-semantics errors passthrough from the Sigil 0.9.0 parser.)*

---

## 6. Core Engines & Validated Workflows

### 6.1 Tree-sitter Extractors & Day-1 `sigil map` (Rust, TS/JS, Python)
- **Qualified `SymId`:** `rel/path::<Scope>::<name>`.
- **Config-Assisted Resolution:** Reads `Cargo.toml`, `tsconfig.json` (`baseUrl`/`paths`), and `pyproject.toml` (`src/` roots).
- **Two-Stage Racily-Clean `ast.json`:** Raw per-file syntax facts + `norm_ast_hash` with `mtime_ns + 2s <= indexed_at_ns` guard + orphan GC.
- **Day-1 `sigil map [path]` (0 LLM, 0 `.sigil` files):** Prints module exports, imports, fan-in/out, and dependency SCCs; feeds `sigil init --from-map` and `sigil ratchet --from-map`.

### 6.2 Executable Test Proof Wrapper (`sigil test -- <cmd>`)
- Wraps `cargo nextest`, `pytest`, or `vitest`/`jest` → `.sigil/cache/proofs.json` keyed by dual-key `TestId` + `dep_closure_hash`. Parameterized tests require 100% pass; ambiguous matches fail closed.

### 6.3 Single-Shot `sigil sync` + Deterministic Auto-Heal (Validated by Spike E)
- **Empirical Baseline (Spike E, N=1 on 7-file `slotted`):** Both frontier (`claude-opus-5-5`) and small (`claude-haiku-5-5`) models converged **170/170 facets in 3 apply rounds with 0 retries and 0 rejections** using a 37-line skill (`97.1%` / `85.3%` relational recall; `3/3` injected bugs caught; ~270s / ~215s wall time).
- **Clear Pack Header (Fix E1):** Prints `sigil sync pack <id> | this pack: N handles | healed H | after this pack: M remaining` (emits `DONE` only when `N == 0`).
- **Per-Item Atomic Apply:** Acquires lockfile, validates per-handle TOCTOU snapshots (per-symbol hash for binds, `sha` for facets), commits fresh handles, and returns only stale handles in `"retry"`.

### 6.4 Ownership Challenge & Risk-First `sigil brief`
`sigil brief` emits four zero-score sections:
1. **Line-1 Spec-Erosion Red Box** *(Diff Mode `--base <ref|dir>`, only shown when non-zero):* Rules/Forbids dropped · Facets hollowed · `Allows`/`OnlyImporter` widened · New `Waives` / `ratchet.lock` growth / `exclude` additions · Linked tests unrun · `STAMPED` answers.
2. **Blast-Radius Hotspots & ≤3 Ownership Challenges:**
   - Reverse import/call-graph blast radius.
   - **Demoted `catch_swallow` (Spike B: 0/19 real concerns):** Non-rethrowing `catch` is **Info** by default — promoted to a blocking Ownership Challenge (`ChallengeOpen` Err under `--gate`) **only** on symbols bound to an active `Rule` (via `ImplementsRule` or via `Implements` for a tag referenced by an active `Rule`). `sigil brief` always lists **all** blocking challenges in full (including `erosion:<Comp>`); the ≤3 cap applies only to non-blocking challenges.
3. **Tag-Linked Rationale Context (`decisions`):** Only `decisions` facets sharing a Tag or Group with touched facets/symbols.
4. **Raw Verification Summary:** Exact error/warn/info counts, **visible `rules: proven / open / unrun / refuted / conflict` counts**, Rule-to-facet ratio, ratchet/waiver counts, zero composite scores.

---

## 7. CLI Surface, Packaging & Skills (v0.1)

- **Single binary `sigil`** (2-crate Rust workspace: pure frontend `crates/sigil-core` + CLI/engine `sigil`; zero `egglog`, zero API keys/HTTP client):
  `init`, `fmt [--check]`, `map`, `ratchet`, `check`, `sync`, `test --`, `brief`, `answer`, `waive`, `merge-driver`.
- **2 flat `<80`-line skills** (`skills/sigil-author.md`, `skills/sigil-review.md`):
  - Explicitly forbid reading/editing `.sigil/*` and forbid agents from answering human challenges.
  - Document `Kernel`, `Target::Tag`, `Pkg`/`Path` literal-prose rule, `this pack / after this pack` loop termination, and emitting `Rule` **only** for test-assertable constraints (preventing paraphrase `Rule` inflation).

---

## 8. Empirical Kill Ledger (Settled by Spikes A–D — Do Not Re-Add Without New Evidence)

To keep v0.1 lean and prevent scope creep, these 6 subsystems were empirically tested or formally refuted and **permanently dropped from v0.1**:

| Dropped Idea | Empirical Evidence | Reason Killed |
|---|---|---|
| **`egglog` v0.1 kernel (`1B1`/`1B2`)** | Bakeoff + 567-LOC Rust spike | Plain Rust implements all real `slotted` laws with native negation & Belnap polarity at ~1/5 the complexity; lazy `.egg` laws deferred to v0.2 only if users ask. |
| **LLM `Inferred` / `CleanRoom` badges (`2A`)** | Bakeoff security audit | Forgeable by any coding agent with shell access; replaced by executable `Proven` + human Ownership Challenges (`2B`). |
| **`sigil mine` offline transcript scraper (Spike A)** | 20 real `~/.claude/projects` sessions | **50% precision** (`8/16`), 4/20 sessions had 0 candidates, 34–62% file edits via `Bash`. *(Live capture-at-the-source hook is a separate future idea.)* |
| **Diff-scoped `UnexplainedBranch` alarm (Spike B)** | 20 real commits + 5 planted bugs | **6.53 alerts/commit**, blind judge **1 REAL / 59 NOT** (`catch_swallow` 0/19 real). |
| **`ProofVacuous` 3-op micro-mutator (Spike C)** | 5 sham + 3 real TS tests | Flagged only **1/5 shams** (4/5 killed flip mutants by crashing, not assertions); 2/3 real targets had 0 mutable operators (`Inapplicable`). |
| **`fold-diff` AST refactor folder (Spike D)** | 5 refactor PRs + Trojan bug | **68.75%** untuned (<70%), 827 LOC (2.4× budget), flagged Trojan bug for wrong reason. *(Only 30-LOC comment/reorder folding was 100%.)* |

---

## 9. Phased Implementation Plan (Evolving the Validated 2,716-LOC Spike → Full v0.1)

1. **Phase 1 — Split into Two Ordered Sub-Plans (Planned under `docs/plans/`):**
   - **Sub-plan 1A — Frontend ([2026-12-07-1452-feat-sigil-core-frontend-plan.md](./docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md)):** Vendor upstream Apache-2.0 `packages/core` as `crates/sigil-core/` with isolated `src/v2/` tokenizer/matcher/canonical-reflow formatter (`sigil fmt [--check]`), replace `src/design.rs`/config boilerplate via adapter, pass pinned `slotted` ref-diff gate + negative corpus + `fmt`→0 `IrStale` + all 11 spike tests with re-baselined `slotted` shas.
   - **Sub-plan 1B — Engine Amendments ([2026-12-07-1501-feat-sigil-engine-amendments-plan.md](./docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md)):** Apply `VALIDATION_REPORT.md` amendments #1–#8 + Spike E fixes E1–E5 (E6–E7 in Phase 4) + `FactsHollowed` TTY `erosion:<Comp>` escape hatch + rule-bound-only `catch_swallow` + workspace lockfile (`.sigil/cache/.write.lock`, 10s wait → exit 2) + per-symbol bind TOCTOU + `literal_uses`/substring `test_exists`/clippy cleanup. Gate: 20 tested Phase 1 diagnostics (18 core + `ConfigAmbiguousScope`, `PackStale`) + clippy clean. *(`Extractor` trait deferred to Phase 2.)*
2. **Phase 2 — Multi-Language Extractors & Test Runner Wrapper:**
   - Complete TS extractor (`tsconfig` paths, `Class.method` SymIds, `export =`, dynamic `import()`); add Rust (`Cargo.toml`, `#[cfg(test)]`, `mod` visibility, stdlib trait filter) and Python (`pyproject.toml`, `__all__`, `if TYPE_CHECKING:`) extractors + two-stage racily-clean `ast.json`.
   - Implement `sigil test -- <cmd>` (JUnit XML, `cargo nextest` JSON, `pytest` JSON, Vitest/Jest JSON) + dual-key `TestId` index.
   - Stress-test `sigil map` + `sigil ratchet` on a real ≥50-file brownfield TS/Rust repo.
3. **Phase 3 — `sigil brief --git-diff`, `sigil merge-driver` & `sigil init`:**
   - Wire native `--git-diff <range>` + call-graph `--blast` into `sigil brief`, ship `sigil merge-driver %O %A %B` + `.gitattributes` scaffolding + `MergeDriverMissing`.
4. **Phase 4 — 2 Stateless Skills & Self-Hosting Dogfood:**
   - Finalize `<80`-line `skills/sigil-author.md` and `skills/sigil-review.md` and run a real-LLM compile test on an **unseen** multi-component design (plus self-hosting dogfood on `sigil-v2`'s own Rust crates).
