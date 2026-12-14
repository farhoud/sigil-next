---
title: Sigil Python Extractor, AST Cache and Brownfield Stress Test (Phase 2B) - Plan
type: feat
date: 2026-12-08
topic: sigil-python-cache-stress
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Sigil Python Extractor, AST Cache and Brownfield Stress Test (Phase 2B) - Plan

## Goal Capsule

- **Objective:** Sigil analyzes TypeScript, Rust and Python code with one engine, and on a real repository a repeat run re-reads only the files that changed while a freshly frozen ratchet baseline stays quiet.
- **Product authority:** The architect's decisions in this brainstorm, recorded under Key Decisions. `DESIGN.md` v0.5, `OLOG.md` v0.5, the Phase 1 plans and the 2A plan (`docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md`) are the baseline wherever this plan does not say otherwise.
- **Active scope:** Sub-plan 2B only: the Python extractor and resolver, the `ast.json` cache, and the brownfield stress test. `sigil test --` (2C) is not active scope.
- **Means:** Python as the third implementer of 2A's per-file extractor and workspace resolver boundary, and a cache that stores only the per-file stage (2A KD1; KTD1, KTD6).
- **Stop conditions:** Stop and ask the architect if a cache hit and a cold parse ever differ in a `check` result, or if the Python work needs a change to a 2A requirement.
- **Execution profile:** Code. Each unit starts from a failing test. The `ce-work` executor finishes it, and nothing is written under `../sigil`.
- **Open blockers:** None. 2A must land first, and U1 re-checks every 2A name this plan relies on against the code before anything builds on it.

---

## Product Contract

**Product Contract preservation:** changed: R11 and R15 were clarified by the architect's Round 1 answers (KD11, KD12); R19 and R20 and AE10 and AE11 were added for decisions the architect confirmed (KD8–KD10); one line was added to "Outside this plan". All other R, AE and KD IDs and meanings are unchanged.

### Summary

Add Python as the third language on 2A's extractor and resolver boundary, add a per-file syntax cache (`.sigil/cache/ast.json`) so repeat runs skip unchanged files, and prove both on real code. A stress test on `sigil-v2` itself and on a pinned external TypeScript repo checks that nothing crashes, that `ratchet` leaves zero new findings on code it just froze, and that the cache re-parses exactly the files that changed.

### Problem Frame

After 2A the engine understands TypeScript and Rust, but two gaps remain. Python repositories get no analysis, and `is_code` accepts no `.py` file. Every command also re-parses every source file on every run, because `load_code` has no memory (`src/ts.rs`, `src/kernel.rs:48`, `src/map.rs:27`). That cost is small on a fixture and grows with the repository, and it lands on `check` in CI and in pre-commit hooks, the commands run most often.

`PROGRESS.md` states the brownfield gate as "a real ≥50-file TS or Rust repo … verify speed, zero noise on frozen baseline, and 0 crashes". It names neither a repo nor a number, and a wall-clock number at that size cannot tell a working cache from none: a 50-file tree-sitter parse takes milliseconds either way.

A Python repository also brings a walk problem the other two languages do not: a checked-out virtualenv holds thousands of third-party `.py` files, and `config::walk` skips only `.git`, `node_modules`, `target`, `.deno`, `build`, `coverage` and `.sigil`.

<!-- ce-section: work-relationships -->
### How This Work Fits Together

This plan covers Sub-plan 2B. The breakdown below is the current understanding, not a committed roadmap.

- **2A Extraction layer, TypeScript completion, Rust.**
  - 2B depends on 2A for the per-file extractor and resolver boundary, the `SymId` grammar, the `unresolved-local` signal and the `FileFacts` shape. The 2A plan is `docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md`.
- **2B Python, `ast.json` cache, brownfield stress test (this plan).**
- **2C `sigil test -- <cmd>`.**
  - Depends on 2B for `pytest` ids and for a stable cache directory shared with `proofs.json`.
  - Still to decide: how runner output maps to the dual-key `TestId`.
- **Phase 3 and Phase 4.**
  - Can proceed independently of 2B. `sigil init` (Phase 3) can later own `.sigil/` scaffolding, including the cache ignore file that 2B writes on first refresh.

### Key Decisions

- **KD1. Python exports are convention plus a literal `__all__` override.** Governs R2, R3. (session-settled: user-directed — chosen over `__all__`-only and over underscore-only: ordinary modules without `__all__` still get checked, and an author's `__all__` still wins.)
- **KD2. Python symbol and test ids follow the 2A grammar, with `@pytest.mark.parametrize` as one id flagged parameterized.** Governs R5, R6. (session-settled: user-approved — proposed as defaults alongside the export question; the architect confirmed them and added `async` tests.)
- **KD3. Every code-reading command uses and refreshes the cache without a workspace lock, and a cache problem never fails a command.** Governs R10, R11. (session-settled: user-directed — chosen over refresh by writers only and over an opt-in flag: `check` and `map` are the commands run in CI and hooks, and a cache they cannot warm is a cache nobody uses.)
- **KD4. Cache refresh happens only where `.sigil/` already exists, and every cache failure is silent.** Governs R11, R12. (session-settled: user-directed — chosen over creating `.sigil/` on first run and over a one-line stderr note: a day-1 `sigil map` must leave no new directory behind, and CI, hooks and JSON callers must stay clean.)
- **KD5. The stress test runs on `sigil-v2` itself (always) and on a pinned external TypeScript repo (opt-in), asserting parse counts rather than wall-clock time.** Governs R14, R15. (session-settled: user-directed — chosen over external repos only and over `sigil-v2` only: the default test run must exercise the stress path, and a wall-clock bound at 50 files would pass with or without the cache.)
- **KD6. Python gets focused fixtures only, with no ≥50-file Python repo.** Governs R15. (session-settled: user-approved — `PROGRESS.md` names a TypeScript or Rust repo for the stress test; the architect confirmed.)
- **KD7. Python's standard library comes from a static table, and no Python runtime is ever invoked.** Governs R4. (session-settled: user-approved — the architect confirmed a built-in module list so stdlib imports never appear as packages.)
- **KD8. The file walk skips Python virtualenvs and tool caches in every workspace.** Governs R19. (session-settled: user-approved — chosen over leaving the walk alone and documenting the limit: without it `map` on a Python repo with a `.venv` lists thousands of third-party files; a TS or Rust repo with a folder literally named `venv` also loses it.)
- **KD9. A Python import edge targets the leaf module only, never the parent packages' `__init__.py`.** Governs R20. (session-settled: user-approved — chosen over also edging to each parent `__init__.py`: a package whose `__init__` re-exports its children would sit in a cycle with every child, the same reason a Rust `mod x;` is not an edge. The limit is that editing a parent `__init__.py` does not make a dependent proof stale unless the test imports it itself.)
- **KD10. A Python file's own directory is an extra import root when it is not a package, and a directory without `__init__.py` resolves by path.** Governs R20. (session-settled: user-approved — chosen over declared source roots only: pytest and scripts resolve `from helpers import x` next to the test, and without this the import reads as a third-party package and its dependency edge is lost.)
- **KD11. Target B is Hono at its `v5.0.0` tag, and a local `SIGIL_STRESS_REPO` overrides it without a pin check.** Governs R15. (session-settled: user-directed — chosen over `zod`, and over requiring the override's HEAD to equal the pin: a developer can then run any local ≥50-file TypeScript or Rust repository offline.)
- **KD12. Everything under `.sigil/cache/` is disposable machine-local cache and stays out of git.** Governs R11. (session-settled: user-approved — chosen over ignoring only `ast.json`: `DESIGN.md` §4 already calls the whole directory disposable, so `proofs.json` and `packs/` are ignored too.)

### Requirements

**Python extractor and resolver**

- R1. A per-file Python extractor, with a per-language resolver, plugs into 2A's boundary with no change to the kernel, `map`, `brief` or `sync`. A file is Python by extension (`.py`, `.pyi`). When a `.py` and a `.pyi` exist for one module, resolution picks the `.py`. Stub semantics (overloads, `py.typed`) are not modeled.
- R2. Without `__all__`, a module's exports are its top-level `def`, `class` and assigned names that do not start with `_`. With a literal `__all__` (a list or tuple of strings, including `+=` and `.extend([...])` of literals), exactly those names are exports: a listed name that starts with `_` counts, and an unlisted public name does not. A non-literal `__all__` is treated as absent.
- R3. In `__init__.py`, a relative `from .x import y` is a re-export of `y` even without `__all__`. Elsewhere an import is a re-export only when it is listed in `__all__`. Definitions and assignments inside `if __name__ == "__main__":`, inside `if TYPE_CHECKING:` (including `if typing.TYPE_CHECKING:`) and in test files (`test_*.py`, `*_test.py`) are not exports.
- R4. Imports under `if TYPE_CHECKING:` are not runtime imports, and a string annotation never creates an edge. The standard library comes from a static table (the union of `sys.stdlib_module_names` for Python 3.10 through 3.13, plus `__future__`) and is never listed as a package. Third-party imports are listed as packages by top-level import name.
- R5. A Python symbol is `rel/path.py::name` at top level and `rel/path.py::Class.method` inside a class, per 2A R5. Methods of a class follow the same definition and export contract as TS `Class.method` in 2A R9.
- R6. Tests are discovered in `test_*.py` and `*_test.py` files: `def test_*` and `async def test_*` functions, and `test_*` methods of `Test*` classes. Ids are `tests/test_booking.py::TestBooking.test_rejects_overlap` and `tests/test_booking.py::test_smoke`. A `@pytest.mark.parametrize` test is one id with the parameterized flag set, and a bare leaf for a nested test is `BrokenBinding`.
- R7. An `except` handler with no `raise` in its body is recorded as a swallowed-handler seed in `FileFacts.catches`, so a rule-bound `catch_swallow` challenge works for Python as it does for TypeScript.
- R8. Python import resolution uses source roots from `pyproject.toml` (`setuptools` `package-dir` and `packages.find`, `hatch`, `poetry` `packages`). With none declared it uses `src/` if it exists and otherwise the repository root. `import a.b.c` and `from a.b import c` resolve to `a/b/c.py` or `a/b/c/__init__.py`; relative imports resolve from the importing file's package. A relative import, or an import whose top-level name matches a source root, that resolves to no file is unresolved-local under 2A R18. The `exports: "boundary"` entrypoint default for Python is `__init__.py` (2A R12).
- R20. A Python import edge points at the imported module's own file only, never at its parent packages' `__init__.py` files (KD9). A Python file whose directory has no `__init__.py` also resolves imports against that directory, after the declared source roots, and a directory without `__init__.py` still resolves by path as a namespace package: importing a bare namespace directory adds no edge and no unresolved-local count (KD10).

**Workspace walk**

- R19. The workspace walk skips, at any depth and in every workspace, directories named `.venv`, `venv`, `__pycache__`, `site-packages`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache` or `*.egg-info`, and any directory that contains a `pyvenv.cfg` (KD8). All other walk behavior is unchanged.

**AST cache**

- R9. `.sigil/cache/ast.json` holds, for each source file, its raw per-file syntax facts and normalized-AST hash. It holds no resolved edges, so an edit to `tsconfig.json`, `Cargo.toml` or `pyproject.toml` re-runs resolution and re-parses no source file.
- R10. A cache entry is reused only when the file's size and `mtime_ns` match and `mtime_ns + 2s <= indexed_at_ns`; an entry whose file was modified within 2 seconds of the time it was indexed is re-parsed on the next run. Editing one file re-parses exactly that file. Deleting a file removes its entry (orphan GC). A run with the cache gives the identical result to a cold parse.
- R11. `map`, `check`, `brief`, `sync` and `ratchet` read and refresh the cache. Writes are temp-file-plus-rename without the workspace write lock, and the last writer wins. The cache is refreshed only when `.sigil/` already exists. The first refresh also creates `.sigil/cache/.gitignore` containing `*`, which keeps every file under `.sigil/cache/`, `proofs.json` and `packs/` included, out of git (KD12). On a repository with no `.sigil/` directory every command runs in memory and leaves no new directory.
- R12. A corrupt file, an unknown `schema_version`, a different `extractor_version`, or an unwritable `.sigil/cache/` silently falls back to a cold parse, never changes an exit code and prints nothing. `--no-cache` skips both reading and writing `ast.json`.
- R13. Cache invalidation and orphan GC touch only `ast.json`. They never read, rewrite or delete `proofs.json`, `packs/` or `.write.lock`.

**Brownfield stress test**

- R14. Target A is `sigil-v2`'s own source (about 70 `.rs` files across `src/`, `tests/` and `crates/sigil-core/`) copied into a temporary workspace, so the test never mutates the repo. It runs in the default `cargo test` with no network.
- R15. Target B is Hono at its `v5.0.0` tag (commit `f2d18687692ee6300620f80f392f9eaea2c1ab29`, at least 50 TypeScript files), and it runs as an ignored test. With `SIGIL_STRESS_REPO` unset the test fetches that commit into `target/` and fails unless the checkout's HEAD equals it. With `SIGIL_STRESS_REPO` set the test uses that local directory directly, asserts only that it exists and holds at least 50 analyzable files, and checks no commit (KD11). It is run at least once during 2B verification. The Python extractor is covered by focused fixtures, not by a stress target.
- R16. On each target the stress run, after `.sigil/` is initialized, shows: zero crashes from `sigil map`, `sigil ratchet` and `sigil check`; zero new findings from `check` immediately after a `ratchet` freeze; a cold run that fills `ast.json`; a warm run that re-parses zero files; one edited file re-parses exactly one file; one deleted file removes its entry. Cold and warm wall-clock times are printed and not asserted.
- R17. The cache tests cover both sides of the racily-clean guard: an entry whose `mtime` is backdated by more than 2 seconds is a warm hit, and an entry written within 2 seconds is re-parsed.
- R18. `DESIGN.md` §6.1 is updated to describe the Python scope separator, the per-file-only cache and the `.sigil/`-exists rule, and `PROGRESS.md` reflects 2B as delivered.

### Acceptance Examples

- AE1. **Covers R2, R3.** **Given** `app/rooms.py` defines `Room`, `_cache` and `make_room` with no `__all__`, **when** exports are computed, **then** `Room` and `make_room` are exports and `_cache` is not. **Given** the same module with `__all__ = ["Room", "_cache"]`, **then** `Room` and `_cache` are exports and `make_room` is not. **Given** `app/__init__.py` contains `from .rooms import Room`, **then** `Room` is re-exported from the package.
- AE2. **Covers R4, R8.** **Given** `import os`, `import requests`, `from app.rooms import api`, and `from typing import TYPE_CHECKING` followed by `if TYPE_CHECKING: from app.booking import Booking`, **when** `sigil map` runs, **then** it lists `requests` as the only package, shows an edge to the file for `app.rooms`, and shows no edge for `app.booking`.
- AE3. **Covers R5, R6.** **Given** `tests/test_booking.py` has `class TestBooking` with `def test_rejects_overlap`, an `async def test_async_ok`, and a `@pytest.mark.parametrize` test `test_window`, **when** a `TestedBy` link names `tests/test_booking.py::TestBooking.test_rejects_overlap`, **then** it resolves, `test_window` is indexed once with the parameterized flag, and a link naming the bare `test_rejects_overlap` is `BrokenBinding`.
- AE4. **Covers R7.** **Given** a Python function bound to an active `Rule` with `except ValueError: pass`, **when** `check --gate` runs, **then** it raises a blocking ownership challenge. **Given** the same handler ending in `raise`, **then** it raises none.
- AE5. **Covers R10, R17.** **Given** a warm cache for a workspace whose files are older than 2 seconds, **when** `check` runs, **then** it re-parses zero files. **Given** a file edited, **then** exactly that file re-parses. **Given** an entry whose file was modified within 2 seconds of indexing, **then** that file re-parses on the next run.
- AE6. **Covers R12, R13.** **Given** a corrupt `ast.json` and a `proofs.json` with a recorded `Pass`, **when** `check` runs, **then** the result and exit code equal a cold run, nothing is printed about the cache, and `proofs.json` is unchanged. With `--no-cache`, `ast.json` is neither read nor written.
- AE7. **Covers R11.** **Given** a repository with no `.sigil/` directory, **when** `sigil map` runs, **then** it succeeds and `.sigil/` does not exist afterward. **Given** `.sigil/` exists, **then** the first run creates `.sigil/cache/ast.json` and `.sigil/cache/.gitignore`.
- AE8. **Covers R9.** **Given** a warm cache and an edit to `tsconfig.json` that changes a `paths` alias, **when** `check` runs, **then** resolution changes and zero source files re-parse.
- AE9. **Covers R14, R16.** **Given** Target A in a temporary workspace with `.sigil/` initialized, **when** the stress run completes, **then** every assertion in R16 holds.
- AE10. **Covers R19.** **Given** `app/main.py`, a `.venv/lib/python3.12/site-packages/requests/__init__.py`, an `env/pyvenv.cfg` beside `env/lib/x.py`, and a `pkg.egg-info/top.py`, **when** `sigil map` runs, **then** it lists only `app/main.py`. A directory named `venvx` is still walked.
- AE11. **Covers R20.** **Given** `app/__init__.py` re-exporting from `.rooms` and `app/booking.py` containing `import app.rooms`, **when** `sigil map` runs, **then** `app/booking.py` has an edge to `app/rooms.py`, none to `app/__init__.py`, and no dependency cycle is reported. **Given** `tests/test_a.py` with `from helpers import fixture` and `tests/helpers.py` in a directory with no `__init__.py`, **then** the edge reaches `tests/helpers.py` and `helpers` is not listed as a package. **Given** `import ns.sub` where `ns/sub/` is a directory with no `__init__.py`, **then** it adds no edge and no unresolved-local count.

### Success Criteria

- The three languages share one engine path: Python fixtures pass the same cross-language integration set that 2A defined for TS and Rust (exports, imports, re-exports, symbol binding).
- The warm-path assertions in R16 pass on Target A in the default test run, and on Target B at least once, with that run's cold and warm timings recorded in the verification notes.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0.

### Scope Boundaries

**Deferred for later**

- `sigil test -- <cmd>`, runner parsers and `proofs.json` writing: 2C.
- A numeric performance ceiling on cold or warm runs.
- A ≥50-file Python stress target.

**Outside this plan**

- Python type-checker semantics (stubs beyond R1, `py.typed`, overload resolution) and `.ipynb` files.
- A `sigil cache` management command; `--no-cache` and deleting `.sigil/cache/ast.json` are the only controls.
- Cross-language edges (FFI, wasm bindings).
- Dynamic Python imports (`importlib.import_module`, `__import__`) and `sys.path` manipulation.

### Dependencies / Assumptions

- 2A is delivered: the extractor and resolver boundary, `SymId` grammar, `unresolved-local` counting and the Rust extractor.
- `tree-sitter-python` is a new build dependency alongside 2A's `tree-sitter-rust`; the architect expects both. Version 0.23.6 is already in the local registry cache and depends on `tree-sitter-language` 0.1, the line the TypeScript grammar and `tree-sitter` 0.25 already use.
- The workspace write lock at `.sigil/cache/.write.lock` guards `.sigil/` state and not `ast.json` (`src/lock.rs`). `store::write_atomic` already provides temp-file-plus-rename.
- `.gitignore` in this repo contains only `target/` (verified), so the cache ignore file in R11 is what keeps `.sigil/cache/` out of a user's `git status` before `sigil init` exists.
- The Hono tag and commit in R15 were checked against the GitHub API during planning: 396 non-`.d.ts` TypeScript files, 268 of them under `src/`, 25 `tsconfig` files, MIT licensed.

### Outstanding Questions

None blocking. The four questions deferred to planning are resolved: Target B and its fetch in R15 and KTD13, the `ast.json` layout, versions and `indexed_at_ns` in KTD6 and KTD7, namespace-package resolution in R20 and KTD4, and third-party package naming in KTD5.

### Sources / Research

- `src/ts.rs` `load_code` and `src/kernel.rs:48`, `src/map.rs:27`: every run re-parses all files today.
- `src/lock.rs`: readers take no lock; `store::write_atomic` creates parent directories and writes `.<name>.<pid>.tmp` beside the target; the write lock covers `.sigil/` state.
- `src/config.rs` `walk`: the skip list in R19's problem statement; its only callers are `World::load` and `map::map`.
- `DESIGN.md` §4 (`cache/` layout: `ast.json`, `proofs.json`, `packs/`) and §6.1 (two-stage racily-clean `ast.json`).
- `PROGRESS.md` Phase 2: the stress-test wording and the Phase 2 acceptance gate.
- `docs/plans/2026-12-08-1036-feat-sigil-extraction-layer-ts-rust-plan.md`: the contract 2B builds on. `docs/plans/2026-12-08-1048-feat-sigil-test-runner-proofs-plan.md`: the consumer of Python test ids and of the shared cache directory.
- A probe of the pre-2A binary on a TypeScript fixture: after `ratchet <Comp> --scope 'src/**'` a `check --json` returned an empty `diags` list. KTD13 reads "zero new findings" in R16 as no `Err` or `Warn` diagnostic.

---

## Planning Contract

### Key Technical Decisions

- KTD1. **Module layout and registry.** New `src/extract/py.rs`, `src/extract/cache.rs`, `src/resolve/py.rs`, `src/resolve/pyproject.rs` and `src/resolve/pystd.rs`. Python adds `Lang::Py` and one extractor and one resolver registration to 2A's registries (2A KTD3), so the kernel, `map`, `brief` and `sync` change only where the cache needs them (KTD8). `Lang::Py` supplies its test-title joiner (`.`) and its entry default (`__init__.py` and `__init__.pyi`), which is why 2A's exhaustive matches on `Lang` fail to compile until each arm exists. Serves R1, R8.
- KTD2. **Python extractor rules.** One `tree-sitter-python` parse per file.
  - Definitions and exports come from module-level statements, descending through `if`/`elif`/`else`, `try`/`except`/`finally` and `with` bodies because conditional definitions are module attributes; `if __name__ == "__main__":` and `if TYPE_CHECKING:` bodies are skipped, the `else` branch of a `TYPE_CHECKING` test is not.
  - Definitions are top-level `def`, `class` and assigned names (plain, annotated and tuple targets), with decorated definitions read through their inner node. `Class.method` and nested `Outer.Inner` definitions are appended after their class in source order, as in 2A KTD6, so a swallowed-handler seed inside a method names the outermost class, the same rule TypeScript follows. Nested functions are not definitions, an `@overload`-decorated definition is skipped so the implementation is the definition (2A R7 applied to Python), and a later duplicate name is dropped.
  - Methods are definitions only, never exports (2A KTD6). Test files export nothing and still define their functions.
  - `__all__` is literal only when every contribution is a list or tuple of string literals combined through `=`, `+=` or `.extend([...])`; any other contribution makes it absent (R2). A literal `__all__` wins over the `__init__.py` re-export convention. A listed name that is an import binding becomes a re-export entry, a listed local definition becomes an export, and a listed name that is neither is ignored.
  - Tests: file names by R6; the title path is the enclosing `Test*` classes then the function, so ids join with `.`. A decorator whose dotted callee ends in `parametrize` sets the parameterized flag, and one on a `Test*` class sets it for every test in that class.
  - `catches` lists every `except` and `except*` clause with no `raise` descendant, with the enclosing definition found as above.
  - The normalized hash skips `comment` nodes through 2A's shared `ends_with("comment")` filter and keeps docstrings, so a docstring edit makes a proof stale (the safe direction, because doctests run).
  Serves R2, R3, R5–R7, KD1, KD2.
- KTD3. **Python import specifiers and resolution tails.** The extractor emits one `Imp` per bound leaf (2A KTD8) and collects imports by a whole-tree scan, because function-level imports are runtime imports, skipping `TYPE_CHECKING` bodies and `from __future__` lines.
  - Spec grammar: `import a.b.c [as d]` gives `a.b.c`; `from M import n [as m]` gives `M:n`, where `M` keeps its leading dots (`.x:y`, `..:y`); `from M import *` gives `M:*` with `star` set. The `:` form is the Python entry-point notation, so a specifier shown in `map` or `check --json` stays readable (`app.rooms:Missing`).
  - The resolver returns `Resolution::File { file, tail }`. `import a.b.c` resolves the module file with tail `Module`. For `M:n` it resolves the module file `F` of `M`, then picks `Symbol(n)` when `F`'s facts define, export or re-export `n`, otherwise `Module` on the submodule file `M.n` when one exists, otherwise `Symbol(n)` when `F` has a star re-export, otherwise unresolved-local. An attribute wins over a submodule, as it does at runtime.
  - A resolved target equal to the importing file is `Ignored` (2A KTD8).
  Serves R4, R8, R20, KD9.
- KTD4. **Source roots, classification and unresolved-local.**
  - The nearest `pyproject.toml` at or above the importing file applies, as the nearest `tsconfig.json` does in 2A KTD5, and 2A's `toml` crate parses it. Roots come from `[tool.setuptools] package-dir` values, `[tool.setuptools.packages.find] where`, hatch wheel `packages` and `sources` (the parent directory of a listed path), and poetry `packages` with `from`. With none declared the root is the project's `src/` when it holds files, otherwise the project directory. The project is the directory of the nearest `pyproject.toml`, and the repository root when none applies, so R8's "repository root" is the single-project case. A malformed `pyproject.toml` counts as absent.
  - Candidate roots in order: declared roots, then the importing file's own directory when it has no `__init__.py` (KD10). For a dotted path the resolver tries the package directory form `__init__.py` before the module form, as CPython does, and `.py` before `.pyi` (R1).
  - A relative import counts its leading dots up from the importing file's directory (an `__init__.py` is in its own package), and one that climbs above the repository root, or lands on no file, is unresolved-local.
  - An absolute import that finds no file is classified in this order: stdlib table gives `Ignored`; a full path that names a directory under a root (a namespace package) gives `Ignored`; a top-level name that exists under a root, as a file or directory, gives unresolved-local; anything else gives `Package(top-level name)`.
  - The unresolved list feeds 2A's `(file, spec)` list, so `check` counts it for managed files and `--json` carries it with no change to 2A's output contract. `module_id(file)` returns the dotted module path from the first root containing the file, for 2C's `pytest` mapping.
  Serves R8, R20, KD10.
- KTD5. **Stdlib table and third-party names.** `src/resolve/pystd.rs` holds a sorted constant slice searched by the top-level name, built once from `sys.stdlib_module_names` of Python 3.10, 3.11, 3.12 and 3.13 (the union covers modules removed in 3.12 and 3.13) and kept with a header comment that records how it was generated. The local default `python3` is 3.9.6 and has no `sys.stdlib_module_names`, so the executor generates the list with `uv` interpreters (`uv` is installed). If `uv` cannot fetch the interpreters, the executor stops and asks rather than hand-writing the list. A pin test checks that `os`, `__future__`, `_thread`, `tomllib` (3.11+) and `distutils` (removed in 3.12) are present and `requests` is not. A third-party package is listed by its top-level import name only: that is the token source code and design prose both use, and a distribution-name mapping needs installed metadata or a hand-kept table. (session-settled: user-approved — static table generated across 3.10 to 3.13 through `uv`, chosen over a hand-typed list and over invoking Python at run time.) Serves R4, KD7.
- KTD6. **`ast.json` layout and entry rule.** One compact JSON object: `schema_version` (1), `extractor_version`, and `files`, a path-sorted map of `{size, mtime_ns, indexed_at_ns, facts}` where `facts` is the whole `FileFacts` including its hash. All languages share the file. `indexed_at_ns` is the loader's clock read just before a file is stat-ed and read, so a file changed after the stat can only produce a mismatch on the next run and never a false hit. `mtime_ns` is nanoseconds since the Unix epoch as `u64`; a file with an unreadable stat, or an mtime before the epoch, gets no entry. A hit needs equal `size`, equal `mtime_ns` and `mtime_ns + 2_000_000_000 <= indexed_at_ns`, evaluated on the stored values; a re-parsed racy entry is re-stamped on that run. One parse of the whole file decides validity: a parse failure and a version mismatch both mean a cold run. Serves R9, R10, R12.
- KTD7. **`extractor_version` follows the extractor source.** It is the first 16 hex of a SHA-256 over `include_str!` of `src/extract/mod.rs`, `ts.rs`, `rust.rs` and `py.rs` plus a `GRAMMAR_PINS` constant listing the `tree-sitter` core and the three grammar crates with their versions, computed once per process behind a `OnceLock` (an immutable derived value). A fitness test reads `Cargo.lock` and fails when a pinned crate's version differs from `GRAMMAR_PINS`, which forces an edit to `mod.rs` and so a new version. Any edit to an extractor source, a comment included, invalidates caches once. (session-settled: user-approved — chosen over a hand-bumped constant: a forgotten bump would serve stale facts, which the stop condition treats as a trust failure.) Serves R12.
- KTD8. **One load seam, options passed explicitly.** `extract::load_code_with(root, files, &LoadOpts)` returns the facts and a `CacheStats` (`parsed` paths sorted, `hits`, `pruned`, `wrote`). `LoadOpts` holds `cache: CacheMode` (`ReadWrite`, the default, or `Off`) and a `clock` (`System`, or `Fixed(ns)` as a test seam that `main` never sets). `World::load(root)` stays as a wrapper over `World::load_with_opts(root, &LoadOpts::default())`, and `World` carries the `load_stats`. `map::map`, `map::ratchet_wait`, `sync::pack_wait`, `sync::apply_wait` and `brief::record_answer_wait` each keep their signature and delegate to a new `*_with` function that takes `&LoadOpts`; `main` builds the options from `--no-cache` and calls the `_with` forms. `sync` and `answer` share `World::load`, so they honor the flag too. Existing test call sites change nothing. `kernel.rs` and `map.rs` name only `extract::load_code_with`, `LoadOpts` and `CacheStats`, so 2A's boundary test still holds. (session-settled: user-directed — chosen over a process-wide flag that `main` sets once: parallel `cargo test` threads would race on it.) Serves R11, R12.
- KTD9. **Cache write policy.** The cache is refreshed only when `root/.sigil` is a directory, and a write happens only when an entry was added, replaced or pruned. It goes through `store::write_atomic` without the workspace lock, so the last writer wins and a reader sees a complete old or new file. The write also ensures `.sigil/cache/.gitignore` holds `*`. Every read, parse and write failure is swallowed with no output and no exit-code change. The module reads and writes `ast.json` and `.gitignore` only; it never lists the directory, so `proofs.json`, `packs/` and `.write.lock` are out of reach by construction. `--no-cache` skips the read, the write and the `.gitignore`. Serves R11–R13, KD3, KD4, KD12.
- KTD10. **Walk skips.** `config::walk` gains the R19 name set and a `pyvenv.cfg` probe (one `is_file` check per directory). It is shared by `World::load` and `map::map`, so both pick it up. Serves R19, KD8.
- KTD11. **`FileFacts` is serializable and comparable.** `FileFacts`, `Def`, `Imp`, `TestDecl`, `ModDecl` and `Lang` gain `Serialize`, `Deserialize`, `PartialEq` and `Eq` derives (additive; `Lang` serializes as a lowercase string), which lets the cache store them and the tests assert that a warm load equals a cold one. (session-settled: user-approved — `serde` derives on the facts, chosen over a hand-written cache schema.) Serves R9, R10.
- KTD12. **Deterministic time in tests.** Files are backdated with `std::fs::File::set_modified` (the toolchain already uses `File::try_lock` from a newer release, so it is available) and the loader's `Fixed` clock decides what counts as racy, so no test sleeps and none depends on how fast the machine is. A racy entry is built by setting a file's mtime to `T` and loading with `Fixed(T + 1s)`; the next load re-parses it, and a load with `Fixed(T + 3s)` re-stamps it so the one after hits. (session-settled: user-approved — `set_modified` backdating, chosen over sleeping past the 2-second window.) Serves R10, R16, R17.
- KTD13. **Stress harness.** `tests/stress.rs` runs one shared routine on a temporary copy of the target, so no target is mutated.
  - Steps: copy the files the engine reads, skipping `.git`, `target`, `node_modules`, every `.sigil` directory and every `*.sigil` design file (the repo's `tests/fixtures/slotted*` design files would otherwise load as the temporary workspace's design, have no compiled IR there and make `check` raise `IrStale`); write the minimal `.sigil/config.json` that `empty_ws` writes; backdate every copied file by an hour; run `map`, then `ratchet <Comp> --scope <glob>`, then `check --json` as subprocesses and assert exit `0` and a `check` result whose `diags` hold no `Err` or `Warn` ("zero new findings" in R16; `Info` diagnostics are allowed); then, on a fresh copy, assert the cache sequence in-process through `World::load_with_opts` stats: cold (`ast.json` and `.gitignore` appear, `parsed` is every code file), warm (`parsed` is empty), one file edited and backdated to a new mtime (`parsed` is that file), one file deleted (`pruned` is 1 and its key is gone).
  - Also assert that `check --json` is byte-identical across a cold, a warm and a `--no-cache` run.
  - Target A is the repo's own `src/`, `tests/`, `crates/` and manifests, with scope `**`. Target B is `Hono` with scope `src/**`: unset `SIGIL_STRESS_REPO` makes the test shallow-fetch the pinned commit into `CARGO_TARGET_TMPDIR` (reused when HEAD already equals it) and fail on a different HEAD; a set `SIGIL_STRESS_REPO` skips the fetch and the pin check and asserts only existence and at least 50 analyzable files (KD11). Cold and warm durations go to stdout and are never asserted.
  - Target B is `#[ignore]`d; Target A is not. Serves R14–R16, KD5, KD11.
- KTD14. **Boundary and fixtures.** 2A's `tests/extraction_boundary.rs` forbidden list gains `extract::py`, `extract::cache`, `resolve::py`, `resolve::pyproject` and `resolve::pystd` for `kernel.rs`, `map.rs`, `brief.rs` and `sync.rs`, and those four files may name only `extract::load_code_with`, `LoadOpts` and `CacheStats`. Python fixtures are written through `Ws::write` in temp workspaces (2A KTD14), so no stray `pyproject.toml` or `.py` tree sits under `tests/fixtures/`. Serves R1.

### High-Level Technical Design

The cache sits between the walk and the resolvers: facts come from the cache or a parse, and the resolvers always run over the facts.

```mermaid
flowchart TB
  F[walked file list] --> C{cache mode}
  C -->|Off| P[parse every claimed file]
  C -->|ReadWrite| L[read ast.json]
  L -->|missing, corrupt, other schema or extractor version| E[empty cache]
  L -->|valid| H[stored entries]
  E --> S
  H --> S[per claimed file: stamp indexed_at, stat size and mtime]
  S --> D{size and mtime equal, and mtime + 2s <= indexed_at?}
  D -->|yes| R[reuse stored facts]
  D -->|no| P2[read and parse, new entry]
  R --> M[facts map]
  P2 --> M
  P --> M
  M --> W{.sigil exists and an entry changed or was pruned?}
  W -->|yes| T[write ast.json atomically, ensure .gitignore]
  W -->|no| X[no write]
  M --> RS[resolvers build the resolution table from facts plus tsconfig, Cargo and pyproject files]
```

How the Python resolver classifies one specifier:

```mermaid
flowchart TB
  S[specifier in file F] --> A{leading dots?}
  A -->|yes| B[base directory from the dots, then the module path]
  A -->|no| C[roots in order: declared roots, then F's directory if not a package]
  B --> D{module file found?}
  C --> D
  D -->|yes, plain import form| MO[File + Module]
  D -->|yes, M:n form| E{F2 defines or re-exports n?}
  E -->|yes| SY[File + Symbol]
  E -->|no| G{submodule file M.n exists?}
  G -->|yes| MO
  G -->|no| H{F2 has a star re-export?}
  H -->|yes| SY
  H -->|no| U[UnresolvedLocal]
  D -->|no, relative| U
  D -->|no, absolute| I{classify}
  I -->|top-level name in stdlib table| IG[Ignored]
  I -->|full path names a directory under a root| IG
  I -->|top-level name exists under a root| U
  I -->|otherwise| PK[Package by top-level name]
```

### Output Structure

    src/extract/py.rs         Python extractor
    src/extract/cache.rs      ast.json read, refresh, stats, LoadOpts
    src/resolve/py.rs         Python resolver: roots, specifier grammar, classification
    src/resolve/pyproject.rs  pyproject.toml source-root reader
    src/resolve/pystd.rs      static stdlib module table
    tests/py_resolution.rs    AE2, AE11
    tests/walk_skips.rs       AE10
    tests/ast_cache.rs        AE5–AE8
    tests/stress.rs           AE9, Target A and ignored Target B

The per-unit `Files` lists stay authoritative.

### System-Wide Impact

- **Every code-reading command** now goes through the cache path. Output is unchanged in text and JSON, and a cache failure is invisible, so the only observable changes are speed, new files under `.sigil/cache/` and the new `--no-cache` flag.
- **State and files:** `.sigil/cache/` gains `ast.json` and `.gitignore`. `lock::acquire` already creates `.sigil/cache/` and `.write.lock` for writers, so a `ratchet` run creates the directory first and the cache refresh in the same run adds the ignore file. No stored id, `proofs.json` row, binding or ratchet entry changes.
- **Walk change:** the skip set applies to TypeScript and Rust workspaces too (KD8). No existing test or fixture names `venv`, `site-packages` or `.egg-info` (verified by grep).
- **2C seams:** `Resolver::module_id` for Python and the shared cache directory are what 2C uses. KD12 means `proofs.json` is never committed unless a team overrides the ignore file, which matches 2C's statement that the tamper-resistant check is a CI run of `sigil test --`.
- **2C limit from KD9:** `Proven` for a Python test does not go stale when only a parent `__init__.py` of an imported package changes. 2C's stop condition names edits to a test and its local imports, and it should treat this as a documented limit.
- **Unchanged surfaces:** the 20-diagnostic gate, `store` schemas, `lock` behavior and `fmt`.

### Risks & Dependencies

| Risk | Mitigation |
|---|---|
| 2A is not built, so its names and shapes may differ from this plan | U1 verifies each 2A name against the code first and stops if Python needs a change to a 2A requirement. |
| A stale cache serves facts an edited extractor would not produce | `extractor_version` follows the extractor source (KTD7), the grammar pins are checked against `Cargo.lock`, and every stress target asserts that a cold, a warm and a `--no-cache` run give byte-identical `check --json`, and `tests/ast_cache.rs` covers the corrupt-cache fallback. |
| The racily-clean window is hard to test without flakiness | An injected clock and `set_modified` make both sides deterministic (KTD12). |
| Cache load costs more than parsing on large repos, because `FileFacts` carries identifier sets | Timings are printed, not asserted (KD5); the executor records cold and warm numbers for both targets, and trimming stored fields is a follow-up only if warm is slower. |
| `pyproject.toml` key shapes for setuptools, hatch and poetry are recalled from tool documentation | The executor checks each shape against current documentation and a fixture per tool before writing the reader. |
| `uv` or the network is unavailable when generating the stdlib table | Stop and ask rather than hand-write the table (KTD5). |
| Leaf-only edges miss a parent `__init__.py` in a dependent proof's hash | Accepted and documented (KD9); noted for 2C. |
| Dynamic imports, `sys.path` edits and plugin-style loading hide edges | Outside this plan; a missed edge is a missing dependency finding, not a crash. |
| Target B needs `git` and network | The test is ignored by default, `SIGIL_STRESS_REPO` runs it offline, and the default run still exercises the whole path on Target A. |
| Walk skips drop a legitimate folder named `venv` in a TS or Rust repo | Accepted by the architect (KD8); `pyvenv.cfg` detection covers other names. |

---

## Implementation Units

Phases: A (U1–U2) prepares the seam and the walk, with no behavior change for TypeScript and Rust beyond the walk skips in R19; B (U3–U4) adds Python; C (U5–U6) adds the cache and wires it through every command; D (U7–U9) proves Python and the stress targets and updates the docs. U5 starts once U3 has created `src/extract/py.rs`, because the extractor version hashes that file (KTD7); U4 and U6 can then proceed in parallel.

### U1. Seam check and serializable facts

- **Goal:** Confirm 2A's interfaces on the branch and make the per-file facts storable and comparable.
- **Requirements:** R1, R9; KTD11, KTD14.
- **Dependencies:** 2A delivered.
- **Files:**
  - Modify: `Cargo.toml` (add `tree-sitter-python` 0.23), `src/extract/mod.rs` (derives), `tests/extraction_boundary.rs`
  - Test: unit tests in `src/extract/mod.rs`
- **Approach:**
  - Before editing, list the 2A names this plan uses (`Extractor`, `Resolver`, `Lang`, `extractor_for`, `build_resolvers`, `FileFacts`, `TestDecl.parameterized`, `ModDecl`, `Resolution`, `Tail`, the `Resolved` table with its unresolved list, `Lang::is_entry_default`, `FileFacts::has_test`'s joiner) and confirm each exists with the planned shape. A difference that 2B can absorb is noted in the unit's commit; one that needs a change to a 2A requirement stops the work.
  - Add `Serialize`, `Deserialize`, `PartialEq` and `Eq` to the fact types, and widen the boundary test's forbidden list (KTD14).
- **Execution note:** Characterization first: the full suite stays green with no edited expectation, and the new derives change no behavior.
- **Patterns to follow:** the existing `#[derive(Serialize, Deserialize)]` on `Diag` in `src/lib.rs`.
- **Test scenarios:**
  - Happy path: facts extracted from a TS sample and a Rust sample round-trip through `serde_json` and compare equal, including a parameterized `TestDecl` and `mods`.
  - Edge case: `Lang` serializes as a lowercase string and a facts value with an unknown `lang` string fails to deserialize.
  - Error path: `tests/extraction_boundary.rs` still passes with the longer forbidden list.
- **Verification:** the suite and clippy are green with zero edited expectations, and every 2A name in the checklist is accounted for.

### U2. Walk skips for virtualenvs and caches

- **Goal:** Keep third-party and generated Python directories out of every analysis.
- **Requirements:** R19; KD8; KTD10.
- **Dependencies:** None.
- **Files:**
  - Modify: `src/config.rs`
  - Test: `tests/walk_skips.rs`
- **Approach:**
  - Extend the directory skip in `walk` with the R19 names, the `.egg-info` suffix and a `pyvenv.cfg` probe; leave file handling and ordering alone.
- **Execution note:** Test-first with AE10.
- **Patterns to follow:** the existing name-list skip in `walk`; `Ws::write` fixtures.
- **Test scenarios:**
  - Covers AE10. A workspace with `app/main.py`, `.venv/lib/python3.12/site-packages/requests/__init__.py`, `env/pyvenv.cfg` plus `env/lib/x.py`, and `pkg.egg-info/top.py` walks to `app/main.py` only among code files.
  - Edge case: directories named `venvx`, `my_venv` and `egg-info-notes` are still walked; `__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache` and a nested `site-packages` are skipped at depth.
  - Edge case: a TS workspace with a directory containing `pyvenv.cfg` loses that directory too, and one without is unchanged.
  - Integration: the committed `slotted` fixtures and every existing suite pass unchanged.
- **Verification:** AE10 passes and no existing expectation changes.

### U3. Python extractor

- **Goal:** Extract Python definitions, exports, imports, re-exports, tests, swallowed-handler seeds and hashes as neutral facts.
- **Requirements:** R1–R7; KD1, KD2, KD9; KTD1, KTD2, KTD3, KTD11.
- **Dependencies:** U1.
- **Files:**
  - Create: `src/extract/py.rs`
  - Modify: `src/extract/mod.rs` (`Lang::Py`, `.py` and `.pyi` claims, `.` joiner, `__init__` entry default, registry line)
  - Test: inline tests in `src/extract/py.rs`
- **Approach:**
  - Parse with `tree-sitter-python`; compute definitions, exports, `__all__`, re-exports, tests, `catches` and the hash per KTD2, and the specifiers per KTD3.
  - Confirm each node kind and field the rules use (`function_definition`'s `async` token, `decorated_definition`, `except_clause`, `except_group_clause`, `relative_import`, `aliased_import`, `wildcard_import`) against the grammar's `node-types.json` while writing the first tests.
- **Execution note:** Test-first, one failing unit test per R and AE before each rule.
- **Patterns to follow:** `mk_def` name masking and `idents` in the TS extractor; the `titles()` helper in the TS tests.
- **Test scenarios:**
  - Covers AE1. `Room`, `_cache` and `make_room` with no `__all__` export `Room` and `make_room`; with `__all__ = ["Room", "_cache"]` they export `Room` and `_cache`; `app/__init__.py` with `from .rooms import Room` re-exports `Room`.
  - Happy path: `__all__ += ["x"]` and `__all__.extend(["y"])` accumulate; `__all__ = list(other)` and `__all__ = ["a"] + b.__all__` make `__all__` absent; a literal `__all__` in `__init__.py` overrides the relative-import convention.
  - Edge case: definitions in `if __name__ == "__main__":` and `if TYPE_CHECKING:` (and `typing.TYPE_CHECKING`) are not exports, a definition in the `else` of `TYPE_CHECKING` is, and a definition in `if sys.version_info >= (3, 11):` is.
  - Edge case: a decorated class and an `async def` are definitions; assigned names (`X = 1`, `Y: int = 2`, `a, b = f()`) are exports when public; nested functions are not definitions; `@overload` stubs are skipped and the implementation is kept.
  - Edge case: `test_*.py` and `*_test.py` export nothing while their functions are still definitions; `conftest.py` exports normally.
  - Covers AE3. `class TestBooking` with `def test_rejects_overlap` indexes `TestBooking.test_rejects_overlap`; `async def test_async_ok` and a top-level `def test_smoke` index; `@pytest.mark.parametrize` and a bare `@parametrize` set the flag once per test; a class-level parametrize flags its methods; the bare leaf `test_rejects_overlap` is not found by `has_test`; a method in a non-`Test*` class and a nested function are not tests.
  - Covers AE4 (facts side). `except ValueError: pass` is in `catches` naming its enclosing definition, a handler ending in `raise` is not, `except*` follows the same rule, and a handler inside a method names the outermost class.
  - Happy path: imports give `a.b.c` for `import a.b.c as d`, `M:n` for `from M import n as m`, `.x:y` and `..:y` for relative forms, and `M:*` with `star` for a wildcard; function-level imports count; `from __future__ import annotations` and `TYPE_CHECKING` bodies do not.
  - Edge case: a file differing only by comments has the same hash, a docstring edit changes it, and a renamed local definition has the same `h`.
  - Error path: unparsable Python returns empty facts without panicking.
- **Verification:** unit tests pass and `Cargo.lock` carries `tree-sitter-python`; the TS and Rust suites are untouched.

### U4. Python resolver, `pyproject.toml` roots and stdlib table

- **Goal:** Resolve Python imports to repo files and classify the rest as stdlib, package or unresolved-local.
- **Requirements:** R1, R4, R8, R20; KD7, KD9, KD10; KTD3, KTD4, KTD5.
- **Dependencies:** U3, and 2A's resolver table.
- **Files:**
  - Create: `src/resolve/py.rs`, `src/resolve/pyproject.rs`, `src/resolve/pystd.rs`, `tests/py_resolution.rs`
  - Modify: `src/resolve/mod.rs` (registry), `tests/common/mod.rs` (Python workspace writer helper)
- **Approach:**
  - `pyproject.rs` reads source roots per KTD4; `py.rs` resolves per the flow in the design section and exposes `module_id`; `pystd.rs` holds the generated table with its provenance header (KTD5).
  - Generate the stdlib table first, with the interpreters fetched through `uv`, and commit the sorted list with the pin test.
- **Execution note:** Test-first, driven by AE2 and AE11 and the classification flow.
- **Patterns to follow:** 2A's `resolve/ts.rs` nearest-config lookup and `resolve/rust.rs` per-leaf tails; the `Ws` helpers.
- **Test scenarios:**
  - Covers AE2. `import os`, `import requests`, `from app.rooms import api` and a `TYPE_CHECKING` import of `app.booking`: `map` lists `requests` only, edges to the `app.rooms` file, and no edge for `app.booking`.
  - Covers AE11. `import app.rooms` from `app/booking.py` edges to `app/rooms.py` only, with `app/__init__.py` re-exporting `.rooms` and no SCC in `map`.
  - Covers AE11. `from helpers import fixture` in `tests/test_a.py` resolves to `tests/helpers.py` when `tests/` has no `__init__.py`, and lists no `helpers` package; with an `__init__.py` in `tests/` it is a package.
  - Covers AE11. `import ns.sub` over a namespace directory adds no edge and no unresolved count, while `import ns.sub.missing` there is unresolved-local.
  - Happy path: `from a.b import c` picks the symbol when `a/b.py` or `a/b/__init__.py` defines or re-exports `c`, the submodule file when only `a/b/c.py` exists, and a symbol through a star re-export; an attribute wins over a same-named submodule.
  - Happy path: relative imports `.x`, `..y`, `from . import z` and `from .. import w` resolve from the importing file's package, and an `__init__.py` counts as its own package.
  - Edge case: `.py` wins over a `.pyi` for one module and a stub-only module resolves to the stub; a package directory wins over a same-named module file.
  - Edge case: roots from setuptools `package-dir` and `packages.find`, hatch `packages`, and poetry `packages` with `from`; none declared uses `src/` when present and the project directory otherwise; the nearest `pyproject.toml` applies in a two-project monorepo; a malformed `pyproject.toml` counts as absent.
  - Edge case: `module_id("src/app/rooms.py")` is `app.rooms` with `src` as the root, and an `__init__.py` gives its package.
  - Error path: `from ...far import x` above the repository root, `from .missing import y` and `import app.gone` (with `app/` present) are unresolved-local, add no edge and are not packages; `import zzz_unknown` is `Package("zzz_unknown")`; `import json` and `from __future__ import annotations` list nothing.
  - Edge case: the stdlib pin test (`os`, `__future__`, `_thread`, `tomllib`, `distutils` present; `requests` absent).
  - Integration: with unresolved imports, `check` prints `unresolved local imports: N` for managed files and `--json` carries the `{file, spec}` objects, with specs such as `app.rooms:Missing`.
- **Verification:** AE2 and AE11 pass, the boundary test passes, and a Python workspace with a malformed manifest maps without a panic.

### U5. Cache core

- **Goal:** Store and reuse per-file facts under the entry rule, with every failure falling back silently.
- **Requirements:** R9, R10, R12, R13, R17; KD3, KD4; KTD6, KTD7, KTD9, KTD11, KTD12.
- **Dependencies:** U1, U3 (`src/extract/py.rs` must exist for the extractor-version hash).
- **Files:**
  - Create: `src/extract/cache.rs`, `tests/ast_cache.rs`
  - Modify: `src/extract/mod.rs` (`load_code_with`, `LoadOpts`, `CacheMode`, `Clock`, `CacheStats`, `GRAMMAR_PINS`, `extractor_version`)
- **Approach:**
  - Implement the load, the entry rule, the version pair and the write policy per KTD6, KTD7 and KTD9 behind `load_code_with`; keep `load_code` as the default-options wrapper.
  - A fitness test compares `GRAMMAR_PINS` with `Cargo.lock`.
- **Execution note:** Test-first; the racy-entry and corrupt-file cases come first because they carry the trust risk.
- **Patterns to follow:** `store::write_atomic` and the `Ws` helpers; `lock.rs` for failure-swallowing style.
- **Test scenarios:**
  - Covers AE5. With every file backdated an hour and `.sigil/` present, a cold load parses all and writes `ast.json`; a second load parses none; after editing one file and backdating it to a new mtime, `parsed` is exactly that file.
  - Covers AE5 and R17. A file with mtime `T` loaded under `Fixed(T + 1s)` is re-parsed on the next load; loaded under `Fixed(T + 3s)` it is re-stamped and the following load hits; a backdated entry is a hit.
  - Happy path: deleting a file prunes its entry (`pruned` is 1, the key is gone); a warm load with nothing changed does not rewrite `ast.json` (its bytes and mtime are unchanged).
  - Covers AE6. Corrupt JSON, truncated JSON, `schema_version: 2`, a different `extractor_version` and an `ast.json` that is a directory each give a cold load equal to a cold run, with no output.
  - Covers AE6 and R13. With `proofs.json` (a `Pass` row), `packs/x.json` and `.write.lock` present, loads that hit, miss, prune and recover from corruption leave those three byte-identical and still present.
  - Covers AE6. `CacheMode::Off` neither reads a seeded sentinel `ast.json` nor rewrites it, and creates no `.gitignore`.
  - Error path: an unwritable `.sigil/cache/` (a file where the directory should be) leaves the load result correct, prints nothing and returns normally.
  - Edge case: with no `.sigil/` directory the load runs in memory and creates nothing; an unreadable or pre-epoch-mtime file gets no entry and is re-read each time.
  - Happy path: a warm `FileFacts` map equals the cold one for TS, Rust and Python fixtures (equality, not only hashes), and `.gitignore` holds `*\n`.
  - Error path: `GRAMMAR_PINS` disagreeing with `Cargo.lock` fails the pin test, and the extractor version differs between two builds of the extractor source that differ by one byte.
- **Verification:** `tests/ast_cache.rs` passes and the TS and Rust suites are unchanged.

### U6. Wire the cache through every command

- **Goal:** Make `map`, `check`, `brief`, `sync`, `answer` and `ratchet` load through the cache, with `--no-cache` and `World` stats.
- **Requirements:** R9, R11, R12; KD3, KD4; KTD8, KTD9.
- **Dependencies:** U5.
- **Files:**
  - Modify: `src/kernel.rs` (`World::load_with_opts`, `load_stats`), `src/map.rs` (`map_with`, `ratchet_with`, `MapReport.stats`), `src/sync.rs` (`pack_with`, `apply_with`), `src/brief.rs` (`record_answer_with`), `src/main.rs` (`--no-cache`, `LoadOpts`)
  - Test: `tests/ast_cache.rs` (CLI cases)
- **Approach:**
  - Add the `_with` forms and make each existing public function a one-line wrapper with default options; `main` passes the options through. `World::load` keeps its signature.
  - `kernel.rs`, `map.rs`, `brief.rs` and `sync.rs` name only `extract::load_code_with`, `LoadOpts` and `CacheStats`.
- **Execution note:** Behavior-preserving for every existing caller; the full suite must pass before the new CLI tests are added.
- **Patterns to follow:** the `*_wait` wrapper pattern already in `src/map.rs` and `src/sync.rs`.
- **Test scenarios:**
  - Covers AE7. `sigil map` on a directory with no `.sigil/` exits 0 and `.sigil/` does not exist afterward; with `.sigil/` present, the first `map` creates `ast.json` and `.gitignore`.
  - Covers AE6. A CLI `check --json` with a corrupt `ast.json` and a `Pass` in `proofs.json` gives the same JSON and exit code as `--no-cache`, prints nothing extra on stderr, and leaves `proofs.json` unchanged; with `--no-cache` the seeded `ast.json` is byte-identical afterward.
  - Covers AE8. With a warm cache and a `tsconfig.json` `paths` edit, `check` output changes through resolution and `World::load_with_opts` reports `parsed` empty.
  - Happy path: `check`, `brief`, `sync --pack`, `sync --apply`, `answer` (non-TTY refusal path) and `ratchet` each accept `--no-cache` and produce their usual output; `check --json` is byte-identical across cold, warm and `--no-cache`.
  - Edge case: `map <subdir>` analyzes that directory as its root and refreshes a cache only if `<subdir>/.sigil` exists.
  - Integration: the four existing `World::load(&root)` test call sites and every existing suite pass with no edit.
- **Verification:** the new CLI tests pass, no existing expectation changes, and the boundary test passes.

### U7. Python in the cross-language proofs

- **Goal:** Run Python through the same kernel assertions as TypeScript and Rust.
- **Requirements:** R1, R3, R5–R8; AE3, AE4; Success Criteria.
- **Dependencies:** U3, U4.
- **Files:**
  - Modify: `tests/cross_language.rs`, `tests/common/mod.rs`
- **Approach:**
  - Add a Python workspace with the same three components and assertion set as 2A's TS and Rust halves, compiled through the `sync` loop, with a hand-written `proofs.json` that uses the real `dep_closure_hash`.
- **Execution note:** Test-first; the Python half starts red.
- **Patterns to follow:** the TS and Rust halves in `tests/cross_language.rs`; `base()` in `tests/amendments.rs`.
- **Test scenarios:**
  - Covers AE3. A `TestedBy` to `tests/test_booking.py::TestBooking.test_rejects_overlap` is `Proven` with `Pass`, `Refuted` with one `Fail`, `Unrun` with no entry; the bare leaf is `BrokenBinding`; the parameterized test is indexed once.
  - Covers AE4. A function bound to an active `Rule` with `except ValueError: pass` raises a blocking ownership challenge under `check --gate`, and the same handler ending in `raise` raises none; outside a rule-bound symbol the finding stays `Info`.
  - Happy path: an `Implements` binding to `src/app/rooms.py::Room.method` resolves and `…::Room.missing` is `BrokenBinding`.
  - Happy path: a package facade (`__init__.py` re-exporting from `.rooms`) makes `resolve_symbol` reach the defining file and merges the alias in `UnexplainedExport` coverage.
  - Edge case: with `exports: "boundary"` a Python component treats `__init__.py` exports as entrypoint exports and a deeper module's export as non-entrypoint.
  - Integration: an aliased package import across components is a `ForbiddenDependency` for a `Forbids` claim, as the TS `@/` case is in 2A.
- **Verification:** the same assertion set passes for TS, Rust and Python, and the full suite and clippy are green.

### U8. Stress harness

- **Goal:** Prove no crashes, a quiet ratchet baseline and exact warm-path parse counts on `sigil-v2` itself and on Hono.
- **Requirements:** R14–R16; KD5, KD11; KTD13.
- **Dependencies:** U6, and 2A's Rust extractor (neither target is Python, KD6).
- **Files:**
  - Create: `tests/stress.rs`
  - Modify: `tests/common/mod.rs` (filtered tree copy, mtime backdating helper)
- **Approach:**
  - One routine takes a source directory and a ratchet scope and runs the steps in KTD13; Target A calls it by default, Target B is `#[ignore]` and resolves its directory from `SIGIL_STRESS_REPO` or the pinned shallow fetch.
- **Execution note:** Run Target A first and let it fail on whatever real Rust code exposes; the stress run is the broader check 2A deferred. Run Target B once during verification and record both targets' cold and warm times.
- **Patterns to follow:** `empty_ws` and `Ws::run` in `tests/common/mod.rs`; `copy_dir`.
- **Test scenarios:**
  - Covers AE9. Target A in a temporary workspace: `map`, `ratchet` and `check` exit 0, `check --json` has no `Err` or `Warn`, the cold load parses every code file and writes `ast.json` and `.gitignore`, the warm load parses none, one edited file re-parses exactly that file, one deleted file removes exactly its entry.
  - Happy path: `check --json` is byte-identical across cold, warm and `--no-cache` runs on Target A.
  - Edge case: the copy skips `target`, `.git`, `.sigil` directories and `*.sigil` files, so the temporary workspace holds no design file and `check` runs over zero design components; the run never reads the repo's own build output and never mutates the repo (the source tree's mtimes are unchanged).
  - Covers AE9 (Target B, ignored). With the pinned checkout the same assertions hold on Hono with scope `src/**`; with `SIGIL_STRESS_REPO` pointing at another local repository the test asserts existence and at least 50 analyzable files and runs without a commit check; a checkout whose HEAD differs from the pin fails when the variable is unset.
  - Error path: a missing `SIGIL_STRESS_REPO` directory fails with a message naming the variable.
- **Verification:** Target A passes in the default `cargo test`, Target B passes once with timings recorded, and no file under `../sigil` is touched.

### U9. Documentation

- **Goal:** Record the delivered 2B scope in the design documents.
- **Requirements:** R18; R11, R19.
- **Dependencies:** U8.
- **Files:**
  - Modify: `DESIGN.md` (§6.1 and the §4 cache note), `PROGRESS.md` (Phase 2 items, the gate and a session-log entry with the Target B timings)
- **Approach:**
  - §6.1 describes the Python `.` separator, the per-file-only cache, the entry rule, the `.sigil`-exists rule and `--no-cache`; §4 notes that `.sigil/cache/.gitignore` ignores the whole directory; `PROGRESS.md` marks the Python extractor, the cache and the stress test delivered, leaves `sigil test --` open, and records exact test counts and the cold and warm timings.
- **Test expectation:** none -- documentation only.
- **Verification:** `DESIGN.md`, `PROGRESS.md` and the code agree on the cache rules and the Python separator.

---

## Verification Contract

| Gate | Command | Applies to |
|---|---|---|
| Full suite | `cargo test --workspace` | every unit; all pre-2B tests stay green with no edited expectation |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | every unit |
| Boundary | `cargo test --test extraction_boundary` | U1 onward; kernel, `map`, `brief`, `sync` name no language or cache module |
| Walk | `cargo test --test walk_skips` | U2 (AE10) |
| Python resolution | `cargo test --test py_resolution` | U4 (AE2, AE11) |
| Cache | `cargo test --test ast_cache` | U5, U6 (AE5–AE8) |
| Cross-language | `cargo test --test cross_language` | U7 (AE3, AE4, Python half) |
| Stress, Target A | `cargo test --test stress` | U8 (AE9) |
| Stress, Target B | `cargo test --test stress -- --ignored --nocapture` | U8, run once with network or `SIGIL_STRESS_REPO`; timings recorded in `PROGRESS.md` |

Nothing is written under `../sigil`, and no timing is asserted (KD5).

## Definition of Done

- All nine units are complete and every Acceptance Example AE1–AE11 has a passing test.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, with no pre-2B expectation edited.
- Target A passes in the default run, Target B has passed once with its cold and warm timings recorded, and `check --json` is byte-identical across cold, warm and `--no-cache` runs on both.
- `tests/extraction_boundary.rs` passes with the extended forbidden list, and `World::load` and every other public entry point keep their signatures.
- `DESIGN.md` §6.1 and §4 and `PROGRESS.md` match what shipped.
- Abandoned-attempt code and scratch fixtures are removed from the diff; `Cargo.lock` changes are limited to `tree-sitter-python` and its dependencies.
