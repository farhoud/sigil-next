# Sigil

Sigil keeps a repository's architecture human-readable and mechanically verified. You write compact `.sigil` component specs describing state, logic, boundaries, and integration interfaces; `sigil` compiles them to IR and symbol/test bindings, checks TypeScript, Rust, and Python code against the contract, and catches silent contract weakening in review.

## Quick Deploy (Claude Code, Pi, and Antigravity)

This repository is a single-source plugin bundle for all three harnesses:

- **Skills** (`skills/sigil-author/SKILL.md`, `skills/sigil-review/SKILL.md`)
- **Conditional workspace rule** (`rules/AGENTS.md` — active only when `.sigil/config.json` exists)
- **Native manifests**:
  - **Claude Code:** `.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json`, `hooks/hooks.json`
  - **Pi:** `package.json`, `.pi/extensions/sigil.ts`
  - **Antigravity:** `plugin.json`, `rules/AGENTS.md`

### One-shot install (binary + all three harnesses)

```bash
./scripts/install.sh --all
```

Install individual targets or skip rebuilding the binary:

```bash
./scripts/install.sh --binary          # build & install ~/.local/bin/sigil
./scripts/install.sh --claude          # register & install sigil@sigil-marketplace
./scripts/install.sh --pi              # install local Pi package
./scripts/install.sh --antigravity     # install ~/.gemini/config/plugins/sigil
./scripts/install.sh --uninstall --all # remove installed targets
```

### Direct harness commands

- **Claude Code:**
  ```bash
  claude plugin marketplace add /path/to/sigil-v2
  claude plugin install sigil@sigil-marketplace
  ```
- **Pi:**
  ```bash
  pi install /path/to/sigil-v2
  # or from a git remote/branch:
  pi install git:github.com/<org>/<repo>@deploy/agent-plugins
  ```
- **Antigravity:**
  `./scripts/install.sh --antigravity` installs the bundle into `~/.gemini/config/plugins/sigil/` (manageable from the Customizations page).

## Core Workflow

1. **Initialize a workspace** (existing brownfield repo):
   ```bash
   sigil init --from-map
   sigil ratchet --from-map
   ```
2. **Author and sync `.sigil` specs** (use the `sigil-author` skill):
   - Write one `.sigil` file per component (`goal`, `state`, `logic`, `constraints`, `cases`, `interface`, `decisions`).
   - Run `sigil fmt`, `sigil check --design-only`, then the `sigil sync --pack` / `sigil sync --apply -` loop until `DONE`.
3. **Verify proofs and strict contract**:
   ```bash
   sigil fmt --check
   sigil test -- cargo test
   sigil check --strict
   ```
4. **Post-session read-only review** (use the `sigil-review` skill):
   ```bash
   sigil brief --git-diff HEAD --blast
   sigil test -- <test-cmd>
   sigil check --gate --base HEAD
   ```

Run `sigil --help` or `sigil <command> --help` for full CLI usage.
