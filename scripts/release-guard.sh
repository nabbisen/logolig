#!/usr/bin/env bash
# release-guard.sh: the two guards that stand in front of the irreversible step of a release (RFC 053, jobs C2 and C4). Each one
# FAILS CLOSED: anything it cannot show is a failure, so a wrong setup, a wrong person or a moved tag publishes nothing.
# Usage: scripts/release-guard.sh <actor|tag> X.Y.Z [REPOSITORY_ROOT]   (the root is used by `tag` only; it defaults to the repository
#   this script is in)
#   actor   the signed tag is the decision, so the run must be the owner's own push of it (RFC 053, amendment "no approval click").
#           No network, no `gh`: only the runner's own variables. Every line below must hold, each is its own check:
#             event          GITHUB_EVENT_NAME is `push` (not a dispatch, not a pull request);
#             ref            GITHUB_REF_TYPE is `tag` and GITHUB_REF_NAME is exactly X.Y.Z;
#             logins         GITHUB_ACTOR, GITHUB_TRIGGERING_ACTOR and GITHUB_REPOSITORY_OWNER are all set and are plain logins
#                            (letters, digits and `-` only; a value with anything else is never printed);
#             actor          GITHUB_ACTOR (who pushed the tag) is the repository owner;
#             triggering-actor  GITHUB_TRIGGERING_ACTOR (who started this run, which differs after a re-run by another person) is the
#                            repository owner.
#           The owner's login is the only value printed.
#   tag     the tag still names the commit that was checked: refs/tags/X.Y.Z exists on GitHub and, peeled, names $GITHUB_SHA (the tag
#           could have been moved or deleted after the gate), and GitHub still verifies the tag's signature
#           (scripts/release-check-online.sh tag-verified is called, not copied).
# Needs in the environment (set by GitHub Actions): actor: the variables named above; tag: GITHUB_REPOSITORY (or a root whose origin is
# on GitHub), GITHUB_SHA, and the token that `gh` uses (GH_TOKEN), which this script never prints. Output as release-check.sh:
# `ok   <check>` / `FAIL <check>: <what is wrong and what to do>`, the last line is the count; exit 0 only when every check passed, 1
# when one failed, 2 for a wrong call.
# Implementation notes: `tag` is READ-ONLY (only GET requests, through gh_api of scripts/release-net.sh, found on PATH so a test puts a
# stub first). Every value taken from the environment or from an answer is checked against a strict pattern before it is used or
# printed; nothing is evaluated. JSON is read with `python3 -I`.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=scripts/release-net.sh
. "$HERE/release-net.sh"
VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+$'
SHA_RE='^[0-9a-f]{40}$'
LOGIN_RE='^[A-Za-z0-9-]+$'

usage() { sed -n '2,/^# Implementation notes/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//' >&2; exit 2; }

MODE=${1:-}
case "$MODE" in actor|tag) ;; *) usage ;; esac
[ $# -ge 2 ] && [ $# -le 3 ] || usage
VERSION=$2
[[ $VERSION =~ $VERSION_RE ]] || usage   # not grep: grep matches line by line, so a value with a second line would pass
if [ "$MODE" = tag ]; then
  ROOT=$(cd "${3:-$HERE/..}" 2>/dev/null && pwd) || { echo "release-guard: the root '${3:-}' is not a directory" >&2; exit 2; }
  if ! find_repo "$ROOT"; then
    echo "release-guard: the repository '${REPO:-none}' is not owner/name (set GITHUB_REPOSITORY, or give a root whose origin is on GitHub)" >&2; exit 2
  fi
fi

FAILS=0
TOTAL=0
ok()  { TOTAL=$((TOTAL + 1)); echo "ok   $1"; }
bad() { TOTAL=$((TOTAL + 1)); FAILS=$((FAILS + 1)); echo "FAIL $1: $2"; }
json() { python3 -I -c "$1" "${@:2}" 2>/dev/null; }

# --- who started this run ----------------------------------------------------------------------------------------------------------
check_actor() {
  local who=${GITHUB_ACTOR-} trig=${GITHUB_TRIGGERING_ACTOR-} owner=${GITHUB_REPOSITORY_OWNER-}
  if [ "${GITHUB_EVENT_NAME-}" = push ]; then ok "event: this run was started by a push"
  else bad event "this run was not started by a push of a tag (a dispatch, a pull request or another event never publishes): nothing is published"; fi
  if [ "${GITHUB_REF_TYPE-}" = tag ] && [ "${GITHUB_REF_NAME-}" = "$VERSION" ]; then ok "ref: the run is for the tag $VERSION"
  else bad ref "the run is not for the tag $VERSION (another tag, a branch or no ref): nothing is published"; fi
  if [[ $who =~ $LOGIN_RE && $trig =~ $LOGIN_RE && $owner =~ $LOGIN_RE ]]; then ok "logins: the actor, the triggering actor and the repository owner are plain logins"
  else
    bad logins "GITHUB_ACTOR, GITHUB_TRIGGERING_ACTOR or GITHUB_REPOSITORY_OWNER is missing, empty or not a plain GitHub login: nothing is published"
    return
  fi
  if [ "$who" = "$owner" ]; then ok "actor: the tag was pushed by the owner $owner"
  else bad actor "the tag was not pushed by the repository owner: only the owner's own push publishes. Nothing is published"; fi
  if [ "$trig" = "$owner" ]; then ok "triggering-actor: this run was started by the owner $owner"
  else bad triggering-actor "this run was started by someone other than the repository owner (a re-run by another person?): nothing is published"; fi
}

# --- the tag still names the checked commit ----------------------------------------------------------------------------------------
check_tag() {
  local sha=${GITHUB_SHA:-} peeled ttype tsha out rc line
  if ! grep -Eq "$SHA_RE" <<<"$sha"; then bad tag-commit "GITHUB_SHA is missing or not a commit hash, so the run's commit is unknown: nothing is published"; return; fi
  if ! gh_api "repos/$REPO/git/ref/tags/$VERSION"; then
    bad tag-commit "GitHub has no tag $VERSION any more ($GH_ERR): it was deleted after the gate. Nothing is published"; return
  fi
  read -r ttype tsha <<<"$(json 'import json,sys; o=json.load(sys.stdin)["object"]; print(o["type"], o["sha"])' <<<"$GH_OUT")"
  if ! grep -Eq "$SHA_RE" <<<"${tsha:-}" || [[ "${ttype:-}" != tag && "${ttype:-}" != commit ]]; then bad tag-commit "GitHub's answer for the tag $VERSION is not in the expected shape: nothing is published"; return; fi
  peeled=$tsha
  if [ "$ttype" = tag ]; then
    if ! gh_api "repos/$REPO/git/tags/$tsha"; then bad tag-commit "the tag object could not be read ($GH_ERR): nothing is published"; return; fi
    read -r ttype peeled <<<"$(json 'import json,sys; o=json.load(sys.stdin)["object"]; print(o["type"], o["sha"])' <<<"$GH_OUT")"
    if ! grep -Eq "$SHA_RE" <<<"${peeled:-}" || [ "${ttype:-}" != commit ]; then bad tag-commit "the tag $VERSION does not name a commit in the expected way: nothing is published"; return; fi
  fi
  if [ "$peeled" = "$sha" ]; then ok "tag-commit: the tag $VERSION still names the commit of this run"
  else bad tag-commit "the tag $VERSION on GitHub no longer names the commit this run checked (it was moved after the gate). Nothing is published: check the tag, and tag again if it was a mistake"; fi
  # the signature: the B1 check, called and not copied
  rc=0; out=$(bash "$HERE/release-check-online.sh" tag-verified "$VERSION" "$ROOT" 2>&1) || rc=$?
  if [ "$rc" = 0 ]; then ok "tag-verified: GitHub still verifies the signature of the tag $VERSION"
  else
    line=$(grep -m1 '^FAIL ' <<<"$out" | cut -c1-400); line=${line#FAIL tag-verified: }
    bad tag-verified "${line:-release-check-online.sh tag-verified failed (status $rc)}"
  fi
}

case "$MODE" in actor) check_actor ;; tag) check_tag ;; esac
echo "release-guard $MODE $VERSION: $TOTAL checks, $FAILS failed"
[ "$FAILS" = 0 ]
