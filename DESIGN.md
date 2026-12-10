# Sigil v2 Design Specification

**Status:** Validated Architecture v0.6 (Phase 1–2 Delivered; Local Human+Agent 4-Pillar Alignment)  
**Grounded in:** [PROBLEM.md](./PROBLEM.md) · [OLOG.md](./OLOG.md) · [VALIDATION_REPORT.md](./VALIDATION_REPORT.md) · [PROGRESS.md](./PROGRESS.md)  
**Language Compatibility:** Sigil 0.9.0 Grammar + v2 Tag-Resolution & Formatting Semantics (`crates/sigil-core` vendored from upstream Apache-2.0 `packages/core` + isolated `src/v2/` module; single always-on code path)  
**Scope:** v0.1 Core Specification

---

## 1. Purpose, Framing & First Principles

AI coding agents generate hundreds of lines of working code in seconds, but without a compact, human-approved contract the codebase accumulates slop, drifts from architecture, and becomes unreadable ([PROBLEM.md](./PROBLEM.md) §§1–3).

**What Sigil v2 actually delivers (4 Pillars — honest scope):**
Empirical validation against the real 7-file `slotted` design showed that ~9% of compiled facets formalize into machine-checkable relational architecture facts (`Forbids`, `Allows`, `OnlyImporter`, `Acyclic`, `Exposes`), while the remaining ~91% (`logic`, `cases`, `state`) represent domain behavior verified through executable tests and human review. Sigil v2 is therefore a **compact specification, comprehension, drift-prevention, and agent-scope-guardrail engine** — *not* a formal prover of arbitrary English prose:

1. **Human-Readable Specs (Zero Slop):** Compact, plain-English `.sigil` files (`sigil fmt`, clean tag resolution) a human can read and approve in minutes without implementation bloat.
2. **Understand Big Code (`sigil map` + `sigil brief`):** Day-1 architectural X-Ray (inputs, outputs, dependency SCCs, fan-in/out) with **zero `.sigil` files and zero LLM calls**, plus risk-first `sigil brief` showing blast radius, tag-linked `decisions`, and spec growth/erosion.
3. **No Code Drift (`sigil ratchet` + `sigil check` + `sigil test --`):** One-way brownfield baseline (`ratchet.lock`), deterministic boundary/export/binding/anchor/probe verification, and executable `Proven` test linkage.
4. **Human-Approved Contract So Agents Stay In Scope:** Agents compile specs via `sigil sync`, but cannot silently add undeclared exports/deps, weaken or delete rules, widen `Allows`/`OnlyImporter`, or loosen `strict`/`exclude` config under `--gate --base` without explicit human approval (`sigil answer`).

### Hard Architectural Laws

- **Sigil 0.9.0 Grammar + v2 Tag Semantics (`crates/sigil-core`):** Zero invented block, contract, or `@import` syntax inside `.sigil`. Built by vendoring upstream Apache-2.0 `sigil-core` (3 deps: `serde`, `serde_json`, `regex`, zero kernel/tree-sitter logic) and attaching 4 intentional tag-resolution/formatting upgrades in an isolated `src/v2/` module (single always-on path; see §3). Note that files valid under 0.9.0 can gain tag references or case-folded duplicate/delimiter collision errors under v2. Case-sensitive component names, `@import` cycles allowed unless `Acyclic` is claimed, unused `@import` errors, Interface evidence, and `tools.sigil` sibling coexistence with `tools.sigilc` per `sigil-config.md:34` are preserved.
- **Plain Deterministic Rust Kernel (`1A` — Zero `egglog` in v0.1):** All structural, boundary, binding, probe, and Belnap polarity checks run in plain Rust (~570 LOC core validated in the spike; ~900 LOC full v0.1). No `0/1` negation hacks, no S-expr emission, no custom law sandbox in v0.1.
- **No Fake LLM Green Badges (`2B`):** LLMs never mint green `Inferred` or `CleanRoom` compliance badges. Automated green `Proven` status comes **exclusively from fresh executable tests** (requiring **every** linked test of a rule to pass).
- **No English-Prose Regexes:** Free human language is never classified into formal logic by keyword regexes. Prose is compiled at author time by the host agent via `sigil sync --pack/--apply` into typed JSONL facts and verified **100% deterministically** thereafter.
- **LLM Never Reads `.jsonl` State + Honest Trust Boundary:** Skills strictly forbid coding agents from opening, reading, or hand-editing `.sigil/{ir,bindings,answers,cache}/*` (preserving zero context bloat). `sigil check` independently re-validates every stored row's **structure and invariants** as untrusted. **Trust-boundary reality:** An agent with unrestricted shell write access can technically forge local `proofs.json` or `answers/*.jsonl`; the CLI's TTY check guards normal interactive sessions, and running `sigil test --` + `sigil check --gate --base <ref>` + `sigil brief` yourself after an agent session verifies that nothing was forged or eroded.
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
    A[".sigil/answers/*.jsonl<br/>(TTY Human Contract Sign-Off & Refutations)"] --> K
    IR --> K["Deterministic Rust Kernel<br/>(9 Relations, Belnap Polarity, 20 v0.1 Diags)"]
    I --> K
    P --> K
    K --> CHK["sigil check [--gate --base <ref>]"]
    K --> BR["sigil brief<br/>(Red Box + Blast Radius + Sign-Off + Decisions)"]
```

### Planning Before Code Exists (Greenfield Mode)

When a component's configured `scope` matches zero files on disk (or `--design-only` is passed):
- Only normative intent facts (`ir/*.jsonl` + `@import`-derived `uses`) enter the Rust kernel.
- Catches `ForbiddenDependency` (transitive, including cross-component `Forbids { subject, target, declared_in }`), `ClosedWorldViolation`, `VisibilityBreach` (`OnlyImporter`), `DependencyCycle` (`Warn`, or `Err` if `Acyclic { over }` covers the cycle), `DanglingRef`, `AnchorLost`, `IrStale`, and `FactsHollowed` **before a single line of code is written**.
- `check --design-only` prints exact rule counts (`rules: N proven / N open / N unrun / N refuted / N conflict`; a rule with no bound test counts as `open`) so paraphrased/unbound rules are never invisible. Rule statuses are computed before the design-only return, so both `check` modes print the same line; the `LinkedTestUnrun`, `RuleRefuted` and `RuleConflict` diagnostics still emit only in full mode.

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

- **Only Three Severity Switches:** `--gate`, `--strict` and the per-component `strict` setting are the only knobs that change severity. The config has no challenge- or erosion-specific toggles, and there is no flag that reads vocabulary `@import` as code dependency (§5).
- **Three Enforcement Gears (`strict`):** `false` (warnings only), `"ratchet"` *(brownfield default — pre-existing debt frozen in `.sigil/ratchet.lock` produces 0 noise; any new unexplained export or undeclared import is `Err`)*, or `true` (strict).
- **Exact `exports: "boundary"` Definition:** Checks only symbols exported from configured component entrypoints (`entry: [...]` as globs or literal paths) **OR** imported by any file outside the component's scope. With no `entry` list the entrypoint default is per language: `index.*` for TS/JS, `lib.rs` and `mod.rs` for Rust (`__init__.py` for Python, Phase 2B); a non-empty `entry` list replaces the default. `"all"` (default) checks all public exports in `scope`.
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
├── answers/                    # Portable TTY-authored human contract sign-offs & rule refutations
│   └── Booking.jsonl
└── cache/                      # Disposable, deterministically rebuildable machine cache
    ├── .gitignore              # `*`: everything in this directory stays out of git (written on the first cache refresh)
    ├── ast.json                # Per-file Tree-sitter facts (racily-clean entry rule); refreshed only where `.sigil/` exists
    ├── proofs.json             # Normalized per-test results (`tests`, dep_closure_hash) plus an optional `ambiguous` section, both written by `sigil test` (Phase 2C)
    └── packs/                  # Ephemeral HandleMap snapshots (<pack_id>.json)
```

- **1 Sorted JSONL File Per Component + Content-Addressed Keys:**
  - `key = contract:group|~:sha8` (first **8 hex** of canonical SHA-256), `sha` = first **16 hex** of `SHA256(canon_prose + "\0" + fence_type + "\0" + dedented_payload + "\0" + referenced_import_providers)`.
- **Disposable Cache:** Everything under `.sigil/cache/` (`ast.json`, `proofs.json`, `packs/`) is machine-local and rebuildable and stays out of git: the first `ast.json` refresh writes `.sigil/cache/.gitignore` containing `*`. `sigil init` is the only command that creates `.sigil/`; a repository with no `.sigil/` directory gets no new directory from any other command; `--no-cache` skips both reading and writing `ast.json`, and deleting it is the only other control. (Phase 2B)
- **Concurrency:** Every `.sigil/` writer (`init`, `sync --pack`, `sync --apply`, `answer`, `ratchet`, `waive`) acquires one workspace OS advisory lock at `.sigil/cache/.write.lock` (`std::fs::File::try_lock`, polled every 50 ms, 10s bounded wait, then operational exit code `2` "workspace busy" with zero writes); read-only commands (`check`, `brief`, `map`, `fmt --check`) stay lock-free. The lock is taken inside each writer function (library callers are covered too), covers load, heal and write, and the lock file is never deleted. A writer that acquires it re-validates its handles, so concurrent changes come back as per-handle `PackStale`. State files (`ir`, `bindings`, `answers`, `ratchet.lock`, the config upsert, the pack file) are written through temp-file-plus-rename so lock-free readers never see a torn file. *(Advisory locks may be unreliable on some network file systems; keep the workspace on a local disk when several writers run.)*
- *(Deferred post-v0.1: multi-dev PR merge ceremony — `sigil merge-driver`, `.gitattributes` `merge=sigil` / `linguist-generated=true`, and `MergeDriverMissing` — removed from v0.1 scope.)*

### 4.1 `.sigil/ir/<Component>.jsonl` (1 Line Per Compiled Facet)

```jsonl
{"key":"constraints:~:ac63cfb6","sha":"ac63cfb619e4a201","facts":[{"Forbids":{"subject":"Rooms","target":{"Comp":"Booking"},"declared_in":"Booking"}},{"Forbids":{"subject":"Availability","target":{"Comp":"Booking"},"declared_in":"Booking"}}]}
{"key":"constraints:~:37b25813","sha":"37b258138e01f2aa","facts":[{"Allows":{"subject":"Booking","target":{"Comp":"Availability"},"declared_in":"Slotted"}},{"Allows":{"subject":"Booking","target":{"Comp":"Rooms"},"declared_in":"Slotted"}},{"ClosedDeps":{"subject":"Booking","declared_in":"Slotted"}},{"Acyclic":{"over":["Identity","Rooms","Availability","Booking","Calendar"],"declared_in":"Slotted"}}]}
{"key":"constraints:~:90aa1102","sha":"90aa1102e5c1b800","facts":[{"Kernel":{"comp":"SharedKernel","declared_in":"Slotted"}}]}
{"key":"constraints:~:12bc4490","sha":"12bc449077de0112","facts":[{"OnlyImporter":{"of":{"Tag":{"comp":"Rooms","tag":"transactional entry"}},"allowed":["Booking"],"declared_in":"Slotted"}}]}
{"key":"cases:~:c784dfd8","sha":"c784dfd89021bc14","facts":[],"unformalized":"illustrative_case"}
```

- **New First-Class Relational Facts (Validated on Whole 7-File `slotted`):**
  - **`Forbids { subject, target, declared_in }`**, **`Allows { subject, target, declared_in }`**, **`ClosedDeps { subject, declared_in }`**, **`Acyclic { over: [Comp...], declared_in }`**, **`Kernel { comp, declared_in }`** *(shared-vocabulary/kernel exemption — any module may depend on a declared `Kernel` component without repeating `Allows` per module, eliminating Haiku's 3 baseline false positives)*, **`OnlyImporter { of: Tag { comp, tag } | Comp, allowed: [Comp...], declared_in }`**, and tag-granular **`Imports { subject, target: Tag { comp, tag } }`** *(distinct from vocabulary `@import` `uses`; `subject` is the importing component. An `Imports` fact also adds a component edge, subject to the tag's owner, to the design graph and counts as a declared dependency for closed-world, because importing a Tag's symbol is a code dependency on its owner)*.
  - **Typed Targets:** `Target::Tag` is legal only inside `Imports`, and `Imports` accepts only a Tag target; `Forbids`, `Allows` and `Depends` reject Tag targets. `declared_in` is required on `ClosedDeps` and `Acyclic` (no serde default), so a pre-1B row is malformed rather than silently accepted.
- **Target Fabrication Gate (From Spike E):** `sigil sync --apply` and `sigil check` reject any `Target::Pkg(p)` or `Target::Path(p)` whose literal string `p` does not appear verbatim in that facet's own evidence (`FabricatedTarget`; prevents LLMs inventing crate/npm names from another file's stack paragraph). Evidence is the facet's canonical prose, its fenced payload body and the file's `@import` lines, and nothing else; sibling facets never count. The matcher (`src/evidence.rs`, engine layer) is whole-token and case-sensitive. Backtick, quote, bracket, `,`, `;`, `!`, `?` and a trailing `.` or `:` end a token; `-`, `_`, `.`, `/`, `@` and an internal `:` stay inside (`@scope/pkg`, `node:fs`, `drizzle-orm`). Leading and trailing `*` are trimmed from a candidate token, so a package named inside Sigil's own `*tag*` markup (`*drizzle-orm*`) still matches. For `Path`, a leading `./` and a trailing `/`, `/*` or `/**` are ignored on both the target and the candidate token. A rejected row feeds no relation.
- **Hollow-Facet & Reword-Hollow Defense:**
  - Every state folder (`ir`, `bindings`, `answers`) is validated as untrusted: a row that fails to parse or breaks a structural rule (16-hex `sha`, closed `unformalized` enum, `Probe.expect` is `present` or `absent`, `Anchor` lines satisfy `1 <= a <= b`, known answer `kind`, non-empty identifiers) is `MalformedStateRow` at `<folder>/<Comp>.jsonl:<line>` and feeds no relation. A row that parses but whose `sha` differs from its facet stays `IrStale`.
  - Bare `"facts": []` is rejected (`MalformedStateRow`, not `IrStale`). Zero-fact rows require a closed `"unformalized"` reason (`"background_prose" | "illustrative_case" | "non_import_ops"`).
  - A **component-name mention gate** rejects `unformalized` on any `constraints` facet naming another declared component without emitting a relational fact. *(Known limit: cannot prevent trivial `Rule` laundering — only `TestedBy` promotes a rule to `Proven`.)*
  - `--base <dir|ref>` must resolve: an unreadable directory, an unresolvable git ref or a base starting with `-` is a hard error (exit 2) in `check` (with or without `--gate`), `brief` and `answer`; only a component with no `.sigil/ir/<Comp>.jsonl` in an otherwise readable base counts as new. `check`, `brief` and `answer` read the base through **one snapshot reader** (`src/base.rs`) that returns the base's IR rows, bindings, `ratchet.lock` and `.sigil/config.json` for a directory or for a git commit (a ref is resolved to its commit id once, so a moving `HEAD` cannot split a run), so the gate, the Red Box and `answer` can never disagree about the base. A base `config.json` or `ratchet.lock` that exists but cannot be parsed is also exit `2` (a gate must never pass on a base it could not read); a missing one is empty and every current component then counts as new. With a readable base, `FactsHollowed` detects same-key downgrades (key unchanged, facts non-empty to empty: `Err` in every mode, never waivable, no answer reaches it) and, from the one weakening producer (`src/weaken.rs`), four more variants, each `Warn` locally and `Err` under `--gate`:
    - `<Comp>:erosion`, cleared only by a non-`STAMPED`, TTY-origin `DEFENDED`/`ACCEPTED-RISK` answer to `erosion:<Comp>`, fires when a component **weakened** vs base: relational/rule facts dropped (the fact count fell, or a base `Rule` by id, `Forbids` by subject and target, `ClosedDeps` by subject, `OnlyImporter` by protected component or tag, or `Acyclic` not covered by a current one is gone even though the count did not fall, so swapping any of them for an unrelated `Depends` cannot hide a drop); `Allows` targets, `OnlyImporter` allowed components or `Kernel` declarations added; the component's config loosened (`strict` downgraded along `true`, `"ratchet"`, `false`; `exports` from `"all"` to `"boundary"`; an `exclude` glob added; a `scope` glob removed; an `entry` glob removed while `exports` is `"boundary"` on both sides; files reassigned out of the component by a more-specific `scope` glob on another component while still matching this component's own `scope`/`exclude` — pre-existing nested scopes already owned elsewhere in base never fire; the component deleted from `tools.sigil.components` while still in the design); or a `Waives` binding absent from the base. The message names the kinds that fired.
    - `<Comp>:removed` fires when a component present in the base (with ≥1 base erosion fact in `.sigil/ir/<Comp>.jsonl`, or a configured component removed from both design and config) is deleted or renamed out of the current design. **No answer clears it**: deleting a component leaves no target for an `answers/` ledger, so it clears when `--base` moves past the commit that removes or renames it.
    - `<Comp>:ratchet` fires when an existing component's `ratchet.lock` entry holds an export or import its base entry lacks (a component with no base entry is a first freeze, and a shrunk entry is never flagged). **No answer clears it**: `sigil ratchet` itself only shrinks a baseline, so it clears when `--base` moves past a commit that holds the change.
    - `config:files` fires when the global `files.exclude` gains a pattern or `files.include` loses one. No answer clears it either; excluding a `.sigil` file would remove whole components from the design, and an agent has no legitimate reason to narrow it mid-session.
    Every config comparison runs only when the base has a `config.json`. The fact set is every fact in the component's own validated live IR rows except `Exposes` and `Claim`. A component that already has an `IrStale`, `MalformedStateRow` or same-key `FactsHollowed` finding reports that finding first and raises no `erosion` finding. The `erosion:<Comp>` `code_fp` hashes the component's sorted relational+rule facts, its parsed config entry, its sorted `Waives`, and (when non-empty) the sorted current code files shadowed from it by another component's more-specific scope, so any further weakening or second scope theft reopens the sign-off while adding a normal file owned by `<Comp>` does not. The finding message names `erosion:<Comp>` and `sigil answer`.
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
- **Test IDs Are Full Title Paths:** `TestedBy.test` is `file::<describe > ... > it>`, the `describe`/`it`/`test`/`suite` titles (and their `.only`/`.skip`/`.todo` forms) joined with ` > `. `test_exists` requires an **exact** match against the test-title index that the extractor builds on `FileFacts` from parsed test files, so the full path of a nested test matches and its bare leaf is `BrokenBinding`. A title that appears only in a comment or an unrelated string never counts. Titles are string literals or template literals without substitutions. `it.each`, `test.each` and `describe.each` are indexed under their template title (`case %i`, `window %i > ok`) with the `parameterized` flag set; computed and non-literal titles are not indexed. A Rust test is a function marked `#[test]` or `#[<path>::test]` (`#[tokio::test]`) and its id is the file-relative qualified path (`src/booking.rs::tests::rejects_overlap`, `tests/booking.rs::rejects_overlap`); each language supplies its own joiner.
- **Fail-Closed `Probe` & `Anchor`:** `Probe { glob, pattern, expect: "present" | "absent" }` **fails closed (`AnchorLost`, Err)** if `glob` matches **0 files** (or is an invalid glob, which matches nothing), whatever `expect` says (renaming `package.json` never silently disables a ban!). Agents supply integer `lines: [a, b]` for `Anchor`; Rust reads disk and computes `fp`.

### 4.3 `.sigil/answers/<Component>.jsonl` (Human Contract Sign-Off & Refutation Ledger)

```jsonl
{"comp":"Booking","challenge":"rule:r_05cf9871","rule":"r_05cf9871","code_fp":"9d12ab04","kind":"REFUTED","by":"tty:alice","answer":"approveBooking checks durationDays > 7 in UTC instead of room-local calendar days across DST transitions."}
```

- **Purpose (v0.6):** `answers/` is strictly for **human contract overrides**, not routine code quizzes: (1) signing off an intentional contract weakening (`erosion:<Comp>` under `--gate --base`), and (2) filing a durable human `REFUTED` tombstone when a passing test is wrong or incomplete.
- **Schema:** Optional `"rule"` field links answers directly to Belnap `REFUTED` tombstones; `code_fp` is the combined `norm_ast_hash` of the rule's bound defs (tombstone expires automatically when the bound code changes; for unbound rules `code_fp` is constant and expires only on explicit human resolution).
- **Typed Answers:** `DEFENDED`, `FIXED`, `ACCEPTED-RISK`, `REFUTED`. `sigil answer` requires a real TTY (`stdin.is_terminal()`).
- **`erosion:<Comp>` Answers:** the only answerable challenge id besides `rule:<id>`; a `seed:` id is rejected as unknown. `sigil answer <Comp> erosion:<Comp> --kind DEFENDED|ACCEPTED-RISK --text ...` is accepted for a declared component, computes `code_fp` from the component's current state, and **rejects text under 40 characters at write time**. The `code_fp` is the first 8 hex of a hash over the component's sorted relational and rule facts, its parsed config entry (key order and whitespace in `config.json` cannot move it), its sorted `Waives`, and (when non-empty) any current code files shadowed from it by another component's more-specific scope, so any further weakening or second scope theft reopens the sign-off. *(Every `erosion:*` answer written before Phase 3A carries the facts-only fingerprint and reopens once; no migration is written, and old `seed:catch-swallow:*` rows stay in the file, are read by nothing and raise nothing.)* An optional `--base <dir|ref>` lets `answer` report the citation check early; without it `STAMPED` for lack of a cited identifier cannot be known at write time and is still applied by `check --gate`. An erosion answer is `STAMPED` when it is under 40 characters or cites none of the affected identifiers: a dropped rule ID, tag or target, a widened target or allowed component or `Kernel` component, a weakened config key (`strict`, `exports`, `exclude`, `scope`, `entry`; a reassigned scope cites the destination component, file path/basename or `scope`; a component removed from the config cites its own name), or a waived symbol (as `file::name` or the bare name). Only a TTY-origin `DEFENDED` or `ACCEPTED-RISK` answer with matching `code_fp` that is not `STAMPED` clears it under `--gate`. Deleted/renamed components (`<Comp>:removed`), `ratchet.lock` growth and narrowed global file selection are cleared by no answer.

---

## 5. Plain Deterministic Rust Verification Kernel (`1A`)

> For the formal 6-object / 9-relation specification and exact Law 1–5 formulas, see [OLOG.md](./OLOG.md).

`sigil-engine` runs a **pure Rust verifier** (567 LOC core in the spike; `src/kernel.rs` is 966 LOC after 1B, with the challenge producer in `src/challenge.rs` and the fabrication matcher in `src/evidence.rs`):
1. **Intra-component re-export union-find** merges same-component aliases (`comp(a) == comp(b)`) only; cross-component re-exports stay distinct.
2. **Vocabulary vs Code Dependency Separation (Validated on Real `slotted`):**
   - `uses` (from Sigil `@import`) feeds **exclusion** (Law 2.1) and **cycles** (Law 2.4) only.
   - `ClosedWorldViolation` (Law 2.2) and `VisibilityBreach` (Law 2.3) run strictly on explicit design `Depends` / `Imports { subject, tag }` facts + observed runtime `i_imports` (0 false positives on unmodified 7-file `slotted`!). An `Imports` fact also adds a component edge (subject to the tag's owner) to the design graph and counts as a declared dependency.
   - `Kernel` components are exempt as a closed-world target in both loops (design and runtime) for every module's `ClosedDeps`, and a `Kernel` target also counts as declared in the ratchet's "new undeclared runtime import" check (a `strict: "ratchet"` component importing a kernel component is not flagged).
   - **Observed `OnlyImporter` enforcement:** the runtime import walk also yields import edges. For `OnlyImporter { of: Comp(p) }`, a managed component outside `allowed` whose bounded walk reaches a file of `p` is a `VisibilityBreach`. For `OnlyImporter { of: Tag { comp, tag } }`, an edge into a file of `comp` breaches when an imported name resolves, through the intra-component union-find, to a symbol bound by `Implements` to that Tag (a `*` import or star edge breaches when any export of the file is in the bound class). The walk stops at other managed components, so a caller of an allowed importer is not flagged. A Tag with no `Implements` binding cannot be enforced in code and shows only as `ObligationUnbindable`.
3. **Dual `TComp`/`TPath` BFS Closure:** `i_imports_tr` traverses managed components and demand-reached unmanaged local files, emitting both `TComp(c)` and matching `TPath(prefix)` so `TPath` bans survive unmanaged→managed promotion.
4. **Belnap 2-Bit Polarity `(t, f)` per Rule:**
   - `LinkedTestUnrun` if any linked test is absent from fresh `proofs.json` (never `Proven`).
   - `t = true` iff ≥1 linked test AND **every** linked test has a fresh `Pass` matching current `dep_closure_hash`.
   - `f = true` iff any linked test has a fresh `Fail` OR an active human `REFUTED` tombstone exists in `answers/`.
   - `(1,1)` → `RuleConflict (Err)` · `(0,1)` → `RuleRefuted (Err)` · `(1,0)` → `Proven` · `(0,0)` → `Open`.
   - **Known Limitation (from Spike C):** Automated `Proven` checks test freshness and existence, not assertion strength against sham happy-path tests.

### Complete Diagnostic Inventory (Kernel/Store Diagnostics + Upstream `SIGIL_*` Passthrough)

**Gate:** **20 gated diagnostics** (`17` core + the operational `ConfigAmbiguousScope`, `PackStale`, `AmbiguousTestMatch`), each proven by a triggering test in the `tests/diagnostics.rs` ledger. Phase 3A removed `catch_swallow` / `ChallengeOpen` and `MergeDriverMissing` is not a diagnostic (deferred post-v0.1). Contract and config tampering is folded into the `FactsHollowed` variants and the Red Box under `--gate --base` rather than added as new codes. `check` text output ends with a `summary:` line and a separate `rules: N proven / N open / N unrun / N refuted / N conflict` line in both modes; `check --json` adds `rule_counts` beside `diags` and `rules`.

| Diagnostic | Default / `--strict` or `--gate` | Trigger |
|---|---|---|
| `ForbiddenDependency` | Err / Err | Design `d_dep⁺ ∩ forbids` or runtime `i_imp⁺ ∩ forbids` (`TComp`/`TPath`/`TPkg`) |
| `ClosedWorldViolation` | Warn / Err | `ClosedDeps(s)` component has `Depends`/`i_imports` to non-`Kernel` target outside `Allows(s)` |
| `VisibilityBreach` | Err / Err | Component violates `OnlyImporter` via `Imports`/`Depends` (design) or `i_imports` (code) |
| `DependencyCycle` | Warn / Err *(if `Acyclic` covers cycle)* | Design or runtime component cycle (`sigil-reference.md:631-637`) |
| `DanglingRef` | Err / Err | Reference to nonexistent `Comp` or nonexistent `decisions` group in `Waives` |
| `IrStale` | Err / Err | Compiled facet `sha` mismatches `ir/*.jsonl` |
| `MalformedStateRow` | Err / Err | Invalid/bare `facts:[]` or schema-corrupt row in `.sigil/{ir,bindings,answers}/*.jsonl` (untrusted validation) |
| `FactsHollowed` | Warn / Err (`--gate`) | At `<Comp>:erosion`: a component weakened vs `--base` (facts dropped, `Allows`/`OnlyImporter`/`Kernel` widened, config loosened, new `Waives`), cleared by a TTY `erosion:<Comp>` answer; at `<Comp>:ratchet`: an existing `ratchet.lock` entry grew; at `config:files`: global `files.exclude` gained or `files.include` lost a pattern (the last two cleared by no answer, only by moving `--base`); or `constraints` naming a component left `unformalized`. A same-key downgrade is `Err` in every mode and never waivable |
| `FabricatedTarget` | Err / Err | `Pkg`/`Path` literal in `ir/` not present in that facet's own prose, fence body or file `@import` lines |
| `BrokenBinding` | Err / Err | Bound `Sym` missing from `i_exports`/`i_defines`, or `TestedBy` not an exact title path in the test index of an existing file |
| `ObligationUnbindable` | Warn / Warn | Managed component `Exposes(tag)` has no `Implements` binding yet (owner question, never false `Err`) |
| `AnchorLost` | Err / Err | `Anchor` fingerprint drifted or `Probe` failed (**fail-closed** if glob matches 0 files) |
| `UnexplainedExport` | Warn / Err (`ratchet` new / `strict`) | Managed export not covered by active `Claim`, `Waives`, `exclude`, or `ratchet.lock` |
| `WaiverObsolete` | Warn / Warn | Frozen `ratchet.lock` export/import no longer exists (prune via `sigil ratchet --tighten`) |
| `RuleConflict` / `RuleRefuted` | Err / Err | Linked test failed, durable `REFUTED` tombstone, or Belnap `(1,1)` conflict |
| `LinkedTestUnrun` | Warn / Err (`--gate`) | Rule has valid `TestedBy` link(s) not present in fresh `proofs.json` |
| `ConfigAmbiguousScope` / `PackStale` / `AmbiguousTestMatch` | Operational | Scope tie (`Err`), TOCTOU stale handle (`sync --apply`), ambiguous test runner match (`Warn`, gated; one per linked rule and ambiguous test id; the rule stays unrun and never `Proven`). *(`MergeDriverMissing` deferred post-v0.1.)* |

*(Plus exact upstream `SIGIL_*` static-semantics errors passthrough from the Sigil 0.9.0 parser.)*

---

## 6. Core Engines & Validated Workflows

### 6.1 Tree-sitter Extractors & Day-1 `sigil map` (Rust, TS/JS, Python)
- **Two stages (Phases 2A and 2B, delivered):** pure per-file extractors (`src/extract/{ts,rust,py}.rs`) return language-neutral `FileFacts`; per-language workspace resolvers (`src/resolve/{ts,rust,cargo,py,pyproject,pystd}.rs`) map every raw specifier to a repo file, an external package, an unresolved-local import or nothing, and the kernel, `map`, `brief` and `sync` read only that one resolution table (`tests/extraction_boundary.rs` enforces it). A new language is an extractor, a resolver and two registry lines.
- **Qualified `SymId`:** `rel/path::<qualified_name>`, split at the first `::`; `<qualified_name>` uses the language's own scope separator. TS/JS joins with `.` (`src/booking.ts::BookingService.approve`); Rust joins inherent impls and inline modules with `::` (`src/booking.rs::Booking::approve`, `src/lib.rs::inner::helper`) and names a trait impl method `<Type as Trait>::method` (a generic trait keeps its arguments, `<Error as From<io::Error>>::from`, so two impls of one trait stay distinct). Python joins with `.` (`src/app/rooms.py::Room.archive`, `tests/test_booking.py::TestBooking.test_rejects_overlap`); a `@pytest.mark.parametrize` test is one id flagged parameterized and a bare leaf of a nested test is `BrokenBinding`. Imports inside `#[cfg(test)]` code are not runtime imports and add no edge. Rust exports are `pub`, `pub(crate)` and `pub(in path)` items, inherent methods with those visibilities and non-std trait impl methods; std-trait impls stay definitions only.
- **Config-Assisted Resolution:** Reads `tsconfig.json` (`baseUrl`, `paths`, `extends`; nearest config wins) and `Cargo.toml` (workspace members, crate library/binary/test roots, `mod` tree, path dependencies); `pyproject.toml` (source roots from `setuptools` `package-dir` and `packages.find`, `hatch` wheel `packages`/`sources`, `poetry` `packages` with `from`; else `src/` when it holds files, else the project directory; the nearest manifest applies and a malformed one counts as absent). A configured-local import that resolves to no file is never an edge and never a package: `sigil map` lists it per file and `sigil check` prints `unresolved local imports: N` (`--json` carries `unresolved_local` as `{file, spec}` objects).
- **Python (Phase 2B):** one `tree-sitter-python` parse per file. Exports are the top-level `def`, `class` and assigned names that do not start with `_`, unless a *literal* `__all__` (list or tuple of strings, `+=` and `.extend([...])` included) names them exactly; a non-literal `__all__` counts as absent. In `__init__.py` a relative `from .x import y` is a re-export; elsewhere an import is a re-export only when `__all__` lists it. Test files export nothing, and definitions under `if __name__ == "__main__":` or `if TYPE_CHECKING:` are not exports. Imports under `if TYPE_CHECKING:` are not runtime imports and a function-level import is. The standard library is a static table generated across CPython 3.10 to 3.13 (`src/resolve/pystd.rs`) and no Python runtime is ever invoked; third-party imports are listed by top-level import name. **A Python import edge points at the imported module's own file only, never at its parent packages' `__init__.py`** (so a facade `__init__` that re-exports its children is no cycle); the limit is that editing a parent `__init__.py` does not make a dependent proof stale unless the test imports it itself. A file whose directory has no `__init__.py` also resolves imports against that directory, and a directory without `__init__.py` is a namespace package (no edge, no unresolved count).
- **Walk skips (every workspace):** `.venv`, `venv`, `__pycache__`, `site-packages`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `*.egg-info` and any directory that holds a `pyvenv.cfg` are skipped at any depth, so a checked-out virtualenv never floods `map` (a TypeScript or Rust folder literally named `venv` is skipped too).
- **Per-File `ast.json` (Phase 2B, delivered):** one compact JSON object (`schema_version`, `extractor_version`, and a path-sorted `files` map of `{size, mtime_ns, indexed_at_ns, facts}`) holding each file's whole raw `FileFacts` and normalized-AST hash, and **no resolved edges**: an edit to `tsconfig.json`, `Cargo.toml` or `pyproject.toml` re-runs resolution and re-parses no source file. An entry is reused only when `size` and `mtime_ns` match and `mtime_ns + 2s <= indexed_at_ns` (the racily-clean guard); a deleted file's entry is pruned. `extractor_version` is a hash of the extractor sources and the grammar pins, so any extractor edit invalidates caches once. `map`, `check`, `brief`, `sync`, `answer` and `ratchet` read and refresh it without the workspace lock (temp-file-plus-rename, last writer wins) and only where `.sigil/` already exists; a corrupt file, another version or an unwritable directory silently falls back to a cold parse and never changes an exit code. A cached run gives results identical to a cold parse.
- **Day-1 `sigil map [path]` (0 LLM, 0 `.sigil` files):** Prints module exports, imports, fan-in/out, and dependency SCCs; feeds `sigil init --from-map` and `sigil ratchet --from-map` (both delivered in Phase 3B, see §7).

### 6.2 Executable Test Proof Wrapper (`sigil test -- <cmd>`)
- **Surface (Phase 2C, implemented):** `sigil test -- <cmd>` runs the command and records its results; `--report <fmt>:<path>` names a report the command writes itself; `--ingest <fmt>:<path>` records an existing report without running anything. Formats: `junit`, `pytest-json`, `vitest-json`, `jest-json`, `nextest-json`. Recognized commands: `cargo test`, `cargo nextest run`, `pytest`, `vitest`, `jest` (launchers such as `npx`, `pnpm`, `yarn`, `uv run`, `poetry run` and `python -m` are skipped); sigil appends or injects the report flags, adopting any the user already passed. `cargo test` is parsed from its merged stdout/stderr; terse output that cannot be attributed to a test binary is unparseable and records nothing.
- **Matching is per test and fail-closed:** each reported result is matched to a `TestId` from the index. A result that fits several ids makes all of them ambiguous; several unmarked results for one id are ambiguous; a parameterized id passes only when every reported case ran and passed (a narrowed run that reports only some cases cannot be told from a full one; see the limits below). Ids with no result stay `NoProof` and ambiguous ids are written to the `ambiguous` section of `proofs.json`, which suppresses the outcome for that id and raises `AmbiguousTestMatch`.
- **Two freshness guards:** `--ingest` records a test only if no file in its closure is newer than the report; a command run accepts the report only if the command wrote it. The hash is taken from one snapshot before the run, so an edit during the run cannot be recorded as proven.
- **`dep_closure_hash` closure:** the test file, its import closure and its support files: Rust `mod` child files and pytest `conftest.py` files in the test directory and every ancestor. Known limits: Vitest/Jest setup files and data files read at run time are not in the closure; a non-strict `xpass` is indistinguishable from a pass in JUnit; a narrowed run (`pytest -k`, a node id, `--lf`) that reports only some cases of a parameterized test records a `Pass` for the group, because the declaration carries no case count; `cargo nextest` older than 0.9.143 needs `--report` or `--ingest`.
- **Locking and exit codes:** the write lock is held only for the merge. The wrapped command's exit code passes through when recording succeeds, or when a failing command wrote no readable report; operational failures print `error: …` and exit `2`; a signal kill exits `128+signal` and records nothing.

### 6.3 Single-Shot `sigil sync` + Deterministic Auto-Heal (Validated by Spike E)
- **Empirical Baseline (Spike E, N=1 on 7-file `slotted`):** Both frontier (`claude-opus-5-5`) and small (`claude-haiku-5-5`) models converged **170/170 facets in 3 apply rounds with 0 retries and 0 rejections** using a 37-line skill (`97.1%` / `85.3%` relational recall; `3/3` injected bugs caught; ~270s / ~215s wall time).
- **Clear Pack Header (Fix E1):** Prints `sigil sync pack <id> | this pack: N handles | healed H | after this pack: M remaining` (emits `DONE` on its own line only when `N == 0`).
- **Per-Item Atomic Apply:** Acquires the workspace write lock (§4), validates per-handle TOCTOU snapshots (per-symbol hash for binds, `sha` for facets), commits fresh handles, and returns only stale handles in `"retry"`. A bind handle's snapshot hashes the sorted `(symbol, definition hash)` pairs of its candidate set recomputed from the current tree, so editing the bound symbol, adding or removing a candidate makes the handle `PackStale`, while editing an unrelated symbol in the same file does not.

### 6.4 Contract Sign-Off & Risk-First `sigil brief`
`sigil brief` emits zero-score sections designed for fast local human inspection after an agent session:
1. **Line-1 Contract-Erosion Red Box** *(Diff Mode: `--base <ref|dir>` or `--git-diff <range>`; shown only when non-zero)*, one `!! SPEC EROSION:` line that lists each kind separately with its count: `Rules/Forbids dropped` · `other facts dropped` · `facets hollowed` · `Allows/OnlyImporter/Kernel widened` · one item per weakened config key (`strict`, `exports`, `exclude`, `scope`, `scope reassigned`, `entry`, component removed) · `components removed` · `new Waives` · `ratchet.lock growth` · `global files narrowed` · `STAMPED answers` · `linked tests unrun`. Every count but the two pinned labels (`Rules/Forbids dropped`, `facets hollowed`) comes from the same weakening result `check --gate --base` uses, and a directory base and a git base holding the same files print the same line. Positive `.sigil` facet and line growth is a separate information-only line, `~ spec growth (information only, never gated): +F facets, +L lines vs base`, so the `!!` prefix always means something a gate can flag; nothing reads it and there is no threshold or score.
2. **Blast-Radius Hotspots & Contract Sign-Off Items:**
   - Reverse import blast radius for the selected files. With `--blast` (Phase 3B, delivered) the blast section is replaced by a symbol-level view under the heading `## Blast radius, symbol level (by name; may over-approximate)`: for each changed definition (with `--git-diff`, the defs whose line ranges overlap a hunk; a changed file with no changed def, or an untracked file, is listed at file level) it lists the definitions that mention it by name, following same-file identifier mentions, renamed and namespace re-exports, star re-exports, and importers through each import's `(orig, local)` bindings (a namespace import counts only when the namespace is used twice). The result is a name-based closure, not a resolved call graph: every line says `(by name)` and the view can over-approximate. Caps: 10 entries, 8 dependents per entry, 2000 visited definitions; a capped entry ends with `(truncated)`. Limits: top-level statements are not definitions, and re-export hops beyond the shown depth are not listed. Without `--blast` the output is unchanged.
   - `## Contract sign-off items`: every open `erosion:<Comp>` item for the selected components, uncapped, then their `AnchorLost` and `ObligationUnbindable` findings; answered items follow under a three-line cap with their answer kind. **Zero `catch_swallow` AST quiz noise** (removed in Phase 3A).
3. **Tag-Linked Rationale Context (`decisions`):** Only `decisions` facets sharing a Tag or Group with touched facets/symbols.
4. **Raw Verification Summary:** Exact error/warn/info counts, **visible rule counts (`rules proven N / open N / unrun N / refuted N / conflict N`; rules with no bound test count as `open`)**, ratchet/waiver counts, compiled facet count, zero composite scores, and the always-printed `spec: F facets, L lines across C components` line (F counts the facets of every contract, compiled or not, so `goal` and `decisions` growth is visible; L is the lines of the `.sigil` source files).

**`sigil brief --git-diff <range>`** reviews the **working tree** against a git base. It accepts `<ref>`, `<A>..`, `<A>..HEAD`, `<A>...` and `<A>...HEAD`: the base is `<ref>` or `A`, or `merge-base(A, HEAD)` for the three-dot forms, and a right-hand endpoint is accepted only when it resolves to `HEAD`'s commit (the head is always the working tree). It exits `2`, writing nothing (not even `.sigil/cache/ast.json`), when the right-hand side is not `HEAD`, when `--base` is also given, when a ref does not resolve or starts with `-`, or when the root is not a git repository. `check` and `answer` keep `--base` and exit `2` on `--git-diff`. The touched files are those that differ between the base and the working tree: committed, staged, unstaged and untracked (`--no-renames`, so a rename is the new path touched and the old path deleted, whatever the index state); a deleted file is listed on a `deleted since base:` line and is never a hotspot. With neither `--files` nor `--component`, the touched files that have extracted code facts select the hotspots and the tag-linked `decisions`; a diff that touches no code file leaves both empty, never every file. The Red Box and the sign-off items are **not** scoped by the touched files, so config-only, `.sigil`-only or `ratchet.lock`-only tampering is never hidden.

---

## 7. CLI Surface, Packaging & Skills (v0.1)

- **Single binary `sigil`** (2-crate Rust workspace: pure frontend `crates/sigil-core` + CLI/engine `sigil`; zero `egglog`, zero API keys/HTTP client):
  `init`, `fmt [--check]`, `map`, `ratchet`, `check`, `sync`, `test --`, `brief [--base <dir|ref> | --git-diff <range>]`, `answer`, `waive`. Implemented through Phase 3B: `init [--from-map]`, `map`, `ratchet [--from-map]`, `check`, `sync`, `brief` (with `--git-diff` and `--blast`), `answer`, `waive`, `fmt`, `test --`. `init [--from-map]` scaffolds `.sigil/config.json` under the write lock (creates `.sigil/` and the cache `.gitignore`, never overwrites an existing config, never writes `.gitattributes`); `--from-map` derives one component per source root (Cargo crates, pyproject source roots, tsconfig `rootDir`/`include` roots) with nested scopes, skips test, fixture and asset directories (they stay outside every contract) and prints a table, any dependency-cycle advisory (a `Warn`, never an `Err`), and an `unmanaged: N analyzable file(s) outside every component` line. `ratchet --from-map` freezes every unfrozen component in one lock and one atomic write, reports `froze N, already frozen N, skipped N`, and takes no `<Comp>`, `--scope` or `--tighten`. `waive <Comp> <sym> --group <group>` is a validated, locked, one-row `Waives` writer (component declared and managed, `sym` an export, `decisions` group present; an exact repeat is a no-op) that prints the `erosion:<Comp>` sign-off as its next step: the TTY `sigil answer` stays the only approval gate. *(`merge-driver` deferred post-v0.1.)*
- **Exit codes:** `check` exits `1` when any `Err` diagnostic exists; `sync --apply` exits `1` on any rejected or stale handle; operational failures (usage errors, `--gate` without `--base`, "workspace busy" after the 10 s write-lock wait, an unreadable `--ingest` report, a missing runner) exit `2`; `test --` otherwise exits with the wrapped command's code. `answer` takes `<Comp> <challenge> --kind ... [--text ...] [--base <dir|ref>]`.
- **2 flat `<80`-line skills** (`skills/sigil-author.md`, `skills/sigil-review.md`):
  - Explicitly forbid reading/editing `.sigil/*` and forbid agents from signing off human contract overrides (`sigil answer`).
  - Enforce **compact, contract-level `.sigil` prose** (no line-by-line implementation slop in `.sigil` files), and document `Kernel`, `Target::Tag`, `Pkg`/`Path` literal-prose rule, `this pack / after this pack` loop termination, and emitting `Rule` **only** for test-assertable constraints.

---

## 8. Empirical Kill & Deferral Ledger (Do Not Re-Add Without New Evidence)

To keep v0.1 lean and focused on the 4 local human+agent pillars, these subsystems were empirically refuted or explicitly deferred post-v0.1:

| Dropped / Deferred Idea | Evidence / Reason | Status |
|---|---|---|
| **`egglog` v0.1 kernel (`1B1`/`1B2`)** | Bakeoff + 567-LOC Rust spike | Killed for v0.1 — plain Rust handles all real `slotted` laws with native negation & Belnap polarity at ~1/5 the complexity. |
| **LLM `Inferred` / `CleanRoom` badges (`2A`)** | Bakeoff security audit | Killed — forgeable by any agent with shell access; replaced by executable `Proven` tests. |
| **`sigil mine` offline transcript scraper (Spike A)** | 20 real `~/.claude/projects` sessions | Killed — **50% precision** (`8/16`), 4/20 sessions had 0 candidates, 34–62% file edits via `Bash`. |
| **Diff-scoped `UnexplainedBranch` & `catch_swallow` quiz (Spike B)** | 20 real commits + 5 planted bugs | Killed — **6.53 alerts/commit**, blind judge **1 REAL / 59 NOT** (`catch_swallow` 0/19 real); removed completely in Phase 3. |
| **`ProofVacuous` 3-op micro-mutator (Spike C)** | 5 sham + 3 real TS tests | Killed — flagged only **1/5 shams**; 2/3 real targets had 0 mutable operators. |
| **`fold-diff` AST refactor folder (Spike D)** | 5 refactor PRs + Trojan bug | Killed — **68.75%** untuned (<70%), 827 LOC (2.4× budget), flagged Trojan bug for wrong reason. |
| **PR / multi-dev Git ceremony (`merge-driver`, `.gitattributes`, `MergeDriverMissing`)** | v0.6 scope focus on local human+agent workflow | Deferred post-v0.1 — PR diff collapsing and multi-branch JSONL merge drivers are unnecessary for local human+agent development. |

---

## 9. Phased Implementation Plan (Evolving the Validated Spike → Full v0.1)

1. **Phase 1 — Frontend & Engine Amendments (Delivered 2026-12-07):**
   - **1A (`crates/sigil-core` + `sigil fmt`):** [2026-12-07-1452-feat-sigil-core-frontend-plan.md](./docs/plans/2026-12-07-1452-feat-sigil-core-frontend-plan.md) — Delivered.
   - **1B (Engine Amendments & Cleanup):** [2026-12-07-1501-feat-sigil-engine-amendments-plan.md](./docs/plans/2026-12-07-1501-feat-sigil-engine-amendments-plan.md) — Delivered.
2. **Phase 2 — Multi-Language Extractors, `ast.json` Cache & Test Runner Wrapper (Delivered 2026-12-08–09):**
   - **2A (`Extractor`/`Resolver`, TS completion, Rust):** Delivered.
   - **2B (Python, racily-clean `ast.json` cache, `sigil-v2` + Hono `v5.0.0` stress test):** Delivered.
   - **2C (`sigil test -- <cmd>`, `--report`, `--ingest`, 5 runner formats, `AmbiguousTestMatch`):** Delivered (639 tests green, clippy clean).
3. **Phase 3 — Local Comprehension, Anti-Tampering & CLI Completion (3A and 3B delivered):**
   - **Remove `catch_swallow` / `ChallengeOpen` & `MergeDriverMissing` *(3A, delivered)*:** Drop AST catch-swallow extraction/challenges (`answers/` stays strictly for `erosion:<Comp>` sign-off & `REFUTED` overrides); lock the complete 20-code v0.1 diagnostic gate.
   - **Contract & config tampering guard under `--gate --base` *(3A, delivered)*:** Catch agent weakening of `.sigil/config.json` (`strict` downgrade, added `exclude` globs) and widened `Allows`/`OnlyImporter` in `check --gate` and `brief` Red Box, plus `.sigil` spec size/facet-growth visibility in `brief`.
   - **`sigil brief --git-diff <range>` *(3A, delivered)* & call-graph `--blast` *(3B, delivered)*:** Native Git diff range inspection + symbol-level call/reference blast radius for fast post-session human comprehension.
   - **`sigil init [--from-map]`, `sigil waive`, and `sigil ratchet --from-map` *(3B, delivered)*:** Complete the v0.1 local CLI surface (no `merge-driver` / `.gitattributes`).
4. **Phase 4 — 2 Stateless Anti-Slop Skills & Self-Hosting Dogfood:**
   - Finalize `<80`-line `skills/sigil-author.md` (enforcing compact, contract-level `.sigil` prose) and `skills/sigil-review.md` (local `brief --git-diff`, `test --`, `check --gate`), run a real-LLM compile test on an **unseen** multi-component design, and self-host Sigil v2 on `sigil-v2`'s own Rust crates.
