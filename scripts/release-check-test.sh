#!/usr/bin/env bash
# release-check-test.sh: shows that scripts/release-check.sh can fail for each of its checks, and passes a good tree (RFC 053, job A1).
# Fixture trees under mktemp -d (removed at the end; nothing is written in the repository): a tiny workspace with the four crates of
# the real one (path dependencies only, so no network), a MetaInfo, a Store manifest, a notes file and the order file; for `tag`, a
# small git repository with a bare origin. "Today" is fixed by RELEASE_CHECK_TODAY. Exit 0 only when every case behaves.
# RELEASE_CHECK_SCRIPT (a path) replaces the script under test: it is how the cases were shown red against an empty script.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
CHECK=${RELEASE_CHECK_SCRIPT:-$HERE/release-check.sh}
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
BAD=0
V=1.2.3
export RELEASE_CHECK_TODAY=2026-12-21
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.org GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.org
git() { command git -c init.defaultBranch=main -c commit.gpgsign=false -c tag.gpgsign=false -c advice.detachedHead=false "$@"; }

# --- the base fixture: built once, copied for every case ---------------------------------------------------------------------
BASE=$WORK/base
mkdir -p "$BASE/crates/core/src" "$BASE/crates/i18n/src" "$BASE/crates/app/src" "$BASE/crates/app-retired/src" \
  "$BASE/packaging/linux" "$BASE/packaging/windows" "$BASE/docs/release-notes" "$BASE/scripts"
cat > "$BASE/Cargo.toml" <<EOF
[workspace]
resolver = "3"
members = ["crates/core", "crates/i18n", "crates/app", "crates/app-retired"]

[workspace.package]
version = "$V"
edition = "2024"
license = "Apache-2.0"

[workspace.dependencies]
logolig-core = { version = "1", path = "crates/core" }
logolig-i18n = { version = "1", path = "crates/i18n" }
EOF
crate() {   # crate DIR NAME [DEPENDENCIES-TEXT] [EXTRA-SECTION]
  printf '[package]\nname = "%s"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\n\n[dependencies]\n%s\n%s\n' "$2" "${3:-}" "${4:-}" > "$BASE/crates/$1/Cargo.toml"
  if [ "$1" = core ] || [ "$1" = i18n ]; then echo '' > "$BASE/crates/$1/src/lib.rs"; else echo 'fn main() {}' > "$BASE/crates/$1/src/main.rs"; fi
}
crate core logolig-core
crate i18n logolig-i18n 'logolig-core = { workspace = true }'
crate app logolig $'logolig-core = { workspace = true }\nlogolig-i18n = { workspace = true }'
crate app-retired logolig-app
cat > "$BASE/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <screenshots>
    <screenshot type="default">
      <image type="source">https://raw.githubusercontent.com/nabbisen/logolig/$V/docs/assets/screenshot-01.png</image>
    </screenshot>
  </screenshots>
  <releases>
    <release version="$V" date="2026-12-20">
      <description><p>Fixture.</p></description>
    </release>
    <release version="1.2.2" date="2026-12-01"/>
  </releases>
</component>
EOF
cat > "$BASE/packaging/windows/AppxManifest.xml" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10">
  <Identity Name="nabbisen.logolig"
            Publisher="CN=X"
            Version="$V.0" />
</Package>
EOF
printf '# %s\n\nFixture notes.\n' "$V" > "$BASE/docs/release-notes/$V.md"
cat > "$BASE/scripts/release-crates.txt" <<'EOF'
# fixture
logolig-core
logolig-i18n
logolig
logolig-app last   # the retired stub
EOF
printf '/target\n' > "$BASE/.gitignore"
( cd "$BASE" && cargo generate-lockfile --offline ) > "$WORK/lock.txt" 2>&1 || { echo "FAIL the fixture's Cargo.lock could not be made:"; cat "$WORK/lock.txt"; exit 1; }

# --- helpers -----------------------------------------------------------------------------------------------------------------
OUT=$WORK/out.txt
fixture() { local t; t=$(mktemp -d "$WORK/t.XXXXXX"); cp -R "$BASE/." "$t/"; echo "$t"; }
run() { local rc=0; "$CHECK" "$@" > "$OUT" 2>&1 || rc=$?; return $rc; }          # run ARGS...: the output is in $OUT
pass() {   # pass NAME ARGS...: exit 0 and a last line that counts 0 failed
  local name=$1; shift; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 0 ] && tail -n 1 "$OUT" | grep -q ' checks, 0 failed$' && ! grep -q '^FAIL' "$OUT"; then echo "ok   $name"
  else echo "FAIL $name (status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
}
fail() {   # fail NAME WANTED-TEXT ARGS...: exit 1, a FAIL line with the text, and the count in the last line
  local name=$1 want=$2; shift 2; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 1 ] && grep -E '^FAIL ' "$OUT" | grep -qF -- "$want" && tail -n 1 "$OUT" | grep -Eq ' checks, [1-9][0-9]* failed$'; then echo "ok   $name"
  else echo "FAIL $name (wanted status 1 and a FAIL line with '$want', status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
}
usage() {  # usage NAME ARGS...: exit 2 and the usage text
  local name=$1; shift; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 2 ] && grep -q 'Usage:' "$OUT"; then echo "ok   $name"; else echo "FAIL $name (wanted status 2 and the usage, status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
}
order_file() { printf '%s\n' "$2" > "$1/scripts/release-crates.txt"; }   # order_file TREE TEXT
# a git repository from a fixture, with a bare origin; main pushed
repo() {   # repo -> prints the work tree
  local t o; t=$(fixture); o=$WORK/o.$RANDOM.git
  git init -q --bare "$o"; git -C "$t" init -q; git -C "$t" add -A; git -C "$t" commit -q -m release
  git -C "$t" remote add origin "$o"; git -C "$t" push -q origin main 2>/dev/null
  echo "$t"
}

# atag TREE [DATE]: an annotated tag $V with a fixed tagger date (default: the release day of the fixture, 2026-12-21 UTC)
atag() { GIT_COMMITTER_DATE="${2:-2026-12-21T12:00:00Z}" git -C "$1" tag -a "$V" -m "$V"; }

# --- usage -------------------------------------------------------------------------------------------------------------------
usage "no mode is a usage error"
usage "an unknown mode is a usage error" frobnicate
usage "tree without a version is a usage error" tree
usage "a malformed version (1.2) is a usage error" tree 1.2 "$BASE"
usage "a malformed version (v1.2.3) is a usage error" tag v1.2.3 "$BASE"
usage "a version with text after it is a usage error" tree "1.2.3;ls" "$BASE"
RELEASE_CHECK_TODAY=tomorrow run tree $V "$BASE"; rc=$?
if [ "$rc" = 2 ] && grep -q 'RELEASE_CHECK_TODAY' "$OUT"; then echo "ok   a malformed RELEASE_CHECK_TODAY is refused (status 2)"; else echo "FAIL malformed RELEASE_CHECK_TODAY (status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi

# --- order -------------------------------------------------------------------------------------------------------------------
pass "order: the good fixture passes" order "$BASE"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig-app last'
fail "order (a): a crate missing from the file" "not listed in scripts/release-crates.txt: logolig" order "$t"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig\nlogolig\nlogolig-app last'
fail "order (a): a crate listed twice" "listed more than once: logolig" order "$t"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig\nlogolig-app last\nlogolig-web'
fail "order (b): an unknown crate listed" "logolig-web (not a workspace package)" order "$t"
t=$(fixture); sed -i 's/^\[package\]$/[package]\npublish = false/' "$t/crates/app-retired/Cargo.toml"; order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig'
pass "order: a crate with publish = false needs no line" order "$t"
t=$(fixture); sed -i 's/^\[package\]$/[package]\npublish = false/' "$t/crates/app-retired/Cargo.toml"
fail "order (b): a crate with publish = false that is listed" "logolig-app (publish = false)" order "$t"
t=$(fixture); order_file "$t" $'logolig-i18n\nlogolig-core\nlogolig\nlogolig-app last'
fail "order (c): a dependency listed after its dependent" "logolig-i18n needs logolig-core, which is listed after it" order "$t"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig\nlogolig-i18n\nlogolig-app last'
fail "order (c): the program before the library it needs" "logolig needs logolig-i18n, which is listed after it" order "$t"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig-app last\nlogolig'
fail "order (d): last is not the final line" "logolig-app is marked last but is not the final line" order "$t"
t=$(fixture); order_file "$t" $'logolig-core last\nlogolig-i18n\nlogolig\nlogolig-app last'
fail "order (d): two crates marked last" "2 crates are marked last" order "$t"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig\nlogolig-app'
pass "order (d): no crate marked last is fine" order "$t"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig\nlogolig-app last extra'
fail "order: a malformed line" "a line is a crate name and, optionally, the word last" order "$t"
t=$(fixture); order_file "$t" $'# comments and blank lines are ignored\n\nlogolig-core   # the library\n\nlogolig-i18n\nlogolig\nlogolig-app   last   # the stub\n'
pass "order: comments, blank lines and spacing are ignored" order "$t"
t=$(fixture); rm "$t/scripts/release-crates.txt"
fail "order: no file" "scripts/release-crates.txt does not exist" order "$t"
# dev-dependencies do not count: core dev-depends on i18n, which depends on core (a legal cycle for cargo); the order stays valid
t=$(fixture); printf '\n[dev-dependencies]\nlogolig-i18n = { workspace = true }\n' >> "$t/crates/core/Cargo.toml"; ( cd "$t" && cargo generate-lockfile --offline ) >/dev/null 2>&1
pass "order: a dev-dependency cycle does not fail (dev-dependencies do not count)" order "$t"
t=$(fixture); printf '\n[build-dependencies]\nlogolig-i18n = { workspace = true }\n' >> "$t/crates/core/Cargo.toml"
( cd "$t" && cargo generate-lockfile --offline ) >/dev/null 2>&1
fail "order (c): a BUILD dependency does count" "logolig-core needs logolig-i18n, which is listed after it" order "$t"
t=$(fixture); printf 'this is not a manifest\n' > "$t/Cargo.toml"
fail "order: a workspace that cargo cannot read" "cargo metadata failed" order "$t"

# --- tree --------------------------------------------------------------------------------------------------------------------
pass "tree: the good fixture passes" tree $V "$BASE"
t=$(fixture); sed -i "s/^version = \"$V\"/version = \"1.2.4\"/" "$t/Cargo.toml"
fail "tree: the workspace version is not the release" "version in Cargo.toml is '1.2.4', the release is $V" tree $V "$t"
t=$(fixture); sed -i 's/^version.workspace = true/version = "1.0.0"/' "$t/crates/i18n/Cargo.toml"; ( cd "$t" && cargo generate-lockfile --offline ) >/dev/null 2>&1
fail "tree: a crate with its own version" "logolig-i18n is 1.0.0" tree $V "$t"
t=$(fixture); sed -i '/^logolig-core = /d' "$t/crates/i18n/Cargo.toml"   # an edge of the lock file is gone from the manifest
fail "tree: Cargo.lock is not current" "Cargo.lock is not current" tree $V "$t"
t=$(fixture); sed -i "s/Version=\"$V.0\"/Version=\"1.0.0.0\"/" "$t/packaging/windows/AppxManifest.xml"
fail "tree: the Store version is named" "appx-version: " tree $V "$t"
t=$(fixture); sed -i "s/<release version=\"$V\"/<release version=\"1.2.2\"/; s/version=\"1.2.2\" date=\"2026-12-01\"/version=\"1.2.1\" date=\"2026-12-01\"/" "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tree: the MetaInfo has no entry for the version (metainfo-version.sh)" "metainfo-version: " tree $V "$t"
t=$(fixture); sed -i 's|^logolig-core$|logolig-core  # see logolig-app|' "$t/scripts/release-crates.txt"; printf 'run cargo install logolig-app\n' > "$t/README.md"
fail "tree: a live file with an old crate name (crate-names.sh)" "crate-names: " tree $V "$t"
t=$(fixture); sed -i 's/date="2026-12-20"/date="2026-12-07"/' "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
pass "tree: a MetaInfo date 14 days old passes" tree $V "$t"
t=$(fixture); sed -i 's/date="2026-12-20"/date="2026-12-06"/' "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tree: a stale MetaInfo date (a placeholder from the candidate stage)" "15 days before today (2026-12-21)" tree $V "$t"
t=$(fixture); sed -i 's/date="2026-12-20"/date="2026-12-22"/' "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tree: a MetaInfo date in the future" "after today" tree $V "$t"
t=$(fixture); sed -i 's/ date="2026-12-20"//' "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tree: a MetaInfo entry with no date" "no valid date" tree $V "$t"
t=$(fixture); sed -i "s|nabbisen/logolig/$V/|nabbisen/logolig/main/|" "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tree: a screenshot URL on main" "line 5 reads the file at 'main'" tree $V "$t"
t=$(fixture); sed -i "s|nabbisen/logolig/$V/|nabbisen/logolig/1.2.2/|" "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tree: a screenshot URL at the older tag" "reads the file at '1.2.2'" tree $V "$t"
t=$(fixture); rm "$t/docs/release-notes/$V.md"
fail "tree: no release notes" "docs/release-notes/$V.md does not exist" tree $V "$t"
t=$(fixture); : > "$t/docs/release-notes/$V.md"
fail "tree: empty release notes" "is empty" tree $V "$t"
t=$(fixture); printf '# 1.2.2\n\nnotes of another version\n' > "$t/docs/release-notes/$V.md"
fail "tree: the notes' heading names another version" "must name $V" tree $V "$t"
t=$(fixture); printf 'no heading at all\n' > "$t/docs/release-notes/$V.md"
fail "tree: notes without a heading" "has no heading line" tree $V "$t"
t=$(fixture); order_file "$t" $'logolig-core\nlogolig-i18n\nlogolig'
fail "tree includes the order checks" "not listed in scripts/release-crates.txt: logolig-app" tree $V "$t"

# --- tag ---------------------------------------------------------------------------------------------------------------------
t=$(repo); atag "$t"
pass "tag: an annotated tag on main, checked out" tag $V "$t"
if grep -q 'tag-on-main (the commit is in origin/main)' "$OUT"; then echo "ok   ... and it says it used origin/main"; else echo "FAIL the output does not name origin/main:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
t=$(repo); git -C "$t" tag $V
fail "tag: a lightweight tag" "an annotated, signed tag is required (git tag -s $V)" tag $V "$t"
t=$(repo)
fail "tag: no such tag" "the tag $V does not exist here" tag $V "$t"
t=$(repo); git -C "$t" checkout -q -b side; git -C "$t" commit -q --allow-empty -m side; atag "$t"
fail "tag: a tag on a commit that is not on main" "is not in origin/main" tag $V "$t"
t=$(repo); atag "$t"; git -C "$t" commit -q --allow-empty -m later
fail "tag: the checked-out commit is not the tagged one" "is not the tagged commit" tag $V "$t"
# the MetaInfo date against the tag's own date (UTC), one day of tolerance
t=$(repo); atag "$t" 2026-12-20T23:30:00Z
pass "tag: the MetaInfo date (2026-12-20) equals the tag's date" tag $V "$t"
t=$(repo); atag "$t" 2026-12-21T01:00:00Z
pass "tag: one day off (the tag is a day after the MetaInfo date) passes" tag $V "$t"
t=$(repo); sed -i 's/date="2026-12-20"/date="2026-12-22"/' "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"; atag "$t" 2026-12-21T12:00:00Z
pass "tag: one day off the other way passes" tag $V "$t"
t=$(repo); atag "$t" 2026-12-22T12:00:00Z
fail "tag: two days off fails, naming both dates" "dated 2026-12-20, the tag 1.2.3 is dated 2026-12-22 (UTC): 2 days apart" tag $V "$t"
t=$(repo); atag "$t" 2026-12-21T23:30:00-05:00     # 2026-12-22 04:30 UTC: the tagger's local day is the 21st, the UTC day the 22nd
fail "tag: the date is read in UTC, not in the tagger's zone" "the tag 1.2.3 is dated 2026-12-22 (UTC)" tag $V "$t"
t=$(repo); git -C "$t" tag $V
fail "tag: a lightweight tag has no tag date (and the check does not crash)" "no tag date" tag $V "$t"
t=$(repo); atag "$t"; sed -i 's/ date="2026-12-20"//' "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tag: a MetaInfo entry with no date" "metainfo-date-tag: the newest <release> has no valid date" tag $V "$t"
t=$(repo); atag "$t"; rm "$t/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "tag: no MetaInfo" "metainfo-date-tag: packaging/linux/io.github.nabbisen.Logolig.metainfo.xml does not exist" tag $V "$t"
# with no origin the check falls back to main, and says so
t=$(fixture); git -C "$t" init -q; git -C "$t" add -A; git -C "$t" commit -q -m release; atag "$t"
pass "tag: with no origin it falls back to main" tag $V "$t"
if grep -q 'the commit is in main' "$OUT"; then echo "ok   ... and says main was used"; else echo "FAIL the fallback is not named:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
t=$(fixture)
fail "tag: not a git repository" "is not a git repository" tag $V "$t"

# --- the real repository -----------------------------------------------------------------------------------------------------
REPO=$(cd "$HERE/.." && pwd)
pass "the real repository: the order file agrees with the workspace" order "$REPO"

if [ "$BAD" = 0 ]; then echo "ALL RELEASE-CHECK CASES BEHAVE"; else echo "$BAD CASE(S) FAILED"; exit 1; fi
