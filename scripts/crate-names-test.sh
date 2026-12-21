#!/usr/bin/env bash
# shellcheck disable=SC2016  # the backticks in the patterns and samples are literal (Markdown code spans), not command substitution
# crate-names-test.sh: shows that scripts/crate-names.sh can fail on each pattern and on each exemption's edge, and passes the real
# repository. Every case builds a tiny tree under mktemp -d (removed at the end; nothing is written in the repository).
# Exit 0 only when every case behaves.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
GUARD="$HERE/crate-names.sh"
REPO=$(cd "$HERE/.." && pwd)
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
BAD=0

manifest() { # NAME [VERSION_LINE]
  printf '[package]\nname = "%s"\n%s\n' "$1" "${2:-version.workspace = true}"
}
# tree: a clean tree (the three crates, a README, a doc); echoes its path. Cases then add or change one file.
tree() {
  local t; t=$(mktemp -d "$WORK/tree.XXXXXX")
  mkdir -p "$t/crates/core" "$t/crates/i18n" "$t/crates/app" "$t/docs/src"
  manifest logolig-core > "$t/crates/core/Cargo.toml"
  manifest logolig-i18n > "$t/crates/i18n/Cargo.toml"
  manifest logolig > "$t/crates/app/Cargo.toml"
  printf 'Install with `cargo install logolig`; the library is `logolig-core`.\n' > "$t/README.md"
  printf 'Run `cargo run -p logolig --release`. The package `logolig` is the program.\n' > "$t/docs/src/development.md"
  echo "$t"
}
put() { mkdir -p "$(dirname "$1/$2")"; printf '%s\n' "$3" > "$1/$2"; } # TREE FILE TEXT
pass() { local out; if out=$("$GUARD" check "$2" 2>&1); then echo "ok   $1"; else echo "FAIL $1: $out"; BAD=$((BAD + 1)); fi; }
fail() { # NAME TREE WANTED
  local out rc=0; out=$("$GUARD" check "$2" 2>&1) || rc=$?
  if [ "$rc" = 1 ] && grep -qF -- "$3" <<<"$out"; then echo "ok   $1"; else echo "FAIL $1 (wanted '$3'): $out"; BAD=$((BAD + 1)); fi
}

t=$(tree); pass "a clean tree passes (the program is -p logolig and package logolig; the library is logolig-core)" "$t"

# The words: one sample for each pattern.
t=$(tree); put "$t" docs/src/user-guide.md 'Install with cargo install logolig-app.'
fail "logolig-app in a document fails, with file and line" "$t" "docs/src/user-guide.md:1: [names the retired logolig-app]"
t=$(tree); put "$t" crates/core/src/lib.rs '//! # logolig (core)'
fail "logolig (core) fails" "$t" "crates/core/src/lib.rs:1: [logolig (core)"
t=$(tree); put "$t" crates/app/src/main.rs 'use logolig::services::exporter;'
fail "logolig:: as a code path fails" "$t" "[logolig:: as a code path"
t=$(tree); put "$t" docs/src/architecture.md 'The library `logolig` has no GUI.'
fail 'the library `logolig` fails' "$t" "[library logolig"
t=$(tree); put "$t" docs/src/architecture.md '`crates/core` (package `logolig`): the pure logic.'
fail "package logolig on a line about the core fails" "$t" "[the core is logolig-core, not logolig]"
t=$(tree); put "$t" docs/src/architecture.md 'Run cargo test -p logolig for the core.'
fail "-p logolig on a line about the core fails" "$t" "[the core is logolig-core, not logolig]"
t=$(tree); put "$t" docs/src/architecture.md 'The core, in the crate logolig, is pure.'
fail "crate logolig on a line about core fails" "$t" "[the core is logolig-core, not logolig]"

# What must not fail.
t=$(tree); put "$t" docs/src/architecture.md 'cargo test -p logolig-core; use logolig_core::SourceAsset; package `logolig-core`; the core crate `logolig-core`.'
pass "the new names pass (logolig-core, logolig_core::, the word core)" "$t"
t=$(tree); put "$t" docs/src/development.md 'The core is not in this crate: package `logolig` builds the program, `cargo run -p logolig`.'
fail "the word 'core' on a line saying -p logolig is a hit, by design (the line must say logolig-core)" "$t" "[the core is logolig-core, not logolig]"
t=$(tree); put "$t" packaging/icons/README.md 'The owner'"'"'s file logolig-app-logo-base.png is a file name, not the crate.'
pass "a file name that starts with logolig-app- is not the crate" "$t"
t=$(tree); put "$t" docs/src/architecture.md '| **v1.5.0** | i18n | keys via `logolig::MessageKey`, logolig (core), logolig-app |'
pass "a version-history row of a document is history" "$t"
t=$(tree); put "$t" docs/src/functional-spec.md '| v1.19.0 | Dead code removal | in logolig (core) and logolig-app |'
pass "a version-history row without bold is history too" "$t"
t=$(tree); put "$t" docs/src/development.md 'and last the retired `logolig-app` stub (crates/app-retired).'
pass "a line that calls logolig-app the retired stub is no hit" "$t"
t=$(tree); put "$t" docs/src/development.md 'Install with cargo install logolig-app (the stub is the retired name).'
pass "the exception is by words on the line: stub or retired (a documented limit of the guard)" "$t"
t=$(tree); put "$t" docs/src/development.md 'The stubborn crate logolig-app consumes both.'
fail "stubborn is not stub" "$t" "docs/src/development.md:1: [names the retired logolig-app]"
t=$(tree); put "$t" docs/src/architecture.md 'Not a row: logolig-app consumes both.'
fail "outside a history row the same words fail" "$t" "docs/src/architecture.md:1: [names the retired logolig-app]"

# The exemptions: each one lets the old words through, and only its own path.
for f in crates/app-retired/README.md docs/release-notes/1.34.0.md rfcs/accepted/051-x.md ROADMAP.md .git-exclude/notes.md \
         scripts/flathub-update.sh scripts/flathub-update-test.sh scripts/release-check-test.sh scripts/release-check-online-test.sh scripts/release-publish-crates-test.sh Cargo.lock; do
  t=$(tree); mkdir -p "$t/crates/app-retired"; manifest logolig-app > "$t/crates/app-retired/Cargo.toml"; put "$t" "$f" 'name = "logolig-app"; logolig (core); logolig::x; cargo install logolig-app'
  pass "exempt: $f" "$t"
done
t=$(tree); put "$t" docs/release-notes-old/1.0.0.md 'cargo install logolig-app'
fail "a path that only looks like an exemption (docs/release-notes-old/) is scanned" "$t" "docs/release-notes-old/1.0.0.md:1:"
t=$(tree); put "$t" scripts/other.sh 'cargo install logolig-app'
fail "another script is scanned" "$t" "scripts/other.sh:1:"

# The packages.
t=$(tree); manifest logolig > "$t/crates/core/Cargo.toml"
fail "the core package named logolig fails" "$t" "crates/core/Cargo.toml: the package is 'logolig', it must be 'logolig-core'"
t=$(tree); manifest logolig-app > "$t/crates/app/Cargo.toml"
fail "the program package named logolig-app fails" "$t" "crates/app/Cargo.toml: the package is 'logolig-app', it must be 'logolig'"
t=$(tree); manifest logolig-i18n 'version = "1.33.0"' > "$t/crates/i18n/Cargo.toml"
fail "a crate with its own version fails" "$t" "crates/i18n/Cargo.toml: no 'version.workspace = true'"
t=$(tree); rm "$t/crates/core/Cargo.toml"
fail "a missing manifest fails" "$t" "crates/core/Cargo.toml does not exist"
t=$(tree); mkdir "$t/crates/app-retired"; manifest logolig-app > "$t/crates/app-retired/Cargo.toml"
pass "the stub crate, named logolig-app, passes" "$t"
t=$(tree); mkdir "$t/crates/app-retired"; manifest logolig > "$t/crates/app-retired/Cargo.toml"
fail "the stub crate named logolig fails" "$t" "crates/app-retired/Cargo.toml: the package is 'logolig', it must be 'logolig-app'"
t=$(tree); mkdir -p "$t/target/debug" "$t/.git"; put "$t" target/debug/x.txt 'logolig-app'; put "$t" .git/config 'logolig-app'
pass "target/ and .git/ are not scanned" "$t"
t=$(tree); printf '\x00logolig-app\x00' > "$t/blob.bin"
pass "a binary file is not scanned" "$t"

# The usage, and the real repository.
rc=0; out=$("$GUARD" 2>&1) || rc=$?
if [ "$rc" = 2 ] && grep -q usage <<<"$out"; then echo "ok   no mode: usage, exit 2"; else echo "FAIL no mode: $out"; BAD=$((BAD + 1)); fi
if out=$("$GUARD" check "$REPO" 2>&1); then echo "ok   the real repository is clean: $out"; else echo "FAIL the real repository: $out"; BAD=$((BAD + 1)); fi

if [ "$BAD" = 0 ]; then echo "ALL CRATE-NAMES CASES BEHAVE"; else echo "$BAD CASE(S) FAILED"; exit 1; fi
