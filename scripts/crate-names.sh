#!/usr/bin/env bash
# shellcheck disable=SC2016  # the backticks in the patterns and samples are literal (Markdown code spans), not command substitution
# crate-names.sh: a live file must not use the crate names of before 1.34.0 (RFC 051, job N2).
# Usage: scripts/crate-names.sh check [REPOSITORY_ROOT]   (default: the repository this script is in; any directory)
#
# Since 1.34.0 the packages are `logolig-core` (the library, crates/core), `logolig-i18n` and `logolig` (the program,
# crates/app); `logolig-app` is only a retired stub (crates/app-retired). Two rules:
#   1. the packages: each crates/* manifest has the expected name and takes the workspace version (`version.workspace = true`);
#   2. the words: no live file says `logolig-app`, `logolig (core)`, `logolig::` as a code path, `-p logolig` / `package
#      `logolig`` / `crate `logolig`` for the core (a line that also says "core"), or "library `logolig`".
#      (`-p logolig` and "package `logolig`" are right for the program, so only a line about the core is a hit.
#      `logolig-app-logo-base.png`, the owner's file name, is not the crate: a following `-` or word character is no hit.
#      A line that calls `logolig-app` the "stub" or "retired" crate tells the truth about it and is no hit: the release
#      procedure and the crate list must name it.)
# Not scanned, and why: crates/app-retired/ (the stub is named `logolig-app`), docs/release-notes/ (they tell the rename
# and the old versions), rfcs/ and ROADMAP.md (the history and the architect's), .git-exclude/ (working files),
# scripts/flathub-update.sh and its test (they name the old package on purpose), this script and its test (they
# hold the patterns), scripts/release-check-test.sh and scripts/release-check-online-test.sh and scripts/release-publish-crates-test.sh (their fixtures hold the stub's name), Cargo.lock (names the stub), and the version-history rows of docs/src/architecture.md
# (lines that begin `| **v`).
# grep, find and sed only; nothing is written. Exit 0 when clean; 1 with the list of hits (file:line: text).
set -u
MODE=${1:-}
ROOT=$(cd "${2:-$(dirname "${BASH_SOURCE[0]}")/..}" && pwd) || exit 2
BAD=0
note() { echo "crate-names: $1" >&2; BAD=$((BAD + 1)); }

# --- 1. the packages ---------------------------------------------------------------------------------------------
expect() { # DIRECTORY NAME
  local m="$ROOT/crates/$1/Cargo.toml" have
  [ -f "$m" ] || { note "crates/$1/Cargo.toml does not exist"; return; }
  have=$(sed -n '/^\[package\][[:space:]]*$/,/^\[/{s/^name[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p}' "$m" | head -1)
  [ "$have" = "$2" ] || note "crates/$1/Cargo.toml: the package is '${have:-none}', it must be '$2'"
  grep -Eq '^version\.workspace[[:space:]]*=[[:space:]]*true' "$m" || note "crates/$1/Cargo.toml: no 'version.workspace = true' (all crates carry the one version)"
}

# --- 2. the words ------------------------------------------------------------------------------------------------
# One pattern per rule; each hit is printed with the rule's name.
scan() { # FILE (relative)
  local f=$1 p="$ROOT/$1" t
  grep -IqE 'logolig' "$p" 2>/dev/null || return 0
  # grep -n prints "N:text"; each rule turns it into "N: [rule] text", so that the hits sort by line.
  t=$(grep -InE 'logolig-app($|[^-A-Za-z0-9_])' "$p" | grep -Eiv '(^|[^A-Za-z])(stub|retired)([^A-Za-z]|$)' | sed 's/^\([0-9]*\):/\1: [names the retired logolig-app] /'
      grep -InE 'logolig[[:space:]]*\(core\)' "$p" | sed 's/^\([0-9]*\):/\1: [logolig (core): the library is logolig-core] /'
      grep -InE '(^|[^A-Za-z0-9_.-])logolig::' "$p" | sed 's/^\([0-9]*\):/\1: [logolig:: as a code path: write logolig_core::] /'
      grep -InE '(library|lib)[[:space:]]+`?logolig`?($|[^-_A-Za-z0-9:])' "$p" | sed 's/^\([0-9]*\):/\1: [library logolig: the library is logolig-core] /'
      grep -InE '(-p|--package|package|crate)[[:space:]=]+`?logolig`?($|[^-_A-Za-z0-9:(])' "$p" \
        | grep -E '(^|[^A-Za-z_])core([^A-Za-z_]|$)' | sed 's/^\([0-9]*\):/\1: [the core is logolig-core, not logolig] /')
  # The version-history rows of the documents say what was true then.
  case "$f" in docs/src/*.md) t=$(grep -vE '^[0-9]+: \[[^]]*\] \| (\*\*)?v[0-9]' <<<"$t") ;; esac
  [ -z "$t" ] && return 0
  while IFS= read -r line; do note "$f:$(cut -c1-170 <<<"$line")"; done < <(sort -n -s -t: -k1,1 <<<"$t")
}

[ "$MODE" = check ] || { echo "usage: $0 check [REPOSITORY_ROOT]" >&2; exit 2; }
expect core logolig-core
expect i18n logolig-i18n
expect app logolig
[ ! -d "$ROOT/crates/app-retired" ] || expect app-retired logolig-app

while IFS= read -r f; do
  case "$f" in
    crates/app-retired/*|docs/release-notes/*|rfcs/*|ROADMAP.md|.git-exclude/*|Cargo.lock) continue ;;
    scripts/flathub-update.sh|scripts/flathub-update-test.sh|scripts/crate-names.sh|scripts/crate-names-test.sh|scripts/release-check-test.sh|scripts/release-check-online-test.sh|scripts/release-publish-crates-test.sh) continue ;;
  esac
  scan "$f"
done < <(cd "$ROOT" && find . \( -name .git -o -name target -o -name .git-exclude -o -name node_modules \) -prune -o -type f -print | sed 's|^\./||' | LC_ALL=C sort)

if [ "$BAD" -gt 0 ]; then
  echo "crate-names: $BAD hit(s). Use logolig-core for the library and logolig for the program (RFC 051)." >&2
  exit 1
fi
echo "crate-names: ok"
