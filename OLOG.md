# Sigil v2 Formal Olog (Ontology Log)

**Status:** Validated Architecture v0.5 (1-to-1 with [DESIGN.md](./DESIGN.md) & [VALIDATION_REPORT.md](./VALIDATION_REPORT.md))  
**Grounded in:** [PROBLEM.md](./PROBLEM.md) · [DESIGN.md](./DESIGN.md)  
**Notation:** Spivak-style Ontology Log realized directly in a plain deterministic Rust kernel (6 objects, 9 relations, Belnap 2-bit polarity, 18 diagnostics — zero `egglog` in v0.1)

---

## 1. Purpose

This Olog defines the exact, empirically validated mathematical model of Sigil v2 v0.5. Every object is a Rust domain type, every arrow/span is a stored or observed relation in `sigil-engine`, and every axiom maps directly to a concrete diagnostic:

- **Honest Scope:** Verifies **architecture + test linkage + human ownership** (empirical testing on real 7-file `slotted` showed ~9% of facets formalize into relational architecture facts; the rest are domain behavior verified via linked executable tests and human review).
- **Vocabulary vs Code Dependency Split:** Sigil 0.9.0 `@import` (`uses`) is strictly separated from explicit code dependency (`Depends` / `Imports { comp, tag }`), eliminating false positives on valid multi-component designs.
- **Dialect, Not Compatibility Claim:** The authored language is Sigil 0.9.0 grammar with v2 tag-resolution and formatting semantics (multi-line tags, final-token plural/possessive inflection, case-insensitive matching with ALL-CAPS acronyms exact, widened `*Tag*` delimiters, and a workspace-wide component-name guard). A file valid under 0.9 can gain references or gain errors (duplicate-by-case definitions, widened-delimiter collisions); no mode reproduces upstream 0.9.0 tag semantics.
- **Explicit Non-Committing Boundary:** `goal` and `decisions` prose paragraphs sit outside compilation (`IrStale` never fires on them); `decisions` Concept Tag groups enter only to validate `Waives` and select tag-linked rationale in `sigil brief`.
- **Human Ownership First:** Behavioral verification uses a **Belnap 2-bit polarity** (`Proven` exclusively from fresh executable tests; durable `Refuted` tombstones from failing tests or human answers) — never fake green LLM `Inferred` badges.

---

## 2. Objects (Types)

| Object | Rust Type | Singular Noun Phrase (Spivak Type) | Notes |
|---|---|---|---|
| **Comp** | `CompId` | *a declared Sigil component* | Case-sensitive in `.sigil` per `sigil-reference.md` |
| **Tag** | `TagId = (CompId, String)` | *a domain concept defined with `*...*` or `Group { ... }`* | Always owned by one `Comp`; whitespace-normalized canonical spelling, case-insensitively unique per `Comp`, resolved via `crates/sigil-core` paragraph tokenizer |
| **Rule** | `RuleId = (CompId, String)` | *a verifiable behavioral rule, constraint, or scenario* | Emitted for test-assertable constraints; stable ID preserved across edits |
| **Sym** | `SymId` | *a qualified code symbol (`rel/path::Scope::name`)* | Quotiented by intra-component re-exports (`Sym/~`) via union-find |
| **Target** | `Target` | *a dependency or visibility target* | Coproduct `TComp(Comp) + TTag(Tag) + TPath(Prefix) + TPkg(Pkg)` |
| **Test** | `TestId` | *a canonical executable test case* | Dual-keyed to Rust / Python / TS runners |

*(Storage keys `FacetKey = contract:group|~:sha8` with 16-hex `sha`, AST hashes `h`, file fingerprints, and CLI severities `Info | Warn | Err` are operational metadata, not domain Olog objects.)*

---

## 3. Olog Diagram

```mermaid
flowchart LR
    Tag["a domain Tag"] -->|"is owned by (owner_T)"| Comp["a Sigil Component"]
    Rule["a verifiable Rule"] -->|"belongs to (owner_R)"| Comp

    Comp -->|"uses (@import) / depends / allows / forbids / i_imports*"| Target["a Target (TComp + TTag + TPath + TPkg)"]
    Comp -->|"only_importer (over TTag | TComp)"| Target
    Comp -->|"claims (Exposes / Rule)"| Tag
    Tag -->|"binds (Implements + h)"| Sym["a code Symbol (Sym/~)"]
    Rule -->|"binds (ImplementsRule + h / Anchor / Probe)"| Sym

    Comp -->|"i_defines / i_exports"| Sym
    Sym -.->|"scope_S (partial)"| Comp

    Rule -->|"binds (TestedBy)"| Test["an executable Test"]
    Rule -->|"polarity (Belnap {t,f}²)"| Pol["Belnap Polarity (Open / Unrun / Proven / Refuted / Conflict)"]
    Rule -->|"challenge (human Q&A + rule link)"| Ans["Human Answer (DEFENDED / FIXED / ACCEPTED-RISK / REFUTED)"]
```

---

## 4. Functional Arrows (Single-Valued Aspects)

| Arrow | Signature | English Reading |
|---|---|---|
| `owner_T` | `Tag → Comp` | a domain Tag **is owned by** a Component |
| `owner_R` | `Rule → Comp` | a verifiable Rule **belongs to** a Component |
| `scope_S` | `Sym ⇀ Comp` | a managed Symbol **is scoped to** a Component *(partial: unmanaged symbols have no `Comp`)* |
| `TComp / TTag / TPath / TPkg` | `Comp / Tag / Path / Pkg → Target` | coproduct injections into `Target` |
| `strict_mode` | `Comp → {false, ratchet, true}` | a Component **enforces boundaries under** mode |
| `polarity` | `Rule → {0,1} × {0,1}` | a Rule **evaluates to Belnap pair** `(t, f)` *(plus `Unrun` when any linked test is absent from `proofs.json`)* |

---

## 5. The 9 Core Relations (Normative `D` · Bridge `B` · Observed `I`)

### Normative Intent (`D` — from `.sigil` + `.sigil/ir/*.jsonl`)
1. **`uses ⊆ Comp × Comp`:** Vocabulary dependency derived deterministically from Sigil 0.9.0 `@import` statements *(feeds exclusion & cycles ONLY — never closed-world or `OnlyImporter`, eliminating false positives on vocabulary imports)*.
2. **`depends ⊆ Comp × Target`:** Explicit design-time code dependency (`Depends { subject, target: Comp | Path | Pkg }` and tag-granular `Imports { subject, target: TTag(Tag) }`).
3. **`allows` (+ `ClosedDeps`, `Kernel`, `Acyclic`):**
   - `Allows { subject: Comp, target: Target, declared_in: Comp }`
   - `ClosedDeps { subject: Comp, declared_in: Comp }`
   - `Kernel { comp: Comp, declared_in: Comp }` *(implicitly allowed under every component's `ClosedDeps`)*
   - `Acyclic { over: 𝒫(Comp), declared_in: Comp }` *(allows an app shell like `Slotted` to declare acyclicity over its modules)*
4. **`forbids ⊆ Comp × Target × Comp` (`Forbids { subject, target, declared_in }`):** Direct or transitive dependency ban — supports component `C1` forbidding `C2` from depending on `T`.
5. **`only_importer ⊆ (TTag(Tag) + TComp(Comp)) × 𝒫(Comp) × Comp` (`OnlyImporter { of, allowed, declared_in }`):** Exclusive consumer visibility restriction.
6. **`claims ⊆ Comp × (Exposes(Tag) + Rule)`:** Declared export promises and test-assertable behavioral rules/scenarios.

### Bridge (`B` — from `.sigil/bindings/*.jsonl` + `.sigil/answers/*.jsonl` + `.sigil/ratchet.lock`)
7. **`binds`:**
   - `Implements { comp, tag, sym, h }` & `ImplementsRule { comp, rule, sym, h }` *(carries 8-hex `norm_ast_hash` `h` for 0-LLM rename auto-heal)*
   - `TestedBy { comp, rule, test }` *(explicit executable test linkage)*
   - `Anchor { comp, rule, file, lines, fp }` & `Probe { comp, rule, glob, pattern, expect }` *(non-AST SQL/CLI invariants; `Probe` fails closed on 0 glob matches)*
   - `Waives { comp, sym, group }` & `RatchetBaseline ⊆ Comp × (Sym + Target)` *(one-way shrinkage)*

### Observed Reality (`I` — from Tree-sitter + `sigil test --` + Filesystem; omitted under `--design-only`)
8. **`i_imports ⊆ Comp × Target` & `i_defines, i_exports ⊆ Comp × Sym`:**
   - Runtime imports closed transitively via BFS across managed components and demand-reached unmanaged local files (`i_file_imports`), emitting **both** `TComp(c)` (if managed) **and** matching declared `TPath(prefix)` so `TPath` bans survive unmanaged→managed promotion.
   - `i_exports ⊆ i_defines` (excluding `exclude` plumbing, optionally boundary-filtered under `exports: "boundary"`).
9. **`i_test_outcome : Test ⇀ {Pass, Fail}`:** Fresh test results in `.sigil/cache/proofs.json` matching current `dep_closure_hash` (100% pass required for parameterized tests; absent ⇒ `Unrun`).

---

## 6. The 5 Formal Laws

### Law 1 — Intra-Component Alias Quotient (`Sym/~` Commutes With `scope_S`)
Two symbols merge in the Rust union-find (`alias ~ orig`) **iff** `reexports(alias, orig) ∧ scope_S(alias) = scope_S(orig)`. Cross-component re-exports stay distinct so component `B`'s bindings never silently excuse component `A`'s exports.

### Law 2 — Deontic Exclusion, Closed-World, Visibility & Claim-Conditioned Acyclicity
Let `d_dep⁺` be the transitive closure of `uses ∪ depends|_{TComp}`, and `i_imp⁺` be the transitive runtime closure of `i_imports` across managed components and demand-reached unmanaged files (including dual `TComp`/`TPath` emission):
1. **Exclusion:** `(d_dep⁺(s, b) ∧ forbids(s, TComp(b), _))` or `(i_imp⁺(s, t) ∧ forbids(s, t, _))` ⇒ `ForbiddenDependency` (`Err`).
2. **Closed-World (Code/Explicit Deps Only):** `ClosedDeps(a) ∧ (depends(a, TComp(b)) ∨ i_imports(a, TComp(b))) ∧ ¬Kernel(b) ∧ b ∉ allows(a)` ⇒ `ClosedWorldViolation` (`strict-sev`). *(Vocabulary `@import` `uses` alone never triggers this law.)*
3. **Visibility (Code/Explicit Tag Imports Only):** `OnlyImporter(x, Allowed, _) ∧ (depends(c, x) ∨ i_imports(c, x)) ∧ c ∉ Allowed` ⇒ `VisibilityBreach` (`Err`). *(Vocabulary `@import` `uses` alone never triggers this law.)*
4. **Claim-Conditioned Acyclicity:** For any cycle $C$ (`|C| ≥ 2`) in `d_dep⁺` or `i_imp⁺|_{TComp}` ⇒ `DependencyCycle` (`Err` iff `∃Acyclic(over)` with $C \subseteq \text{over}$ or $C \cap \text{over} \neq \emptyset$ as claimed, else `Warn` — honoring `sigil-reference.md:631-637`).
5. **Referential Integrity:** Every referenced `Comp` and every `Waives` `decisions` group must exist (`DanglingRef`, `Err`).

### Law 3 — Binding, Probe & Ratcheted Export Coverage
For every managed component $c$:
1. **Forward Soundness:** Every `Exposes(tag)` with `Implements(tag, s)` must satisfy `i_exports(c, s)`; every `Rule` bound to `s` (for a tag owned by $c$ or via `ImplementsRule`) must satisfy `i_defines(c, s)`; every `TestedBy(r, t)` must exist on disk (`BrokenBinding`, `Err`). Managed `Exposes(tag)` with no `Implements` binding yet emits pinned `ObligationUnbindable` (`Warn`, never `Err`).
2. **Fail-Closed Anchor & Probe Soundness:** Every `Anchor` fingerprint must match disk, and every `Probe { glob, pattern, expect }` must match ≥1 file AND satisfy `present`/`absent` (`AnchorLost`, `Err`).
3. **Reverse Completeness (Ratcheted):** Every `i_exports(c, s)` must be covered by an active `Claim` owned by $c$, a valid `Waives(c, s, g)`, `exclude`, or a frozen `RatchetBaseline` entry (`UnexplainedExport`: `Err` for new exports under `ratchet` or `strict: true`, `0` noise for frozen baseline; vanished baseline items emit `WaiverObsolete`).

### Law 4 — Belnap 2-Bit Polarity & Human Ownership Challenge
For every behavioral rule $r$ in managed component $c$, let $T(r) = \{t \mid \text{TestedBy}(r, t)\}$:
- **`Unrun` check:** If $T(r) \neq \emptyset$ and $\exists t \in T(r)$ absent from fresh `proofs.json` ⇒ **`LinkedTestUnrun`** (`Warn` / `Err` under `--gate`; never `Proven`).
- **Positive bit `t`:** $t(r) = 1 \iff T(r) \neq \emptyset \;\land\; \forall t \in T(r).\; \text{i\_test\_outcome}(t) = \text{Pass}$.
- **Negative bit `f`:** $f(r) = 1 \iff (\exists t \in T(r).\; \text{i\_test\_outcome}(t) = \text{Fail}) \;\lor\; \text{has\_active\_refuted\_answer}(r)$.
- **Belnap Resolution:** `(1, 1)` ⇒ **`RuleConflict` (`Err`)** · `(0, 1)` ⇒ **`RuleRefuted` (`Err`)** · `(1, 0)` ⇒ **`Proven`** · `(0, 0)` ⇒ **`Open`** *(visible in `check` & `brief`; known limitation: does not detect sham happy-path tests)*.
- **Human Ownership Gate:** Active challenges require a non-`STAMPED`, TTY-origin human answer in `answers/*.jsonl` (`ChallengeOpen`). Non-rethrowing `catch` is `Info` unless inside a symbol bound to an active `Rule` (via `ImplementsRule` or via `Implements` for a tag referenced by an active `Rule`). Component-level fact drops under `--gate` clear only via a non-`STAMPED`, TTY-origin `DEFENDED`/`ACCEPTED-RISK` answer to `erosion:<Comp>` keyed to the component's current sorted relational+rule fact-set `code_fp`.

### Law 5 — Prose-to-IR Coherence, Anti-Hollowing & Fabrication Gate
1. Every compiled facet in `{state, logic, constraints, cases, interface}` must match its content-addressed `sha` in `.sigil/ir/<Comp>.jsonl` (`IrStale`, `Err`); malformed/bare `facts:[]` rows emit `MalformedStateRow` (`Err`). **Formatter Invariance:** `sha` is invariant under `sigil fmt` (rewrapping prose or healing multi-line tags via `crates/sigil-core` preserves `FacetKey` and emits 0 `IrStale`).
2. Zero-fact facets require a closed `unformalized` code (`background_prose | illustrative_case | non_import_ops`); `constraints` naming another declared component cannot be `unformalized`; same-key downgrades (always `Err`, unwaivable) OR component fact-count drops vs `--base` (`Warn` locally; `Err` under `--gate` unless cleared by a TTY `erosion:<Comp>` answer) emit **`FactsHollowed`**.
3. **Fabrication Gate:** Any `Target::Pkg(p)` or `Target::Path(p)` in `ir/` whose literal string `p` does not appear verbatim in that facet's prose or file imports emits **`FabricatedTarget`** (`Err`).

---

## 7. Complete Diagnostic-to-Law Traceability Matrix (18 Core Diagnostics)

| Diagnostic | Default / `--strict` or `--gate` | Violated Law / Trigger | Greenfield? |
|---|---|---|---|
| `ForbiddenDependency` | Err / Err | Law 2.1 (Exclusion) | Yes |
| `ClosedWorldViolation` | Warn / Err | Law 2.2 (Closed-World, non-`Kernel`) | Yes |
| `VisibilityBreach` | Err / Err | Law 2.3 (OnlyImporter) | Yes |
| `DependencyCycle` | Warn / Err *(if `Acyclic`)* | Law 2.4 (Claim-Conditioned Acyclicity) | Yes |
| `DanglingRef` | Err / Err | Law 2.5 (Referential Integrity) | Yes |
| `IrStale` | Err / Err | Law 5.1 (Prose-to-IR Coherence) | Yes |
| `MalformedStateRow` | Err / Err | Law 5.1 (Untrusted JSONL Validation) | Yes |
| `FactsHollowed` | Warn / Err (`--gate`) | Law 5.2 (Key + Fact-Count Anti-Hollowing) | Yes |
| `FabricatedTarget` | Err / Err | Law 5.3 (Literal Prose/Import Target Gate) | Yes |
| `AnchorLost` | Err / Err | Law 3.2 (Fail-Closed Anchor & Probe) | Yes |
| `BrokenBinding` | Err / Err | Law 3.1 (Forward Binding Soundness) | No |
| `ObligationUnbindable` | Warn / Warn | Law 3.1 (Unbound `Exposes` Owner Question) | No |
| `UnexplainedExport` | Warn / Err (`ratchet` new / `strict`) | Law 3.3 (Ratcheted Reverse Completeness) | No |
| `WaiverObsolete` | Warn / Warn | Law 3.3 (One-Way Ratchet Shrinkage) | No |
| `RuleConflict` / `RuleRefuted` | Err / Err | Law 4 (Belnap Polarity) | No |
| `LinkedTestUnrun` | Warn / Err (`--gate`) | Law 4 (All-Linked-Tests Fresh) | No |
| `ChallengeOpen` | Surface / Err (`--gate` seeds) | Law 4 (Human Ownership Gate) | No |
| `ConfigAmbiguousScope` / `PackStale` / `MergeDriverMissing` / `AmbiguousTestMatch` | Operational | Scope tie, TOCTOU, Git driver, runner ambiguity | Varies |
