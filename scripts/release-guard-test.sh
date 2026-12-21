#!/usr/bin/env bash
# release-guard-test.sh: shows that scripts/release-guard.sh passes the good case and fails closed on every other (RFC 053, job C2),
# without touching the network. `gh` is a stub in a temporary directory placed FIRST on PATH; it answers from fixture files by API path,
# records every call, and notes any request it was not given an answer for (the test fails on it). No real approvals answer was ever
# seen: the fixtures follow GitHub's documented shape.
# RELEASE_GUARD_SCRIPT (a path) replaces the script under test: it is how the cases were shown red against an empty script.
# Exit 0 only when every case behaves.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
SCRIPT=${RELEASE_GUARD_SCRIPT:-$HERE/release-guard.sh}
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
BAD=0
V=1.2.3
REPO=nabbisen/logolig
RUNID=4242
TAGSHA=1111111111111111111111111111111111111111
COMMIT=2222222222222222222222222222222222222222
OTHER=3333333333333333333333333333333333333333

BIN=$WORK/bin; mkdir -p "$BIN"
LOG=$WORK/calls.log; UNEXPECTED=$WORK/unexpected.log; : > "$LOG"; : > "$UNEXPECTED"
cat > "$BIN/gh" <<'STUB'
#!/usr/bin/env bash
echo "gh $*" >> "$STUB_LOG"
if [ "$#" != 2 ] || [ "$1" != api ]; then echo "gh $*" >> "$STUB_UNEXPECTED"; echo "gh: the stub only answers: gh api PATH" >&2; exit 1; fi
key=${2//[^A-Za-z0-9._-]/_}
if [ -f "$STUB_FIX/$key" ]; then cat "$STUB_FIX/$key"; exit 0; fi
if [ -f "$STUB_FIX/$key.404" ]; then echo "gh: Not Found (HTTP 404)" >&2; exit 1; fi
echo "gh api $2" >> "$STUB_UNEXPECTED"; echo "gh: no answer for $2" >&2; exit 1
STUB
cat > "$BIN/curl" <<'STUB'
#!/usr/bin/env bash
echo "curl $*" >> "$STUB_UNEXPECTED"; exit 6
STUB
chmod +x "$BIN/gh" "$BIN/curl"
export STUB_LOG="$LOG" STUB_UNEXPECTED="$UNEXPECTED"
export PATH="$BIN:$PATH"
CLONE=$WORK/clone; mkdir -p "$CLONE"

FIX=""
key() { echo "${1//[^A-Za-z0-9._-]/_}"; }
put() { printf '%s' "$2" > "$FIX/$(key "$1")"; }
gone() { rm -f "$FIX/$(key "$1")"; : > "$FIX/$(key "$1").404"; }
newfix() {   # the good world: the tag names the run's commit and is verified; one approval for release
  FIX=$(mktemp -d "$WORK/fix.XXXXXX"); export STUB_FIX=$FIX
  put "repos/$REPO/git/ref/tags/$V" "{\"object\":{\"sha\":\"$TAGSHA\",\"type\":\"tag\"}}"
  put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":true,\"reason\":\"valid\",\"signature\":\"SECRET-SIGNATURE\"}}"
  approvals '[{"state":"approved","comment":"go","user":{"login":"nabbisen"},"environments":[{"name":"release"}]}]'
}
approvals() { put "repos/$REPO/actions/runs/$RUNID/approvals" "$1"; }

OUT=$WORK/out.txt
run() {   # run ARGS...: with the environment of a workflow run unless the case overrides it
  local rc=0
  ( cd "$WORK" && env GITHUB_REPOSITORY="$REPO" GITHUB_RUN_ID="${RUN_ENV-$RUNID}" GITHUB_SHA="${SHA_ENV-$COMMIT}" GH_TOKEN=SECRET-TOKEN-xyz "$SCRIPT" "$@" ) > "$OUT" 2>&1 || rc=$?
  return $rc
}
no() { echo "FAIL $1"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); }
pass() { local name=$1; shift; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 0 ] && tail -n 1 "$OUT" | grep -q ' checks, 0 failed$' && ! grep -q '^FAIL' "$OUT"; then echo "ok   $name"; else no "$name (status $rc)"; fi; }
fail() { local name=$1 want=$2; shift 2; local rc=0; run "$@" || rc=$?
  if [ "$rc" = 1 ] && grep -E '^FAIL ' "$OUT" | grep -qF -- "$want" && tail -n 1 "$OUT" | grep -Eq ' checks, [1-9][0-9]* failed$'; then echo "ok   $name"; else no "$name (wanted status 1 and a FAIL line with '$want', status $rc)"; fi; }
has() { if grep -qF -- "$2" "$OUT"; then echo "ok   $1"; else no "$1 (no '$2' in the output)"; fi; }
usage() { local name=$1; shift; local rc=0; run "$@" || rc=$?; if [ "$rc" = 2 ]; then echo "ok   $name"; else no "$name (wanted status 2, status $rc)"; fi; }

# --- usage -----------------------------------------------------------------------------------------------------------------------
newfix
usage "no mode is a usage error"
usage "an unknown mode is a usage error" frobnicate $V "$CLONE"
usage "a missing version is a usage error" approval
usage "a malformed version is a usage error" approval 1.2 "$CLONE"
usage "a version with text after it is a usage error" tag '1.2.3;ls' "$CLONE"

# --- approval --------------------------------------------------------------------------------------------------------------------
newfix; pass "approval: approved for the environment release" approval $V "$CLONE"
has "... the approver's login is printed" "approved by nabbisen"
has "... and the comment" 'comment: "go"'
newfix; approvals '[{"state":"approved","comment":"","user":{"login":"nabbisen"},"environments":[{"name":"staging"}]}]'
fail "approval: approved for another environment" "not for the environment 'release'" approval $V "$CLONE"
newfix; approvals '[{"state":"approved","user":{"login":"nabbisen"}}]'
fail "approval: an approval entry with no environments" "not for the environment 'release'" approval $V "$CLONE"
newfix; approvals '[{"state":"rejected","comment":"no","user":{"login":"nabbisen"},"environments":[{"name":"release"}]}]'
fail "approval: rejected" "was rejected" approval $V "$CLONE"
newfix; approvals '[]'
fail "approval: an empty list (nobody approved, or the environment has no reviewer)" "nobody has approved" approval $V "$CLONE"
newfix; approvals '[{"state":"rejected","user":{"login":"a"},"environments":[{"name":"release"}]},{"state":"approved","comment":"ok","user":{"login":"nabbisen"},"environments":[{"name":"release"}]}]'
pass "approval: one rejected and one approved entry passes" approval $V "$CLONE"
newfix; approvals 'this is not json'
fail "approval: an answer that is not JSON" "not in the expected shape" approval $V "$CLONE"
newfix; approvals '{"state":"approved"}'
fail "approval: an object instead of a list" "not in the expected shape" approval $V "$CLONE"
newfix; approvals '["approved"]'
fail "approval: an entry that is not an object" "not readable" approval $V "$CLONE"
newfix; approvals '[{"state":"pending","user":{"login":"nabbisen"},"environments":[{"name":"release"}]}]'
fail "approval: a state that is not approved" "not readable" approval $V "$CLONE"
newfix; gone "repos/$REPO/actions/runs/$RUNID/approvals"
fail "approval: the API cannot be read" "could not be read (HTTP 404)" approval $V "$CLONE"
newfix; approvals '[{"state":"approved","comment":"x","user":{"login":"evil;touch /tmp/pwned-g"},"environments":[{"name":"release"}]}]'
fail "approval: a hostile login is refused" "not a plain GitHub login" approval $V "$CLONE"
newfix; approvals "[{\"state\":\"approved\",\"comment\":\"\$(touch /tmp/pwned-g)\`touch /tmp/pwned-g\` $(printf 'x%.0s' $(seq 1 600))\\nsecond line\",\"user\":{\"login\":\"nabbisen\"},\"environments\":[{\"name\":\"release\"}]}]"
pass "approval: a hostile comment is cleaned and cut, and still passes" approval $V "$CLONE"
# shellcheck disable=SC2016  # the patterns are literal
if [ "$(grep -c '' "$OUT")" = 2 ] && [ "$(grep '^ok ' "$OUT" | wc -c)" -lt 330 ] && ! grep -q '\$(' "$OUT" && ! grep -q '`' "$OUT"; then echo "ok   ... the comment is one line, cut at 200, without \$( or backticks"; else no "the comment was not cleaned"; fi
if [ ! -e /tmp/pwned-g ]; then echo "ok   ... nothing was executed"; else no "/tmp/pwned-g exists"; fi
newfix; RUN_ENV='' fail "approval: no run id" "GITHUB_RUN_ID is missing" approval $V "$CLONE"
newfix; RUN_ENV='1;ls' fail "approval: a run id that is not a number" "GITHUB_RUN_ID is missing or not a number" approval $V "$CLONE"
unset RUN_ENV

# --- tag -------------------------------------------------------------------------------------------------------------------------
newfix; pass "tag: unchanged, naming the run's commit, still verified" tag $V "$CLONE"
if ! grep -q SECRET "$OUT"; then echo "ok   ... no signature or token is printed"; else no "a secret was printed"; fi
newfix; SHA_ENV=$OTHER fail "tag: moved to another commit after the gate" "no longer names the commit this run checked" tag $V "$CLONE"
newfix; gone "repos/$REPO/git/ref/tags/$V"
fail "tag: deleted after the gate" "GitHub has no tag $V any more" tag $V "$CLONE"
newfix; put "repos/$REPO/git/ref/tags/$V" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"}}"
fail "tag: a lightweight tag (names the commit, but is not signed)" "tag-verified" tag $V "$CLONE"
has "... the commit check itself passes for it" "ok   tag-commit"
newfix; put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":false,\"reason\":\"unknown_key\"}}"
fail "tag: the signature is no longer verified" "tag-verified" tag $V "$CLONE"
has "... with the reason" "unknown_key"
newfix; SHA_ENV='' fail "tag: no GITHUB_SHA" "GITHUB_SHA is missing" tag $V "$CLONE"
newfix; SHA_ENV='abc;touch /tmp/pwned-g' fail "tag: a hostile GITHUB_SHA is refused" "GITHUB_SHA is missing or not a commit hash" tag $V "$CLONE"
newfix; put "repos/$REPO/git/ref/tags/$V" '{"object":{"sha":"x;touch /tmp/pwned-g","type":"tag"}}'
fail "tag: a hostile sha in the ref answer is refused" "not in the expected shape" tag $V "$CLONE"
newfix; put "repos/$REPO/git/tags/$TAGSHA" '{"object":{"sha":"../../etc","type":"commit"},"verification":{"verified":true,"reason":"valid"}}'
fail "tag: a hostile commit sha in the tag object is refused" "does not name a commit in the expected way" tag $V "$CLONE"
newfix; put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"tree\"},\"verification\":{\"verified\":true,\"reason\":\"valid\"}}"
fail "tag: a tag object that names a tree" "does not name a commit in the expected way" tag $V "$CLONE"
newfix; gone "repos/$REPO/git/tags/$TAGSHA"
fail "tag: the tag object cannot be read" "tag object could not be read" tag $V "$CLONE"
unset SHA_ENV

# --- read only, no network ------------------------------------------------------------------------------------------------------
if [ ! -e /tmp/pwned-g ]; then echo "ok   no hostile value was ever executed"; else no "/tmp/pwned-g exists"; fi
if [ ! -s "$UNEXPECTED" ]; then echo "ok   the stub was never asked for anything it had no answer for (no case reached the network)"; else no "unexpected requests:"; sed 's/^/       /' "$UNEXPECTED"; fi
if grep -E '^gh ' "$LOG" | grep -vqE '^gh api [^ ]+$'; then no "a gh call was not a plain 'gh api PATH'"; else echo "ok   every gh call was a plain 'gh api PATH' (no -X, no field, no POST)"; fi

if [ "$BAD" = 0 ]; then echo "ALL RELEASE-GUARD CASES BEHAVE"; else echo "$BAD CASE(S) FAILED"; exit 1; fi
