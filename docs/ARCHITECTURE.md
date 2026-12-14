# Sigil Architecture (v0.1.0)

Sigil separates **architectural intent** (`.sigil` files read and approved by humans) from **mechanical verification** (a deterministic Rust kernel). An AI agent translates `.sigil` prose into structured IR and bindings via `sigil sync`, but the kernel treats every stored IR row, binding, and answer as untrusted input—re-checking prose hashes, evidence literals, code ASTs, and test closure hashes on every run.

---

## 1. Seven-Layer Module Architecture

Sigil is a 2-crate Rust workspace (`sigil` + vendored `crates/sigil-core`) partitioned into seven strictly downward-only layers. The repo enforces this exact partition on itself via [`design/`](../design/) and `sigil check --strict`.

```mermaid
flowchart TD
    Cli["Cli (src/main.rs)"]
    Commands["Commands (src/{init,map,fmt,sync,brief,blast,gitdiff,derive,waive,lock}.rs, src/runner/*)"]
    Verification["Verification (src/{kernel,store,base,weaken,challenge,evidence}.rs)"]
    Extraction["Extraction (src/extract/*, src/resolve/*)"]
    Frontend["Frontend (src/{config,design}.rs)"]
    SigilCore["SigilCore (crates/sigil-core/**)"]
    Vocab["Vocab — Kernel (src/lib.rs)"]

    Cli --> Commands
    Commands --> Verification
    Commands --> Extraction
    Commands --> Frontend
    Verification --> Extraction
    Verification --> Frontend
    Extraction --> Frontend
    Frontend --> SigilCore
    Cli -.-> Vocab
    Commands -.-> Vocab
    Verification -.-> Vocab
    Extraction -.-> Vocab
    Frontend -.-> Vocab
```

| Layer | Scope | Role | Boundary |
| :--- | :--- | :--- | :--- |
| **Vocab** (`Kernel`) | `src/lib.rs` | Shared primitives: `Diag`, `Sev`, `sha_hex`, top-level module exports. | Exempt from `ClosedDeps`; depends on nothing above it. |
| **SigilCore** | `crates/sigil-core/**` | `.sigil` parser, v2 tokenizer/tag resolver, width checker, and canonical paragraph reflow formatter. | `ClosedDeps` (zero workspace deps). |
| **Frontend** | `src/config.rs`, `src/design.rs` | Loads `.sigil/config.json`, compiles workspace `.sigil` files via `sigil-core`, builds `Design`/`Facet` views, facet keys/SHAs, and evidence text. | `ClosedDeps`: `SigilCore` (+ `Vocab`) only. |
| **Extraction** | `src/extract/**`, `src/resolve/**` | Tree-sitter AST extractors (TypeScript/JS, Rust, Python), `ast.json` syntax cache, and language import/module resolvers. | Never imports `Verification`, `Commands`, or `Cli`. Consumers see only neutral `FileFacts` and `Resolved`. |
| **Verification** | `src/kernel.rs`, `src/store.rs`, `src/base.rs`, `src/weaken.rs`, `src/challenge.rs`, `src/evidence.rs` | Validates stored JSONL state, executes deterministic verification laws, computes weakening vs a base snapshot, evaluates Belnap rule proofs. | Never imports `Commands` or `Cli`. |
| **Commands** | `src/{init,map,fmt,sync,brief,blast,gitdiff,derive,waive,lock}.rs`, `src/runner/**` | Implements every CLI verb as a typed library function, owns the workspace write lock, sync pack/apply loop, blast radius, and test runner proof ingestion. | Never imports `Cli`. |
| **Cli** | `src/main.rs` | Thin argument parser, `--help`, stdout/stderr formatting, and exit-code mapping (`0` clean, `1` verification failure, `2` usage/IO/busy error). | Top layer; no layer imports it. |

---

## 2. On-Disk Workspace Layout & Concurrency

```text
<repo>/
├── design/*.sigil                 # Human-approved architectural specs (source of truth)
└── .sigil/
    ├── config.json                # Component scopes, strictness, export mode, include/exclude
    ├── ratchet.lock               # One-way frozen baseline of legacy exports and import edges
    ├── ir/<Comp>.jsonl            # Compiled relational/rule facts per facet key + prose SHA
    ├── bindings/<Comp>.jsonl      # Implements, ImplementsRule, TestedBy, Anchor, Probe, Waives
    ├── answers/<Comp>.jsonl       # Human TTY sign-offs (erosion:<Comp>) and REFUTED overrides
    └── cache/                     # Machine-local & gitignored (.sigil/cache/.gitignore = "*")
        ├── ast.json               # Raw FileFacts cache keyed by (size, mtime, extractor_version)
        ├── proofs.json            # Test pass/fail proofs + ambiguity table from `sigil test --`
        ├── packs/<id>.json        # Ephemeral sync pack state for `sigil sync --apply`
        └── .write.lock            # Advisory lock held by all state writers (10 s timeout → exit 2)
```

- **Readers are lock-free** (`check`, `brief`, `map`, `fmt --check`). Every state file write uses atomic temp-file rename so readers never observe partial files.
- **Writers lock first** (`init`, `ratchet`, `sync`, `waive`, `answer`, `test` proof merge) via `.sigil/cache/.write.lock`, re-validating disk state after acquiring the lock to prevent lost updates.
- **Agents must never read or edit `.sigil/{ir,bindings,answers,cache}` directly.** All mutations flow through `sigil sync`, `sigil test`, `sigil ratchet`, `sigil waive`, or human-only TTY `sigil answer`.

---

## 3. Core Pipelines

### 3.1 Design Frontend & Formatter (`SigilCore` → `Frontend`)
1. `Config::load` parses `.sigil/config.json` (workspace metadata, `files.include`/`exclude`, per-component `scope`, `exclude`, `strict` (`false` | `"ratchet"` | `true`), `exports` (`"all"` | `"boundary"`), `entry`).
2. `Design::load` runs `sigil-core` over every `.sigil` file:
   - Parses `component Name { goal state logic constraints cases interface decisions }` and top-level `@file.sigil from Comp import { tag }`.
   - Resolves tags using the v2 shared tokenizer: case-insensitive, whitespace-normalized, English singular/plural folding, and workspace-wide single-token component-name guard (prevents bare component names from colliding with unrelated tags).
   - Computes a canonical **facet key** (`section:group:sha8`) and **prose SHA** (`Facet::sha()`) from normalized token/tag text.
3. `sigil fmt [--check]` reflows paragraphs to ≤79 chars without splitting multi-word tags or links, verifying that formatted output resolves identically and preserves every `Facet::sha()` (Formatter-to-IR invariance).

### 3.2 Code Extraction, Caching & Resolution (`Extraction`)
1. **Extractors** (`src/extract/{ts,rust,py}.rs`) parse `.ts/.tsx/.js/.jsx/.mjs/.cjs`, `.rs`, and `.py/.pyi` with Tree-sitter into a language-neutral `FileFacts` struct:
   - `defs`: definitions with line span (`start..end`, including leading Rust attributes) and `norm_ast_hash` (`h`, comment-insensitive).
   - `exports`, `reexports`, `star_from`: public API surface (in Rust, `std` trait impls are excluded from exports; test files export nothing).
   - `imports`: runtime imports with `(orig, local)` bound names (`Imp.binds`). In Rust, this covers both `use` declarations and inline `crate::`/`super::`/`self::` qualified paths in types, generics, `impl` headers/bounds, and expressions (skipping visibility modifiers, attributes, and `#[cfg(test)]`/`#[test]` bodies).
   - `tests`: indexed test declarations (`describe > it` in TS, `mod::fn` in Rust, `Class.test_fn` / `test_fn` in Python, plus `parameterized` flag).
2. **Syntax cache** (`src/extract/cache.rs`): `.sigil/cache/ast.json` stores raw `FileFacts` only (no resolved paths), keyed by file size, mtime, a 2 s racily-clean window, and `extractor_version()` (a hash of the extractor source files). Config edits re-run resolution without re-parsing unchanged source files. Corrupt or unwritable cache silently falls back to cold parsing.
3. **Resolvers** (`src/resolve/{ts,rust,py}.rs`): turn raw specifiers into intra-repo file paths or external package names using `tsconfig.json` (`baseUrl`/`paths`, JSONC-tolerant), `Cargo.toml` workspaces/targets, and `pyproject.toml` (`setuptools`/`poetry`/`hatch`) + stdlib table. Unresolved configured-local imports are reported as informational counts, never errors.

### 3.3 Facet-to-IR Compilation (`sigil sync`, `src/sync.rs`)
`sigil` itself contains **no LLM client or API key**. Converting `.sigil` prose into IR is a three-step handshake between the deterministic binary and your coding agent (driven by `skills/sigil-author/SKILL.md`):

1. **`sigil sync --pack` (deterministic pack builder):**
   - First runs rename auto-heal: any `Implements` / `ImplementsRule` binding whose symbol vanished is re-pointed automatically if a unique unbound symbol in the same component has the exact same `norm_ast_hash` (`h`).
   - Collects every compiled facet (`state`, `logic`, `constraints`, `cases`, `interface`) that has no live matching row in `.sigil/ir/<Comp>.jsonl` (missing, stale SHA, or invalid) plus every unbound `interface` tag with name-matched symbol candidates.
   - Emits a token-budgeted pack (`≤3,800` tokens) of short handles (`f1`, `f2`, … for facets; `b1`, `b2`, … for bindings) and snapshots each handle's `Facet::sha()` / candidate hashes to `.sigil/cache/packs/<id>.json`.
2. **Agent translation (prose → typed Fact JSON):**
   - Your coding agent reads each `fN` handle and translates it into either:
     - `"facts": [...]` using the 11-variant `Fact` enum (`Kernel`, `Forbids`, `Allows`, `ClosedDeps`, `Acyclic`, `OnlyImporter`, `Depends`, `Imports`, `Exposes`, `Claim`, `Rule`), or
     - `"unformalized": "background_prose" | "illustrative_case" | "non_import_ops"` for descriptive facets with no enforceable boundary or rule.
   - Example:
     ```text
     # Pack input (stdout of `sigil sync --pack`):
     f1 Extraction constraints:~:c49e3705 tags=["neutral facts boundary"]
        consumers read only neutral file facts and the resolver table, never a language module or the parser

     # Resulting IR row written to `.sigil/ir/Extraction.jsonl`:
     {"key":"constraints:~:c49e3705","sha":"c49e3705852e2b45","facts":[{"Rule":{"id":"r_neutral_facts","tag":"neutral facts boundary","summary":"consumers read only neutral file facts and the resolver table, never a language module or the parser"}}]}
     ```
3. **`sigil sync --apply -` (deterministic validator & atomic writer):**
   - Acquires `.sigil/cache/.write.lock`, re-loads disk state, and checks every item individually:
     - **TOCTOU freshness:** rejects as `stale` (retry) if `f.sha()` or bind candidates changed since `--pack`.
     - **Shape, anti-fabrication, anti-hollowing (`store::validate_row`):** rejects invalid JSON, combining non-empty `facts` with `unformalized`, `Tag` targets outside `Imports`, `Pkg`/`Path` literals missing from that facet's own evidence (`FabricatedTarget`), `constraints` facets naming a declared component left `unformalized` (`FactsHollowed`), and unknown `Comp` refs (`DanglingRef`).
     - **Direct bindings:** validates new `Implements`, `ImplementsRule`, `TestedBy`, `Anchor`, and `Probe` rows against real symbols/tests/files on disk.
   - Atomically upserts accepted rows stamped with `sha: f.sha()[..16]` into `.sigil/ir/<Comp>.jsonl` (garbage-collecting orphan rows whose facet keys were removed from `.sigil`) and prints per-item `committed` / `stale` / `rejected` lists. Repeat `--pack` until `this pack: 0` / `DONE`.

### 3.4 Verification Kernel (`src/kernel.rs`)
`kernel::check_with_base` evaluates the loaded `World` in five deterministic passes:

1. **Law 5 — Prose-to-IR coherence & anti-hollowing:**
   - Every compiled facet (`state`, `logic`, `constraints`, `cases`, `interface`; never `goal` or `decisions`) is classified as `Missing`, `BadSha`, `Stale`, `Invalid` (`Hollowed`/`Fabricated`/`Malformed`), or `Live`.
   - Same-key downgrade from non-empty base facts to `unformalized` is always `Err FactsHollowed` (unwaivable).
   - Only `Live` rows feed Laws 2–4; components with ingest errors are recorded in `blocked` so fact-drop erosion does not double-report, while config/waive weakening still runs.
2. **Weakening check (when `--base` is given):**
   - Calls `weaken::compute(&now, &base, &blocked)` and turns component weakenings into `erosion:<Comp>` challenges (`Warn` normally, `Err` under `--gate`).
   - Removed/renamed components, `ratchet.lock` growth, and narrowed global `files.include`/`exclude` emit unwaivable `FactsHollowed`.
3. **Law 2 — Dependency & visibility laws (design side + runtime side):**
   - **2.1 Exclusion (`Forbids`):** Direct and transitive reachability (`d_dep+ ∩ forbids` in design; full BFS over observed imports in code) → `Err ForbiddenDependency`.
   - **2.2 Closed world (`ClosedDeps` + `Allows`, `Kernel` exempt):** Any edge outside `Allows` (or any new undeclared runtime edge on a `strict: true | "ratchet"` component not in `ratchet.lock`) → `ClosedWorldViolation`.
   - **2.3 Visibility (`OnlyImporter`):** Protects a component or an `Implements`-bound tag (tracked through re-export union-find equivalence classes) → `Err VisibilityBreach`.
   - **2.4 Acyclicity (`Acyclic`):** Strongly connected components over declared or observed graphs → `Err DependencyCycle` when covered by `Acyclic`, `Warn` otherwise.
4. **Law 3 — Binding soundness & export completeness:**
   - Verifies every `Implements`, `ImplementsRule`, `TestedBy`, `Anchor` (line-range fingerprint), `Probe` (glob + present/absent pattern), and `Waives` (valid `decisions` group).
   - On managed components, every export (or boundary export when `exports: "boundary"`) must be covered by an `Implements`/`ImplementsRule` binding, a `Waives` row, or `ratchet.lock` → otherwise `UnexplainedExport`. Dead `ratchet.lock` entries warn `WaiverObsolete`.
5. **Law 4 — Belnap rule proofs:**
   - Each `Rule` evaluates to one of 5 statuses from `TestedBy` proofs and human `REFUTED` answers:
     - `Proven`: ≥1 linked test, every linked test has a fresh passing proof matching `dep_closure_hash`, and no refutation.
     - `Open`: no `TestedBy` binding.
     - `Unrun`: at least one linked test lacks a fresh proof (missing, skipped, ambiguous, or stale closure hash) → `LinkedTestUnrun`.
     - `Refuted`: a linked test failed or a human `REFUTED` answer is active → `Err RuleRefuted`.
     - `Conflict`: both passing proof and refutation hold → `Err RuleConflict`.

#### Gated Diagnostic Surface (20 Codes)

| Category | Codes |
| :--- | :--- |
| **Dependency & Visibility** | `ForbiddenDependency`, `ClosedWorldViolation`, `VisibilityBreach`, `DependencyCycle` |
| **IR & Contract Integrity** | `DanglingRef`, `IrStale`, `MalformedStateRow`, `FactsHollowed`, `FabricatedTarget`, `ConfigAmbiguousScope`, `PackStale` |
| **Bindings & Ratchet** | `BrokenBinding`, `ObligationUnbindable`, `AnchorLost`, `UnexplainedExport`, `WaiverObsolete` |
| **Rule Proofs** | `RuleConflict`, `RuleRefuted`, `LinkedTestUnrun`, `AmbiguousTestMatch` |

### 3.5 Test Runner & Closure-Hash Proofs (`src/runner/**`)
1. `sigil test -- <cmd>` snapshots the test index and `dep_closure_hash` (sorted normalized-AST hashes of the test file + its full local import closure + test-support files like Rust `mod` children or pytest `conftest.py`) **before** running the suite.
2. Recognizes `cargo test`, `cargo nextest`, `vitest`, `jest`, and `pytest` automatically (injecting private temp report flags where needed, without polluting the repo), or ingests explicit `--report <fmt>:<path>` / `--ingest <fmt>:<path>`.
3. Matches reported test cases to indexed `file::title` IDs (supporting parameterized templates). Any skipped, ignored, partly-run, or ambiguous test removes proof rather than writing one (fail-closed) and records ambiguity diagnostics.

### 3.6 Weakening, Diff Review & Blast Radius (`weaken`, `brief`, `blast`, `answer`, `waive`)
- **`Base::open` (`src/base.rs`)**: reads `.sigil/{config.json,ratchet.lock,ir,bindings}` identically from a directory snapshot or a git ref (resolved once to a commit SHA).
- **`weaken::compute` (`src/weaken.rs`)**: pure diff detecting dropped facts (by count or lost `Rule`/`Forbids`/`ClosedDeps`/`OnlyImporter`/`Acyclic` identity), widened `Allows`/`OnlyImporter`/`Kernel`, loosened component config (including `scope` theft to another component), new `Waives`, `ratchet.lock` growth, removed/renamed components, and narrowed global `files.include`/`exclude`.
- **`sigil answer`**: requires an interactive TTY (`IsTerminal`), computes `code_fp` over the current facts + config + waives + shadowed files, and marks answers with `<40` chars or zero affected identifiers as `STAMPED` (never clears `--gate`). Any further weakening moves `code_fp` and reopens the sign-off.
- **`sigil brief`**: risk-first summary showing Red Box erosion counters, `.sigil` facet/line size & growth, touched components, `decisions`, open sign-off items, and (with `--git-diff <range> --blast`) changed definitions plus name-based transitive dependents across aliases and barrel re-exports (`src/blast.rs`).

---

## 4. What Sigil Checks vs. Current Limits (v0.1.0)

| Area | Enforced Today (v0.1.0) | Current Limit / Not Yet Checked |
| :--- | :--- | :--- |
| **Layer & import boundaries** | `Forbids`, `ClosedDeps`/`Allows` (`Kernel` exempt), `OnlyImporter`, `Acyclic` across TS/JS, Rust (including inline `crate::`/`super::`/`self::` paths), and Python. | Dynamic imports (`import(var)`), reflection/exec, Rust external-crate inline paths (without `use`). |
| **Design-vs-design conflicts** | Relational contradictions (`Forbids` vs `Allows`/`Depends`/`Imports`, `ClosedDeps` breaches, `OnlyImporter` breaches, `Acyclic` cycles, duplicate/dangling tags). | Prose/behavioral contradictions between `state`, `logic`, `cases`, or `Rule` text; design-only `Allows` vs `Forbids` on `Path`/`Pkg` targets. |
| **Spec-to-code mapping** | `interface` (`Exposes` → `Implements`), `constraints` (`Rule` → `ImplementsRule` + `TestedBy` + `Anchor`/`Probe`), export ratchet (`UnexplainedExport`). | Descriptive `state`, `logic`, and `cases` facets are typically `unformalized`; `Implements` verifies symbol existence and rename auto-heal, not body-change drift (`h` changes). |
| **Behavioral proofs** | Closure-hashed `TestedBy` test proofs (`Proven`/`Unrun`/`Refuted`/`Conflict`); any edit to a test or its imported files stales the proof immediately. | Proofs live in machine-local `.sigil/cache/proofs.json` (must run `sigil test --` per checkout/CI job). |
| **Anti-erosion / governance** | `--gate --base` catches fact drops/swaps, widened rules, config loosening, scope theft, new waivers, removed components, and `ratchet.lock` growth; TTY-only `sigil answer` sign-off. | Local-first; no PR bot or merge-driver ceremony in v0.1.0. |
