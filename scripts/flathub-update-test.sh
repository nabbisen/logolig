#!/usr/bin/env bash
# flathub-update-test.sh: shows that scripts/flathub-update.sh and scripts/flathub-check.sh can fail (RFC 044).
# Scratch git repositories (under mktemp -d, removed at the end; nothing is written in this repository) stand in for
# THIS project (with a bare "origin") and for the Flathub checkout; a stand-in generator replaces the real one through
# LOGOLIG_FLATHUB_TEST, a variable that only this test sets (see the header of flathub-update.sh). No network, no
# Flatpak, no `gh`. Each failure case must fail with its message; the success case must change two lines and one file
# (three lines when the manifest still builds `-p logolig-app` for a tag that renamed the package) and make no commit. Exit 0 only when every case behaves.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
WORK=$(mktemp -d)
# A cache directory OUTSIDE the temporary area, for the --build cases (the real sandboxed lint does not see /tmp but does see the home); removed at the end.
mkdir -p "${HOME:?}/.cache"; CACHE=$(mktemp -d "$HOME/.cache/flathub-update-test.XXXXXX")
trap 'rm -rf "$WORK" "$CACHE"' EXIT
BAD=0
# Make git independent of the machine: no global or system config, an identity, no signing, a fixed branch name.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.org GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.org
git() { command git -c init.defaultBranch=master -c commit.gpgsign=false -c tag.gpgsign=false -c advice.detachedHead=false "$@"; }
FLATHUB_URL=https://github.com/flathub/io.github.nabbisen.Logolig.git
COMMIT40=0123456789abcdef0123456789abcdef01234567

METAINFO_DIR=packaging/linux
METAINFO=$METAINFO_DIR/io.github.nabbisen.Logolig.metainfo.xml

# A stand-in generator: stdlib only, writes a JSON that names the lock it was given (a hash of it), and leaves a marker.
mkgen() {   # mkgen DIR  (also writes DIR/sha256 = the hash of the stand-in, so that the pinned check is passed on purpose)
  mkdir -p "$1"
  cat > "$1/generator.py" <<'PY'
import hashlib, json, os, sys
lock, out = sys.argv[1], sys.argv[sys.argv.index("-o") + 1]
open(os.environ["LOGOLIG_TEST_MARKER"], "w").write("ran\n")
json.dump([{"lock-sha256": hashlib.sha256(open(lock, "rb").read()).hexdigest()}], open(out, "w"), indent=4)
PY
  sha256sum "$1/generator.py" | cut -d' ' -f1 > "$1/sha256"
}

# A project: $P/origin.git (bare), $P/work (a clone with scripts/, MetaInfo, Cargo.lock) and the tag 1.2.3, annotated and pushed.
# The working tree's Cargo.lock is changed after the tag, so a script that read the working tree would be caught.
project() {   # project -> prints the work directory
  local p; p=$(mktemp -d "$WORK/proj.XXXXXX")
  git init -q --bare "$p/origin.git"
  git clone -q "$p/origin.git" "$p/work" 2>/dev/null
  mkdir -p "$p/work/$METAINFO_DIR" "$p/work/scripts"
  cp "${FLATHUB_UPDATE_SCRIPT:-$HERE/flathub-update.sh}" "$p/work/scripts/flathub-update.sh"; cp "$HERE/flathub-check.sh" "$p/work/scripts/"
  printf '<component>\n  <releases>\n    <release version="1.2.3" date="2026-01-02">\n    </release>\n    <release version="1.2.2" date="2026-01-01"/>\n  </releases>\n</component>\n' > "$p/work/$METAINFO"
  printf 'version = 4\n# the lock of 1.2.3\n' > "$p/work/Cargo.lock"
  printf '[workspace]\nmembers = ["crates/*"]\nresolver = "3"\n' > "$p/work/Cargo.toml"   # the virtual root manifest: it comes first in the tag and has no [package]
  if [ -n "${PKG_APP:-}" ]; then   # the workspace of the tag has a package crates/app named $PKG_APP (RFC 051); APP_EXTRA is text added to its manifest
    mkdir -p "$p/work/crates/app"; printf '[package]\nname = "%s"\nversion = "1.2.3"\n' "$PKG_APP" > "$p/work/crates/app/Cargo.toml"
    [ -z "${APP_EXTRA:-}" ] || printf '%s\n' "$APP_EXTRA" >> "$p/work/crates/app/Cargo.toml"
  fi
  if [ -n "${STUB:-}" ]; then   # the retired stub of 1.34.0 (RFC 051 R1): a package logolig-app WITHOUT a binary named logolig, beside the program
    mkdir -p "$p/work/crates/app-retired"
    # shellcheck disable=SC2016  # the backticks are literal text of the description
    printf '[package]\nname        = "logolig-app"\ndescription = "Renamed to `logolig`: run `cargo install logolig`."\nversion = "1.2.3"\n\n[lints]\nworkspace = true\n' > "$p/work/crates/app-retired/Cargo.toml"
  fi
  git -C "$p/work" add -A; git -C "$p/work" commit -q -m release
  git -C "$p/work" tag -a 1.2.3 -m 1.2.3
  git -C "$p/work" push -q origin HEAD:master 1.2.3 2>/dev/null
  printf '# the lock of the working tree, newer than the tag\n' >> "$p/work/Cargo.lock"
  echo "$p/work"
}

# A Flathub checkout: clean, on master, origin the Flathub URL, the manifest of the real shape.
checkout() {  # checkout -> prints the directory
  local c; c=$(mktemp -d "$WORK/flathub.XXXXXX")
  git init -q "$c"
  cat > "$c/io.github.nabbisen.Logolig.yml" <<EOF
app-id: io.github.nabbisen.Logolig
runtime-version: '26.08'
command: logolig
modules:
  - name: logolig
    buildsystem: simple
    # Section which depends on release tags
    sources:
      - type: git
        url: https://github.com/nabbisen/logolig.git
        tag: 1.2.2
        commit: $COMMIT40
      # Generated by flatpak-builder-tools' cargo generator from Cargo.lock
      - cargo-sources.json
EOF
  printf '[]\n' > "$c/cargo-sources.json"
  git -C "$c" add -A; git -C "$c" commit -q -m manifest
  git -C "$c" remote add origin "$FLATHUB_URL"
  echo "$c"
}

# A Flathub checkout whose manifest also has a build line with the given -p argument (RFC 051: the package of the program was renamed).
checkout_building() {   # checkout_building PACKAGE [FLAG TEXT, default "-p PACKAGE"] -> prints the directory
  local c; c=$(checkout)
  sed -i "s|^    buildsystem: simple\$|    buildsystem: simple\n    build-commands:\n      - cargo --offline build --release --locked ${2:--p $1}|" "$c/io.github.nabbisen.Logolig.yml"
  git -C "$c" commit -q -am "build line"
  echo "$c"
}

# run NAME PROJECT ARGS...: runs the project's copy of flathub-update.sh with the stand-in generator ($GEN).
GEN=$WORK/gen-ok; mkgen "$GEN"
GEN_BAD=$WORK/gen-bad; mkgen "$GEN_BAD"; rm "$GEN_BAD/sha256"          # no hash file: the pinned hash applies and cannot match
OUT=$WORK/out.txt
MARK=$WORK/ran    # the stand-in generator creates this file when it runs
runs() { local proj=$1; shift; ( cd "$proj" && LOGOLIG_TEST_MARKER="$MARK" LOGOLIG_FLATHUB_TEST="${TESTDIR:-$GEN}" bash scripts/flathub-update.sh "$@" ) > "$OUT" 2>&1; }
# pass NAME / fail NAME MESSAGE: the last run must have succeeded / failed with MESSAGE in its output.
fail() {
  local rc=$1 name=$2 msg=$3
  if [ "$rc" != 0 ] && grep -qF -- "$msg" "$OUT"; then echo "ok   $name"; else echo "FAIL $name (wanted '$msg', status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
}
ok() { local rc=$1 name=$2; if [ "$rc" = 0 ]; then echo "ok   $name"; else echo "FAIL $name (status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi; }
nothing_written() {   # the checkout is exactly as it was: clean, no ran marker
  local c=$1 name=$2
  if [ -z "$(git -C "$c" status --porcelain)" ] && [ ! -e "$MARK" ]; then echo "ok   $name (nothing written, nothing run)"; else echo "FAIL $name: something was written or run"; BAD=$((BAD + 1)); fi
}

P=$(project); C=$(checkout); rm -f "$MARK"

# --- 1 the tag ---------------------------------------------------------------------------------------------------------
for t in "1.2" "v1.2.3" "1.2.3.4" "1.2.3;ls" "latest"; do
  runs "$P" "$t" "$C"; fail $? "tag text '$t' is refused" "must look like X.Y.Z"
done
runs "$P" 9.9.9 "$C"; fail $? "a tag that does not exist" "the tag 9.9.9 does not exist"
git -C "$P" tag 1.2.4 HEAD~0; runs "$P" 1.2.4 "$C"; fail $? "a lightweight tag" "is not an annotated tag"
git -C "$P" tag -a 1.2.5 -m 1.2.5; runs "$P" 1.2.5 "$C"; fail $? "an annotated tag that is not on origin" "is not on origin"
# on origin, but pointing elsewhere there: move the local tag
git -C "$P" tag -a 1.2.6 -m 1.2.6; git -C "$P" push -q origin 1.2.6 2>/dev/null
git -C "$P" commit -q --allow-empty -m other; git -C "$P" tag -f -a 1.2.6 -m 1.2.6 >/dev/null 2>&1
runs "$P" 1.2.6 "$C"; fail $? "a tag that points elsewhere on origin" "points to"
# MetaInfo without the release
git -C "$P" tag -a 1.2.7 -m 1.2.7; git -C "$P" push -q origin 1.2.7 2>/dev/null   # on origin, annotated, but the MetaInfo has no 1.2.7
runs "$P" 1.2.7 "$C"; fail $? "MetaInfo without the release" "has no <release version=\"1.2.7\""
nothing_written "$C" "the tag cases leave the checkout alone"
# The stand-in generator is announced (RFC 044 review): one WARNING line, the first output after the arguments are checked.
WARN="WARNING: LOGOLIG_FLATHUB_TEST is set: the stand-in generator is used, not the pinned one"
runs "$P" latest "$C"
if [ "$(head -n 1 "$OUT")" = "$WARN" ] && [ "$(grep -c '^WARNING' "$OUT")" = 1 ]; then echo "ok   a set LOGOLIG_FLATHUB_TEST prints one WARNING line first"; else echo "FAIL the test-variable warning is not the first and only WARNING line:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
( cd "$P" && env -u LOGOLIG_FLATHUB_TEST bash scripts/flathub-update.sh latest "$C" ) > "$OUT" 2>&1
if ! grep -q 'WARNING' "$OUT" && grep -qF "must look like X.Y.Z" "$OUT"; then echo "ok   without LOGOLIG_FLATHUB_TEST there is no such warning"; else echo "FAIL a warning appears without the test variable:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
( cd "$P" && LOGOLIG_FLATHUB_TEST="$GEN" bash scripts/flathub-update.sh only-one-argument ) > "$OUT" 2>&1
if ! grep -q 'WARNING' "$OUT" && grep -q '^usage:' "$OUT"; then echo "ok   a wrong argument list is a usage error before the warning"; else echo "FAIL the usage error is wrong:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
C3=$(checkout); runs "$P" 1.2.3 "$C3"; if grep -qF "signature of the tag 1.2.3 could not be verified" "$OUT" || grep -qF "signature: verified" "$OUT"; then echo "ok   the signature result is printed (a warning for an unsigned tag)"; else echo "FAIL the signature result is not printed:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi

# --- 2 the checkout ----------------------------------------------------------------------------------------------------
runs "$P" 1.2.3 "$WORK/no-such-dir"; fail $? "a checkout that is not a directory" "is not a directory"
mkdir "$WORK/plain"; runs "$P" 1.2.3 "$WORK/plain"; fail $? "a directory that is not a git work tree" "is not a git work tree"
C2=$(checkout); echo x >> "$C2/cargo-sources.json"; runs "$P" 1.2.3 "$C2"; fail $? "a modified checkout" "is not clean"
C2=$(checkout); echo x > "$C2/untracked.txt"; runs "$P" 1.2.3 "$C2"; fail $? "an untracked file in the checkout" "is not clean"
C2=$(checkout); git -C "$C2" checkout -q -b feature; runs "$P" 1.2.3 "$C2"; fail $? "the wrong branch" "must be on master (it is on 'feature')"
C2=$(checkout); git -C "$C2" remote set-url origin https://github.com/someone/else.git; runs "$P" 1.2.3 "$C2"; fail $? "the wrong origin" "is not the Flathub repository of this application"
C2=$(checkout); git -C "$C2" remote set-url origin https://github.com/flathub/io.github.nabbisen.Logolig.git.evil; runs "$P" 1.2.3 "$C2"; fail $? "an origin that only starts like Flathub's" "is not the Flathub repository"
C2=$(checkout); git -C "$C2" remote set-url origin git@github.com:flathub/io.github.nabbisen.Logolig.git; runs "$P" 1.2.3 "$C2"; ok $? "the ssh form of the Flathub origin is accepted"

rm -f "$MARK"
# --- 3 the manifest ----------------------------------------------------------------------------------------------------
edit_manifest() { local c=$1; shift; sed -i "$@" "$c/io.github.nabbisen.Logolig.yml"; git -C "$c" commit -q -am edit; }
C2=$(checkout); edit_manifest "$C2" '/^ *tag: /d'; runs "$P" 1.2.3 "$C2"; fail $? "a manifest with zero tag: lines" "has 0 lines 'tag: X.Y.Z'"
C2=$(checkout); edit_manifest "$C2" 's/^\( *\)tag: 1.2.2/\1tag: 1.2.2\n\1tag: 1.2.1/'; runs "$P" 1.2.3 "$C2"; fail $? "a manifest with two tag: lines" "has 2 lines 'tag: X.Y.Z'"
C2=$(checkout); edit_manifest "$C2" '/^ *commit: /d'; runs "$P" 1.2.3 "$C2"; fail $? "a manifest with no commit: line" "has 0 lines 'commit: <40 hex>'"
C2=$(checkout); edit_manifest "$C2" 's#url: https://github.com/nabbisen/logolig.git#url: https://example.org/other.git#'; runs "$P" 1.2.3 "$C2"; fail $? "a manifest of another source" "has 0 lines 'url: https://github.com/nabbisen/logolig.git'"
C2=$(checkout); edit_manifest "$C2" 's/^\( *\)tag: 1.2.2$/\1# moved\n\1tag: 1.2.2/'; runs "$P" 1.2.3 "$C2"; fail $? "a tag: line that is not directly under the url: line" "are not directly under"
nothing_written "$C2" "the manifest cases leave the checkout alone"

rm -f "$MARK"
# --- 4 the generator ---------------------------------------------------------------------------------------------------
C2=$(checkout); TESTDIR=$GEN_BAD runs "$P" 1.2.3 "$C2"; rc=$?; fail $rc "a generator whose hash does not match the pinned one" "does not match the pinned one"
nothing_written "$C2" "a hash mismatch"
if grep -q 'nothing was run' "$OUT"; then echo "ok   the message says nothing was run"; else echo "FAIL the mismatch message does not say nothing was run"; BAD=$((BAD + 1)); fi
# Without the test variable the only generator is the pinned one: the script's own constants (a guard on the text).
if grep -Eq '^GEN_COMMIT=[0-9a-f]{40} ' "$HERE/flathub-update.sh" && grep -Eq '^GEN_SHA256=[0-9a-f]{64} ' "$HERE/flathub-update.sh" \
   && grep -qF "gen_url=\$GEN_URL" "$HERE/flathub-update.sh"; then echo "ok   the production path uses the pinned commit and hash"; else echo "FAIL the pinned constants or the default path are missing"; BAD=$((BAD + 1)); fi

# --- 5 the success case ------------------------------------------------------------------------------------------------
C2=$(checkout); before_head=$(git -C "$C2" rev-parse HEAD); rm -f "$MARK"
runs "$P" 1.2.3 "$C2"; ok $? "the success case runs"
if [ -e "$MARK" ]; then echo "ok   the stand-in generator ran (the marker exists)"; else echo "FAIL the generator did not run"; BAD=$((BAD + 1)); fi
want_commit=$(git -C "$P" rev-parse '1.2.3^{commit}')
if grep -qF "tag:    1.2.2 -> 1.2.3" "$OUT" && grep -qF "commit: $COMMIT40 -> $want_commit" "$OUT"; then echo "ok   it prints old -> new tag and commit"; else echo "FAIL the old -> new lines are wrong:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
if [ "$(git -C "$C2" rev-parse HEAD)" = "$before_head" ]; then echo "ok   HEAD of the checkout is unchanged (no commit)"; else echo "FAIL a commit was made"; BAD=$((BAD + 1)); fi
if git -C "$C2" diff --cached --quiet; then echo "ok   nothing is staged"; else echo "FAIL something is staged"; BAD=$((BAD + 1)); fi
if [ "$(git -C "$C2" status --porcelain | sort | tr '\n' '|')" = " M cargo-sources.json| M io.github.nabbisen.Logolig.yml|" ]; then echo "ok   exactly the two files changed, none added"; else echo "FAIL the changed files are wrong: $(git -C "$C2" status --porcelain)"; BAD=$((BAD + 1)); fi
changed=$(git -C "$C2" diff -U0 -- io.github.nabbisen.Logolig.yml | grep -E '^[-+][^-+]' | sort | tr '\n' '|')
want="+        commit: $want_commit|+        tag: 1.2.3|-        commit: $COMMIT40|-        tag: 1.2.2|"
if [ "$changed" = "$(printf '%s' "$want" | tr '|' '\n' | sort | tr '\n' '|')" ]; then echo "ok   the manifest differs in the tag: and commit: lines only"; else echo "FAIL the manifest diff is wrong: $changed"; BAD=$((BAD + 1)); fi
tag_lock_sha=$(git -C "$P" show 1.2.3:Cargo.lock | sha256sum | cut -d' ' -f1); work_lock_sha=$(sha256sum < "$P/Cargo.lock" | cut -d' ' -f1)
if grep -q "$tag_lock_sha" "$C2/cargo-sources.json" && ! grep -q "$work_lock_sha" "$C2/cargo-sources.json"; then echo "ok   the generator was given the Cargo.lock OF THE TAG, not the working tree's"; else echo "FAIL the sources file does not come from the tag's lock"; BAD=$((BAD + 1)); fi
if ! git -C "$P" status --porcelain | grep -q 'cargo-sources'; then echo "ok   nothing was written in the project"; else echo "FAIL the project was written to"; BAD=$((BAD + 1)); fi
# a second run on the now-dirty checkout is refused, and an update to the same tag is a no-op diff but still runs on a clean one
runs "$P" 1.2.3 "$C2"; fail $? "a second run on the changed checkout" "is not clean"

# --- 5b --build, with stand-ins for flatpak-builder and flatpak-builder-lint on PATH (no Flatpak is run) ---------------------------
STUBS=$WORK/stubs; mkdir -p "$STUBS"
cat > "$STUBS/flatpak-builder" <<'SH'
#!/bin/sh
echo "stub flatpak-builder: $*" > "$STUB_LOG"; exit "${STUB_BUILD_RC:-0}"
SH
cat > "$STUBS/flatpak-builder-lint" <<'SH'
#!/bin/sh
echo "stub lint: $*" >> "$STUB_LOG"
if [ "$1" = manifest ]; then exit "${STUB_MANIFEST_RC:-0}"; fi
# STUB_HIDDEN: a directory this "sandbox" does not see (the real Flatpak Builder sandbox does not see the host's /tmp): the repository under it cannot be opened
if [ "$1" = repo ] && [ -n "${STUB_HIDDEN:-}" ]; then case "$2" in "$STUB_HIDDEN"/*)
  printf 'Traceback (most recent call last):\n  File "ostree.py", line 18, in open_ostree_repo\nFileNotFoundError: Could not find repo directory: %s\n' "$2"; exit 1 ;; esac; fi
if [ -n "$STUB_REPO_OUT" ]; then printf '%s\n' "$STUB_REPO_OUT"; else echo '{"message": "ok"}'; fi; exit "${STUB_REPO_RC:-0}"
SH
chmod +x "$STUBS/flatpak-builder" "$STUBS/flatpak-builder-lint"
KNOWN='{"errors": ["appstream-external-screenshot-url", "appstream-screenshots-not-mirrored-in-ostree"], "info": []}'
EXTRA=()    # more arguments for the script in build(), e.g. --patch FILE
build() {   # build ENV... : the success path with --build and the stubs, extra environment as arguments
  local c; c=$(checkout)
  ( cd "$P" && env XDG_CACHE_HOME="$CACHE" STUB_LOG="$WORK/stub.log" PATH="$STUBS:$PATH" LOGOLIG_TEST_MARKER="$MARK" LOGOLIG_FLATHUB_TEST="$GEN" "$@" bash scripts/flathub-update.sh 1.2.3 "$c" --build "${EXTRA[@]}" ) > "$OUT" 2>&1
}
build; ok $? "--build: the build and both lints pass"
if grep -q 'build and lint: ok' "$OUT" && grep -q -- '--force-clean' "$WORK/stub.log" && ! grep -q -- '--install$\|--install ' "$WORK/stub.log"; then echo "ok   --build: flatpak-builder is forced clean and does not install into the user's Flatpak"; else echo "FAIL --build did not run as expected:"; cat "$WORK/stub.log"; BAD=$((BAD + 1)); fi
build STUB_REPO_RC=1 "STUB_REPO_OUT=$KNOWN"; ok $? "--build: only the two screenshot findings of a local build are set aside"
if grep -q 'the two findings of every local build' "$OUT"; then echo "ok   --build: it says so"; else echo "FAIL --build did not say what it set aside"; BAD=$((BAD + 1)); fi
build STUB_REPO_RC=1 'STUB_REPO_OUT={"errors": ["appstream-external-screenshot-url", "some-other-error"]}'; fail $? "--build: any other lint error fails" "some-other-error"
build STUB_REPO_RC=1 'STUB_REPO_OUT=not json at all'; fail $? "--build: a lint output that is not JSON fails" "is not the expected JSON"
build STUB_MANIFEST_RC=1; fail $? "--build: a manifest lint failure fails" "flatpak-builder-lint reported problems"
build STUB_BUILD_RC=1; fail $? "--build: a failed build fails" "the build failed"
# the sandboxed lint (RFC 044 P2): the repository must be where the sandbox can read it
HIDDEN=$(dirname "$WORK")
case "$CACHE/" in "$HIDDEN"/*) echo "FAIL the test's cache directory $CACHE is inside the hidden area $HIDDEN: the cases below prove nothing"; BAD=$((BAD + 1)) ;; esac
build "STUB_HIDDEN=$HIDDEN"; ok $? "--build, sandboxed lint that does not see $HIDDEN: the repository is where it can be read"
if grep -q -- "--repo=$CACHE/" "$WORK/stub.log"; then echo "ok   --build: the repository is made under the cache directory, not under the temporary one"; else echo "FAIL --build: the repository is not under $CACHE: $(cat "$WORK/stub.log")"; BAD=$((BAD + 1)); fi
if [ -z "$(ls -A "$CACHE")" ]; then echo "ok   --build: nothing is left in the cache directory"; else echo "FAIL --build left files in the cache directory: $(ls -A "$CACHE")"; BAD=$((BAD + 1)); fi
mkdir "$WORK/cache-hidden"
build "STUB_HIDDEN=$HIDDEN" "XDG_CACHE_HOME=$WORK/cache-hidden"; fail $? "--build: a lint that cannot read its repository says so" "the lint could not read its repository (a sandbox that does not see"
if [ -z "$(ls -A "$WORK/cache-hidden")" ]; then echo "ok   --build: ... and the repository directory is removed even then"; else echo "FAIL --build left files in a cache directory: $(ls -A "$WORK/cache-hidden")"; BAD=$((BAD + 1)); fi
build; ok $? "--build: the plain (host) lint still passes with the repository in the cache directory"

# --- 5c --patch FILE (RFC 050, job W1): the patch and the report that CI hands to the owner ----------------------------------
PT=$WORK/patches; mkdir "$PT" "$PT/f1" "$PT/f2"
nofile() { if [ ! -e "$1" ]; then echo "ok   $2"; else echo "FAIL $2: $1 exists"; BAD=$((BAD + 1)); fi; }
has() { if grep -qF -- "$2" "$1"; then echo "ok   $3"; else echo "FAIL $3 (no '$2' in $1):"; sed 's/^/       /' "$1" 2>/dev/null; BAD=$((BAD + 1)); fi; }
Cp=$(checkout); runs "$P" 1.2.3 "$Cp" --patch "$PT/u.patch"; ok $? "--patch: the success case writes a patch and a report"
if [ -s "$PT/u.patch" ]; then echo "ok   --patch: the patch file is not empty"; else echo "FAIL --patch: no patch file"; BAD=$((BAD + 1)); fi
want_commit=$(git -C "$P" rev-parse '1.2.3^{commit}')
has "$PT/report.txt" "tag: 1.2.2 -> 1.2.3" "--patch: the report names the old and the new tag"
has "$PT/report.txt" "commit: $COMMIT40 -> $want_commit" "--patch: the report names the old and the new commit"
has "$PT/report.txt" "patch sha256: $(sha256sum "$PT/u.patch" | cut -d' ' -f1)" "--patch: the report holds the patch's sha256"
has "$PT/report.txt" "build and lint: not run" "--patch: the report says the build was not run (no --build)"
has "$PT/report.txt" "flathub base: $(git -C "$Cp" rev-parse HEAD)" "--patch: the report names the Flathub commit the patch applies to"
files=$(grep '^diff --git' "$PT/u.patch" | sort | tr '\n' '|')
if [ "$files" = "diff --git a/cargo-sources.json b/cargo-sources.json|diff --git a/io.github.nabbisen.Logolig.yml b/io.github.nabbisen.Logolig.yml|" ]; then echo "ok   --patch: the patch touches the manifest and cargo-sources.json only"; else echo "FAIL --patch: files in the patch: $files"; BAD=$((BAD + 1)); fi
# the patch applies to a fresh checkout and gives the same two files as the script's own run
Cq=$(checkout); if git -C "$Cq" apply "$PT/u.patch" && cmp -s "$Cq/io.github.nabbisen.Logolig.yml" "$Cp/io.github.nabbisen.Logolig.yml" && cmp -s "$Cq/cargo-sources.json" "$Cp/cargo-sources.json"; then echo "ok   --patch: git apply on a fresh checkout gives exactly the files the script wrote"; else echo "FAIL --patch: the patch does not reproduce the update"; BAD=$((BAD + 1)); fi
# an update that the checkout already holds (the Flathub repository merged it before the run): no patch, and the message says why
Cr=$(checkout); git -C "$Cr" apply "$PT/u.patch" && git -C "$Cr" commit -q -am "update 1.2.3"; mkdir "$PT/r"
runs "$P" 1.2.3 "$Cr" --patch "$PT/r/x.patch"; fail $? "--patch: an update the checkout already holds is not turned into an empty patch" "the Flathub repository may already hold the tag 1.2.3"
nofile "$PT/r/x.patch" "--patch: ... no patch file"; nofile "$PT/r/report.txt" "--patch: ... no report"
# nothing is staged or committed by it
if [ -z "$(git -C "$Cp" diff --cached --name-only)" ] && [ "$(git -C "$Cp" rev-list --count HEAD)" = 1 ]; then echo "ok   --patch: nothing staged, nothing committed"; else echo "FAIL --patch staged or committed"; BAD=$((BAD + 1)); fi
Cq=$(checkout); runs "$P" 1.2.3 "$Cq" --patch "$PT/u.patch"; fail $? "--patch: an existing file is not overwritten" "already exists"
Cq=$(checkout); runs "$P" 1.2.3 "$Cq" --patch "$WORK/no-such-dir/x.patch"; fail $? "--patch: a directory that does not exist" "the directory of the patch file does not exist"
rm -f "$MARK"; Cq=$(checkout); runs "$P" 1.2.3 "$Cq" --patch "$WORK/no-such-dir/x.patch"; nothing_written "$Cq" "--patch: a refused run leaves the checkout alone and runs no generator"
Cq=$(checkout); runs "$P" 1.2.3 "$Cq" --patch; fail $? "--patch without a file is a usage error" "usage:"
Cq=$(checkout); runs "$P" 1.2.3 "$Cq" --bogus; fail $? "an unknown option is a usage error" "usage:"
Cq=$(checkout); runs "$P" 9.9.9 "$Cq" --patch "$PT/f1/x.patch"; fail $? "--patch: a failing run (bad tag) ..." "does not exist"; nofile "$PT/f1/x.patch" "--patch: ... writes no patch"
C2=$(checkout); echo x >> "$C2/cargo-sources.json"; runs "$P" 1.2.3 "$C2" --patch "$PT/f2/x.patch"; fail $? "--patch: a failing run (dirty checkout) ..." "is not clean"; nofile "$PT/f2/x.patch" "--patch: ... writes no patch"
rm -rf "$PT/report.txt"
EXTRA=(--patch "$PT/b.patch"); build; ok $? "--patch with --build: passes with the stand-ins"
has "$PT/report.txt" "build and lint: ok" "--patch with --build: the report says the build and lint passed"
if [ -s "$PT/b.patch" ]; then echo "ok   --patch with --build: the patch is written"; else echo "FAIL --patch with --build: no patch"; BAD=$((BAD + 1)); fi
rm -f "$PT/b.patch" "$PT/report.txt"
build STUB_BUILD_RC=1; fail $? "--patch with --build: a failed build ..." "the build failed"; nofile "$PT/b.patch" "--patch: ... leaves no patch (a patch of an unbuilt update is not handed out)"
build STUB_REPO_RC=1 'STUB_REPO_OUT={"errors": ["some-other-error"]}'; fail $? "--patch with --build: a lint error ..." "some-other-error"; nofile "$PT/b.patch" "--patch: ... leaves no patch"
build STUB_MANIFEST_RC=1; fail $? "--patch with --build: a manifest lint failure ..." "reported problems"; nofile "$PT/b.patch" "--patch: ... leaves no patch"
nofile "$PT/report.txt" "--patch: ... and no report"
EXTRA=()

# --- 5d RFC 051, RFC 053 D1: the Flathub manifest builds `-p logolig-app`; unless the package logolig-app of the tag IS the program (it has
# [[bin]] name = "logolig"), the script changes that token itself. The real 1.34.0 layout has the retired stub logolig-app (no binary) beside the
# program: a test of "a package of that name exists" kept the line and the Flatpak build compiled the stub (run 51045309949) ---
MANI=io.github.nabbisen.Logolig.yml
BIN_LOGOLIG=$'[[bin]]\nname = "logolig"\npath = "src/main.rs"'
PN=$(PKG_APP=logolig STUB=yes project)            # the 1.34.0 layout: the program `logolig`, the stub `logolig-app` beside it
PN0=$(PKG_APP=logolig project)                    # the program renamed and no stub at all
Cold=$(checkout_building logolig-app); rm -f "$MARK"; mkdir -p "$PT/n3"
runs "$PN" 1.2.3 "$Cold" --patch "$PT/n3/u.patch"; ok $? "the old build line, for the 1.34.0 layout (the stub logolig-app beside the program logolig), is rewritten and not refused"
has "$OUT" "build line: -p logolig-app -> -p logolig (manifest line 8)" "... the summary names the build line and its manifest line"
has "$PT/n3/report.txt" "build line: -p logolig-app -> -p logolig (manifest line 8)" "... the report names it too"
if grep -qE -- '-p logolig([[:space:]]|$)' "$Cold/$MANI" && ! grep -q -- 'logolig-app' "$Cold/$MANI"; then echo "ok   ... the manifest builds -p logolig now"; else echo "FAIL the manifest after the run:"; sed 's/^/       /' "$Cold/$MANI"; BAD=$((BAD + 1)); fi
# exactly three lines of the manifest change: the tag, the commit and the build line (and nothing else in it)
changed=$(awk '/^diff --git/ { f = ($0 ~ /Logolig\.yml/) } f && /^[-+]/ && !/^(---|\+\+\+)/' "$PT/n3/u.patch")
if [ "$(grep -c '^-' <<<"$changed")" = 3 ] && [ "$(grep -c '^+' <<<"$changed")" = 3 ] \
   && grep -qF -- '-      - cargo --offline build --release --locked -p logolig-app' <<<"$changed" && grep -qF -- '+      - cargo --offline build --release --locked -p logolig' <<<"$changed" \
   && grep -q 'tag: 1.2.2' <<<"$changed" && grep -q 'tag: 1.2.3' <<<"$changed" && grep -q "commit: $COMMIT40" <<<"$changed"; then
  echo "ok   ... the patch changes exactly three manifest lines (tag, commit, build line)"
else echo "FAIL the manifest part of the patch:"; printf '%s\n' "$changed" | sed 's/^/       /'; BAD=$((BAD + 1)); fi
Cfresh=$(checkout_building logolig-app)
if git -C "$Cfresh" apply "$PT/n3/u.patch" && cmp -s "$Cfresh/$MANI" "$Cold/$MANI" && cmp -s "$Cfresh/cargo-sources.json" "$Cold/cargo-sources.json"; then echo "ok   ... git apply on a fresh checkout gives exactly the files the script wrote"; else echo "FAIL the patch does not reproduce the update"; BAD=$((BAD + 1)); fi
if [ -z "$(git -C "$Cold" diff --cached --name-only)" ] && [ "$(git -C "$Cold" rev-list --count HEAD)" = 2 ]; then echo "ok   ... nothing staged, nothing committed"; else echo "FAIL the run staged or committed"; BAD=$((BAD + 1)); fi
# nothing is written before every check has passed: a failing check (a generator that does not match) leaves the build line alone
rm -f "$MARK"; Cgen=$(checkout_building logolig-app); TESTDIR=$GEN_BAD runs "$PN" 1.2.3 "$Cgen"; fail $? "a failing check ..." "does not match the pinned one"
if [ -z "$(git -C "$Cgen" status --porcelain)" ]; then echo "ok   ... leaves the build line as it was (nothing written)"; else echo "FAIL a failed run changed the checkout"; BAD=$((BAD + 1)); fi
# the new line: nothing to change, nothing said
Cnew=$(checkout_building logolig); rm -f "$PT/n3/report.txt"; runs "$PN" 1.2.3 "$Cnew" --patch "$PT/n3/new.patch"; ok $? "the manifest that already builds -p logolig proceeds"
if ! grep -q 'build line:' "$OUT" && ! grep -q 'build line:' "$PT/n3/report.txt"; then echo "ok   ... and no 'build line:' line is printed or reported"; else echo "FAIL a build line is reported for nothing:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
# the program renamed and no stub in the tag: the same rewrite
Cns=$(checkout_building logolig-app); rm -f "$PT/n3/report.txt"; runs "$PN0" 1.2.3 "$Cns" --patch "$PT/n3/ns.patch"; ok $? "no stub at all: the program is the package logolig"
has "$OUT" "build line: -p logolig-app -> -p logolig (manifest line 8)" "... the line is rewritten"
# the old world (1.33.0): the package logolig-app IS the program, it has [[bin]] name = "logolig": the line stays
PO=$(PKG_APP=logolig-app APP_EXTRA="$BIN_LOGOLIG" project); Cold2=$(checkout_building logolig-app); rm -f "$PT/n3/report.txt"; runs "$PO" 1.2.3 "$Cold2" --patch "$PT/n3/old.patch"; ok $? "the old line proceeds for a tag whose package logolig-app is the program (the 1.33.0 layout)"
if grep -q -- '-p logolig-app$' "$Cold2/$MANI" && ! grep -q 'build line:' "$OUT" && ! grep -q 'build line:' "$PT/n3/report.txt"; then echo "ok   ... the line is left alone and nothing is said about it"; else echo "FAIL the old world was changed:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
# no -p line at all
Cplain=$(checkout); rm -f "$PT/n3/report.txt"; runs "$PN" 1.2.3 "$Cplain" --patch "$PT/n3/plain.patch"; ok $? "a manifest without any -p line is not affected"
if ! grep -q 'build line:' "$OUT"; then echo "ok   ... and says nothing about a build line"; else echo "FAIL"; BAD=$((BAD + 1)); fi
# the other spellings
Clong=$(checkout_building logolig-app "--package logolig-app"); rm -f "$PT/n3/report.txt"; runs "$PN" 1.2.3 "$Clong" --patch "$PT/n3/long.patch"; ok $? "--package logolig-app is handled"
has "$OUT" "build line: --package logolig-app -> --package logolig (manifest line 8)" "... and named as it was written"
if grep -qE -- '--package logolig$' "$Clong/$MANI"; then echo "ok   ... the manifest has --package logolig"; else echo "FAIL --package line:"; sed 's/^/       /' "$Clong/$MANI"; BAD=$((BAD + 1)); fi
Ceq=$(checkout_building logolig-app "--package=logolig-app"); rm -f "$PT/n3/report.txt"; runs "$PN" 1.2.3 "$Ceq" --patch "$PT/n3/eq.patch"; ok $? "--package=logolig-app is handled"
if grep -qE -- '--package=logolig$' "$Ceq/$MANI"; then echo "ok   ... the manifest has --package=logolig"; else echo "FAIL --package= line:"; sed 's/^/       /' "$Ceq/$MANI"; BAD=$((BAD + 1)); fi
Ctwo=$(checkout_building logolig-app); sed -i 's|^      - cargo --offline build --release --locked -p logolig-app$|&\n      - cargo --offline test --locked -p logolig-app|' "$Ctwo/$MANI"; git -C "$Ctwo" commit -q -am "two lines"
rm -f "$PT/n3/report.txt"; runs "$PN" 1.2.3 "$Ctwo" --patch "$PT/n3/two.patch"; ok $? "two lines with the old package"
has "$OUT" "(manifest line 8)" "... the first is named"; has "$OUT" "(manifest line 9)" "... and the second"
if ! grep -q 'logolig-app' "$Ctwo/$MANI"; then echo "ok   ... both are changed"; else echo "FAIL a line was left"; BAD=$((BAD + 1)); fi
# what counts as "the package is the program": the [[bin]] in the SAME manifest as the name logolig-app, however it is written
for spec in 'name first, no spaces|[[bin]]\nname="logolig"\npath = "src/main.rs"' 'name after other keys|[[bin]]\npath = "src/main.rs"\nrequired-features = []\nname = "logolig"' 'single quotes and a comment between|[[bin]]\n# the program\nname   =   '"'"'logolig'"'"'' 'spaces inside the header brackets|[[ bin ]]\nname = "logolig"' 'a comment after the name|[[bin]]\nname = "logolig" # the binary'; do
  lbl=${spec%%|*}; txt=$(printf '%b' "${spec#*|}")
  Pv=$(PKG_APP=logolig-app APP_EXTRA="$txt" project); Cv=$(checkout_building logolig-app); runs "$Pv" 1.2.3 "$Cv"; ok $? "the program with a [[bin]] ($lbl): proceeds"
  if grep -q -- '-p logolig-app$' "$Cv/$MANI" && ! grep -q 'build line:' "$OUT"; then echo "ok   ... the line stays and nothing is said"; else echo "FAIL ($lbl): the line was changed"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
done
# a package logolig-app that is NOT the program: another binary name, no binary, the binary in another manifest, a different package name
for spec in 'a [[bin]] with another name|logolig-app|[[bin]]\nname = "other"|' 'a bin named logolig-app|logolig-app|[[bin]]\nname = "logolig-app"|' 'a bin of logolig in a package called logolig|logolig|[[bin]]\nname = "logolig"|' 'the binary only in another manifest|logolig-app||yes'; do
  IFS='|' read -r lbl pk extra other <<<"$spec"; txt=$(printf '%b' "$extra")
  Pv=$(PKG_APP=$pk APP_EXTRA="$txt" project)
  if [ -n "$other" ]; then mkdir -p "$Pv/crates/other"; printf '[package]\nname = "x"\nversion = "1.2.3"\n\n[[bin]]\nname = "logolig"\n' > "$Pv/crates/other/Cargo.toml"; git -C "$Pv" add -A; git -C "$Pv" commit -q -m other; git -C "$Pv" tag -f -a 1.2.3 -m 1.2.3 >/dev/null; git -C "$Pv" push -q -f origin HEAD:master 1.2.3 2>/dev/null; fi
  Cv=$(checkout_building logolig-app); runs "$Pv" 1.2.3 "$Cv"; ok $? "not the program ($lbl): proceeds"
  if grep -qE -- '-p logolig$' "$Cv/$MANI" && ! grep -q 'logolig-app' "$Cv/$MANI" && grep -q 'build line:' "$OUT"; then echo "ok   ... the line is rewritten and named"; else echo "FAIL ($lbl): the line was kept"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
done
# a manifest of the tag that cannot be read stops the run and writes nothing
Pbad=$(PKG_APP=logolig-app APP_EXTRA=$'[[bin]\nname = ' project); Cbad=$(checkout_building logolig-app); rm -f "$MARK"; runs "$Pbad" 1.2.3 "$Cbad"; fail $? "a Cargo.toml of the tag that is not TOML" "as a Cargo manifest"
nothing_written "$Cbad" "... a manifest that cannot be read"
Cother=$(checkout_building logolig-app-tools); runs "$PN" 1.2.3 "$Cother"; ok $? "another package whose name only begins with logolig-app"
if grep -q -- '-p logolig-app-tools$' "$Cother/$MANI" && ! grep -q 'build line:' "$OUT"; then echo "ok   ... is not touched"; else echo "FAIL logolig-app-tools was changed"; BAD=$((BAD + 1)); fi
rm -f "$MARK"

# --- 6 the scripts never do what they must not -------------------------------------------------------------------------
# Code lines only (comments removed): no git add/commit/push/stash/reset/checkout in the checkout, no gh, no eval, no curl | sh, no token.
FORBIDDEN='(^|[^a-z-])gh[[:space:]]|git( -C ("[^"]*"|[^ ]+))? (add|commit|push|stash|reset|clean|restore|merge|rebase|pull|fetch|checkout)[[:space:]]|\beval\b|\|[[:space:]]*(ba)?sh\b|TOKEN|--install[[:space:]]'
for s in flathub-update.sh flathub-check.sh; do
  code=$(sed -E 's/^[[:space:]]*#.*$//; s/[[:space:]]#[[:space:]].*$//' "$HERE/$s")
  if grep -Eq "$FORBIDDEN" <<<"$code"; then
    echo "FAIL $s contains a forbidden command:"; grep -nE "$FORBIDDEN" <<<"$code" | sed 's/^/       /'; BAD=$((BAD + 1))
  else echo "ok   $s: no git add/commit/push/..., no gh, no eval, no pipe into a shell, no token, no --install"; fi
  if grep -q '^set -euo pipefail$' "$HERE/$s"; then echo "ok   $s: set -euo pipefail"; else echo "FAIL $s lacks set -euo pipefail"; BAD=$((BAD + 1)); fi
done

# --- 7 flathub-check.sh ------------------------------------------------------------------------------------------------
api() {   # api VERSION... writes $WORK/api.json listing those versions (a few non-version entries too)
  python3 -I - "$@" > "$WORK/api.json" <<'PY'
import json, sys
rel = [{"version": v, "timestamp": "1", "type": "stable"} for v in sys.argv[1:]]
json.dump({"id": "io.github.nabbisen.Logolig", "releases": rel}, sys.stdout)
PY
}
chk() { ( LOGOLIG_FLATHUB_CHECK_TEST_URL="file://$WORK/api.json" LOGOLIG_FLATHUB_CHECK_TEST_SECONDS="${SECS:-1:2}" bash "$HERE/flathub-check.sh" "$@" ) > "$OUT" 2>&1; }
api 1.2.3 1.2.2 1.10.0; chk 1.10.0; ok $? "check: the tag is the newest release (1.10 is above 1.9: numeric, not text)"
api 1.2.3 1.2.2; chk 1.2.2; fail $? "check: an older tag is not the newest" "Flathub lists 1.2.3 as the newest release; 1.2.2 is not there yet"
api 1.2.2; chk 1.2.3; fail $? "check: the tag is not there yet" "1.2.3 is not there yet"
chk v1.2.3; fail $? "check: a bad tag text" "must look like X.Y.Z"
printf 'not json' > "$WORK/api.json"; chk 1.2.3; fail $? "check: an answer that is not JSON" "the answer is not the expected JSON"
printf '{"releases": []}' > "$WORK/api.json"; chk 1.2.3; fail $? "check: no release listed" "lists no release"
( LOGOLIG_FLATHUB_CHECK_TEST_URL="file://$WORK/missing.json" bash "$HERE/flathub-check.sh" 1.2.3 ) > "$OUT" 2>&1; fail $? "check: the API cannot be read" "could not read the newest release"
api 1.2.2; SECS=1:2 chk 1.2.3 --wait; fail $? "check --wait: gives up after the limit" "gave up after 2 seconds"
api 1.2.3; chk 1.2.3 --wait; ok $? "check --wait: returns at once when the tag is there"
# it appears while waiting: a background writer changes the file after a second
api 1.2.2; ( sleep 1; api 1.2.3 1.2.2 ) & SECS=1:5 chk 1.2.3 --wait; rc=$?; wait; ok $rc "check --wait: sees the tag appear"
bash "$HERE/flathub-check.sh" > "$OUT" 2>&1; fail $? "check: no argument is a usage error" "usage:"

# --- the repository's own scripts --------------------------------------------------------------------------------------
if command -v shellcheck >/dev/null; then
  if shellcheck "$HERE/flathub-update.sh" "$HERE/flathub-check.sh" "$HERE/flathub-update-test.sh" > "$OUT" 2>&1; then echo "ok   shellcheck"; else echo "FAIL shellcheck:"; cat "$OUT"; BAD=$((BAD + 1)); fi
else echo "skip shellcheck (not installed)"; fi

if [ "$BAD" = 0 ]; then echo "ALL FLATHUB-UPDATE CASES BEHAVE"; else echo "$BAD case(s) FAILED"; exit 1; fi
