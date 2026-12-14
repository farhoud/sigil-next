# Sigil (`sigil-next`)

Sigil keeps a codebase's architecture human-readable and mechanically verified.

Instead of letting coding agents silently erode boundaries or bury architecture in sprawling docs, you maintain compact `.sigil` component specs (`goal`, `state`, `logic`, `constraints`, `cases`, `interface`, `decisions`). `sigil` compiles those specs into deterministic IR and code/test bindings, checks TypeScript, Rust, and Python source against the approved contract, tracks test-backed rule proofs, and catches silent contract weakening during review.

This repository dogfoods itself: see [`design/`](design/) for Sigil's own 7-layer architectural contract.

---

## 1. Install the `sigil` CLI

Requires Rust (`cargo`).

```bash
# Install directly from GitHub
cargo install --git https://github.com/farhoud/sigil-next
```

Or from a local clone (builds release binary and installs to `~/.local/bin/sigil`):

```bash
git clone https://github.com/farhoud/sigil-next.git
cd sigil-next
./scripts/install.sh --binary
```

Verify the install:

```bash
sigil --help
```

---

## 2. Install & Use in Your Coding Agent

This repository is a single-source plugin bundle containing:
- **Skills:** [`skills/sigil-author/SKILL.md`](skills/sigil-author/SKILL.md) (author `.sigil` specs + compile IR/bindings via `sigil sync`) and [`skills/sigil-review/SKILL.md`](skills/sigil-review/SKILL.md) (read-only post-session verification & erosion report).
- **Conditional workspace rule:** [`rules/AGENTS.md`](rules/AGENTS.md) — activates **only** when `.sigil/config.json` exists in the workspace, reminding agents to respect the contract and never hand-edit `.sigil/` state or run `sigil answer`.

### One-shot local install (Binary + Claude Code + Pi + Antigravity)

```bash
git clone https://github.com/farhoud/sigil-next.git
cd sigil-next
./scripts/install.sh --all
```

Target a subset or uninstall cleanly:

```bash
./scripts/install.sh --binary          # build & install ~/.local/bin/sigil
./scripts/install.sh --claude          # register & install Claude Code plugin
./scripts/install.sh --pi              # install Pi package
./scripts/install.sh --antigravity     # install Antigravity plugin
./scripts/install.sh --skip-binary --all
./scripts/install.sh --uninstall --all
```

---

### Claude Code

**Install from GitHub:**
```bash
claude plugin marketplace add farhoud/sigil-next
claude plugin install sigil@sigil-marketplace
```

**Install from a local clone:**
```bash
./scripts/install.sh --claude
```

**Usage in Claude Code:**
- **Author / sync specs:** Ask Claude to use the `sigil-author` skill (e.g., *"Use sigil-author to write `.sigil` specs for this repo and run `sigil sync`."*).
- **Post-session review:** In a fresh session, ask Claude to use `sigil-review` (e.g., *"Use sigil-review to review my changes against `HEAD`."*).
- **Automatic workspace guard:** [`hooks/hooks.json`](hooks/hooks.json) runs a `SessionStart` hook that injects [`rules/AGENTS.md`](rules/AGENTS.md) only when `.sigil/config.json` exists (zero tokens on non-Sigil repos).

---

### Pi (`pi-coding-agent`)

**Install from GitHub:**
```bash
pi install git:github.com/farhoud/sigil-next
```

**Install from a local clone:**
```bash
pi install /path/to/sigil-next
# or:
./scripts/install.sh --pi
```

**Usage in Pi:**
- Invoke skills explicitly via `/skill:sigil-author` or `/skill:sigil-review`, or let Pi load them on demand by description.
- **Automatic workspace guard:** [`.pi/extensions/sigil.ts`](.pi/extensions/sigil.ts) registers `./skills` and appends [`rules/AGENTS.md`](rules/AGENTS.md) on `before_agent_start` only when `.sigil/config.json` is present in the working directory.

---

### Antigravity

**Install from a local clone:**
```bash
git clone https://github.com/farhoud/sigil-next.git
cd sigil-next
./scripts/install.sh --antigravity
```

This installs [`plugin.json`](plugin.json), `skills/`, and [`rules/AGENTS.md`](rules/AGENTS.md) into `~/.gemini/config/plugins/sigil/` (manageable from the Customizations page).

**Usage in Antigravity:**
- Ask Antigravity to use `sigil-author` to design and sync `.sigil` specs, or `sigil-review` to run a read-only post-session review against `HEAD` or a base ref.
- [`rules/AGENTS.md`](rules/AGENTS.md) is bundled with the plugin and scoped strictly to workspaces containing `.sigil/config.json`.

---

### Codex CLI, Cursor, and Other Agent Skills Hosts

All skills follow the open Agent Skills `SKILL.md` standard (`skills/<name>/SKILL.md`), so any compatible host can load them directly:

- **Codex CLI:** copy or symlink `skills/sigil-author` and `skills/sigil-review` into `~/.codex/skills/` (or `.agents/skills/` in a repo), and optionally append [`rules/AGENTS.md`](rules/AGENTS.md) to your `AGENTS.md`.
- **Cursor / Windsurf / OpenCode:** copy or symlink `skills/sigil-author` and `skills/sigil-review` into your agent's skills directory (e.g., `.cursor/skills/` or `.agents/skills/`), and optionally add [`rules/AGENTS.md`](rules/AGENTS.md) as a project rule.

---

## 3. Core Workflow

### Day-1 Brownfield Onboarding

Initialize `.sigil/config.json` from the existing repository structure and freeze current boundary debt so no new boundary leaks can slip in:

```bash
sigil init --from-map
sigil ratchet --from-map
sigil check
```

### Author & Compile Specs (`sigil-author`)

1. Write one `.sigil` file per component (`component Name { goal state logic constraints cases interface decisions }`).
2. Format and validate the design:
   ```bash
   sigil fmt
   sigil check --design-only
   ```
3. Compile facets to IR and bind exposed interfaces/rules to real symbols and tests using the `sigil sync` pack loop (handled by the `sigil-author` skill):
   ```bash
   sigil sync --pack
   printf '%s' '{"pack_id":"...","items":[...]}' | sigil sync --apply -
   ```

### Verify & Record Rule Proofs (R17 Order)

Always run tests through `sigil test --` **before** gating so linked `Rule` proofs are recorded against the current code closure:

```bash
sigil fmt --check
sigil test -- cargo test --workspace   # or vitest / jest / pytest / cargo nextest
sigil check --strict
```

### Post-Session Review & Erosion Gate (`sigil-review`)

```bash
sigil brief --git-diff HEAD --blast    # diff summary, spec growth, Red Box erosion, symbol blast radius
sigil test -- <test-command>           # refresh linked rule proofs
sigil check --gate --base HEAD         # fail on boundary errors, unrun/refuted rules, or unapproved weakening
```

### Human Contract Sign-Off & Waivers

- **Intentional contract change (`erosion:<Comp>`):** only a human at an interactive terminal can sign off contract weakening:
  ```bash
  sigil answer <Comp> erosion:<Comp> --kind DEFENDED --text "<reason citing affected items>" --base HEAD
  ```
- **Waiving an export under an approved `decisions` group:**
  ```bash
  sigil waive <Comp> <file::symbol> --group <decisions-group>
  ```

Run `sigil <command> --help` for full options on any subcommand (`init`, `map`, `ratchet`, `check`, `sync`, `answer`, `brief`, `waive`, `fmt`, `test`).

---

## 4. Documentation & Repository Layout

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — How Sigil works today (7-layer architecture, pipelines, state layout, verification laws, and v0.1.0 limits).
- [`design/`](design/) — Sigil's own 7-layer self-hosting `.sigil` specs (`Vocab`, `SigilCore`, `Frontend`, `Extraction`, `Verification`, `Commands`, `Cli`).
- [`skills/`](skills/) — Agent skills (`sigil-author`, `sigil-review`).
- [`docs/PROBLEM.md`](docs/PROBLEM.md) — Problem statement and 4-pillar focus.
- [`docs/DESIGN.md`](docs/DESIGN.md) & [`docs/OLOG.md`](docs/OLOG.md) — Historical design spec and formal domain model.
- [`docs/PROGRESS.md`](docs/PROGRESS.md) — Phase-by-phase delivery ledger and evidence.
- [`docs/validation/`](docs/validation/) — Blind multi-model skill validation and self-hosting dogfood reports.
- [`docs/plans/`](docs/plans/) — Implementation plans across Phases 1–4.

## License

MIT — see [`LICENSE`](LICENSE). The vendored [`crates/sigil-core`](crates/sigil-core) crate retains its upstream Apache-2.0 license ([`crates/sigil-core/LICENSE`](crates/sigil-core/LICENSE)).
