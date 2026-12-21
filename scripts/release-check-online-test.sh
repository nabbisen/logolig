#!/usr/bin/env bash
# release-check-online-test.sh: shows that scripts/release-check-online.sh can fail for each of its checks and passes the good case,
# without touching the network (RFC 053, job B1). `gh` and `curl` are small stubs in a temporary directory placed FIRST on PATH; they
# answer from fixture files by API path or URL, record every call, and note any request they were not given an answer for. The test
# fails if a stub was asked something unexpected, if any call was not a plain GET, and if the script ever used another identity than
# its User-Agent. A fixture git repository (a tag with a screenshot file) stands for the clone; the order file is the real format.
# RELEASE_CHECK_ONLINE_SCRIPT (a path) replaces the script under test: it is how the cases were shown red against an empty script.
# Exit 0 only when every case behaves.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
CHECK=${RELEASE_CHECK_ONLINE_SCRIPT:-$HERE/release-check-online.sh}
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
BAD=0
V=1.2.3
REPO=nabbisen/logolig
TAGSHA=1111111111111111111111111111111111111111
COMMIT=2222222222222222222222222222222222222222
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.org GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.org
git() { command git -c init.defaultBranch=main -c commit.gpgsign=false -c tag.gpgsign=false -c advice.detachedHead=false "$@"; }

# --- the stubs --------------------------------------------------------------------------------------------------------------------
BIN=$WORK/bin; mkdir -p "$BIN"
LOG=$WORK/calls.log; UNEXPECTED=$WORK/unexpected.log; : > "$LOG"; : > "$UNEXPECTED"
cat > "$BIN/gh" <<'STUB'
#!/usr/bin/env bash
echo "gh $*" >> "$STUB_LOG"
if [ "$#" != 2 ] || [ "$1" != api ]; then echo "gh $*" >> "$STUB_UNEXPECTED"; echo "gh: the stub only answers: gh api PATH" >&2; exit 1; fi
key=$(sed 's/[^A-Za-z0-9._-]/_/g' <<<"$2")
if [ -f "$STUB_FIX/gh/$key" ]; then cat "$STUB_FIX/gh/$key"; exit 0; fi
if [ -f "$STUB_FIX/gh/$key.404" ]; then echo "gh: Not Found (HTTP 404)" >&2; exit 1; fi
echo "gh api $2" >> "$STUB_UNEXPECTED"; echo "gh: no answer for $2" >&2; exit 1
STUB
cat > "$BIN/curl" <<'STUB'
#!/usr/bin/env bash
echo "curl $*" >> "$STUB_LOG"
out=""; url=""; want_code=no
while [ $# -gt 0 ]; do
  case "$1" in -o) out=$2; shift 2 ;; -w) want_code=yes; shift 2 ;; -H|--proto|--proto-redir|--max-time|--max-filesize) shift 2 ;; https://*) url=$1; shift ;; *) shift ;; esac
done
key=$(sed 's/[^A-Za-z0-9._-]/_/g' <<<"$url")
if [ -z "$out" ] || [ -z "$url" ] || [ ! -f "$STUB_FIX/http/$key.code" ]; then echo "curl $url" >> "$STUB_UNEXPECTED"; exit 6; fi
if [ -f "$STUB_FIX/http/$key.body" ]; then cp "$STUB_FIX/http/$key.body" "$out"; else : > "$out"; fi
[ "$want_code" = yes ] && cat "$STUB_FIX/http/$key.code"
exit 0
STUB
chmod +x "$BIN/gh" "$BIN/curl"
export STUB_LOG="$LOG" STUB_UNEXPECTED="$UNEXPECTED"
export PATH="$BIN:$PATH"

# --- the fixture clone: a repository with a MetaInfo, a screenshot, the order file and the annotated tag $V -----------------------
CLONE=$WORK/clone
mkdir -p "$CLONE/packaging/linux" "$CLONE/docs/assets" "$CLONE/scripts"
printf '\x89PNG fixture screenshot bytes\n' > "$CLONE/docs/assets/screenshot-01.png"
cat > "$CLONE/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml" <<EOF
<component>
  <screenshots><screenshot type="default"><image type="source">https://raw.githubusercontent.com/$REPO/$V/docs/assets/screenshot-01.png</image></screenshot></screenshots>
  <releases><release version="$V" date="2026-12-21"/></releases>
</component>
EOF
printf '# fixture\nlogolig-core\nlogolig-i18n\nlogolig\nlogolig-app last   # the retired stub\n' > "$CLONE/scripts/release-crates.txt"
git -C "$CLONE" init -q; git -C "$CLONE" add -A; git -C "$CLONE" commit -q -m release; git -C "$CLONE" tag -a "$V" -m "$V"
git -C "$CLONE" remote add origin "https://github.com/$REPO.git"

# --- fixture answers --------------------------------------------------------------------------------------------------------------
key() { echo "${1//[^A-Za-z0-9._-]/_}"; }
FIX=""
newfix() {   # newfix: a fresh answer set describing the good world; sets FIX
  FIX=$(mktemp -d "$WORK/fix.XXXXXX"); mkdir -p "$FIX/gh" "$FIX/http"
  export STUB_FIX=$FIX
  gh_put "repos/$REPO/git/ref/tags/$V" "{\"ref\":\"refs/tags/$V\",\"object\":{\"sha\":\"$TAGSHA\",\"type\":\"tag\"}}"
  gh_put "repos/$REPO/git/tags/$TAGSHA" "{\"sha\":\"$TAGSHA\",\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":true,\"reason\":\"valid\",\"signature\":\"SECRET-SIGNATURE\",\"payload\":\"SECRET-PAYLOAD\"}}"
  runs ci.yml '[{"id":10,"status":"completed","conclusion":"success","created_at":"2026-12-21T10:00:00Z"}]'
  runs flatpak-upstream.yml '[{"id":11,"status":"completed","conclusion":"success","created_at":"2026-12-21T10:01:00Z"}]'
  http_put "https://raw.githubusercontent.com/$REPO/$V/docs/assets/screenshot-01.png" 200 "$CLONE/docs/assets/screenshot-01.png"
  for c in logolig-core logolig-i18n logolig logolig-app; do crate_not_published $c; done
}
gh_put() { printf '%s' "$2" > "$FIX/gh/$(key "$1")"; }                        # gh_put PATH BODY
gh_404() { : > "$FIX/gh/$(key "$1").404"; }                                    # gh_404 PATH
http_put() { printf '%s' "$2" > "$FIX/http/$(key "$1").code"; [ -z "${3:-}" ] || cp "$3" "$FIX/http/$(key "$1").body"; }   # http_put URL CODE [BODYFILE]
runs() {   # runs WORKFLOW JSON-ARRAY: the runs on the release commit
  local arr; arr=$(python3 -I -c 'import json,sys; print(json.dumps({"workflow_runs":[dict(r, head_sha=sys.argv[2]) for r in json.loads(sys.argv[1])]}))' "$2" "${3:-$COMMIT}")
  gh_put "repos/$REPO/actions/workflows/$1/runs?head_sha=$COMMIT&per_page=100" "$arr"
}
crate_url() { echo "https://crates.io/api/v1/crates/$1/$V"; }
crate_published() { local f; f=$(mktemp "$WORK/crate.XXXXXX"); printf '{"version":{"crate":"%s","num":"%s"}}' "${2:-$1}" "${3:-$V}" > "$f"; http_put "$(crate_url "$1")" 200 "$f"; }
crate_not_published() { http_put "$(crate_url "$1")" 404; }

OUT=$WORK/out.txt
run() { local rc=0; ( cd "$WORK" && GITHUB_REPOSITORY="${REPO_ENV-$REPO}" "$CHECK" "$@" ) > "$OUT" 2>&1 || rc=$?; return $rc; }
pass() {   # pass NAME ARGS...: exit 0, no FAIL line, a count line with 0 failed
  local name=$1; shift; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 0 ] && tail -n 1 "$OUT" | grep -q ' checks, 0 failed$' && ! grep -q '^FAIL' "$OUT"; then echo "ok   $name"
  else echo "FAIL $name (status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
}
fail() {   # fail NAME WANTED-TEXT ARGS...
  local name=$1 want=$2; shift 2; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 1 ] && grep -E '^FAIL ' "$OUT" | grep -qF -- "$want" && tail -n 1 "$OUT" | grep -Eq ' checks, [1-9][0-9]* failed$'; then echo "ok   $name"
  else echo "FAIL $name (wanted status 1 and a FAIL line with '$want', status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
}
has() { if grep -qF -- "$2" "$OUT"; then echo "ok   $1"; else echo "FAIL $1 (no '$2' in the output):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi; }
usage() {  # usage NAME ARGS...: exit 2 and the usage text
  local name=$1; shift; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 2 ]; then echo "ok   $name"; else echo "FAIL $name (wanted status 2, status $rc):"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
}

# --- usage -----------------------------------------------------------------------------------------------------------------------
newfix
usage "no mode is a usage error"
usage "an unknown mode is a usage error" frobnicate $V "$CLONE"
usage "a missing version is a usage error" tag-verified
usage "a malformed version (1.2) is a usage error" tag-verified 1.2 "$CLONE"
usage "a malformed version (v1.2.3) is a usage error" tag-verified v1.2.3 "$CLONE"
usage "a version with text after it is a usage error" tag-verified '1.2.3;ls' "$CLONE"
for bad_repo in 'a/b/c' '../x' 'x/..' 'no-slash' 'o/n;ls' 'o/n n'; do
  REPO_ENV=$bad_repo usage "a malformed repository '$bad_repo' is a usage error" tag-verified $V "$CLONE"
done
REPO_ENV='' usage "no GITHUB_REPOSITORY and an origin that is not on GitHub is a usage error" tag-verified $V "$(mktemp -d "$WORK/nogit.XXXXXX")"
# the repository can come from the origin URL
REPO_ENV='' pass "the repository is read from the origin URL when GITHUB_REPOSITORY is unset" tag-verified $V "$CLONE"

# --- tag-verified ----------------------------------------------------------------------------------------------------------------
newfix; pass "tag-verified: an annotated tag that GitHub verifies" tag-verified $V "$CLONE"
if ! grep -q 'SECRET' "$OUT"; then echo "ok   ... and no signature or payload is printed"; else echo "FAIL a secret appears in the output"; BAD=$((BAD + 1)); fi
newfix; gh_put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":false,\"reason\":\"unsigned\"}}"
fail "tag-verified: an unsigned tag" "(reason: unsigned)" tag-verified $V "$CLONE"
has "... and says what to do" "git tag -s"
newfix; gh_put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":false,\"reason\":\"unknown_key\"}}"
fail "tag-verified: a key GitHub does not know" "(reason: unknown_key)" tag-verified $V "$CLONE"
newfix; gh_put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":false,\"reason\":\"x; rm -rf /\"}}"
fail "tag-verified: a hostile reason is not printed" "(reason: unreadable)" tag-verified $V "$CLONE"
newfix; gh_put "repos/$REPO/git/ref/tags/$V" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"}}"
fail "tag-verified: the ref points straight at a commit (a lightweight tag)" "a lightweight tag" tag-verified $V "$CLONE"
newfix; rm "$FIX/gh/$(key "repos/$REPO/git/ref/tags/$V")"; gh_404 "repos/$REPO/git/ref/tags/$V"
fail "tag-verified: GitHub has no such tag" "GitHub has no tag $V" tag-verified $V "$CLONE"
newfix; gh_put "repos/$REPO/git/ref/tags/$V" 'not json'
fail "tag-verified: an answer that is not JSON" "not in the expected shape" tag-verified $V "$CLONE"
newfix; gh_put "repos/$REPO/git/ref/tags/$V" '{"object":{"sha":"abc;touch /tmp/pwned","type":"tag"}}'
fail "tag-verified: a hostile sha in the ref answer is refused before use" "not in the expected shape" tag-verified $V "$CLONE"
newfix; gh_put "repos/$REPO/git/tags/$TAGSHA" '{"object":{"sha":"../../etc","type":"commit"},"verification":{"verified":true,"reason":"valid"}}'
fail "tag-verified: a hostile commit sha in the tag object is refused" "not in the expected shape" tag-verified $V "$CLONE"
newfix; rm "$FIX/gh/$(key "repos/$REPO/git/tags/$TAGSHA")"; gh_404 "repos/$REPO/git/tags/$TAGSHA"
fail "tag-verified: the tag object cannot be read" "the tag object could not be read" tag-verified $V "$CLONE"

# --- ci-green --------------------------------------------------------------------------------------------------------------------
newfix; pass "ci-green: both workflows succeeded on the release commit" ci-green $V "$CLONE"
newfix; runs ci.yml '[{"id":10,"status":"completed","conclusion":"failure","created_at":"2026-12-21T10:00:00Z"}]'
fail "ci-green: the only run failed" "no successful run of ci.yml" ci-green $V "$CLONE"
newfix; runs ci.yml '[{"id":10,"status":"completed","conclusion":"success","created_at":"2026-12-21T10:00:00Z"},{"id":12,"status":"in_progress","conclusion":null,"created_at":"2026-12-21T11:00:00Z"}]'
fail "ci-green: a run is still running" "is still running" ci-green $V "$CLONE"
newfix; runs ci.yml '[{"id":10,"status":"queued","conclusion":null,"created_at":"2026-12-21T10:00:00Z"}]'
fail "ci-green: the only run is queued" "is still running" ci-green $V "$CLONE"
newfix; runs ci.yml '[{"id":10,"status":"completed","conclusion":"success","created_at":"2026-12-21T10:00:00Z"},{"id":12,"status":"completed","conclusion":"failure","created_at":"2026-12-21T11:00:00Z"}]'
fail "ci-green: a failure after the last success" "came after the last successful one" ci-green $V "$CLONE"
newfix; runs ci.yml '[{"id":9,"status":"completed","conclusion":"failure","created_at":"2026-12-21T09:00:00Z"},{"id":10,"status":"completed","conclusion":"success","created_at":"2026-12-21T10:00:00Z"}]'
pass "ci-green: a failure that a later re-run fixed is fine" ci-green $V "$CLONE"
newfix; runs flatpak-upstream.yml '[]'
fail "ci-green: no run at all of flatpak-upstream.yml" "no run of flatpak-upstream.yml on the release commit" ci-green $V "$CLONE"
has "... and says why it must exist and what to do" "start it with workflow_dispatch"
newfix; runs ci.yml '[{"id":10,"status":"completed","conclusion":"success","created_at":"2026-12-21T10:00:00Z"}]' 3333333333333333333333333333333333333333
fail "ci-green: a success on another commit only" "no run of ci.yml on the release commit" ci-green $V "$CLONE"
newfix; rm "$FIX/gh/$(key "repos/$REPO/actions/workflows/ci.yml/runs?head_sha=$COMMIT&per_page=100")"; gh_404 "repos/$REPO/actions/workflows/ci.yml/runs?head_sha=$COMMIT&per_page=100"
fail "ci-green: the runs cannot be read" "the runs could not be read" ci-green $V "$CLONE"
newfix; gh_404 "repos/$REPO/git/ref/tags/$V"; rm "$FIX/gh/$(key "repos/$REPO/git/ref/tags/$V")"
fail "ci-green: no tag on GitHub, so no commit" "GitHub has no tag $V" ci-green $V "$CLONE"
newfix; gh_put "repos/$REPO/git/tags/$TAGSHA" '{"object":{"sha":"x y","type":"commit"},"verification":{"verified":true,"reason":"valid"}}'
fail "ci-green: a hostile commit sha is refused before it is put in a path" "not in the expected shape" ci-green $V "$CLONE"

# --- screenshot-hash -------------------------------------------------------------------------------------------------------------
newfix; pass "screenshot-hash: the served file has the hash of the file in the tag" screenshot-hash $V "$CLONE"
newfix; printf 'another picture' > "$WORK/other.png"; http_put "https://raw.githubusercontent.com/$REPO/$V/docs/assets/screenshot-01.png" 200 "$WORK/other.png"
fail "screenshot-hash: a different file is served" "the file served at the tag has sha256" screenshot-hash $V "$CLONE"
newfix; http_put "https://raw.githubusercontent.com/$REPO/$V/docs/assets/screenshot-01.png" 404
fail "screenshot-hash: the URL answers 404 (the tag may not be pushed)" "answered 404" screenshot-hash $V "$CLONE"
newfix; http_put "https://raw.githubusercontent.com/$REPO/$V/docs/assets/screenshot-01.png" 500
fail "screenshot-hash: the URL answers 500" "answered 500" screenshot-hash $V "$CLONE"
newfix; C2=$WORK/clone2; rm -rf "$C2"; cp -R "$CLONE" "$C2"; sed -i "s|docs/assets/screenshot-01.png|docs/assets/not-in-the-tag.png|" "$C2/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
http_put "https://raw.githubusercontent.com/$REPO/$V/docs/assets/not-in-the-tag.png" 200 "$CLONE/docs/assets/screenshot-01.png"
fail "screenshot-hash: a file that is not in the tag" "is not in the tag $V of this clone" screenshot-hash $V "$C2"
newfix; C3=$WORK/clone3; rm -rf "$C3"; cp -R "$CLONE" "$C3"; sed -i "s|docs/assets/screenshot-01.png|docs/../../etc/passwd|" "$C3/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "screenshot-hash: a path with .. is refused before any request" "not a plain relative path" screenshot-hash $V "$C3"
newfix; C4=$WORK/clone4; rm -rf "$C4"; cp -R "$CLONE" "$C4"; sed -i "s|docs/assets/screenshot-01.png|a;b.png|" "$C4/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
fail "screenshot-hash: a path with ; is refused before any request" "not a plain relative path" screenshot-hash $V "$C4"
newfix; C5=$WORK/clone5; rm -rf "$C5"; cp -R "$CLONE" "$C5"; sed -i "s|/$V/docs|/1.0.0/docs|" "$C5/packaging/linux/io.github.nabbisen.Logolig.metainfo.xml"
pass "screenshot-hash: a URL at another tag is not this check's business (release-check.sh tree has it)" screenshot-hash $V "$C5"

# --- crates-state ----------------------------------------------------------------------------------------------------------------
newfix; pass "crates-state: none of the four is published yet" crates-state $V "$CLONE"
has "... each says so, in the order of the file" "crates-state logolig-core $V: not yet published"
if [ "$(grep '^ok   crates-state' "$OUT" | awk '{print $3}' | tr '\n' ' ')" = "logolig-core logolig-i18n logolig logolig-app " ]; then echo "ok   ... in the order of the file"; else echo "FAIL the order of the crates:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
newfix; crate_published logolig-core; crate_published logolig-i18n
pass "crates-state: two published, two not (information, not a failure)" crates-state $V "$CLONE"
has "... a published crate says the publisher will compare and skip" "crates-state logolig-core $V: already published (the publisher will compare and skip)"
newfix; http_put "$(crate_url logolig-i18n)" 500
fail "crates-state: crates.io answers 500" "crates.io answered 500, so the registry's state is unknown" crates-state $V "$CLONE"
newfix; http_put "$(crate_url logolig-i18n)" 000
fail "crates-state: no answer (000)" "crates.io answered 000" crates-state $V "$CLONE"
newfix; crate_published logolig-i18n logolig-other
fail "crates-state: an answer that names another crate" "names 'logolig-other 1.2.3'" crates-state $V "$CLONE"
newfix; crate_published logolig-i18n logolig-i18n 9.9.9
fail "crates-state: an answer that names another version" "names 'logolig-i18n 9.9.9'" crates-state $V "$CLONE"
newfix; f=$WORK/junk; printf 'not json' > "$f"; http_put "$(crate_url logolig-i18n)" 200 "$f"
fail "crates-state: a 200 whose body is not JSON" "names 'nothing readable'" crates-state $V "$CLONE"
newfix; C6=$WORK/clone6; rm -rf "$C6"; cp -R "$CLONE" "$C6"; printf 'logolig-core\nevil;touch\n../x\n' > "$C6/scripts/release-crates.txt"
fail "crates-state: a hostile name in the order file is refused before any request" "not a crate name; refused" crates-state $V "$C6"
newfix; C7=$WORK/clone7; rm -rf "$C7"; cp -R "$CLONE" "$C7"; rm "$C7/scripts/release-crates.txt"
fail "crates-state: no order file" "scripts/release-crates.txt does not exist" crates-state $V "$C7"

# --- all -------------------------------------------------------------------------------------------------------------------------
newfix; pass "all: the good world passes" all $V "$CLONE"
if [ "$(grep -c '^ok' "$OUT")" = 8 ]; then echo "ok   ... 8 checks (1 + 2 + 1 + 4)"; else echo "FAIL all: the number of checks:"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); fi
newfix; gh_put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":false,\"reason\":\"unsigned\"}}"; runs ci.yml '[]'
fail "all: two failures are both reported, the later checks still run" "ci-green ci.yml" all $V "$CLONE"
has "... and the first" "FAIL tag-verified"
has "... and the count" "release-check-online all $V: 8 checks, 2 failed"

# --- no network, no write, no other identity ---------------------------------------------------------------------------------------
if [ ! -s "$UNEXPECTED" ]; then echo "ok   the stubs were never asked for anything they had no answer for (no case reached the real network)"
else echo "FAIL the stubs were asked unexpected things:"; sed 's/^/       /' "$UNEXPECTED"; BAD=$((BAD + 1)); fi
if grep -E '^gh ' "$LOG" | grep -vqE '^gh api [^ ]+$'; then echo "FAIL a gh call was not a plain 'gh api PATH':"; grep -E '^gh ' "$LOG" | grep -vE '^gh api [^ ]+$' | head -3; BAD=$((BAD + 1))
else echo "ok   every gh call was a plain 'gh api PATH' (no -X, no field, no POST)"; fi
if grep -q '^curl ' "$LOG" && ! grep '^curl ' "$LOG" | grep -vq -- "--proto =https .*-H User-Agent: logolig-release-check (https://github.com/nabbisen/logolig)"; then echo "ok   every curl call was https only and carried the one User-Agent"
else echo "FAIL a curl call lacked --proto =https or the User-Agent:"; grep '^curl ' "$LOG" | grep -v -- "--proto =https" | head -3; BAD=$((BAD + 1)); fi
if ! grep '^curl ' "$LOG" | grep -qiE -- 'authorization|--user|-u |--header [^U]|-H [^U]|-X |--request|--data|-d |-F '; then echo "ok   no curl call carried another header, a credential, a method or a body"
else echo "FAIL a curl call carried something else:"; grep '^curl ' "$LOG" | grep -iE -- 'authorization|--user|-u |-X |--request|--data|-d |-F ' | head -3; BAD=$((BAD + 1)); fi
if [ ! -e /tmp/pwned ]; then echo "ok   no hostile value was ever executed"; else echo "FAIL /tmp/pwned exists"; BAD=$((BAD + 1)); fi

if [ "$BAD" = 0 ]; then echo "ALL RELEASE-CHECK-ONLINE CASES BEHAVE"; else echo "$BAD CASE(S) FAILED"; exit 1; fi
