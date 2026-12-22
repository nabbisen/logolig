#!/usr/bin/env bash
# release-guard-test.sh: shows that scripts/release-guard.sh passes the good case and fails closed on every other (RFC 053, jobs C2, C4),
# without touching the network. `gh` is a stub in a temporary directory placed FIRST on PATH; it answers from fixture files by API path,
# records every call, and notes any request it was not given an answer for (the test fails on it). The mode `actor` makes no call at
# all (the test shows that); its cases run with a clean environment (`env -i`), so a variable that is not given is really missing.
# RELEASE_GUARD_SCRIPT (a path) replaces the script under test: it is how the cases were shown red against an empty script.
# Exit 0 only when every case behaves.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
SCRIPT=${RELEASE_GUARD_SCRIPT:-$HERE/release-guard.sh}
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
BAD=0
V=1.2.3
REPO=nabbisen/logolig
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
newfix() {   # the good world: the tag names the run's commit and is verified
  FIX=$(mktemp -d "$WORK/fix.XXXXXX"); export STUB_FIX=$FIX
  put "repos/$REPO/git/ref/tags/$V" "{\"object\":{\"sha\":\"$TAGSHA\",\"type\":\"tag\"}}"
  put "repos/$REPO/git/tags/$TAGSHA" "{\"object\":{\"sha\":\"$COMMIT\",\"type\":\"commit\"},\"verification\":{\"verified\":true,\"reason\":\"valid\",\"signature\":\"SECRET-SIGNATURE\"}}"
}

OUT=$WORK/out.txt
run() {   # run ARGS...: with the environment of a workflow run unless the case overrides it
  local rc=0
  ( cd "$WORK" && env GITHUB_REPOSITORY="$REPO" GITHUB_SHA="${SHA_ENV-$COMMIT}" GH_TOKEN=SECRET-TOKEN-xyz "$SCRIPT" "$@" ) > "$OUT" 2>&1 || rc=$?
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
usage "a missing version is a usage error" actor
usage "a malformed version is a usage error" actor 1.2 "$CLONE"
usage "the old mode approval is gone" approval $V "$CLONE"
usage "a version with a second line is a usage error" actor "$(printf '1.2.3\nx')"
usage "a version with text after it is a usage error" tag '1.2.3;ls' "$CLONE"

# --- actor: who started this run (no network, no gh) -------------------------------------------------------------------------------
OWNER=nabbisen
arun() {   # arun VAR=value ... : the mode actor in an EMPTY environment plus the given variables (a variable not given is missing)
  local rc=0
  ( cd "$WORK" && env -i PATH="$PATH" "$@" "$SCRIPT" actor $V ) > "$OUT" 2>&1 || rc=$?
  return $rc
}
GOOD=(GITHUB_EVENT_NAME=push GITHUB_REF_TYPE=tag "GITHUB_REF_NAME=$V" "GITHUB_ACTOR=$OWNER" "GITHUB_TRIGGERING_ACTOR=$OWNER" "GITHUB_REPOSITORY_OWNER=$OWNER")
with() {   # with VAR=value ... : GOOD with the variables given replaced (an empty value is allowed); prints one NUL-ended word per variable (a value may hold a newline)
  local g v name o
  for g in "${GOOD[@]}"; do
    name=${g%%=*}
    for o in "$@"; do [ "${o%%=*}" = "$name" ] && continue 2; done
    printf '%s\0' "$g"
  done
  for v in "$@"; do printf '%s\0' "$v"; done
}
apass() { local name=$1; shift; local rc=0; mapfile -d '' -t E < <(with "$@"); arun "${E[@]}" || rc=$?
  if [ "$rc" = 0 ] && tail -n 1 "$OUT" | grep -q ' checks, 0 failed$' && ! grep -q '^FAIL' "$OUT"; then echo "ok   $name"; else no "$name (status $rc)"; fi; }
afail() { local name=$1 want=$2; shift 2; local rc=0; mapfile -d '' -t E < <(with "$@"); arun "${E[@]}" || rc=$?
  if [ "$rc" = 1 ] && grep -E '^FAIL ' "$OUT" | grep -qF -- "$want" && tail -n 1 "$OUT" | grep -Eq ' checks, [1-9][0-9]* failed$'; then echo "ok   $name"; else no "$name (wanted status 1 and a FAIL line with '$want', status $rc)"; fi; }

apass "actor: the owner pushed the tag"
has "... the actor is printed" "the owner nabbisen"
if [ "$(grep -c '^ok ' "$OUT")" = 5 ]; then echo "ok   ... five checks, each its own line"; else no "not five ok lines"; fi
afail "actor: the tag was pushed by another login" "actor:" GITHUB_ACTOR=mallory GITHUB_TRIGGERING_ACTOR=mallory
afail "actor: another login started the run, the owner pushed (a push by the owner but GITHUB_ACTOR differs)" "actor:" GITHUB_ACTOR=mallory
afail "actor: a re-run by someone else (the triggering actor differs)" "triggering-actor:" GITHUB_TRIGGERING_ACTOR=mallory
apass "actor: a re-run by the owner themself passes" GITHUB_TRIGGERING_ACTOR=$OWNER
afail "actor: the event is workflow_dispatch" "event:" GITHUB_EVENT_NAME=workflow_dispatch
afail "actor: the event is pull_request" "event:" GITHUB_EVENT_NAME=pull_request
afail "actor: the ref is a branch" "ref:" GITHUB_REF_TYPE=branch
afail "actor: the ref is another tag" "ref:" GITHUB_REF_NAME=9.9.9
afail "actor: the ref name is the version plus text" "ref:" "GITHUB_REF_NAME=$V-x"
afail "actor: the repository owner is another login" "actor:" GITHUB_REPOSITORY_OWNER=someone-else
for var in GITHUB_EVENT_NAME GITHUB_REF_TYPE GITHUB_REF_NAME GITHUB_ACTOR GITHUB_TRIGGERING_ACTOR GITHUB_REPOSITORY_OWNER; do
  # a variable that is empty, and one that is missing altogether
  mapfile -d '' -t E < <(with "$var=" ); rc=0; arun "${E[@]}" || rc=$?
  if [ "$rc" = 1 ] && grep -q '^FAIL ' "$OUT"; then echo "ok   actor: $var empty fails"; else no "actor: $var empty (status $rc)"; fi
  mapfile -d '' -t E < <(with | grep -zv "^$var="); rc=0; arun "${E[@]}" || rc=$?
  if [ "$rc" = 1 ] && grep -q '^FAIL ' "$OUT"; then echo "ok   actor: $var missing fails"; else no "actor: $var missing (status $rc)"; fi
done
# shellcheck disable=SC2016  # the hostile values are literal
for hostile in 'evil;touch /tmp/pwned-g' 'two words' 'a$(touch /tmp/pwned-g)' '`touch /tmp/pwned-g`' "$(printf 'nabbisen\nmallory')" "$(printf 'mallory\nnabbisen')" 'nab_bisen' 'nabbisen ' '-é'; do
  mapfile -d '' -t E < <(with "GITHUB_ACTOR=$hostile" "GITHUB_TRIGGERING_ACTOR=$hostile" "GITHUB_REPOSITORY_OWNER=$hostile"); rc=0; arun "${E[@]}" || rc=$?
  if [ "$rc" = 1 ] && grep -q '^FAIL logins' "$OUT" && ! grep -qF -- "$hostile" "$OUT"; then echo "ok   actor: a hostile login (${hostile//$'\n'/\\n}) is refused and never printed"; else no "actor: hostile login (status $rc)"; fi
done
# the hostile value in the owner only, and in each of the other two, one at a time
for var in GITHUB_ACTOR GITHUB_TRIGGERING_ACTOR GITHUB_REPOSITORY_OWNER; do
  mapfile -d '' -t E < <(with "$var=evil;touch /tmp/pwned-g"); rc=0; arun "${E[@]}" || rc=$?
  if [ "$rc" = 1 ] && grep -q '^FAIL logins' "$OUT" && ! grep -q 'evil' "$OUT"; then echo "ok   actor: a hostile $var alone is refused and not printed"; else no "actor: hostile $var (status $rc)"; fi
done
mapfile -d '' -t E < <(with "GITHUB_REF_NAME=$(printf '%s\nx' "$V")"); rc=0; arun "${E[@]}" || rc=$?
if [ "$rc" = 1 ] && grep -q '^FAIL ref' "$OUT"; then echo "ok   actor: a ref name with a second line is refused"; else no "actor: ref name with a newline (status $rc)"; fi
mapfile -d '' -t E < <(with); arun "${E[@]}" || true
if [ ! -s "$LOG" ] && [ ! -s "$UNEXPECTED" ]; then echo "ok   actor: no gh and no curl call was made by any actor case"; else no "the mode actor called gh or curl"; fi
unset E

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
