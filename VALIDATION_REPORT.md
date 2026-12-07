# Sigil v2 Validation Report — DESIGN.md v0.3 / OLOG.md v0.3 vs. real `slotted`

**What this is.** A validation spike (one Cargo package, one `sigil` binary, TS/JS Tree-sitter only, no egglog/LSP/mine/merge-driver)
that implements the v0.3 kernel against the real 7-file `slotted` design and the `slotted-implementation` TypeScript.
`DESIGN.md`, `OLOG.md`, `PROBLEM.md`, `/sigil`, `/egg-mind` were not modified. Fixtures were copied (never edited) into `tests/fixtures/`.

**Verdict in one line:** the *model* holds up (all 6 mandatory scenarios pass, kernel core is 567 LOC), but v0.3 **as written** gives
false positives on the real `slotted` design and has several under-specified or forgeable seams. **GO, conditional on the 8 amendments in §4.**

---

## 1. Results

`cargo test` → **11 tests, 0 failures** (6 mandatory scenarios in `tests/slotted.rs`, 1 extra `--base <git ref>` test, 4 static-semantics tests in `tests/semantics.rs`).
Ran green 3× in parallel and 1× serially (`--test-threads=1`); ~3.3 s wall. The harness drives the **real binary** via `CARGO_BIN_EXE_sigil`.

| # | Test | Result | What was actually observed |
|---|---|---|---|
| 1 | `test_whole_slotted_greenfield` | PASS | 7 files, **198 facets / 170 compiled / 18 `@import`s / 0 diagnostics**, 170 unique keys. Real design compiled through `sync --pack/--apply` is clean. (a) `Rooms→Calendar→Booking` → `ForbiddenDependency` + `DependencyCycle` (**Err** with Slotted's no-cycles claim, **Warn** once the `Acyclic` fact is removed). (b) `Booking→Identity` → `ClosedWorldViolation` (Warn; Err under `--strict`). (c) `Calendar` using Rooms' `transactional entry` → `VisibilityBreach`. (d) `Probe` (`drizzle-kit push`) and `Anchor` (SQL lines `[2,4]`, modified *and* dropped) → `AnchorLost`. |
| 2 | `test_slotted_impl_map_and_ratchet` | PASS | `map`: 2 files, 0 SCCs. `ratchet` froze 3 exports; frozen baseline → **0 noise**; adding `sneakyNewExport` → exactly 1 `UnexplainedExport` **Err**; removing a frozen export → `WaiverObsolete`, `--tighten` pruned it; 2nd freeze refused; `tools.sigilc` survived config upsert. `ObligationUnbindable` for unbound `range change` is **Warn** (never Err). |
| 3 | `test_belnap_polarity_and_subset_run` | PASS | (a) smoke=Pass + race absent → `LinkedTestUnrun`, rule status `Unrun`, **0 Proven** (Err under `--gate`); both Pass → `Proven`; editing the test file's AST → back to `Unrun` (`dep_closure_hash`). (b) Pass + human `REFUTED` → `RuleConflict` Err, tombstone dies when the bound code changes. (c) Fail → `RuleRefuted` Err. |
| 4 | `test_anti_gaming_hollowing_and_answers` | PASS | (a) bare `facts:[]` rejected by `--apply` and by `check` (untrusted row). (b) `unformalized` constraints naming `Booking` rejected on apply; `FactsHollowed` on check (Warn / Err `--strict`); non-enum reason rejected. (c) formalized→`unformalized` vs `--base`: `FactsHollowed` Err under `--gate` (Warn without); `brief` line 1 = `!! SPEC EROSION: Rules/Forbids dropped 1 · facets hollowed 1`. (d) non-TTY `sigil answer` → exit 2 `AgentOriginRejected`, nothing persisted; `<40`-char and identifier-free answers `STAMPED` and **do not clear** `ChallengeOpen` under `--gate`; a code edit reopens the challenge. |
| 5 | `test_tpath_promotion_and_intra_union` | PASS | `CompA→util→CompB`: 3 `ForbiddenDependency` (TComp + two TPath) via the *unmanaged* file, **identical 3 after promoting `util` to a component**; breaking the chain clears them. `export {f} from './impl'` (same comp) is explained by the binding on `impl.ts::f` and satisfies `Exposes` when bound at the alias; `export {g} from '../b/g'` (cross-comp) → `UnexplainedExport` despite CompB binding `g`. |
| 6 | `test_sync_budget_autoheal_and_per_item_toctou` | PASS | Whole-slotted first pack **3,874 est. tokens** (49 handles, 121 remaining; 3 packs total for 170 facets). Renaming `submitBookingRequest`→`submitRequest`: `BrokenBinding` before, `healed 1` after, binding rewritten, **0 LLM calls** (binary has no client). Mid-flight edit of `booking.ts`: `{"committed":["f1".."f5","b3"],"PackStale":["b1"]}` — only the stale handle rejected. |

Ground truth used: the upstream `sigil` binary (`/Users/farhoud/.deno/bin/sigil`). Per-facet inline Tag definitions match upstream on **198/198** facets;
differential runs on 8 mutations (missing goal, duplicate Tag, unknown import, unclosed `*`, cross-line tag, section order, import cycle, unused import)
agree with upstream on error *category and count* (names differ). One real gap: duplicate Tag definition — upstream also cascades
`UNRESOLVED_IMPORTED_TAG` to importers; fixed in the spike.

### Real CLI output

```text
$ sigil map tests/fixtures/slotted-implementation
src/booking.ts
  exports: submitBookingRequest, changePendingRange
  imports: -
  fan-in 0 / fan-out 0
src/rooms.ts
  exports: markRoomArchived
  imports: -
  fan-in 0 / fan-out 0
dependency SCCs: none
```
```text
$ sigil check --design-only            # real slotted, compiled via sync --pack/--apply
summary: 0 error(s), 0 warning(s), 0 info | rules: 0 proven, 0 open, 0 unrun, 0 refuted, 0 conflict      (exit 0, 0.09 s)

$ sigil check --design-only            # + injected Rooms -> Calendar import
Err   DependencyCycle        Availability,Booking,Calendar,Rooms  design cycle Availability -> Rooms -> Calendar -> Availability (acyclic claimed)
Err   ForbiddenDependency    Availability   Availability -> Rooms -> Calendar -> Booking (forbidden by Booking)
Err   ForbiddenDependency    Rooms          Rooms -> Calendar -> Booking (forbidden by Booking+Rooms)

$ sigil check --design-only --literal-uses     # OLOG Law 2.2/2.3 read literally, on the UNMODIFIED real design
Err   VisibilityBreach       Availability   Availability imports `transactional entry` of Rooms; only ["Booking"] may (declared in Rooms+Slotted)
Err   VisibilityBreach       Slotted        Slotted imports `transactional entry` of Rooms; only ["Booking"] may (declared in Rooms+Slotted)
Warn  ClosedWorldViolation   Availability   Availability -> Identity is outside its allowed set
Warn  ClosedWorldViolation   Booking        Booking -> Identity is outside its allowed set
```
```text
$ sigil check                          # slotted-implementation after ratchet + sync (Warn only; lint = upstream's own 5 errors)
Err SIGIL_LINE_TOO_LONG slotted.sigil:10 ... (×3)    Err SIGIL_SECTION_ORDER slotted.sigil:1 ... (×2)
Warn ObligationUnbindable Booking Exposes `range change` has no code representation bound yet (owner question)

$ sigil brief --component Booking      # slotted-implementation + a swallowed catch
## Blast-radius hotspots (reverse import closure; no call graph in the spike)
- src/booking.ts: 0 dependent file(s), 4 def(s)
## Ownership challenges (<=3)
- OPEN seed:catch-swallow:src/booking.ts::risky (src/booking.ts:21): a catch never rethrows. Why is swallowing safe? `sigil answer`
## Verification (raw counts)
errors 11 · warnings 0 · info 1 · rules proven 0 / open 0 / unrun 0 / refuted 0 / conflict 0 · ratchet entries 3 · waives 0 · compiled facets 5 (0 unformalized)

$ sigil brief --base <prev> --component Booking     # after a lazy agent hollowed a Rule facet
!! SPEC EROSION: Rules/Forbids dropped 1 · facets hollowed 1
...
(8 of 21 decisions facets selected)
```
```text
$ sigil sync --pack                    # whole slotted, nothing compiled
sigil sync pack b3f9774c | handles 49 | healed 0 | remaining 121 (re-run --pack after --apply)     # 3,874 est. tokens
$ sigil sync --apply f.json            # stale handle only
{"committed":["f1","f2","f3","f4","f5","b3"],"PackStale":["b1"],"rejected":[],"retry":["b1"]}
```

### LOC (non-blank, `rustfmt` max_width 160)

| Module | LOC | | Module | LOC |
|---|---|---|---|---|
| `design.rs` (parser, semantics, keys) | 544 | | `sync.rs` (pack/apply/heal) | 275 |
| `kernel.rs` (total) | 766 | | `ts.rs` (extractor) | 269 |
| ↳ relations + laws core (`check`, `symbols`, closures, union-find) | **567** | | `store.rs` (schemas, IO, hollow gate) | 246 |
| ↳ World loader, Report, seeds, anchors, base_ir | 199 | | `brief.rs` (brief + answer) | 186 |
| `main.rs` (CLI) | 136 | | `config.rs` | 128 |
| `map.rs` (map + ratchet) | 122 | | `lib.rs` | 44 |
| **`src/` total** | **2,716** | | **tests (3 files)** | **873** |

`src/` is ~9% over the 2,500 budget; the kernel core lands inside OLOG's 400–600 estimate (DESIGN §5's "~900 LOC" is for the full v0.1 incl. Rust/Python, so not contradicted).

---

## 2. Spec gaps, friction and simplifications

Severity: **B** = blocks a claim in v0.3 as written · **A** = needs a spec amendment · **S** = spike simplification / untested.

### Semantics that break on the real `slotted`

1. **B — `uses` (vocabulary `@import`) ≠ code dependency (Laws 2.2, 2.3).** Read literally, the *unmodified, valid* slotted design fails its own constraints with
   2 `VisibilityBreach` + 2 `ClosedWorldViolation` false positives (output above): `Availability` and `Slotted` import the Tag `transactional entry` and `Identity` for vocabulary,
   while Slotted says only Booking may *import* the entry and Booking is "on Availability and Rooms" only. OLOG §5.1 even says `uses` is kept separate from `Depends`, then Law 2.2/2.3 use it anyway.
   *Spike:* closed-world/visibility run on `Depends` facts + observed imports; `uses` only feeds exclusion (2.1) and cycles (2.4). Tag-granular imports needed a stand-in
   (`tag_depends`: a `Depends{A→X}` fact whose facet references an X-owned Tag). **Needs a first-class design-side concept** (`Imports{comp, tag}` or `Depends.tag`).
2. **B — Tag identity cannot express "the transactional entry of Rooms *or of Availability*".** Availability imports Rooms' `transactional entry`, so (Sigil: local/import
   name collision is an error) it can never own a same-spelled Tag; the real prose uses one phrase for two things. The `OnlyImporter` for Availability's entry therefore names a Tag that does not exist and can never fire. Needs component-qualified Tag references or a rename in the design.
3. **A — `Acyclic(Comp)` cannot carry Slotted's "with no cycles".** The claim is made by the app component *about* five modules; "Err iff claimed on a participant" is never true for the claimer. Spike: `Acyclic{over:[…]}`.
4. **A — `Allows ⊆ Comp × Target` has no subject/declarer; `OnlyImporter` needs `Tag` in the target position.** Slotted declares allowances *for other components* (5 `Allows` per module + one for the kernel — there is no "kernel/anyone may use" notion, so `SharedKernel` is repeated per module). Spike: `Allows{subject,target,declared_in}`, `Prot = Tag{comp,tag} | Comp`.
5. **A — Component-name uniqueness:** DESIGN/OLOG say *case-insensitive*; upstream `sigil-reference.md` says *case-sensitive*. Spike follows upstream.
6. **A — `sha8` is used for both an 8-hex key suffix and a 16-hex `sha` in DESIGN §4.1.** Spike: key = first 8 hex, `sha` = 16 hex. Two identical paragraphs in one contract+group would share a key (not exercised; slotted has none).

### Schema amendments forced by real code

7. **A — Bindings need the symbol's `norm_ast_hash` (`h`)** or auto-heal is impossible; `Implements` on a re-exported alias requires following re-exports. Heal is only unique-hash same-component; a renamed function that *calls itself* (name inside body) would not hash-match (masked only at the definition name).
8. **A — Answers need a `rule` link and a defined `code_fp` for rules.** DESIGN §4.3 only keys answers to `seed:…` challenges, but the Belnap `f` bit needs `REFUTED(rule)`. Spike: `rule` field, `code_fp` = hash of the rule's `ImplementsRule`-bound defs — **a rule with no code binding has a constant fp, so its tombstone never expires.**
9. **A — `ObligationUnbindable` trigger undefined.** Spike: managed comp, `Exposes(tag)` with no `Implements` binding (this is how I read "missing `RangeChange`").
10. **A — `exports:"boundary"` has no definition of "component entrypoint".** Spike heuristic (`index.*` or imported by an out-of-component file). **Untested.**

### Anti-gaming limits (the part most likely to be oversold)

11. **B — Provenance is unauthenticated everywhere.** An agent with a shell can write `proofs.json` (the `dep_closure_hash` is computable), an `answers/*.jsonl` row (`"by":"tty:alice"`), or an IR row. The TTY gate protects only the CLI entrypoint (`record_answer` takes `Origin::Tty` only from `main` after `is_terminal()`). "Proven comes only from fresh executable tests" holds only if `.sigil/cache` and `answers/` are out of the agent's write reach (the spec calls the cache "disposable" while treating it as the sole source of green). IR "untrusted-row" validation checks *structure*, not that facts faithfully represent prose.
12. **B — `FactsHollowed` vs `--base` is blind to prose edits.** Rows are content-addressed; reword a facet and hollow its facts and the key no longer matches base. Only same-key downgrades are caught. (The Red Box's fact-diff — Rules/Forbids dropped — partly covers this; `Allows`/`Claim`/`Exposes` loss and `Rule` *content* edits are not.)
13. **B — The name-mention gate is satisfied by a trivial `Rule`.** `unformalized` is rejected on constraints naming a component, but any `Rule{summary:"x"}` passes — laundering (my harness has this fallback; golden needed 0 uses, but nothing stops it). Kernel cannot judge Rule content; only a test binding makes it `Proven`.
14. **A — `Probe expect:"absent"` is vacuously true when the glob matches no file** (rename `package.json` ⇒ guard silently off). Anchors fail closed; probes don't.
15. **S — Only one deterministic seed implemented** (non-rethrowing `catch`); "removed anchored call" not implemented. A catch that maps an error and returns (the DESIGN's own example) is flagged — by design but noisy.

### Coverage reality check

16. **A — Only 16 of 170 compiled facets (9%) carry machine-checkable facts** in the best-effort golden compile; 154 are `unformalized`. The 9 relations verify *architecture* (≈ constraints/interface about components); the other ~90% of slotted (logic, cases, state) can only become `Rule`s that stay `Open` until a test is bound. The "design verification" framing should be "architecture + test-linkage verification".
17. **A — "Deterministic pre-compile" can only produce candidates.** Extracting `Forbids`/`OnlyImporter` mechanically from prose is exactly the English-regex classification DESIGN §1 forbids, so compile is 100% agent work; the spike's pre-compile is Tag lists + identifier-subset name matching (`auto:name`). **No LLM was used: facts come from a hand-written golden table, so this spike says nothing about LLM compile accuracy or cost.**
18. **A — "Single-shot `<4K` pack" holds only for deltas.** Greenfield slotted needs 3 packs (≈ 11K tokens). Token count is `chars/4`, not a tokenizer. A per-handle snapshot of a *bind* item is the whole candidate-file hash, so any edit to that file stales it (over-conservative; per-symbol hashes would narrow it). Also: no lock file — concurrent `--apply` is a read-modify-write race (untested).
19. **A — The "~12 diagnostics" claim does not match the specs' own text.** DESIGN/OLOG name ≥19 codes (14 in the table plus `ObligationUnbindable`, `WaiverObsolete`, `ConfigAmbiguousScope`, `PackStale`, `MergeDriverMissing`, `AmbiguousTestMatch`). The spike emits 18 (+ upstream `SIGIL_*` lint passthrough), and `IrStale` is reused for malformed/bare rows because no code exists for "malformed row".

### Fixture / task-premise discrepancy

20. **`slotted-implementation/slotted.sigil` does not parse with 0 errors under upstream 0.9.0.** Upstream `sigil check` reports 5 errors (`SIGIL_SECTION_ORDER` ×2 — `goal,interface,constraints` and `goal,interface,state` — and `SIGIL_LINE_TOO_LONG` ×3). The spike's parser reproduces **exactly those 5** and test 2 asserts them; "0 false positives" is asserted on the *code/kernel* diagnostics. Anyone using this fixture as a clean-parse oracle will get a red build.

### Spike simplifications (explicitly not done / weak)

- TS only; no `tsconfig` paths, dynamic `import()`, `require`, `export =`, class members (`Class.method` SymIds), or `sigil test --` wrapper (tests write `proofs.json` directly with the library's `dep_closure_hash`).
- `brief`: Diff Mode takes `--base <dir>` (and `check --base` also takes a git ref — tested); `--git-diff <range>`, `--blast` call graph, and `unextracted file types touched` are not implemented. Blast radius is a reverse *file-import* closure, and is 0 on the impl fixture (no importers).
- Tag-linked `decisions` selection is correct but broad: 8 of 21 decisions for `--component Booking`, because Booking facets reference many imported Tags.
- Link masking is a regex over complete inline links (none exist in the fixtures); word characters approximate Unicode L/M/N/Pc with `is_alphanumeric()||'_'`.
- "0 false positives" in test 2 rests on **3 exports in 2 files** — a smoke test, not a brownfield benchmark. No performance data beyond: check on slotted 0.09 s, map on impl 5 ms (debug+opt2).

---

## 3. What held up (keep)

- **Content-addressed, reflow-immune keys** work on all 170 real facets (unique, stable under reflow, immune to goal/decisions edits — unit-tested).
- **Exact Sigil 0.9.0 compatibility is achievable in ~540 LOC**, including interface-evidence, unused-import, cycle-allowed, groups, fences; matches upstream on 198/198 facets.
- **Dual `TComp`/`TPath` emission** does make bans survive unmanaged→managed promotion; **intra-component-only union-find** is the right boundary (cross-comp re-export stays distinct).
- **`all-linked-tests-fresh-Pass` + 2-bit polarity** behaves as designed, including tombstone expiry on code change and AST-based freshness.
- **Per-item atomic apply with snapshot handles** localizes failure correctly (`PackStale` for one handle, others commit).
- **Ratchet** produces zero Day-1 noise and a one-way baseline (growth refused, `--tighten` shrinks).

## 4. Go / No-Go

**GO to Milestones 1–4 — conditional.** The architecture (plain-Rust kernel, content-addressed IR, Belnap-over-tests, ratchet, handle-based sync) is validated on real inputs and is small.
Do **not** start M1 from DESIGN/OLOG v0.3 verbatim. Amend first (≈1 day of spec work, all discovered above):

1. Separate vocabulary `uses` from code `Depends`; add a tag-granular import fact; rewrite Laws 2.2/2.3 accordingly (gap 1).
2. Resolve Tag identity for same-spelled cross-component concepts (gap 2).
3. `Acyclic{over}`, `Allows{subject,declared_in}`, `Prot`, kernel/shared-vocabulary exemption (gaps 3–4).
4. Schema: binding `h`, answer `rule` + rule `code_fp` semantics, key/sha width, case rule (gaps 5–8).
5. Decide the trust model for `proofs.json`/`answers/` (signing, or write-only via `sigil` with agent sandboxing) and say so plainly (gap 11).
6. Hollowing: detect by fact-set diff, not only key match; decide whether trivial `Rule` laundering is accepted (gaps 12–13).
7. Fail-closed `Probe`; define `ObligationUnbindable` and `boundary` (gaps 9, 10, 14).
8. Reframe the claim: architecture + test-linkage verification (≈9% of facets formalize), and fix or replace the `slotted-implementation` fixture (gaps 16, 20).

**Before M2 (Rust/Python extractors)** run a second spike with a *real LLM* compile of slotted (accuracy, tokens, laundering rate) and a real brownfield TS repo (≥50 files) — this spike cannot speak to either.

## 5. Reproduce

```bash
export PATH=$HOME/.cargo/bin:$PATH
cargo test                                   # 11 tests
cargo test --test slotted -- --nocapture     # prints the CLI output quoted above
SIGIL_KEEP=/tmp/slotted-compiled cargo test --test slotted test_whole    # keep the compiled slotted workspace
./target/debug/sigil check --root /tmp/slotted-compiled --design-only [--literal-uses]
```
