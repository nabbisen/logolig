#!/usr/bin/env bash
# release-check.sh: the plain facts that must be true before a release, in one place (RFC 053, job A1).
# Usage: scripts/release-check.sh <mode> [X.Y.Z] [REPOSITORY_ROOT]   (the root defaults to the repository this script is in)
#   order                   [ROOT]          scripts/release-crates.txt agrees with the workspace (no version, no network)
#   tree    X.Y.Z [ROOT]    the files at this commit are a releasable X.Y.Z (includes `order`; `cargo metadata --locked` may need
#                           the registry index, which CI has)
#   tag     X.Y.Z [ROOT]    the tag as git sees it here: annotated, on origin/main (else main), the commit checked out, and the
#                           newest MetaInfo date within one day of the tag's own date (UTC)
#   package X.Y.Z [ROOT]    `cargo package --workspace --locked` (heavy; WRITES target/package; run by hand or by the release job)
# One line per check: `ok   <check>` or `FAIL <check>: <what is wrong and what to do>`; the last line is the count. Exit 0 only when
# every check passed; 1 when one failed; 2 for a wrong call (unknown mode, a version that is not X.Y.Z, a malformed environment
# variable). Nothing is written (except by `package`) and nothing is fetched (except what cargo itself reads for the lock check).
# Environment: RELEASE_CHECK_TODAY=YYYY-MM-DD replaces "today" (UTC) in the MetaInfo date check; only the test sets it.
# What no mode does: it does not verify the tag's SIGNATURE (GitHub's verification is read online by the release workflow, RFC 053 D3),
# it does not read GitHub (CI conclusions, the screenshot's hash by URL), it does not change anything, and `tree` is not a CI step
# (it fails by design until the release commit exists); `order` is.
# The facts come from `cargo metadata`, parsed by `python3 -I` (three lines, standard library only): the JSON is the one stable,
# complete source, and python3 is already required by the Flathub scripts' CI step. Everything else is grep, sed, awk and git.
# Needs bash 4 (associative arrays) and GNU date.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ORDER_FILE=scripts/release-crates.txt
METAINFO=packaging/linux/io.github.nabbisen.Logolig.metainfo.xml
VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+$'

usage() {
  sed -n '2,/^# Environment/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//' >&2
  exit 2
}

MODE=${1:-}
VERSION=""
ROOT_ARG=""
case "$MODE" in
  order) [ $# -le 2 ] || usage; ROOT_ARG=${2:-} ;;
  tree|tag|package)
    [ $# -ge 2 ] && [ $# -le 3 ] || usage
    VERSION=$2; ROOT_ARG=${3:-}
    grep -Eq "$VERSION_RE" <<<"$VERSION" || usage ;;
  *) usage ;;
esac
ROOT=$(cd "${ROOT_ARG:-$HERE/..}" 2>/dev/null && pwd) || { echo "release-check: the root '${ROOT_ARG}' is not a directory" >&2; exit 2; }
TODAY=${RELEASE_CHECK_TODAY:-$(date -u +%F)}
if ! grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' <<<"$TODAY" || ! date -u -d "$TODAY" +%s >/dev/null 2>&1; then
  echo "release-check: RELEASE_CHECK_TODAY must be a date YYYY-MM-DD (got '$TODAY')" >&2; exit 2
fi

FAILS=0
TOTAL=0
ok()  { TOTAL=$((TOTAL + 1)); echo "ok   $1"; }
bad() { TOTAL=$((TOTAL + 1)); FAILS=$((FAILS + 1)); echo "FAIL $1: $2"; }
# run_script NAME SCRIPT: one composed check, the script's own text on failure.
run_script() {
  local out
  if out=$(bash "$HERE/$2" check "$ROOT" 2>&1); then ok "$1"; else bad "$1" "$(tr '\n' ' ' <<<"$out" | sed 's/ *$//')"; fi
}

# --- the facts of the workspace -----------------------------------------------------------------------------------------------
# FACTS: one line per workspace package: name TAB version TAB publishable(yes|no) TAB workspace crates it needs, normal and build
# (dev-dependencies do not count for an order), comma separated, or "-".
FACTS=""
FACTS_ERR=""
load_facts() {
  local meta
  meta=$(cargo metadata --manifest-path "$ROOT/Cargo.toml" --no-deps --format-version 1 --locked 2>&1) || { FACTS_ERR=$(tail -n 3 <<<"$meta" | tr '\n' ' '); return; }
  FACTS=$(python3 -I -c '
import json, sys
m = json.load(sys.stdin)
names = {p["name"] for p in m["packages"]}
for p in m["packages"]:
    deps = sorted({d["name"] for d in p["dependencies"] if d["name"] in names and d["name"] != p["name"] and d.get("kind") in (None, "build")})
    print(p["name"], p["version"], "no" if p.get("publish") == [] else "yes", ",".join(deps) or "-", sep="\t")
' <<<"$meta") || FACTS_ERR="the metadata could not be read (python3 -I)"
}

# --- order -------------------------------------------------------------------------------------------------------------------
check_order() {
  local f="$ROOT/$ORDER_FILE" line n name word extra
  if [ ! -f "$f" ]; then bad order-file "$ORDER_FILE does not exist: it lists the crates to publish, dependencies first"; return; fi
  [ -n "$FACTS" ] || { bad order-workspace "cargo metadata failed (${FACTS_ERR:-no packages}); nothing can be compared"; return; }
  declare -A publishable=() needs=() pos=() count=() last=()
  local -a listed=()
  while IFS=$'\t' read -r name _ pub deps; do publishable[$name]=$pub; needs[$name]=$deps; done <<<"$FACTS"
  n=0
  local malformed=""
  while IFS= read -r line; do
    line=${line%%#*}
    # shellcheck disable=SC2086
    set -- $line
    [ $# -gt 0 ] || continue
    name=$1; word=${2:-}; extra=${3:-}
    if [ -n "$extra" ] || { [ -n "$word" ] && [ "$word" != last ]; }; then malformed+="'$line' "; continue; fi
    n=$((n + 1)); listed+=("$name"); count[$name]=$(( ${count[$name]:-0} + 1 )); pos[$name]=${pos[$name]:-$n}
    [ "$word" = last ] && last[$name]=$n
  done < "$f"
  if [ -n "$malformed" ]; then bad order-format "$ORDER_FILE: a line is a crate name and, optionally, the word last: $malformed"; else ok order-format; fi
  # (a) every publishable crate exactly once
  local missing="" dup=""
  for name in "${!publishable[@]}"; do
    [ "${publishable[$name]}" = yes ] || continue
    case ${count[$name]:-0} in 0) missing+="$name " ;; 1) ;; *) dup+="$name " ;; esac
  done
  if [ -z "$missing$dup" ]; then ok order-complete
  else bad order-complete "${missing:+not listed in $ORDER_FILE: ${missing% } (add each, after the crates it depends on). }${dup:+listed more than once: ${dup% }}"; fi
  # (b) nothing listed that is not a publishable workspace package
  local unknown=""
  for name in "${listed[@]}"; do
    if [ -z "${publishable[$name]:-}" ]; then unknown+="$name (not a workspace package) "
    elif [ "${publishable[$name]}" = no ]; then unknown+="$name (publish = false) "; fi
  done
  if [ -z "$unknown" ]; then ok order-known; else bad order-known "$ORDER_FILE lists what cannot be published: ${unknown% }"; fi
  # (c) every workspace crate a listed crate needs is listed earlier
  local late="" d
  for name in "${listed[@]}"; do
    [ -n "${pos[$name]:-}" ] || continue
    [ "${needs[$name]:-}" ] && [ "${needs[$name]}" != - ] || continue
    for d in ${needs[$name]//,/ }; do
      if [ -n "${pos[$d]:-}" ] && [ "${pos[$d]}" -ge "${pos[$name]}" ]; then late+="$name needs $d, which is listed after it; "; fi
    done
  done
  if [ -z "$late" ]; then ok order-dependencies; else bad order-dependencies "dependencies come first: ${late%; }"; fi
  # (d) at most one `last`, and it is the final line
  local nl=${#last[@]}
  if [ "$nl" -gt 1 ]; then bad order-last "${nl} crates are marked last (at most one)"
  elif [ "$nl" = 1 ]; then
    for name in "${!last[@]}"; do
      if [ "${last[$name]}" = "${#listed[@]}" ]; then ok order-last; else bad order-last "$name is marked last but is not the final line of $ORDER_FILE"; fi
    done
  else ok order-last; fi
}

# --- tree --------------------------------------------------------------------------------------------------------------------
workspace_version() {
  sed -n '/^\[workspace\.package\][[:space:]]*$/,/^\[/{s/^version[[:space:]]*=[[:space:]]*"\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)"[[:space:]]*\(#.*\)\{0,1\}$/\1/p}' "$ROOT/Cargo.toml" 2>/dev/null | head -1
}

check_tree() {
  local v bad_crates name ver
  v=$(workspace_version)
  if [ "$v" = "$VERSION" ]; then ok version-workspace
  else bad version-workspace "[workspace.package] version in Cargo.toml is '${v:-none}', the release is $VERSION"; fi
  if [ -z "$FACTS" ]; then bad version-crates "cargo metadata failed (${FACTS_ERR:-no packages}), so the crates' versions cannot be read"
  else
    bad_crates=""
    while IFS=$'\t' read -r name ver _; do [ "$ver" = "$VERSION" ] || bad_crates+="$name is $ver; "; done <<<"$FACTS"
    if [ -z "$bad_crates" ]; then ok version-crates; else bad version-crates "every crate takes the workspace version ($VERSION): ${bad_crates%; }"; fi
  fi
  local lock
  if lock=$(cargo metadata --manifest-path "$ROOT/Cargo.toml" --locked --format-version 1 2>&1 >/dev/null); then ok lockfile
  else bad lockfile "Cargo.lock is not current ($(tail -n 2 <<<"$lock" | tr '\n' ' ' | sed 's/ *$//')); run cargo update -w and commit it"; fi
  run_script appx-version appx-version.sh
  run_script metainfo-version metainfo-version.sh
  run_script crate-names crate-names.sh
  check_metainfo
  check_notes
  check_order
}

# The date attribute of the first (newest) <release> of the MetaInfo, or nothing.
metainfo_date() {
  sed -z 's/<!--\([^-]\|-[^-]\)*-->//g' "$ROOT/$METAINFO" | tr '\n' ' ' | { grep -o '<release[[:space:]][^>]*>' || true; } | head -1 \
    | sed -n 's/.*[[:space:]]date="\([^"]*\)".*/\1/p'
}

# `tree` can only say that the date is not in the future and not older than 14 days: a coarse net against a stale placeholder from the
# candidate stage. The reliable fact exists once the tag does: `tag` compares the date with the tag's own date (metainfo-date-tag).
check_metainfo() {
  local mi="$ROOT/$METAINFO" date ds ts age line ref wrong=""
  if [ ! -f "$mi" ]; then bad metainfo-date "$METAINFO does not exist"; bad metainfo-urls "$METAINFO does not exist"; return; fi
  date=$(metainfo_date)
  if ! grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' <<<"$date" || ! ds=$(date -u -d "$date" +%s 2>/dev/null); then
    bad metainfo-date "the newest <release> has no valid date=\"YYYY-MM-DD\" (found '${date:-nothing}')"
  else
    ts=$(date -u -d "$TODAY" +%s); age=$(( (ts - ds) / 86400 ))
    if [ "$age" -lt 0 ]; then bad metainfo-date "the newest <release> is dated $date, which is after today ($TODAY)"
    elif [ "$age" -gt 14 ]; then bad metainfo-date "the newest <release> is dated $date, $age days before today ($TODAY): set the release day's date (a placeholder from the candidate stage?)"
    else ok metainfo-date; fi
  fi
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    ref=$(sed -E 's|.*raw\.githubusercontent\.com/nabbisen/logolig/([^/"<[:space:]]*)/.*|\1|' <<<"$line")
    [ "$ref" = "$VERSION" ] || wrong+="line ${line%%:*} reads the file at '$ref'; "
  done < <(grep -nE 'https://raw\.githubusercontent\.com/nabbisen/logolig/' "$mi" || true)
  if [ -z "$wrong" ]; then ok metainfo-urls; else bad metainfo-urls "a MetaInfo URL must name the tag $VERSION, not a branch or an older tag: ${wrong%; }"; fi
}

check_notes() {
  local n="docs/release-notes/$VERSION.md" h
  if [ ! -f "$ROOT/$n" ]; then bad release-notes "$n does not exist"; return; fi
  if [ ! -s "$ROOT/$n" ]; then bad release-notes "$n is empty"; return; fi
  h=$(grep -m1 '^#' "$ROOT/$n" || true)
  if [ -z "$h" ]; then bad release-notes "$n has no heading line"
  elif ! grep -qF -- "$VERSION" <<<"$h"; then bad release-notes "the first heading of $n is '$h': it must name $VERSION"
  else ok release-notes; fi
}

# --- tag ---------------------------------------------------------------------------------------------------------------------
check_tag() {
  local g=(git -C "$ROOT") kind commit base head
  if ! "${g[@]}" rev-parse --git-dir >/dev/null 2>&1; then bad tag-annotated "$ROOT is not a git repository"; bad tag-on-main "no git repository"; bad tag-is-head "no git repository"; return; fi
  if ! commit=$("${g[@]}" rev-parse --verify --quiet "refs/tags/$VERSION^{commit}"); then
    bad tag-annotated "the tag $VERSION does not exist here (git fetch --tags?)"; bad tag-on-main "no tag"; bad tag-is-head "no tag"; return
  fi
  kind=$("${g[@]}" cat-file -t "refs/tags/$VERSION" 2>/dev/null)
  if [ "$kind" = tag ]; then ok tag-annotated
  else bad tag-annotated "$VERSION is a lightweight tag: an annotated, signed tag is required (git tag -s $VERSION)"; fi
  if "${g[@]}" rev-parse --verify --quiet refs/remotes/origin/main >/dev/null; then base=origin/main; else base=main; fi
  if ! "${g[@]}" rev-parse --verify --quiet "$base" >/dev/null; then bad tag-on-main "neither origin/main nor main exists here, so the tag cannot be placed"
  elif "${g[@]}" merge-base --is-ancestor "$commit" "$base"; then ok "tag-on-main (the commit is in $base)"
  else bad tag-on-main "the tagged commit ${commit:0:12} is not in $base: a release is tagged on main"; fi
  head=$("${g[@]}" rev-parse HEAD 2>/dev/null || true)
  if [ "$head" = "$commit" ]; then ok tag-is-head
  else bad tag-is-head "the commit checked out (${head:0:12}) is not the tagged commit (${commit:0:12}): check out the tag, so that the checks of tree ran on its files"; fi
  check_date_tag
}

# The newest MetaInfo date is the release day: within one day of the tag's own date, in UTC (one day because the owner's local day and
# UTC can differ). A lightweight tag has no tagger date: tag-annotated says so, and this check says "no tag date" and does not crash.
check_date_tag() {
  local tdate mdate ts ms diff
  tdate=$(TZ=UTC git -C "$ROOT" for-each-ref --format='%(taggerdate:format-local:%Y-%m-%d)' "refs/tags/$VERSION" 2>/dev/null)
  if ! grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' <<<"$tdate"; then bad metainfo-date-tag "no tag date: the tag $VERSION is not an annotated tag (git tag -s $VERSION)"; return; fi
  [ -f "$ROOT/$METAINFO" ] || { bad metainfo-date-tag "$METAINFO does not exist"; return; }
  mdate=$(metainfo_date)
  if ! grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2}$' <<<"$mdate" || ! ms=$(date -u -d "$mdate" +%s 2>/dev/null); then
    bad metainfo-date-tag "the newest <release> has no valid date=\"YYYY-MM-DD\" (found '${mdate:-nothing}')"; return
  fi
  ts=$(date -u -d "$tdate" +%s); diff=$(( (ts - ms) / 86400 )); [ "$diff" -ge 0 ] || diff=$(( -diff ))
  if [ "$diff" -le 1 ]; then ok metainfo-date-tag
  else bad metainfo-date-tag "the newest <release> is dated $mdate, the tag $VERSION is dated $tdate (UTC): $diff days apart; set the release day's date in the MetaInfo before tagging"; fi
}

# --- package -----------------------------------------------------------------------------------------------------------------
check_package() {
  local start secs log
  PKG_LOG=$(mktemp) || { echo "release-check: no temporary file" >&2; exit 2; }
  log=$PKG_LOG
  trap 'rm -f "$PKG_LOG"' EXIT
  start=$(date +%s)
  if (cd "$ROOT" && cargo package --workspace --locked) > "$log" 2>&1; then
    secs=$(( $(date +%s) - start )); ok "package (cargo package --workspace --locked, $secs s)"
  else
    secs=$(( $(date +%s) - start )); bad package "cargo package --workspace --locked failed after $secs s: $(tail -n 8 "$log" | tr '\n' ' ' | sed 's/ *$//')"
  fi
}

# --- run ---------------------------------------------------------------------------------------------------------------------
case "$MODE" in
  order)   load_facts; check_order ;;
  tree)    load_facts; check_tree ;;
  tag)     check_tag ;;
  package) check_package ;;
esac
echo "release-check $MODE${VERSION:+ $VERSION}: $TOTAL checks, $FAILS failed"
[ "$FAILS" = 0 ]
