#!/usr/bin/env bash
# release-publish-crates.sh: publish the crates of a release to crates.io, in order, and never twice (RFC 053, job C1).
# Usage: scripts/release-publish-crates.sh X.Y.Z [--dry-run] [REPOSITORY_ROOT]   (the root defaults to the repository this script is in)
# The crates are those of scripts/release-crates.txt, in that order (the only place the order is kept).
#   Phase 1, changes nothing. For every crate, ask crates.io (GET https://crates.io/api/v1/crates/NAME/X.Y.Z):
#     absent (404)                  -> to publish
#     present (200, names this crate and version, not yanked)
#                                   -> download its .crate (a URL built here from the checked name and version), build the local
#                                      package (`cargo package --workspace --locked --no-verify`, once), and compare. Identical -> skip.
#                                      Different -> the whole run stops, nothing is published, the files that differ are named.
#     anything else (500, no answer, an answer that names another crate or version, a yanked version) -> unknown: the run stops.
#     The plan is printed: one line per crate, `publish` or `skip (identical)`.
#   Phase 2, only when phase 1 found no problem, and not with --dry-run: for each crate to publish, in order, `cargo publish --locked --no-verify -p NAME`
#     (cargo waits for the index itself); then poll crates.io until the crate is present with the same name and version (every 10 s, at
#     most 10 minutes). The first failure stops the run. At the end every crate must be present; the result table is printed.
#   --dry-run runs phase 1 and prints the plan. It NEVER calls `cargo publish` (the publish is one function, cargo_publish, which a test replaces).
# What "identical" means. The .crate is compared with the package that this tree would publish, file by file: the set of file names
# and the bytes of every file are equal, except three files that cargo generates and that differ legitimately between cargo versions
# and machines (a crate someone published by hand with another cargo must not fail for them):
#   Cargo.toml             the normalised manifest: compared as data, by package name and version and its dependencies,
#                          build-dependencies, dev-dependencies, target and features tables (not by bytes or key order);
#   Cargo.lock             compared as data without its format `version`; present on one side only is not a difference (older cargo
#                          did not put one in a library);
#   .cargo_vcs_info.json   compared by git.sha1 only; present on one side only is not a difference.
# Cargo.toml.orig (the author's manifest) and every source, asset and document is compared by its bytes.
# Exit 0 only when every crate is present at the end (published now, or identical before); 1 for a failure; 2 for a wrong call.
# A real run (without --dry-run) needs CARGO_REGISTRY_TOKEN (non-empty) and RELEASE_PUBLISH_CONFIRM equal to the version (the workflow
# sets it; it keeps a stray local run from publishing). The token is read by cargo from its environment and nowhere else: it is never on
# a command line, never printed, never written to a file, and the `cargo package` calls do not even see it.
# For tests only: RELEASE_PUBLISH_POLL_INTERVAL (seconds between polls, default 10) and RELEASE_PUBLISH_POLL_ATTEMPTS (default 60).
# The network is reached by two functions of scripts/release-net.sh (`curl` found on PATH, only GET, https only); cargo is found on PATH.
# JSON, TOML and the archives are read with `python3 -I` (standard library). Needs bash 4.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ORDER_FILE=scripts/release-crates.txt
VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+$'
NAME_RE='^[a-z0-9][a-z0-9_-]*$'
# shellcheck source=scripts/release-net.sh
. "$HERE/release-net.sh"

usage() { sed -n '2,/^# JSON, TOML/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//' >&2; exit 2; }

[ $# -ge 1 ] || usage
VERSION=$1; shift
grep -Eq "$VERSION_RE" <<<"$VERSION" || usage
DRY=0; ROOT_ARG=""
for a in "$@"; do
  case "$a" in
    --dry-run) DRY=1 ;;
    -*) usage ;;
    *) [ -z "$ROOT_ARG" ] || usage; ROOT_ARG=$a ;;
  esac
done
ROOT=$(cd "${ROOT_ARG:-$HERE/..}" 2>/dev/null && pwd) || { echo "release-publish-crates: the root '${ROOT_ARG:-}' is not a directory" >&2; exit 2; }
if [ "$DRY" = 0 ]; then
  [ "${RELEASE_PUBLISH_CONFIRM:-}" = "$VERSION" ] || { echo "release-publish-crates: a real run needs RELEASE_PUBLISH_CONFIRM=$VERSION in the environment (the release workflow sets it); to see the plan only, use --dry-run" >&2; exit 2; }
  [ -n "${CARGO_REGISTRY_TOKEN:-}" ] || { echo "release-publish-crates: a real run needs CARGO_REGISTRY_TOKEN in the environment (the release workflow gets it from crates.io); to see the plan only, use --dry-run" >&2; exit 2; }
fi
POLL_INTERVAL=${RELEASE_PUBLISH_POLL_INTERVAL:-10}
POLL_ATTEMPTS=${RELEASE_PUBLISH_POLL_ATTEMPTS:-60}
if ! grep -Eq '^[0-9]+$' <<<"$POLL_INTERVAL" || ! grep -Eq '^[0-9]+$' <<<"$POLL_ATTEMPTS"; then echo "release-publish-crates: the poll settings must be whole numbers" >&2; exit 2; fi

TMP=$(mktemp -d) || { echo "release-publish-crates: no temporary directory" >&2; exit 1; }
trap '[ -n "${TMP:-}" ] && [ -d "$TMP" ] && rm -rf -- "$TMP"' EXIT

die() { echo "FAIL $*" >&2; exit 1; }
json() { python3 -I -c "$1" "${@:2}" 2>/dev/null; }

# --- the one place that publishes -----------------------------------------------------------------------------------------------
# cargo_publish NAME: `cargo publish --locked --no-verify -p NAME` from the root. cargo reads CARGO_REGISTRY_TOKEN itself.
# --no-verify is REQUIRED: the verification build would run the build script of every dependency with the publish token in its
# environment, so code from the whole dependency tree could read it. The gate's `package` check has already compiled the same commit
# (with verification, against the overlay), so the verification here adds nothing but that exposure. --no-verify changes nothing about
# WHAT is published. No other flag: nothing else that changes what is published.
cargo_publish() { ( cd "$ROOT" && cargo publish --locked --no-verify -p "$1" ); }

# --- the order file --------------------------------------------------------------------------------------------------------------
CRATES=()
read_order() {
  local f="$ROOT/$ORDER_FILE" line name rest n
  [ -f "$f" ] || die "$ORDER_FILE does not exist in $ROOT; nothing was published"
  while IFS= read -r line; do
    line=${line%%#*}
    # shellcheck disable=SC2086  # splitting into words is the point
    set -- $line
    [ $# -gt 0 ] || continue
    name=$1; rest=${2:-}
    grep -Eq "$NAME_RE" <<<"$name" || die "$ORDER_FILE names '$name', which is not a crate name; refused; nothing was published"
    { [ $# -eq 1 ] || { [ $# -eq 2 ] && [ "$rest" = last ]; }; } || die "$ORDER_FILE: the line for $name has something after the name that is not 'last'; refused; nothing was published"
    for n in "${CRATES[@]}"; do [ "$n" != "$name" ] || die "$ORDER_FILE names $name twice; nothing was published"; done
    CRATES+=("$name")
  done < "$f"
  [ "${#CRATES[@]}" -gt 0 ] || die "$ORDER_FILE names no crate; nothing was published"
}

# --- what crates.io says ---------------------------------------------------------------------------------------------------------
# crate_state NAME: sets STATE to absent | present | unknown and WHY (one line) for unknown.
STATE=""; WHY=""
crate_state() {
  local code seen
  STATE=unknown; WHY=""
  code=$(http_get "https://crates.io/api/v1/crates/$1/$VERSION" "$TMP/api.json")
  case "$code" in
    404) STATE=absent ;;
    200)
      seen=$(json 'import json,sys; v=json.load(sys.stdin)["version"]; print(v["crate"], v["num"], "yanked" if v.get("yanked") else "live")' < "$TMP/api.json")
      if [ "$seen" = "$1 $VERSION live" ]; then STATE=present
      elif [ "$seen" = "$1 $VERSION yanked" ]; then WHY="$1 $VERSION is on crates.io but yanked: whether to use a yanked version is a decision for a person"
      else WHY="crates.io answered 200 but the answer names '${seen:-nothing readable}', not $1 $VERSION"; fi ;;
    *) WHY="crates.io answered $code, so the state of $1 $VERSION is unknown" ;;
  esac
}

# --- the comparison --------------------------------------------------------------------------------------------------------------
# compare_crates PUBLISHED LOCAL NAME: prints `identical`, or `different: <what>`, or `error: <why>`.
compare_crates() {
  python3 -I -c '
import sys, tarfile, json, tomllib
pub, loc, name, ver = sys.argv[1:5]
LIMIT = 200_000_000
def clean(s):
    return "".join(c if (c.isalnum() and c.isascii()) or c in "._/-+@ " else "?" for c in s)[:80]
def load(path):
    files, total = {}, 0
    prefix = name + "-" + ver + "/"
    with tarfile.open(path, "r:gz") as t:
        for m in t:
            if m.isdir():
                continue
            if not m.isreg():
                raise ValueError("an entry that is not a regular file: " + clean(m.name))
            n = m.name
            if not n.startswith(prefix) or n.startswith("/") or ".." in n.split("/"):
                raise ValueError("an entry outside " + prefix + ": " + clean(n))
            total += m.size
            if total > LIMIT:
                raise ValueError("the archive is too large")
            files[n[len(prefix):]] = t.extractfile(m).read()
    return files
def view(d):
    p = d.get("package", {})
    v = {"name": p.get("name"), "version": p.get("version")}
    for k in ("dependencies", "build-dependencies", "dev-dependencies", "target", "features"):
        v[k] = d.get(k, {})
    return v
try:
    a, b = load(pub), load(loc)
    diffs = []
    GENERATED = {"Cargo.toml", "Cargo.lock", ".cargo_vcs_info.json"}
    for f in sorted((set(a) | set(b)) - GENERATED):
        if f not in a:
            diffs.append(clean(f) + " (only in the package of this tree)")
        elif f not in b:
            diffs.append(clean(f) + " (only on crates.io)")
        elif a[f] != b[f]:
            diffs.append(clean(f) + " (the bytes differ)")
    if "Cargo.toml" not in a or "Cargo.toml" not in b:
        diffs.append("Cargo.toml (missing on one side)")
    else:
        va, vb = view(tomllib.loads(a["Cargo.toml"].decode())), view(tomllib.loads(b["Cargo.toml"].decode()))
        for k in sorted(va):
            if va[k] != vb[k]:
                diffs.append("Cargo.toml (" + k + " differs)")
    if "Cargo.lock" in a and "Cargo.lock" in b:
        la, lb = tomllib.loads(a["Cargo.lock"].decode()), tomllib.loads(b["Cargo.lock"].decode())
        la.pop("version", None); lb.pop("version", None)
        if la != lb:
            diffs.append("Cargo.lock (the locked dependencies differ)")
    if ".cargo_vcs_info.json" in a and ".cargo_vcs_info.json" in b:
        sa = json.loads(a[".cargo_vcs_info.json"]).get("git", {}).get("sha1")
        sb = json.loads(b[".cargo_vcs_info.json"]).get("git", {}).get("sha1")
        if sa != sb:
            diffs.append(".cargo_vcs_info.json (built from another commit)")
    print("identical" if not diffs else "different: " + "; ".join(diffs[:5]) + (" and %d more" % (len(diffs) - 5) if len(diffs) > 5 else ""))
except Exception as e:
    print("error: " + clean(type(e).__name__ + " " + str(e)))
' "$1" "$2" "$3" "$VERSION" 2>&1 | head -n 1
}

PACKAGED=""   # "" not tried, ok, or the reason it failed
package_locally() {
  [ -z "$PACKAGED" ] || return 0
  # the token is not needed to package: the call does not get it. A scratch target directory: nothing is written into the tree.
  if ( cd "$ROOT" && env -u CARGO_REGISTRY_TOKEN CARGO_TARGET_DIR="$TMP/target" cargo package --workspace --locked --no-verify ) > "$TMP/package.log" 2>&1; then PACKAGED=ok
  else PACKAGED="cargo package failed: $(tail -n 3 "$TMP/package.log" | tr '\n' ' ' | tr -c 'A-Za-z0-9 ._:/`'"'"'=,()<>-' '?' | cut -c1-300)"; fi
}

# --- phase 1 ---------------------------------------------------------------------------------------------------------------------
read_order
echo "release-publish-crates $VERSION: ${#CRATES[@]} crates from $ORDER_FILE$([ "$DRY" = 1 ] && echo ' (dry run: nothing will be published)')"
PLAN=(); PROBLEMS=0
for name in "${CRATES[@]}"; do
  crate_state "$name"
  case "$STATE" in
    absent) PLAN+=(publish); echo "plan  $name $VERSION: publish (not on crates.io)" ;;
    present)
      code=$(http_get "https://static.crates.io/crates/$name/$name-$VERSION.crate" "$TMP/pub-$name.crate")
      if [ "$code" != 200 ]; then PLAN+=(problem); PROBLEMS=$((PROBLEMS + 1)); echo "FAIL  $name $VERSION: it is on crates.io but its .crate could not be downloaded (answer $code)"; continue; fi
      package_locally
      if [ "$PACKAGED" != ok ]; then PLAN+=(problem); PROBLEMS=$((PROBLEMS + 1)); echo "FAIL  $name $VERSION: it is on crates.io but this tree could not be packaged to compare: $PACKAGED"; continue; fi
      if [ ! -f "$TMP/target/package/$name-$VERSION.crate" ]; then PLAN+=(problem); PROBLEMS=$((PROBLEMS + 1)); echo "FAIL  $name $VERSION: it is on crates.io but cargo package made no $name-$VERSION.crate (is it in the workspace at this version?)"; continue; fi
      verdict=$(compare_crates "$TMP/pub-$name.crate" "$TMP/target/package/$name-$VERSION.crate" "$name")
      case "$verdict" in
        identical) PLAN+=(skip); echo "plan  $name $VERSION: skip (identical to the package of this tree)" ;;
        different:*) PLAN+=(problem); PROBLEMS=$((PROBLEMS + 1)); echo "FAIL  $name $VERSION: what is on crates.io is NOT what this tree would publish (${verdict#different: }). Nothing is published. Decide by hand: this tag may be on the wrong commit, or the version was published from another state" ;;
        *) PLAN+=(problem); PROBLEMS=$((PROBLEMS + 1)); echo "FAIL  $name $VERSION: the comparison could not be made (${verdict#error: })" ;;
      esac ;;
    *) PLAN+=(problem); PROBLEMS=$((PROBLEMS + 1)); echo "FAIL  $name $VERSION: $WHY" ;;
  esac
done
if [ "$PROBLEMS" -gt 0 ]; then echo "release-publish-crates $VERSION: $PROBLEMS problem(s) in the pre-flight; NOTHING was published"; exit 1; fi
if [ "$DRY" = 1 ]; then echo "release-publish-crates $VERSION: dry run ends here; nothing was published and cargo publish was not called"; exit 0; fi

# --- phase 2 ---------------------------------------------------------------------------------------------------------------------
DONE=()   # published by this run
i=0
for name in "${CRATES[@]}"; do
  if [ "${PLAN[$i]}" = publish ]; then
    echo "publishing $name $VERSION"
    if ! cargo_publish "$name"; then
      echo "FAIL  cargo publish failed for $name $VERSION (its own message is above)." >&2
      echo "      published by this run: ${DONE[*]:-nothing}. Not attempted: the crates after $name." >&2
      echo "      A brand-new crate may need its first version published by hand (RFC 053): publish it, then run this again: it will be adopted. Nothing already published is published twice." >&2
      exit 1
    fi
    n=0; seen=no
    while [ "$n" -lt "$POLL_ATTEMPTS" ]; do
      crate_state "$name"
      if [ "$STATE" = present ]; then seen=yes; break; fi
      n=$((n + 1)); [ "$POLL_INTERVAL" = 0 ] || sleep "$POLL_INTERVAL"
    done
    if [ "$seen" != yes ]; then
      echo "FAIL  $name $VERSION did not show on crates.io after $POLL_ATTEMPTS checks; the upload may still complete. Published by this run: ${DONE[*]:-nothing}. Look at https://crates.io/crates/$name/versions, then run this again: it will skip what is there." >&2
      exit 1
    fi
    DONE+=("$name")
  fi
  i=$((i + 1))
done

# --- the final check and the table -------------------------------------------------------------------------------------------------
echo "result:"
i=0; MISSING=0
for name in "${CRATES[@]}"; do
  crate_state "$name"
  if [ "$STATE" = present ]; then
    if [ "${PLAN[$i]}" = publish ]; then echo "  $name $VERSION: published now"; else echo "  $name $VERSION: identical before; skipped"; fi
  else echo "  $name $VERSION: NOT PRESENT (${WHY:-absent})"; MISSING=$((MISSING + 1)); fi
  i=$((i + 1))
done
if [ "$MISSING" -gt 0 ]; then echo "release-publish-crates $VERSION: $MISSING crate(s) missing at the end" >&2; exit 1; fi
echo "release-publish-crates $VERSION: all ${#CRATES[@]} crates are on crates.io"
exit 0
