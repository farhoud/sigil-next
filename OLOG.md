# Sigil v2 Formal Olog (Ontology Log)

**Status:** Validated Architecture v0.6 (1-to-1 with [DESIGN.md](./DESIGN.md) & [PROBLEM.md](./PROBLEM.md))  
**Grounded in:** [PROBLEM.md](./PROBLEM.md) · [DESIGN.md](./DESIGN.md)  
**Notation:** Spivak-style Ontology Log realized directly in a plain deterministic Rust kernel (6 objects, 9 relations, Belnap 2-bit polarity, 20 v0.1 diagnostics since Phase 3A removed `catch_swallow`/`ChallengeOpen` — zero `egglog` in v0.1)

---

## 1. Purpose

This Olog defines the exact, empirically validated mathematical model of Sigil v2 v0.6. Every object is a Rust domain type, every arrow/span is a stored or observed relation in `sigil-engine`, and every axiom maps directly to a concrete diagnostic:

- **Honest Scope (4 Pillars):** Verifies **architecture, boundaries, test linkage, and human-approved contract stability** so humans keep a compact readable model of big code and agents cannot drift or go out of scope (empirical testing on real 7-file `slotted` showed ~9% of facets formalize into relational architecture facts; the rest are domain behavior verified via linked executable tests and human review).
- **Vocabulary vs Code Dependency Split:** Sigil 0.9.0 `@import` (`uses`) is strictly separated from explicit code dependency (`Depends` / `Imports { subject, tag }`), eliminating false positives on valid multi-component designs.
- **Dialect, Not Compatibility Claim:** The authored language is Sigil 0.9.0 grammar with v2 tag-resolution and formatting semantics (multi-line tags, final-token plural/possessive inflection, case-insensitive matching with ALL-CAPS acronyms exact, widened `*Tag*` delimiters, and a workspace-wide component-name guard). A file valid under 0.9 can gain references or gain errors (duplicate-by-case definitions, widened-delimiter collisions); no mode reproduces upstream 0.9.0 tag semantics.
- **Explicit Non-Committing Boundary:** `goal` and `decisions` prose paragraphs sit outside compilation (`IrStale` never fires on them); `decisions` Concept Tag groups enter only to validate `Waives` and select tag-linked rationale in `sigil brief`.
- **Executable Proof + Human Contract Sign-Off:** Behavioral verification uses a **Belnap 2-bit polarity** (`Proven` exclusively from fresh executable tests; durable `Refuted` tombstones from failing tests or human overrides) — never fake green LLM `Inferred` badges and never AST quizzes on routine code.

---

## 2. Objects (Types)

| Object | Rust Type | Singular Noun Phrase (Spivak Type) | Notes |
|---|---|---|---|
| **Comp** | `CompId` | *a declared Sigil component* | Case-sensitive in `.sigil` per `sigil-reference.md` |
| **Tag** | `TagId = (CompId, String)` | *a domain concept defined with `*...*` or `Group { ... }`* | Always owned by one `Comp`; whitespace-normalized canonical spelling, case-insensitively unique per `Comp`, resolved via `crates/sigil-core` paragraph tokenizer |
| **Rule** | `RuleId = (CompId, String)` | *a verifiable behavioral rule, constraint, or scenario* | Emitted for test-assertable constraints; stable ID preserved across edits |
| **Sym** | `SymId` | *a qualified code symbol (`rel/path::<qualified_name>`, with the language's own scope separator)* | Quotiented by intra-component re-exports (`Sym/~`) via union-find |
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
    Rule -->|"sign-off / override (TTY)"| Ans["Human Sign-Off (erosion:<Comp> approval / REFUTED override)"]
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
2. **`depends ⊆ Comp × Target`:** Explicit design-time code dependency (`Depends { subject, target: Comp | Path | Pkg }` and tag-granular `Imports { subject, target: TTag(Tag) }`). An `Imports` fact also contributes a component edge (`subject` to the tag's owner) to the design graph and counts as a declared dependency for closed-world, because importing a Tag's symbol is a code dependency on its owner. `Target::Tag` is legal only in `Imports`, and `Imports` takes only a Tag target.
3. **`allows` (+ `ClosedDeps`, `Kernel`, `Acyclic`):**
   - `Allows { subject: Comp, target: Target, declared_in: Comp }`
   - `ClosedDeps { subject: Comp, declared_in: Comp }`
   - `Kernel { comp: Comp, declared_in: Comp }` *(exempt as a closed-world target under every component's `ClosedDeps`, design and runtime, and counted as declared in the ratchet's "new undeclared runtime import" check)*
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
9. **`i_test_outcome : Test ⇀ {Pass, Fail}`:** Fresh test results in `.sigil/cache/proofs.json` matching current `dep_closure_hash` (100% pass required for parameterized tests; absent ⇒ `Unrun`; an id in the `ambiguous` section has no outcome). The hash covers the test file, its import closure and its support files (Rust `mod` children, pytest `conftest.py`).

---

## 6. The 5 Formal Laws

### Law 1 — Intra-Component Alias Quotient (`Sym/~` Commutes With `scope_S`)
Two symbols merge in the Rust union-find (`alias ~ orig`) **iff** `reexports(alias, orig) ∧ scope_S(alias) = scope_S(orig)`. Cross-component re-exports stay distinct so component `B`'s bindings never silently excuse component `A`'s exports.

### Law 2 — Deontic Exclusion, Closed-World, Visibility & Claim-Conditioned Acyclicity
Let `d_dep⁺` be the transitive closure of `uses ∪ depends|_{TComp}` (including the component edge that each `Imports` fact adds), and `i_imp⁺` be the transitive runtime closure of `i_imports` across managed components and demand-reached unmanaged files (including dual `TComp`/`TPath` emission):
1. **Exclusion:** `(d_dep⁺(s, b) ∧ forbids(s, TComp(b), _))` or `(i_imp⁺(s, t) ∧ forbids(s, t, _))` ⇒ `ForbiddenDependency` (`Err`).
2. **Closed-World (Code/Explicit Deps Only):** `ClosedDeps(a) ∧ (depends(a, TComp(b)) ∨ i_imports(a, TComp(b))) ∧ ¬Kernel(b) ∧ b ∉ allows(a)` ⇒ `ClosedWorldViolation` (`strict-sev`). *(Vocabulary `@import` `uses` alone never triggers this law.)*
3. **Visibility (Code/Explicit Tag Imports Only):** `OnlyImporter(x, Allowed, _) ∧ (depends(c, x) ∨ i_imports(c, x)) ∧ c ∉ Allowed` ⇒ `VisibilityBreach` (`Err`). *(Vocabulary `@import` `uses` alone never triggers this law.)* The observed side is enforced for a component `x` and for a Tag bound by `Implements`: the runtime walk yields import edges, and the bounded walk (which stops at other managed components) attributes an edge to a direct importer or one reached through unmanaged files, so a caller of an allowed importer is not flagged. For a Tag, an edge into a file of its owner breaches when an imported name resolves, through the intra-component union-find, to a symbol bound to that Tag (`*` or star edges breach when any export of the file is in the bound class). A Tag without an `Implements` binding cannot be enforced in code (only `ObligationUnbindable`).
4. **Claim-Conditioned Acyclicity:** For any cycle $C$ (`|C| ≥ 2`) in `d_dep⁺` or `i_imp⁺|_{TComp}` ⇒ `DependencyCycle` (`Err` iff `∃Acyclic(over)` with $C \subseteq \text{over}$ or $C \cap \text{over} \neq \emptyset$ as claimed, else `Warn` — honoring `sigil-reference.md:631-637`).
5. **Referential Integrity:** Every referenced `Comp` and every `Waives` `decisions` group must exist (`DanglingRef`, `Err`).

### Law 3 — Binding, Probe & Ratcheted Export Coverage
For every managed component $c$:
1. **Forward Soundness:** Every `Exposes(tag)` with `Implements(tag, s)` must satisfy `i_exports(c, s)`; every `Rule` bound to `s` (for a tag owned by $c$ or via `ImplementsRule`) must satisfy `i_defines(c, s)`; every `TestedBy(r, t)` must exist on disk (`BrokenBinding`, `Err`). A test id is `file::<describe > ... > it>` (Rust: the file-relative qualified path, `file::tests::name`; `it.each`/`describe.each` are indexed under their template titles) and must equal a title path in the test index built from the parsed test file (exact match; a bare leaf of a nested test, or a title only in a comment or string, is `BrokenBinding`). Managed `Exposes(tag)` with no `Implements` binding yet emits pinned `ObligationUnbindable` (`Warn`, never `Err`).
2. **Fail-Closed Anchor & Probe Soundness:** Every `Anchor` fingerprint must match disk, and every `Probe { glob, pattern, expect }` must match ≥1 file (an invalid glob matches none) AND satisfy `present`/`absent` (`AnchorLost`, `Err`).
3. **Reverse Completeness (Ratcheted):** Every `i_exports(c, s)` must be covered by an active `Claim` owned by $c$, a valid `Waives(c, s, g)`, `exclude`, or a frozen `RatchetBaseline` entry (`UnexplainedExport`: `Err` for new exports under `ratchet` or `strict: true`, `0` noise for frozen baseline; vanished baseline items emit `WaiverObsolete`).

### Law 4 — Belnap 2-Bit Polarity & Human Contract Sign-Off
For every behavioral rule $r$ in managed component $c$, let $T(r) = \{t \mid \text{TestedBy}(r, t)\}$:
- **`Unrun` check:** If $T(r) \neq \emptyset$ and $\exists t \in T(r)$ absent from fresh `proofs.json` ⇒ **`LinkedTestUnrun`** (`Warn` / `Err` under `--gate`; never `Proven`).
- **Positive bit `t`:** $t(r) = 1 \iff T(r) \neq \emptyset \;\land\; \forall t \in T(r).\; \text{i\_test\_outcome}(t) = \text{Pass}$.
- **Negative bit `f`:** $f(r) = 1 \iff (\exists t \in T(r).\; \text{i\_test\_outcome}(t) = \text{Fail}) \;\lor\; \text{has\_active\_refuted\_answer}(r)$.
- **Belnap Resolution:** `(1, 1)` ⇒ **`RuleConflict` (`Err`)** · `(0, 1)` ⇒ **`RuleRefuted` (`Err`)** · `(1, 0)` ⇒ **`Proven`** · `(0, 0)` ⇒ **`Open`** *(visible in `check` & `brief`; known limitation: does not detect sham happy-path tests)*.
- **Human Contract Sign-Off Gate:** `answers/*.jsonl` is strictly for human contract overrides: (1) signing off a component-level weakening vs `--base` (`erosion:<Comp>`: `Warn` locally, `Err` under `--gate`, clearing only via a non-`STAMPED`, TTY-origin `DEFENDED`/`ACCEPTED-RISK` answer keyed to a `code_fp` over the component's current sorted relational+rule facts, its config entry and its `Waives`, where `STAMPED` means under 40 chars or citing none of the affected identifiers: a dropped rule ID, tag or target, a widened target or allowed component, a weakened config key, or a waived symbol), and (2) filing a human `REFUTED` tombstone on a rule whose passing test is wrong. The weakening set of a component is the union of facts dropped, `Allows`/`OnlyImporter`/`Kernel` widened, config loosened (`strict`, `exports`, `exclude`, `scope`, scope reassigned by another component's glob, `entry`, component removed) and a new `Waives`. Three weakenings are unwaivable under `--gate` and clear only when `--base` moves past them: a component deleted or renamed out of the design (`<Comp>:removed`), growth of an existing component's `ratchet.lock` entry (`<Comp>:ratchet`), and a narrowed global `files.exclude`/`files.include` (`config:files`). *(`catch_swallow` / `ChallengeOpen` were removed in Phase 3A; no AST quiz on routine code remains.)*
- **Visible Counts:** every rule, including one with no bound test (`Open`), is counted; `check` and `check --design-only` print `rules: N proven / N open / N unrun / N refuted / N conflict` (and `--json` adds `rule_counts`), and `brief` repeats the counts in its verification summary.

### Law 5 — Prose-to-IR Coherence, Anti-Hollowing & Fabrication Gate
1. Every compiled facet in `{state, logic, constraints, cases, interface}` must match its content-addressed `sha` in `.sigil/ir/<Comp>.jsonl` (`IrStale`, `Err`); malformed/bare `facts:[]` rows, and schema-corrupt rows in any of `ir`, `bindings` and `answers`, emit `MalformedStateRow` (`Err`); a parsed row whose `sha` mismatches its facet stays `IrStale`. **Formatter Invariance:** `sha` is invariant under `sigil fmt` (rewrapping prose or healing multi-line tags via `crates/sigil-core` preserves `FacetKey` and emits 0 `IrStale`).
2. Zero-fact facets require a closed `unformalized` code (`background_prose | illustrative_case | non_import_ops`); `constraints` naming another declared component cannot be `unformalized`; same-key downgrades (key unchanged, facts non-empty to empty: `Err` in every mode, unwaivable) OR a component weakening vs `--base` (facts dropped, reworded or deleted; `Allows`/`OnlyImporter`/`Kernel` widened; config loosened or files reassigned out via another component's glob; a new `Waives`: `Warn` locally; `Err` under `--gate` unless cleared by a TTY `erosion:<Comp>` answer), a component deleted or renamed from the design, a grown `ratchet.lock` entry or a narrowed global file selection (the last three cleared by no answer) emit **`FactsHollowed`**. All three read one base snapshot, whether `--base` is a directory or a git ref. A component that already has an `IrStale`, `MalformedStateRow` or same-key finding raises no erosion finding on top.
3. **Fabrication Gate:** Any `Target::Pkg(p)` or `Target::Path(p)` in `ir/` whose literal string `p` does not appear verbatim in that facet's own evidence (canonical prose, fenced payload body, file `@import` lines; never a sibling facet) emits **`FabricatedTarget`** (`Err`). The match is whole-token and case-sensitive, trims leading and trailing `*` from a candidate token (so `*drizzle-orm*` matches), and for `Path` ignores a leading `./` and a trailing `/`, `/*` or `/**` on both sides.

---

## 7. Complete Diagnostic-to-Law Traceability Matrix

*The complete v0.1 gate is **20 diagnostics** (17 core + 3 operational: `ConfigAmbiguousScope`, `PackStale`, `AmbiguousTestMatch`); Phase 3A removed `catch_swallow`/`ChallengeOpen`, and `MergeDriverMissing` is deferred post-v0.1.*

| Diagnostic | Default / `--strict` or `--gate` | Violated Law / Trigger | Greenfield? |
|---|---|---|---|
| `ForbiddenDependency` | Err / Err | Law 2.1 (Exclusion) | Yes |
| `ClosedWorldViolation` | Warn / Err | Law 2.2 (Closed-World, non-`Kernel`) | Yes |
| `VisibilityBreach` | Err / Err | Law 2.3 (OnlyImporter) | Yes |
| `DependencyCycle` | Warn / Err *(if `Acyclic`)* | Law 2.4 (Claim-Conditioned Acyclicity) | Yes |
| `DanglingRef` | Err / Err | Law 2.5 (Referential Integrity) | Yes |
| `IrStale` | Err / Err | Law 5.1 (Prose-to-IR Coherence) | Yes |
| `MalformedStateRow` | Err / Err | Law 5.1 (Untrusted JSONL Validation) | Yes |
| `FactsHollowed` | Warn / Err (`--gate`) | Law 5.2 (Key Anti-Hollowing; component weakening/scope theft vs `--base`, removed/renamed components, `ratchet.lock` growth, narrowed global files) | Yes |
| `FabricatedTarget` | Err / Err | Law 5.3 (Literal Prose/Import Target Gate) | Yes |
| `AnchorLost` | Err / Err | Law 3.2 (Fail-Closed Anchor & Probe) | Yes |
| `BrokenBinding` | Err / Err | Law 3.1 (Forward Binding Soundness) | No |
| `ObligationUnbindable` | Warn / Warn | Law 3.1 (Unbound `Exposes` Owner Question) | No |
| `UnexplainedExport` | Warn / Err (`ratchet` new / `strict`) | Law 3.3 (Ratcheted Reverse Completeness) | No |
| `WaiverObsolete` | Warn / Warn | Law 3.3 (One-Way Ratchet Shrinkage) | No |
| `RuleConflict` / `RuleRefuted` | Err / Err | Law 4 (Belnap Polarity) | No |
| `LinkedTestUnrun` | Warn / Err (`--gate`) | Law 4 (All-Linked-Tests Fresh) | No |
| `ConfigAmbiguousScope` / `PackStale` / `AmbiguousTestMatch` | Operational | Scope tie, TOCTOU, runner ambiguity (all 3 gated; `MergeDriverMissing` deferred post-v0.1) | Varies |
