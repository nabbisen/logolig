#!/usr/bin/env bash
# flathub-update.sh: prepare the Flathub update for a release tag (RFC 044). The owner commits; this script does not.
#
# Usage (run it from anywhere; it works on THIS repository, the one the script is in):
#   scripts/flathub-update.sh <tag> <flathub-checkout> [--build] [--patch <file>]                       the TAG MODE (the real update)
#   scripts/flathub-update.sh --candidate <X.Y.Z> <commit> <flathub-checkout> [--build] [--patch <file>]   the CANDIDATE MODE (a rehearsal)
#     <tag>              the release tag, X.Y.Z (no "v"), annotated, pushed to origin
#     <flathub-checkout> a clean git clone of https://github.com/flathub/io.github.nabbisen.Logolig on `master`
#     --build            afterwards: flatpak-builder (forced clean; its repository is under $XDG_CACHE_HOME or ~/.cache, so that the
#                        lint in the Flatpak Builder's sandbox, which does not see /tmp, can read it; removed at the end) and flatpak-builder-lint
#     --candidate        (RFC 053 D2) the release rehearsal: the version X.Y.Z of a release that is not tagged yet, and the full 40-hex hash
#                        of the commit that would be tagged. Everything is read from that commit exactly as the tag mode reads it from the
#                        tag (Cargo.lock, the MetaInfo release entry, every Cargo.toml for step 3b, the manifest edits, the generator, the
#                        build, the lint); only the checks ABOUT A TAG are skipped (exists, annotated, on origin, `tag -v`). It is chosen
#                        by this argument alone, there is no environment variable and no fallback: a tag run uses the tag mode, and a
#                        tag or a branch name given to --candidate, or a commit given to the tag mode, is an error. What it makes is
#                        never for taking: with --patch the file name must start with `flathub-rehearsal-`, and report.txt starts with
#                        the line `REHEARSAL: ...`. With --build, flatpak-builder gets a COPY of the checkout whose `tag:` line is removed
#                        (the tag does not exist yet, so it could not be fetched; the `commit:` line alone names the source); the
#                        patch and the lint of the manifest use the real checkout, which keeps its `tag:` line.
#
# What it does, in this order, stopping at the first failure with a plain message:
#   1. the tag: looks like X.Y.Z; exists here; is an annotated tag; is on origin with the same commit; the MetaInfo
#      at the tag has <release version="X.Y.Z"; `git tag -v` is run and its result printed (a key that is not in the
#      keyring, or an unsigned tag, is a warning; a BAD signature is an error);
#   2. the checkout: a clean git work tree, on `master`, whose origin is the Flathub repository of this application;
#   3. the manifest: exactly one `url:` line of the logolig git source, directly followed by exactly one `tag:` line
#      and one `commit:` line (anchored; fewer or more is an error). Nothing is written before every check has passed;
#   3b. the build line (RFC 051, RFC 053 D1): if the manifest builds `-p logolig-app` (or `--package logolig-app`), that token is to be
#      replaced by `-p logolig` on every such line, UNLESS the package `logolig-app` of the tag is the program: a `Cargo.toml` of
#      the tag has `name = "logolig-app"` in `[package]` AND a `[[bin]]` with `name = "logolig"` (1.33.0 and before). The fact relied
#      on: the old package built the binary `logolig` through an explicit `[[bin]]`; since 1.34.0 the package `logolig-app` is only a
#      stub (crates/app-retired) that has no such binary and sits BESIDE the program, which is the package `logolig`, so the mere
#      existence of a package of that name proves nothing. The manifests are read as TOML (python3, tomllib), so spacing and a name
#      on the next line do not matter; a manifest that cannot be read is an error, never a guess. Decided here, written in step 5;
#   4. the generator: flatpak-cargo-generator.py at the commit and sha256 pinned below, downloaded into a new
#      temporary directory, its hash compared BEFORE it runs, run with a pinned virtual environment and `python -I`
#      on the Cargo.lock OF THE TAG (`git show <tag>:Cargo.lock`, never the working tree's), from another directory;
#   5. only then are the manifest's tag and commit lines replaced (and, as in 3b, the build line) and cargo-sources.json written in
#      the checkout;
#   6. it prints the old and new tag and commit, a line `build line: -p logolig-app -> -p logolig (manifest line N)` for each build
#      line it changed (none when there is nothing to change), and `git diff --stat` of the checkout.
# It NEVER runs `git add`, `commit`, `push` or any `gh` command, uses no token, and writes no text for a commit or a
# pull request: you read the diff, then you commit and push or open the pull request yourself.
#
# TO CHANGE THE GENERATOR (a reviewed commit, never silently): pick a commit of flatpak/flatpak-builder-tools, fetch
# cargo/flatpak-cargo-generator.py at that commit into an empty directory, read it, run `sha256sum` on it, and edit
# GEN_COMMIT and GEN_SHA256 below (and PIP_PINS if its dependencies changed). Prove it with the 1.30.0 lock: its output
# must equal the cargo-sources.json that Flathub holds for 1.30.0 (RFC 044, report of job P1).
#
# TEST ONLY: the variable LOGOLIG_FLATHUB_TEST, a directory, is set by scripts/flathub-update-test.sh and by nothing
# else. When it is set, the generator is taken from <dir>/generator.py (a stand-in), its expected hash is the content of
# <dir>/sha256 if that file exists (else the pinned GEN_SHA256, which the stand-in does not match), and the system
# python3 is used instead of a virtual environment (no network). Unset, none of this exists: the pinned path is the
# only path. When it is set, one WARNING line says so on stderr, right after the arguments are checked.
set -euo pipefail

# --- pinned (see "TO CHANGE THE GENERATOR") --------------------------------------------------------------------------
GEN_COMMIT=9d86d336a39b9af38b86f114b6ce5820fe260f91   # flatpak/flatpak-builder-tools, master on 2026-12-12
GEN_SHA256=0a2db6be87d75910facef28ab46d4d6460802e8419ab850d0caa6a364d26b380   # cargo/flatpak-cargo-generator.py there
GEN_URL="https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/$GEN_COMMIT/cargo/flatpak-cargo-generator.py"
# The generator's Python dependencies (aiohttp, PyYAML, tomlkit and what aiohttp needs): exact versions, wheels only
# (no build step runs), installed into a virtual environment inside the scratch directory. Not hash-pinned: the wheel
# files differ by platform.
PIP_PINS=(aiohttp==3.14.5 aiohappyeyeballs==2.7.1 aiosignal==1.4.0 attrs==26.1.0 frozenlist==1.8.0 idna==3.22
  multidict==7.2.1 propcache==0.5.4 yarl==1.25.1 PyYAML==6.0.4 tomlkit==0.15.3)
# --- this project and its Flathub repository -------------------------------------------------------------------------
METAINFO=packaging/linux/io.github.nabbisen.Logolig.metainfo.xml
MANIFEST=io.github.nabbisen.Logolig.yml
SOURCES=cargo-sources.json
SOURCE_URL=https://github.com/nabbisen/logolig.git
FLATHUB_ORIGIN_RE='^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)flathub/io\.github\.nabbisen\.Logolig(\.git)?/?$'

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
die() { echo "flathub-update: $1" >&2; exit 1; }
usage() { echo "usage: $0 <tag> <flathub-checkout> [--build] [--patch <file>]   or   $0 --candidate <X.Y.Z> <commit> <flathub-checkout> [--build] [--patch <file>]" >&2; exit 2; }

MODE=tag
CANDIDATE_COMMIT=""
if [ "${1:-}" = --candidate ]; then
  MODE=candidate
  [ $# -ge 4 ] || usage
  TAG=$2
  CANDIDATE_COMMIT=$3
  CHECKOUT=$4
  shift 4
else
  [ $# -ge 2 ] || usage
  TAG=$1
  CHECKOUT=$2
  shift 2
fi
BUILD=no
PATCH=""
while [ $# -gt 0 ]; do
  case "$1" in
    --build) BUILD=yes; shift ;;
    --patch) [ $# -ge 2 ] || usage; PATCH=$2; shift 2 ;;
    *) usage ;;
  esac
done

# A set test variable replaces the pinned generator and its hash: say so, loudly, before anything else (the owner's
# own shell is the only way it can be set, but a tool that checks a download must not be quietly told not to).
if [ -n "${LOGOLIG_FLATHUB_TEST:-}" ]; then
  echo "WARNING: LOGOLIG_FLATHUB_TEST is set: the stand-in generator is used, not the pinned one" >&2
fi

# --patch: refused before anything is read or written if its place is not usable (RFC 050)
if [ -n "$PATCH" ]; then
  [ -d "$(dirname "$PATCH")" ] || die "the directory of the patch file does not exist: $(dirname "$PATCH")"
  PATCH="$(cd "$(dirname "$PATCH")" && pwd)/$(basename "$PATCH")"
  REPORT="$(dirname "$PATCH")/report.txt"
  case "$MODE:$(basename "$PATCH")" in
    candidate:flathub-rehearsal-*) ;;
    candidate:*) die "the patch of a candidate must be named flathub-rehearsal-*: it is never for taking, and its name must say so" ;;
    tag:*rehearsal*) die "the patch of a tag must not be named like a rehearsal: use the tag mode only for a real tag" ;;
  esac
  [ ! -e "$PATCH" ] || die "the patch file $PATCH already exists (it is not overwritten)"
  [ ! -e "$REPORT" ] || die "the report file $REPORT already exists (it is not overwritten)"
fi

# 1. The tag (the tag mode) or the candidate commit (the candidate mode) ------------------------------------------------
grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' <<<"$TAG" || die "the tag '$TAG' must look like X.Y.Z (three numbers, no 'v')"
SIG_STATE="not verified here"
if [ "$MODE" = tag ]; then
  REV=$TAG
  git -C "$ROOT" rev-parse --verify --quiet "refs/tags/$TAG" >/dev/null || die "the tag $TAG does not exist in this repository"
  [ "$(git -C "$ROOT" cat-file -t "refs/tags/$TAG")" = tag ] || die "the tag $TAG is not an annotated tag (it is a lightweight tag); releases use annotated, signed tags"
  TAG_COMMIT=$(git -C "$ROOT" rev-parse "refs/tags/$TAG^{commit}")
  REMOTE_LINES=$(git -C "$ROOT" ls-remote --tags origin "refs/tags/$TAG" "refs/tags/$TAG^{}") || die "could not read the tags of origin (git ls-remote origin failed)"
  REMOTE_COMMIT=$(awk -v ref="refs/tags/$TAG^{}" '$2 == ref { print $1 }' <<<"$REMOTE_LINES")
  [ -n "$REMOTE_LINES" ] || die "the tag $TAG is not on origin: push the tag to origin first"
  [ -n "$REMOTE_COMMIT" ] || die "the tag $TAG on origin is not an annotated tag"
  [ "$REMOTE_COMMIT" = "$TAG_COMMIT" ] || die "the tag $TAG points to $TAG_COMMIT here and to $REMOTE_COMMIT on origin"
else
  # Only the checks ABOUT A TAG are skipped. The commit must be a full hash of a commit of this repository: a tag name, a branch name
  # or a short hash is refused, so that a tag can never reach this mode by "the tag is missing, use the commit".
  REV=$CANDIDATE_COMMIT
  grep -Eq '^[0-9a-f]{40}$' <<<"$CANDIDATE_COMMIT" || die "the candidate must be a full 40-hex commit hash (a tag or a branch name is refused: a tag run uses the tag mode)"
  [ "$(git -C "$ROOT" cat-file -t "$CANDIDATE_COMMIT" 2>/dev/null || true)" = commit ] || die "the candidate $CANDIDATE_COMMIT is not a commit of this repository"
  TAG_COMMIT=$CANDIDATE_COMMIT
fi
if [ "$MODE" = tag ]; then AT="the tag"; HAS="the tag $TAG"; else AT="the candidate commit"; HAS="the candidate commit"; fi
RELEASE_RE="<release[[:space:]]+[^>]*version=\"${TAG//./\\.}\""
META=$(git -C "$ROOT" show "$REV:$METAINFO" 2>/dev/null || true)   # captured: `grep -q` in a pipe would SIGPIPE `git show` under pipefail
grep -Eq "$RELEASE_RE" <<<"$META" || die "the MetaInfo at $AT ($METAINFO) has no <release version=\"$TAG\": the release procedure puts it there before the tag"
git -C "$ROOT" cat-file -e "$REV:Cargo.lock" 2>/dev/null || die "$HAS has no Cargo.lock"
if [ "$MODE" = tag ]; then
  echo "tag $TAG -> $TAG_COMMIT (annotated, on origin, MetaInfo has the release)"
  if VERIFY=$(git -C "$ROOT" tag -v "$TAG" 2>&1); then
    echo "signature: verified"
    SIG_STATE=verified
  elif grep -q 'BAD signature' <<<"$VERIFY"; then
    die "the signature of the tag $TAG is BAD: $(grep 'BAD signature' <<<"$VERIFY" | head -1)"
  else
    echo "WARNING: the signature of the tag $TAG could not be verified here ($(tail -1 <<<"$VERIFY")); a key missing from the keyring looks like this" >&2
  fi
else
  SIG_STATE="none (a candidate commit has no tag)"
  echo "REHEARSAL: candidate $TAG -> commit $TAG_COMMIT (MetaInfo has the release); there is no tag to check, nothing here is for taking"
fi

# 2. The checkout ----------------------------------------------------------------------------------------------------
[ -d "$CHECKOUT" ] || die "the Flathub checkout '$CHECKOUT' is not a directory"
CHECKOUT=$(cd "$CHECKOUT" && pwd)
TOP=$(git -C "$CHECKOUT" rev-parse --show-toplevel 2>/dev/null) || die "'$CHECKOUT' is not a git work tree"
[ "$TOP" = "$CHECKOUT" ] || die "'$CHECKOUT' is inside a git work tree but is not its top ($TOP)"
[ -z "$(git -C "$CHECKOUT" status --porcelain)" ] || die "the Flathub checkout is not clean (git status shows changes): commit or discard them first"
BRANCH=$(git -C "$CHECKOUT" symbolic-ref --quiet --short HEAD || true)
[ "$BRANCH" = master ] || die "the Flathub checkout must be on master (it is on '${BRANCH:-a detached HEAD}')"
ORIGIN=$(git -C "$CHECKOUT" remote get-url origin 2>/dev/null || true)
grep -Eq "$FLATHUB_ORIGIN_RE" <<<"$ORIGIN" || die "the origin of the checkout ('${ORIGIN:-none}') is not the Flathub repository of this application (flathub/io.github.nabbisen.Logolig)"
echo "checkout $CHECKOUT (clean, master, origin $ORIGIN); it is not updated from the remote: pull it first if it is old"

# 3. The manifest: nothing is written yet ----------------------------------------------------------------------------
M="$CHECKOUT/$MANIFEST"
[ -f "$M" ] || die "the manifest $MANIFEST is not in the checkout"
[ -f "$CHECKOUT/$SOURCES" ] || die "$SOURCES is not in the checkout"
count() { grep -Ec -- "$1" "$M" || true; }
URL_RE="^[[:space:]]+url:[[:space:]]+${SOURCE_URL//./\\.}[[:space:]]*\$"
TAG_RE='^[[:space:]]+tag:[[:space:]]+[0-9]+\.[0-9]+\.[0-9]+[[:space:]]*$'
COMMIT_RE='^[[:space:]]+commit:[[:space:]]+[0-9a-f]{40}[[:space:]]*$'
n=$(count "$URL_RE");    [ "$n" = 1 ] || die "the manifest has $n lines 'url: $SOURCE_URL' (exactly 1 expected)"
n=$(count "$TAG_RE");    [ "$n" = 1 ] || die "the manifest has $n lines 'tag: X.Y.Z' (exactly 1 expected)"
n=$(count "$COMMIT_RE"); [ "$n" = 1 ] || die "the manifest has $n lines 'commit: <40 hex>' (exactly 1 expected)"
URL_LINE=$(grep -En -- "$URL_RE" "$M" | cut -d: -f1)
[ "$(sed -n "$((URL_LINE + 1))p" "$M" | grep -Ec -- "$TAG_RE" || true)" = 1 ] && [ "$(sed -n "$((URL_LINE + 2))p" "$M" | grep -Ec -- "$COMMIT_RE" || true)" = 1 ] \
  || die "the 'tag:' and 'commit:' lines are not directly under the 'url: $SOURCE_URL' line of the logolig source"
OLD_TAG=$(sed -n "$((URL_LINE + 1))p" "$M" | sed -E 's/^[[:space:]]+tag:[[:space:]]+([0-9.]+)[[:space:]]*$/\1/')
OLD_COMMIT=$(sed -n "$((URL_LINE + 2))p" "$M" | sed -E 's/^[[:space:]]+commit:[[:space:]]+([0-9a-f]+)[[:space:]]*$/\1/')

# 3b. RFC 051: the package of the program was renamed from logolig-app to logolig. The Flathub manifest builds it with `-p logolig-app`.
# That token is replaced by `-p logolig`, together with the tag and commit lines (step 5), unless the package logolig-app of the tag IS
# the program (see the header): the patch shows the change and the report names it. A package logolig-app that builds no `logolig`
# binary is the retired stub of 1.34.0, which sits beside the program: building it would give no program at all (RFC 053 D1).
# is_app_program TOML-TEXT: 0 = a package named logolig-app with a [[bin]] named logolig; 1 = not that; 2 = unreadable.
is_app_program() {
  python3 -I -c '
import sys
try:
    import tomllib
    d = tomllib.loads(sys.stdin.read())
    pkg = d.get("package")
    if isinstance(pkg, dict) and pkg.get("name") == "logolig-app" and any(isinstance(b, dict) and b.get("name") == "logolig" for b in (d.get("bin") or [])):
        sys.exit(0)
    sys.exit(1)
except SystemExit:
    raise
except Exception:
    sys.exit(2)
' <<<"$1"
}
BUILD_RE='(-p|--package)([[:space:]=]+)logolig-app([[:space:]]|$)'
BUILD_LINES=$(grep -nE -- "$BUILD_RE" "$M" | cut -d: -f1 || true)
BUILD_TEXT=""   # one `build line: ...` line per changed line, for the summary and the report
SED_BUILD=()
if [ -n "$BUILD_LINES" ]; then
  app_is_program=no
  while IFS= read -r f; do
    toml=$(git -C "$ROOT" show "$REV:$f") || die "could not read $f at $AT"   # captured: `grep -q` in a pipe would SIGPIPE `git show` under pipefail
    rc=0; is_app_program "$toml" || rc=$?
    case $rc in
      0) app_is_program=yes; break ;;
      1) ;;
      *) die "could not read $f at $AT as a Cargo manifest (python3 with tomllib, 3.11 or newer, is needed): nothing was changed" ;;
    esac
  done < <(git -C "$ROOT" ls-tree -r --name-only "$REV" | grep -E '(^|/)Cargo\.toml$')
  if [ "$app_is_program" = no ]; then
    while IFS= read -r n; do
      old=$(sed -n "${n}p" "$M" | grep -oE '(-p|--package)[[:space:]=]+logolig-app' | head -1)
      BUILD_TEXT+="${BUILD_TEXT:+$'\n'}build line: $old -> ${old%logolig-app}logolig (manifest line $n)"
      SED_BUILD+=(-e "${n}s/$BUILD_RE/\\1\\2logolig\\3/g")
    done <<<"$BUILD_LINES"
  fi
fi

# 4. The generator ---------------------------------------------------------------------------------------------------
SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/flathub-update.XXXXXX")
REPO_DIR=""   # --build only: the OSTree repository, under the cache directory (see "--build" below); the trap removes it too
trap 'rm -rf "$SCRATCH" ${REPO_DIR:+"$REPO_DIR"}' EXIT
mkdir "$SCRATCH/gen" "$SCRATCH/work" "$SCRATCH/cache"
if [ -n "${LOGOLIG_FLATHUB_TEST:-}" ]; then
  gen_url="file://$LOGOLIG_FLATHUB_TEST/generator.py"
  want_sha=$GEN_SHA256
  [ -f "$LOGOLIG_FLATHUB_TEST/sha256" ] && want_sha=$(cat "$LOGOLIG_FLATHUB_TEST/sha256")
  PY=$(command -v python3)
else
  gen_url=$GEN_URL
  want_sha=$GEN_SHA256
fi
curl --fail --silent --show-error --max-time 120 --output "$SCRATCH/gen/flatpak-cargo-generator.py" "$gen_url" || die "could not download the generator from $gen_url"
have_sha=$(sha256sum "$SCRATCH/gen/flatpak-cargo-generator.py" | cut -d' ' -f1)
[ "$have_sha" = "$want_sha" ] || die "the generator's sha256 ($have_sha) does not match the pinned one ($want_sha): nothing was run"
echo "generator: flatpak-builder-tools $GEN_COMMIT, sha256 $have_sha (matches)"
if [ -z "${LOGOLIG_FLATHUB_TEST:-}" ]; then
  python3 -m venv "$SCRATCH/venv" || die "could not create a virtual environment (python3 -m venv)"
  "$SCRATCH/venv/bin/python" -I -m pip install --quiet --disable-pip-version-check --only-binary=:all: --no-deps "${PIP_PINS[@]}" \
    || die "could not install the generator's pinned Python dependencies"
  PY="$SCRATCH/venv/bin/python"
fi
git -C "$ROOT" show "$REV:Cargo.lock" > "$SCRATCH/work/Cargo.lock"
# From the work directory, so that nothing is run from inside the downloaded directory; its git cache is in the scratch.
( cd "$SCRATCH/work" && XDG_CACHE_HOME="$SCRATCH/cache" "$PY" -I "$SCRATCH/gen/flatpak-cargo-generator.py" Cargo.lock -o cargo-sources.json ) \
  || die "the generator failed (its output is above); nothing was changed in the checkout"
[ -s "$SCRATCH/work/cargo-sources.json" ] || die "the generator wrote no $SOURCES; nothing was changed in the checkout"

# 5. Write: the tag and commit lines (and the build line, 3b) of the manifest and the sources file -----------------------------------------------------------
NEW_COMMIT=$TAG_COMMIT
sed -E -e "$((URL_LINE + 1))s/^([[:space:]]+tag:[[:space:]]+)[0-9.]+([[:space:]]*)\$/\1$TAG\2/" \
       -e "$((URL_LINE + 2))s/^([[:space:]]+commit:[[:space:]]+)[0-9a-f]{40}([[:space:]]*)\$/\1$NEW_COMMIT\2/" \
       ${SED_BUILD[@]+"${SED_BUILD[@]}"} "$M" > "$SCRATCH/manifest.new"
cat "$SCRATCH/manifest.new" > "$M"
cat "$SCRATCH/work/cargo-sources.json" > "$CHECKOUT/$SOURCES"

# finish STATE: with --patch, the patch (git diff of the checkout) and report.txt next to it; STATE is what the build part found
finish() {
  [ -n "$PATCH" ] || return 0
  git -C "$CHECKOUT" diff --no-color --no-ext-diff > "$PATCH" || die "could not write the patch $PATCH"
  [ -s "$PATCH" ] || { rm -f "$PATCH"; die "the update changes nothing in the checkout (the Flathub repository may already hold the tag $TAG): no patch was written"; }
  {
    [ "$MODE" != candidate ] || echo "REHEARSAL: this patch is for a candidate commit, not for a tag; do not take it"
    echo "Flathub update prepared by scripts/flathub-update.sh (RFC 050); facts only, no text for Flathub"
    echo "tag: $OLD_TAG -> $TAG"
    echo "commit: $OLD_COMMIT -> $NEW_COMMIT"
    [ -z "$BUILD_TEXT" ] || echo "$BUILD_TEXT"
    echo "tag signature: $SIG_STATE"
    [ "$MODE" != candidate ] || echo "build: from a copy of the manifest without its tag: line (the tag does not exist yet); the commit: line names the source"
    echo "flathub base: $(git -C "$CHECKOUT" rev-parse HEAD)"
    if [ -n "${LOGOLIG_FLATHUB_TEST:-}" ]; then echo "generator: a stand-in (test)"; else echo "generator: flatpak-builder-tools $GEN_COMMIT, sha256 $have_sha"; fi
    echo "$SOURCES sha256: $(sha256sum "$CHECKOUT/$SOURCES" | cut -d' ' -f1)"
    echo "build and lint: $1"
    echo "patch sha256: $(sha256sum "$PATCH" | cut -d' ' -f1)"
  } > "$REPORT"
  echo "patch:  $PATCH"
  echo "report: $REPORT"
}

# 6. What changed ----------------------------------------------------------------------------------------------------
echo
echo "tag:    $OLD_TAG -> $TAG"
echo "commit: $OLD_COMMIT -> $NEW_COMMIT"
[ -z "$BUILD_TEXT" ] || echo "$BUILD_TEXT"
echo
git -C "$CHECKOUT" diff --stat
echo
if [ "$MODE" = candidate ]; then
  echo "REHEARSAL: nothing was staged or committed, and nothing here is for taking: it is for a candidate commit, not for a tag."
else
  echo "Nothing was staged or committed. Read the diff (git -C '$CHECKOUT' diff $MANIFEST), then commit and push or open the pull request yourself."
fi

# --build: flatpak-builder in the scratch directory, then the lint --------------------------------------------------
if [ "$BUILD" != yes ]; then finish "not run"; exit 0; fi
echo
echo "== build =="
command -v flatpak-builder >/dev/null || die "flatpak-builder is not installed: the build was not run"
# No --install: the build goes to a repository of its own, not into your Flatpak installation. The repository is NOT in the
# scratch directory (which is under ${TMPDIR:-/tmp}): the lint may run in the Flatpak Builder's sandbox (below), which sees the
# home but not the host's /tmp ("Could not find repo directory"). It is made under the cache directory, which the trap removes.
mkdir -p "${XDG_CACHE_HOME:-${HOME:?}/.cache}" || die "could not make the cache directory for the repository"
REPO_DIR=$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/flathub-update.XXXXXX") || die "could not make a repository directory under the cache directory"
REPO="$REPO_DIR/repo"
BUILD_M=$M
if [ "$MODE" = candidate ]; then
  # The tag of a candidate does not exist yet, so flatpak-builder could not fetch it: it builds a COPY of the checkout (the files the
  # manifest names sit next to it) whose `tag:` line is removed, so the `commit:` line alone names the source. The real checkout, the
  # patch and the manifest lint keep the `tag:` line.
  mkdir "$SCRATCH/candidate-copy"
  ( cd "$CHECKOUT" && tar --exclude=.git -cf - . ) | ( cd "$SCRATCH/candidate-copy" && tar -xf - ) || die "could not copy the checkout for the candidate build"
  BUILD_M="$SCRATCH/candidate-copy/$MANIFEST"
  sed -i "$((URL_LINE + 1))d" "$BUILD_M"
  [ "$(grep -Ec -- "$TAG_RE" "$BUILD_M" || true)" = 0 ] && [ "$(grep -Ec -- "$COMMIT_RE" "$BUILD_M" || true)" = 1 ] || die "the candidate copy of the manifest is not as expected (no tag: line, one commit: line)"
fi
( cd "$SCRATCH" && flatpak-builder --user --install-deps-from=flathub --force-clean --state-dir="$SCRATCH/state" \
    --repo="$REPO" "$SCRATCH/build" "$BUILD_M" ) || die "the build failed (its output is above)"
echo "== lint =="
if command -v flatpak-builder-lint >/dev/null; then
  LINT=(flatpak-builder-lint)
elif command -v flatpak >/dev/null && flatpak info org.flatpak.Builder >/dev/null 2>&1; then
  LINT=(flatpak run --command=flatpak-builder-lint org.flatpak.Builder)
else
  echo "flatpak-builder-lint is not available here; the repository is deleted with the scratch files, so run the build and then:"
  echo "  flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest '$M'"
  echo "  flatpak run --command=flatpak-builder-lint org.flatpak.Builder repo <the repository of your build>"
  finish "the build passed; the lint is not available here"
  exit 0
fi
rc=0
"${LINT[@]}" manifest "$M" || rc=1
repo_rc=0
repo_out=$("${LINT[@]}" repo "$REPO" 2>&1) || repo_rc=$?
echo "$repo_out"
if [ "$repo_rc" != 0 ] && grep -q 'Could not find repo directory' <<<"$repo_out"; then
  rc=1
  echo "flathub-update: the lint could not read its repository (a sandbox that does not see $REPO); give it a cache directory the sandbox sees, e.g. XDG_CACHE_HOME under your home" >&2
elif [ "$repo_rc" != 0 ]; then
  # A local build always shows two findings about screenshots (Flathub's own build mirrors them; the unchanged manifest
  # at 1.30.0 shows the same two): they are named and set aside, and any other error still fails.
  other=$(python3 -I -c '
import json, sys
known = {"appstream-external-screenshot-url", "appstream-screenshots-not-mirrored-in-ostree"}
print("\n".join(e for e in json.load(sys.stdin).get("errors", []) if e not in known))
' <<<"$repo_out" 2>/dev/null) || other="(the lint output of the repository is not the expected JSON)"
  if [ -n "$other" ]; then
    rc=1
    echo "flathub-update: the repository lint reports, besides the two screenshot findings of every local build: $other" >&2
  else
    echo "note: the repository lint reports only appstream-external-screenshot-url and appstream-screenshots-not-mirrored-in-ostree, the two findings of every local build (Flathub's own build mirrors the screenshots)."
  fi
fi
[ "$rc" = 0 ] || die "flatpak-builder-lint reported problems (its output is above)"
echo "build and lint: ok"
finish ok
