# Sigil Workspace Contract Rule

Apply this rule **only** when the active workspace contains `.sigil/config.json`:

- Treat the workspace's `.sigil` design files as the human-approved architectural contract. Run `sigil brief` before non-trivial edits and `sigil check` after edits to keep code inside declared boundaries.
- Never read, search, or hand-edit `.sigil/ir`, `.sigil/bindings`, `.sigil/answers`, or `.sigil/cache`, and never run `sigil answer` (human TTY only).
- Use the `sigil-author` skill when authoring or syncing `.sigil` specs, and the `sigil-review` skill when running read-only post-session verification.
