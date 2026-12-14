#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
AGY_PLUGIN_DIR="${HOME}/.gemini/config/plugins/sigil"

DO_BINARY=0
DO_CLAUDE=0
DO_PI=0
DO_ANTIGRAVITY=0
SKIP_BINARY=0
UNINSTALL=0
EXPLICIT_TARGET=0

usage() {
  cat <<'EOF'
Usage: scripts/install.sh [options]

Deploy Sigil (CLI binary + skills + conditional workspace rule) to Claude Code, Pi, and Antigravity.

Options:
  --all            Install binary + Claude Code + Pi + Antigravity (default)
  --binary         Build and install the release `sigil` binary
  --skip-binary    Skip building/installing the `sigil` binary
  --bin-dir <dir>  Target directory for `sigil` binary (default: ~/.local/bin)
  --claude         Install/update Claude Code plugin (sigil@sigil-marketplace)
  --pi             Install/update Pi package (skills + conditional rule extension)
  --antigravity    Install/update Antigravity plugin (~/.gemini/config/plugins/sigil)
  --uninstall      Uninstall selected targets instead of installing
  -h, --help       Show this help text
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --all)
      DO_BINARY=1; DO_CLAUDE=1; DO_PI=1; DO_ANTIGRAVITY=1; EXPLICIT_TARGET=1; shift ;;
    --binary)
      DO_BINARY=1; EXPLICIT_TARGET=1; shift ;;
    --skip-binary)
      SKIP_BINARY=1; shift ;;
    --bin-dir)
      [[ $# -ge 2 ]] || { echo "error: --bin-dir requires a path" >&2; exit 2; }
      BIN_DIR="$2"; shift 2 ;;
    --claude)
      DO_CLAUDE=1; EXPLICIT_TARGET=1; shift ;;
    --pi)
      DO_PI=1; EXPLICIT_TARGET=1; shift ;;
    --antigravity)
      DO_ANTIGRAVITY=1; EXPLICIT_TARGET=1; shift ;;
    --uninstall)
      UNINSTALL=1; shift ;;
    -h|--help)
      usage; exit 0 ;;
    *)
      echo "error: unknown option '$1'" >&2
      usage >&2
      exit 2 ;;
  esac
done

if [[ $EXPLICIT_TARGET -eq 0 ]]; then
  DO_BINARY=1; DO_CLAUDE=1; DO_PI=1; DO_ANTIGRAVITY=1
fi
if [[ $SKIP_BINARY -eq 1 ]]; then
  DO_BINARY=0
fi

find_cargo() {
  if command -v cargo >/dev/null 2>&1; then
    command -v cargo
  elif [[ -x "${HOME}/.cargo/bin/cargo" ]]; then
    echo "${HOME}/.cargo/bin/cargo"
  else
    return 1
  fi
}

install_binary() {
  local cargo_bin
  cargo_bin="$(find_cargo)" || { echo "error: cargo not found on PATH or in ~/.cargo/bin" >&2; exit 1; }
  echo "==> Building release sigil binary..."
  (cd "${REPO_ROOT}" && "${cargo_bin}" build --release --bin sigil)
  mkdir -p "${BIN_DIR}"
  local tmp="${BIN_DIR}/.sigil.$$.tmp"
  cp "${REPO_ROOT}/target/release/sigil" "${tmp}"
  chmod +x "${tmp}"
  mv -f "${tmp}" "${BIN_DIR}/sigil"
  echo "    Installed ${BIN_DIR}/sigil"
  local active
  active="$(command -v sigil || true)"
  if [[ -n "${active}" && "${active}" != "${BIN_DIR}/sigil" ]]; then
    echo "    warning: '${active}' currently shadows '${BIN_DIR}/sigil' on PATH"
  elif [[ -z "${active}" ]]; then
    echo "    note: add '${BIN_DIR}' to your PATH to run 'sigil' directly"
  fi
}

uninstall_binary() {
  if [[ -e "${BIN_DIR}/sigil" ]]; then
    rm -f "${BIN_DIR}/sigil"
    echo "    Removed ${BIN_DIR}/sigil"
  fi
}

archive_legacy_claude_v1_skills() {
  local skills_dir="${HOME}/.claude/skills"
  local backup_dir="${skills_dir}/.trash/sigil-v1-backup"
  local moved=0
  for old in sigil sigil-evaluate sigil-understand sigil-write; do
    if [[ -L "${skills_dir}/${old}" ]]; then
      local target
      target="$(readlink "${skills_dir}/${old}")"
      if [[ "${target}" == *"Workspace/sigil/"* ]]; then
        mkdir -p "${backup_dir}"
        mv "${skills_dir}/${old}" "${backup_dir}/${old}"
        moved=1
      fi
    fi
  done
  if [[ $moved -eq 1 ]]; then
    echo "    Archived legacy Sigil v1 skill symlinks to ${backup_dir}"
  fi
}

install_claude() {
  if ! command -v claude >/dev/null 2>&1; then
    echo "==> Skipping Claude Code: 'claude' CLI not found on PATH"
    return 0
  fi
  echo "==> Installing Claude Code plugin (sigil@sigil-marketplace)..."
  archive_legacy_claude_v1_skills
  claude plugin validate --strict "${REPO_ROOT}/.claude-plugin/marketplace.json" >/dev/null
  claude plugin validate --strict "${REPO_ROOT}/.claude-plugin/plugin.json" >/dev/null
  claude plugin marketplace remove sigil-marketplace >/dev/null 2>&1 || true
  claude plugin marketplace add "${REPO_ROOT}"
  claude plugin uninstall sigil@sigil-marketplace >/dev/null 2>&1 || true
  claude plugin install sigil@sigil-marketplace
}

uninstall_claude() {
  if ! command -v claude >/dev/null 2>&1; then
    return 0
  fi
  echo "==> Uninstalling Claude Code plugin (sigil@sigil-marketplace)..."
  claude plugin uninstall sigil@sigil-marketplace || true
  claude plugin marketplace remove sigil-marketplace || true
}

install_pi() {
  if ! command -v pi >/dev/null 2>&1; then
    echo "==> Skipping Pi: 'pi' CLI not found on PATH"
    return 0
  fi
  echo "==> Installing Pi package (${REPO_ROOT})..."
  pi install "${REPO_ROOT}"
}

uninstall_pi() {
  if ! command -v pi >/dev/null 2>&1; then
    return 0
  fi
  echo "==> Removing Pi package (${REPO_ROOT})..."
  pi remove "${REPO_ROOT}" || true
}

install_antigravity() {
  echo "==> Installing Antigravity plugin (${AGY_PLUGIN_DIR})..."
  mkdir -p "${AGY_PLUGIN_DIR}/skills/sigil-author" "${AGY_PLUGIN_DIR}/skills/sigil-review" "${AGY_PLUGIN_DIR}/rules"
  cp "${REPO_ROOT}/plugin.json" "${AGY_PLUGIN_DIR}/plugin.json"
  cp "${REPO_ROOT}/README.md" "${AGY_PLUGIN_DIR}/README.md"
  cp "${REPO_ROOT}/skills/sigil-author/SKILL.md" "${AGY_PLUGIN_DIR}/skills/sigil-author/SKILL.md"
  cp "${REPO_ROOT}/skills/sigil-review/SKILL.md" "${AGY_PLUGIN_DIR}/skills/sigil-review/SKILL.md"
  cp "${REPO_ROOT}/rules/AGENTS.md" "${AGY_PLUGIN_DIR}/rules/AGENTS.md"
  echo "    Installed Antigravity plugin at ${AGY_PLUGIN_DIR}"
}

uninstall_antigravity() {
  if [[ -d "${AGY_PLUGIN_DIR}" ]]; then
    rm -rf "${AGY_PLUGIN_DIR}"
    echo "    Removed Antigravity plugin at ${AGY_PLUGIN_DIR}"
  fi
}

if [[ $UNINSTALL -eq 1 ]]; then
  [[ $DO_CLAUDE -eq 1 ]] && uninstall_claude
  [[ $DO_PI -eq 1 ]] && uninstall_pi
  [[ $DO_ANTIGRAVITY -eq 1 ]] && uninstall_antigravity
  [[ $DO_BINARY -eq 1 ]] && uninstall_binary
else
  [[ $DO_BINARY -eq 1 ]] && install_binary
  [[ $DO_CLAUDE -eq 1 ]] && install_claude
  [[ $DO_PI -eq 1 ]] && install_pi
  [[ $DO_ANTIGRAVITY -eq 1 ]] && install_antigravity
fi

echo "Done."
