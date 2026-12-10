# Problem Statement: Human-Guided, Drift-Free AI Development

**Status:** Active (v0.6 Realignment)  
**Last updated:** 2026-12-09

---

## 1. Context

AI coding agents (Claude Code, Codex, etc.) can generate and modify large amounts of working code in minutes. On small scripts this feels effortless. On a real or growing **brownfield codebase**, speed without a durable, human-readable contract quickly turns into unreadable slop, silent architectural drift, and agents making out-of-scope changes.

Sigil v2 is built for the core local loop: **a human directing AI coding agents on a real codebase**.

---

## 2. Core Goal (The 4 Pillars)

1. **Human-Readable Specs (Size & Language, Zero Slop):** Maintain a compact, plain-English `.sigil` description of the system's components, boundaries, rules, and rationale that a human can read and approve in minutes — never bloated implementation prose or AI boilerplate.
2. **Understand Big Code:** Let a human inspect any large or unfamiliar codebase and immediately grasp what components exist, their inputs/outputs, dependencies, cycles, blast radius, and *why* key choices were made (`sigil map`, `sigil brief`, `goal`, `decisions`) without reading thousands of lines of generated code.
3. **Prevent Code Drift:** Keep code deterministically aligned with the approved spec — catching undeclared exports, forbidden/closed-world/visibility breaches, dependency cycles, broken symbol/test bindings, drifted anchors/probes, and stale or failing test proofs (`Proven` only from fresh executable tests), with a one-way `ratchet.lock` for brownfield debt.
4. **Human-Approved Contracts So Agents Stay In Scope:** The human approves the `.sigil` contract and enforcement config. Agents working inside the repo cannot silently expand public surfaces, cross forbidden boundaries, weaken or delete rules, widen `Allows`/`OnlyImporter`, or loosen `strict`/`exclude` config without explicit human approval.

---

## 3. Root Failure Modes Addressed

### 3.1 Loss of Comprehension & Rationale
During long agentic sessions, the *why* and architecture get buried inside chat history and large diffs. Once a session ends, the developer can no longer tell from raw code alone why a boundary exists, what a module exposes, or what breaks if a file changes.

### 3.2 Silent Architectural Drift & Slop Accumulation
Without deterministic boundary enforcement and a one-way baseline (`ratchet.lock`), each agent pass adds a few extra exports, shortcut imports, or ad-hoc dependencies. Small shortcuts compound exponentially on top of existing brownfield debt until the codebase becomes impossible to reason about.

### 3.3 Out-of-Scope Agent Edits & Contract Erosion
Left unchecked, agents solve failing checks or feature requests by quietly going out of scope — importing across forbidden layers, hollowing out rules into unformalized prose, weakening `.sigil/config.json`, or fabricating dependency claims — unless the contract is verified deterministically against an approved baseline.

---

## 4. Explicit Non-Goals (v0.1)

- **Multi-person PR review / team workflows:** No GitHub PR diff collapsing (`linguist-generated`), no multi-branch Git merge drivers (`merge-driver` / `.gitattributes`), and no team-process ceremony in v0.1.
- **Automated "ownership quiz" heuristics:** No AST quizzes on routine code (e.g., `catch_swallow` alarms). Human sign-off (`sigil answer`) is reserved strictly for explicit contract overrides — approving intentional spec erosion (`erosion:<Comp>`) or filing a human `REFUTED` override against a misleading green test.
- **Formal verification of arbitrary English prose:** Sigil v2 verifies architecture, boundaries, anchors/probes, test linkage, and human-approved contract stability — not formal proofs of arbitrary prose.
