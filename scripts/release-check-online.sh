#!/usr/bin/env bash
# release-check-online.sh: the release facts that exist only on GitHub or on crates.io, read-only (RFC 053, job B1).
# Usage: scripts/release-check-online.sh <mode> X.Y.Z [REPOSITORY_ROOT]   (the root defaults to the repository this script is in)
#   tag-verified      refs/tags/X.Y.Z on GitHub is an annotated tag object and GitHub reports its signature as verified
#   ci-green          the tag's commit has a completed successful run of ci.yml and of flatpak-upstream.yml, and nothing running
#                     or failed after it
#   screenshot-hash   every raw.githubusercontent.com URL of the MetaInfo at the tag has the SHA-256 of the same file at the tag
#   crates-state      for each crate of scripts/release-crates.txt: is X.Y.Z already on crates.io? (information; never a FAIL
#                     for "already published": the publisher compares and skips)
#   all               the four, in this order
# The repository (owner/name) is $GITHUB_REPOSITORY (set in Actions) or, when unset, the origin URL of the root. Output as
# release-check.sh: `ok   <check>` / `FAIL <check>: <what is wrong and what to do>`, the last line is the count; exit 0 only when
# every check passed, 1 when one failed, 2 for a wrong call (unknown mode, a version that is not X.Y.Z, a repository that is not
# owner/name).
# READ-ONLY: only GET requests. The network is reached through two functions, gh_api (`gh api PATH`) and http_get
# (`curl`), found on PATH, so that a test puts stubs first and never touches the network. The only credential is the one `gh`
# already has (its login or GITHUB_TOKEN); the script never prints a signature, a payload or a token, evaluates nothing from the data,
# and checks every sha, name and path taken from an answer against a strict pattern before it is used in a path, a URL or a file name.
# What it does not do: it does not change anything on GitHub or crates.io, and it does not check anything the files can say (that is
# release-check.sh). JSON is read with `python3 -I` (standard library), as in release-check.sh. Needs bash 4.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ORDER_FILE=scripts/release-crates.txt
METAINFO=packaging/linux/io.github.nabbisen.Logolig.metainfo.xml
CI_WORKFLOWS=(ci.yml flatpak-upstream.yml)
USER_AGENT='logolig-release-check (https://github.com/nabbisen/logolig)'
VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+$'
REPO_RE='^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$'
SHA_RE='^[0-9a-f]{40}$'

usage() { sed -n '2,/^# What it does not do/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//' >&2; exit 2; }

MODE=${1:-}
case "$MODE" in tag-verified|ci-green|screenshot-hash|crates-state|all) ;; *) usage ;; esac
[ $# -ge 2 ] && [ $# -le 3 ] || usage
VERSION=$2
grep -Eq "$VERSION_RE" <<<"$VERSION" || usage
ROOT=$(cd "${3:-$HERE/..}" 2>/dev/null && pwd) || { echo "release-check-online: the root '${3:-}' is not a directory" >&2; exit 2; }

REPO=${GITHUB_REPOSITORY:-}
if [ -z "$REPO" ]; then
  url=$(git -C "$ROOT" remote get-url origin 2>/dev/null || true)
  REPO=$(sed -nE 's#^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)([^/]+/[^/]+)$#\2#p' <<<"$url")
  REPO=${REPO%.git}
fi
if ! grep -Eq "$REPO_RE" <<<"$REPO" || [ "$REPO" = "." ] || grep -q '\.\.' <<<"$REPO"; then
  echo "release-check-online: the repository '${REPO:-none}' is not owner/name (set GITHUB_REPOSITORY, or give a root whose origin is on GitHub)" >&2; exit 2
fi

FAILS=0
TOTAL=0
ok()  { TOTAL=$((TOTAL + 1)); echo "ok   $1"; }
bad() { TOTAL=$((TOTAL + 1)); FAILS=$((FAILS + 1)); echo "FAIL $1: $2"; }

# --- the network, in two places ------------------------------------------------------------------------------------------------
# gh_api PATH: the answer's JSON in GH_OUT; on failure a short one-line reason in GH_ERR and a non-zero status. (Variables, not
# stdout: a command substitution would lose GH_ERR.)
GH_OUT=""
GH_ERR=""
gh_api() {
  local out errf rc code
  GH_OUT=""; GH_ERR=""
  command -v gh >/dev/null 2>&1 || { GH_ERR="the gh command is not installed"; return 1; }
  errf=$(mktemp) || { GH_ERR="no temporary file"; return 1; }
  out=$(gh api "$1" 2>"$errf"); rc=$?
  if [ "$rc" = 0 ]; then GH_OUT=$out; rm -f "$errf"; return 0; fi
  # gh puts GitHub's JSON answer on stdout and its own words on stderr: only the status code is kept, never the body
  code=$(printf '%s\n' "$out"; cat "$errf")
  code=$(grep -oE 'HTTP [0-9]{3}|"status": *"[0-9]{3}"' <<<"$code" | grep -oE '[0-9]{3}' | head -n 1)
  rm -f "$errf"
  GH_ERR=${code:+HTTP $code}; GH_ERR=${GH_ERR:-the request failed}
  return 1
}
# http_get URL OUTFILE: the body goes to OUTFILE, the HTTP status code (or 000) to stdout. Only https, also after a redirect; no -f,
# because 404 and 500 must be told apart. No identity but the User-Agent.
http_get() {
  local code
  command -v curl >/dev/null 2>&1 || { echo 000; return 0; }
  code=$(curl -sSL --proto '=https' --proto-redir '=https' --max-time 30 --max-filesize 50000000 \
    -H "User-Agent: $USER_AGENT" -o "$2" -w '%{http_code}' "$1" 2>/dev/null) || code=000
  case "$code" in [0-9][0-9][0-9]) echo "$code" ;; *) echo 000 ;; esac
}
json() { python3 -I -c "$1" "${@:2}" 2>/dev/null; }   # json PROGRAM [ARGUMENT...] < input: a one-line answer, or nothing

# --- the tag on GitHub ---------------------------------------------------------------------------------------------------------
TAG_TYPE=""; TAG_SHA=""; TAG_COMMIT=""; TAG_VERIFIED=""; TAG_REASON=""; TAG_ERR=""
load_tag() {
  [ -z "$TAG_ERR$TAG_TYPE" ] || return 0
  if ! gh_api "repos/$REPO/git/ref/tags/$VERSION"; then TAG_ERR="GitHub has no tag $VERSION ($GH_ERR); push the tag first"; return 0; fi
  read -r TAG_TYPE TAG_SHA <<<"$(json 'import json,sys; o=json.load(sys.stdin)["object"]; print(o["type"], o["sha"])' <<<"$GH_OUT")"
  if ! grep -Eq "$SHA_RE" <<<"$TAG_SHA" || [[ "$TAG_TYPE" != tag && "$TAG_TYPE" != commit ]]; then TAG_ERR="GitHub's answer for the tag $VERSION is not in the expected shape"; TAG_TYPE=""; return 0; fi
  if [ "$TAG_TYPE" = commit ]; then TAG_COMMIT=$TAG_SHA; return 0; fi
  if ! gh_api "repos/$REPO/git/tags/$TAG_SHA"; then TAG_ERR="the tag object could not be read ($GH_ERR)"; TAG_TYPE=""; return 0; fi
  read -r TAG_COMMIT TAG_VERIFIED TAG_REASON <<<"$(json 'import json,sys; d=json.load(sys.stdin); v=d.get("verification") or {}; print(d["object"]["sha"], str(v.get("verified")), v.get("reason") or "-")' <<<"$GH_OUT")"
  grep -Eq "$SHA_RE" <<<"$TAG_COMMIT" || { TAG_ERR="GitHub's answer for the tag object is not in the expected shape"; TAG_TYPE=""; TAG_COMMIT=""; return 0; }
  grep -Eq '^[A-Za-z_]+$' <<<"$TAG_REASON" || TAG_REASON="unreadable"
}

check_tag_verified() {
  load_tag
  if [ -n "$TAG_ERR" ]; then bad tag-verified "$TAG_ERR"; return; fi
  if [ "$TAG_TYPE" != tag ]; then bad tag-verified "refs/tags/$VERSION on GitHub points straight at a commit (a lightweight tag): an annotated, signed tag is required (git tag -s $VERSION)"; return; fi
  if [ "$TAG_VERIFIED" = True ]; then ok tag-verified
  else bad tag-verified "GitHub does not verify the signature of the tag $VERSION (reason: $TAG_REASON). Sign it with git tag -s, and register the signing key in the account's settings (SSH and GPG keys) so that GitHub shows it as Verified"; fi
}

# --- CI on the tag's commit ----------------------------------------------------------------------------------------------------
check_ci_green() {
  local wf verdict word detail
  load_tag
  if [ -n "$TAG_ERR" ]; then for wf in "${CI_WORKFLOWS[@]}"; do bad "ci-green $wf" "$TAG_ERR"; done; return; fi
  [ -n "$TAG_COMMIT" ] || { for wf in "${CI_WORKFLOWS[@]}"; do bad "ci-green $wf" "the tag's commit is unknown"; done; return; }
  for wf in "${CI_WORKFLOWS[@]}"; do
    if ! gh_api "repos/$REPO/actions/workflows/$wf/runs?head_sha=$TAG_COMMIT&per_page=100"; then bad "ci-green $wf" "the runs could not be read ($GH_ERR)"; continue; fi
    verdict=$(json '
import json, sys
sha = sys.argv[1]
runs = [r for r in json.load(sys.stdin).get("workflow_runs", []) if r.get("head_sha") == sha]
if not runs:
    print("none"); sys.exit()
key = lambda r: (r.get("created_at") or "", r.get("id") or 0)
open_ = [r for r in runs if r.get("status") != "completed"]
good = [r for r in runs if r.get("status") == "completed" and r.get("conclusion") == "success"]
if open_:
    print("running", len(open_)); sys.exit()
if not good:
    print("failed", ",".join(sorted({str(r.get("conclusion")) for r in runs}))); sys.exit()
last_good = max(good, key=key)
after = [r for r in runs if key(r) > key(last_good)]
if after:
    print("after", ",".join(sorted({str(r.get("conclusion")) for r in after}))); sys.exit()
print("success", len(good))
' "$TAG_COMMIT" <<<"$GH_OUT")
    read -r word detail <<<"$verdict"
    case "$word" in
      success) ok "ci-green $wf" ;;
      none)    bad "ci-green $wf" "no run of $wf on the release commit ${TAG_COMMIT:0:12}. The release commit changes the MetaInfo, so flatpak-upstream.yml must have run on it; start it with workflow_dispatch if it did not" ;;
      running) bad "ci-green $wf" "a run of $wf on ${TAG_COMMIT:0:12} is still running (${detail:-?}); wait for it" ;;
      failed)  bad "ci-green $wf" "no successful run of $wf on ${TAG_COMMIT:0:12} (conclusions: ${detail:-none})" ;;
      after)   bad "ci-green $wf" "a run of $wf on ${TAG_COMMIT:0:12} that did not succeed came after the last successful one (conclusions: ${detail:-?})" ;;
      *)       bad "ci-green $wf" "GitHub's answer about the runs of $wf is not in the expected shape" ;;
    esac
  done
}

# --- the screenshot at the tag -------------------------------------------------------------------------------------------------
check_screenshot_hash() {
  local mi="$ROOT/$METAINFO" url path code want have tmp urls n=0
  if [ ! -f "$mi" ]; then bad screenshot-hash "$METAINFO does not exist"; return; fi
  urls=$(grep -oE "https://raw\.githubusercontent\.com/$REPO/$VERSION/[^\"<[:space:]]+" "$mi" | sort -u || true)
  if [ -z "$urls" ]; then ok "screenshot-hash (the MetaInfo names no file at the tag: nothing to compare)"; return; fi
  tmp=$(mktemp) || { bad screenshot-hash "no temporary file"; return; }
  while IFS= read -r url; do
    n=$((n + 1))
    path=${url#"https://raw.githubusercontent.com/$REPO/$VERSION/"}
    if ! grep -Eq '^[A-Za-z0-9._/-]+$' <<<"$path" || grep -Eq '(^|/)\.\.?(/|$)' <<<"$path"; then bad "screenshot-hash $path" "the path is not a plain relative path; refused"; continue; fi
    if ! git -C "$ROOT" cat-file -e "refs/tags/$VERSION:$path" 2>/dev/null; then
      bad "screenshot-hash $path" "the file is not in the tag $VERSION of this clone (git fetch --tags?)"; continue
    fi
    want=$(git -C "$ROOT" cat-file blob "refs/tags/$VERSION:$path" | sha256sum | cut -d' ' -f1)
    code=$(http_get "$url" "$tmp")
    if [ "$code" != 200 ]; then bad "screenshot-hash $path" "$url answered $code (the tag may not be pushed yet)"; continue; fi
    have=$(sha256sum "$tmp" | cut -d' ' -f1)
    if [ "$have" = "$want" ]; then ok "screenshot-hash $path"
    else bad "screenshot-hash $path" "the file served at the tag has sha256 ${have:0:16}…, the file in the tag has ${want:0:16}…"; fi
  done <<<"$urls"
  rm -f "$tmp"
}

# --- crates.io -----------------------------------------------------------------------------------------------------------------
check_crates_state() {
  local f="$ROOT/$ORDER_FILE" line name tmp code seen
  if [ ! -f "$f" ]; then bad crates-state "$ORDER_FILE does not exist"; return; fi
  tmp=$(mktemp) || { bad crates-state "no temporary file"; return; }
  while IFS= read -r line; do
    line=${line%%#*}
    name=$(awk '{print $1}' <<<"$line")
    [ -n "$name" ] || continue
    if ! grep -Eq '^[a-z0-9_-]+$' <<<"$name"; then bad "crates-state $name" "not a crate name; refused"; continue; fi
    code=$(http_get "https://crates.io/api/v1/crates/$name/$VERSION" "$tmp")
    case "$code" in
      200)
        seen=$(json 'import json,sys; v=json.load(sys.stdin)["version"]; print(v["crate"], v["num"])' < "$tmp")
        if [ "$seen" = "$name $VERSION" ]; then ok "crates-state $name $VERSION: already published (the publisher will compare and skip)"
        else bad "crates-state $name $VERSION" "crates.io answered 200 but the answer names '${seen:-nothing readable}', so the registry's state is unknown"; fi ;;
      404) ok "crates-state $name $VERSION: not yet published" ;;
      *)   bad "crates-state $name $VERSION" "crates.io answered $code, so the registry's state is unknown" ;;
    esac
  done < "$f"
  rm -f "$tmp"
}

case "$MODE" in
  tag-verified)    check_tag_verified ;;
  ci-green)        check_ci_green ;;
  screenshot-hash) check_screenshot_hash ;;
  crates-state)    check_crates_state ;;
  all)             check_tag_verified; check_ci_green; check_screenshot_hash; check_crates_state ;;
esac
echo "release-check-online $MODE $VERSION: $TOTAL checks, $FAILS failed"
[ "$FAILS" = 0 ]
