#!/usr/bin/env bash
# release-guard.sh: the two guards that stand in front of the irreversible step of a release (RFC 053, job C2). Read-only; each one
# FAILS CLOSED: anything it cannot show is a failure, so a missing setup publishes nothing.
# Usage: scripts/release-guard.sh <approval|tag> X.Y.Z [REPOSITORY_ROOT]   (the root defaults to the repository this script is in)
#   approval   the click happened: GET repos/OWNER/NAME/actions/runs/$GITHUB_RUN_ID/approvals has at least one entry whose state is
#              `approved`, whose environments include `release`, and whose user.login is a plain login. The approver's login (and the
#              time and the comment, when the answer has them) are printed, the comment cleaned to plain characters and cut at 200.
#              An empty list, a rejection, an approval for another environment, an answer of another shape, an API error and a missing
#              or malformed GITHUB_RUN_ID all fail. This holds even when the environment has no protection: then nobody approves, there
#              is no entry, and nothing is published.
#   tag        the tag still names the commit that was checked: refs/tags/X.Y.Z exists on GitHub and, peeled, names $GITHUB_SHA (the click
#              may come days after the gate: the tag could have been moved or deleted), and GitHub still verifies the tag's signature
#              (scripts/release-check-online.sh tag-verified is called, not copied).
# Needs in the environment (set by GitHub Actions): GITHUB_REPOSITORY (or a root whose origin is on GitHub), GITHUB_RUN_ID (approval),
# GITHUB_SHA (tag), and the token that `gh` uses (GH_TOKEN), which this script never prints. Output as release-check.sh: `ok   <check>` /
# `FAIL <check>: <what is wrong and what to do>`, the last line is the count; exit 0 only when every check passed, 1 when one failed,
# 2 for a wrong call.
# READ-ONLY: only GET requests, through gh_api of scripts/release-net.sh (found on PATH, so a test puts a stub first). Every value taken
# from an answer is checked against a strict pattern before it is used or printed; nothing is evaluated. JSON is read with `python3 -I`.
# The shape of the approvals answer is GitHub's documented one (an array of {state, comment, user, environments}); it has not been seen
# from a real run, so the parser is strict and the failure messages are plain.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=scripts/release-net.sh
. "$HERE/release-net.sh"
VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+$'
SHA_RE='^[0-9a-f]{40}$'
ENVIRONMENT=release

usage() { sed -n '2,/^# The shape of the approvals/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//' >&2; exit 2; }

MODE=${1:-}
case "$MODE" in approval|tag) ;; *) usage ;; esac
[ $# -ge 2 ] && [ $# -le 3 ] || usage
VERSION=$2
grep -Eq "$VERSION_RE" <<<"$VERSION" || usage
ROOT=$(cd "${3:-$HERE/..}" 2>/dev/null && pwd) || { echo "release-guard: the root '${3:-}' is not a directory" >&2; exit 2; }
if ! find_repo "$ROOT"; then
  echo "release-guard: the repository '${REPO:-none}' is not owner/name (set GITHUB_REPOSITORY, or give a root whose origin is on GitHub)" >&2; exit 2
fi

FAILS=0
TOTAL=0
ok()  { TOTAL=$((TOTAL + 1)); echo "ok   $1"; }
bad() { TOTAL=$((TOTAL + 1)); FAILS=$((FAILS + 1)); echo "FAIL $1: $2"; }
json() { python3 -I -c "$1" "${@:2}" 2>/dev/null; }

# --- the approval ------------------------------------------------------------------------------------------------------------------
check_approval() {
  local run=${GITHUB_RUN_ID:-} verdict kind rest login when comment
  if ! grep -Eq '^[0-9]+$' <<<"$run"; then bad approval "GITHUB_RUN_ID is missing or not a number, so the run's approvals cannot be asked for: nothing is published"; return; fi
  if ! gh_api "repos/$REPO/actions/runs/$run/approvals"; then
    bad approval "the approvals of this run could not be read ($GH_ERR): nothing is published. Check that the job has actions: read"; return
  fi
  verdict=$(json '
import json, re, sys
try:
    entries = json.load(sys.stdin)
except Exception:
    print("shape"); sys.exit()
if not isinstance(entries, list):
    print("shape"); sys.exit()
if not entries:
    print("empty"); sys.exit()
def clean(s, n):
    return "".join(c if (c.isascii() and (c.isalnum() or c in " .,:;!?()/_-")) else "?" for c in str(s))[:n]
other = rejected = badlogin = unreadable = False
for e in entries:
    if not isinstance(e, dict):
        unreadable = True; continue
    envs = [x.get("name") for x in e.get("environments") or [] if isinstance(x, dict)]
    state = e.get("state")
    user = e.get("user")
    login = user.get("login") if isinstance(user, dict) else None
    if state == "rejected":
        rejected = True; continue
    if state != "approved":
        unreadable = True; continue
    if "release" not in envs:
        other = True; continue
    if not isinstance(login, str) or not re.fullmatch(r"[A-Za-z0-9-]+", login):
        badlogin = True; continue
    when = "-"
    for k in ("updated_at", "created_at"):
        v = e.get(k)
        if isinstance(v, str) and re.fullmatch(r"[0-9T:Z.+-]{10,40}", v):
            when = v; break
    print("ok", login, when, clean(e.get("comment") or "", 200).replace("\n", " "))
    sys.exit()
print("none", "other" if other else "", "rejected" if rejected else "", "badlogin" if badlogin else "", "unreadable" if unreadable else "")
' <<<"$GH_OUT")
  kind=${verdict%% *}; rest=${verdict#* }
  case "$kind" in
    ok)
      login=${rest%% *}; rest=${rest#* }; when=${rest%% *}; comment=${rest#* }; [ "$comment" != "$when" ] || comment=""
      ok "approval: the deployment to '$ENVIRONMENT' was approved by $login (time $when; comment: \"$comment\")" ;;
    empty) bad approval "nobody has approved a deployment on this run (an empty list). Approve the deployment '$ENVIRONMENT' on the run's page (Review deployments); if there is nothing to approve, the environment '$ENVIRONMENT' is missing or has no required reviewer: nothing is published" ;;
    none)
      if grep -q rejected <<<"$rest"; then bad approval "the deployment was rejected: nothing is published"
      elif grep -q other <<<"$rest"; then bad approval "an approval exists, but not for the environment '$ENVIRONMENT': nothing is published"
      elif grep -q badlogin <<<"$rest"; then bad approval "an approval exists, but the approver's login is not a plain GitHub login: nothing is published"
      else bad approval "the approvals answer has entries that are not readable: nothing is published"; fi ;;
    *) bad approval "the approvals answer is not in the expected shape (a list of entries): nothing is published" ;;
  esac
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
  else bad tag-commit "the tag $VERSION on GitHub no longer names the commit this run checked (it was moved after the gate). Nothing is published: decline this run's deployment, check the tag, and tag again if it was a mistake"; fi
  # the signature: the B1 check, called and not copied
  rc=0; out=$(bash "$HERE/release-check-online.sh" tag-verified "$VERSION" "$ROOT" 2>&1) || rc=$?
  if [ "$rc" = 0 ]; then ok "tag-verified: GitHub still verifies the signature of the tag $VERSION"
  else
    line=$(grep -m1 '^FAIL ' <<<"$out" | cut -c1-400); line=${line#FAIL tag-verified: }
    bad tag-verified "${line:-release-check-online.sh tag-verified failed (status $rc)}"
  fi
}

case "$MODE" in approval) check_approval ;; tag) check_tag ;; esac
echo "release-guard $MODE $VERSION: $TOTAL checks, $FAILS failed"
[ "$FAILS" = 0 ]
