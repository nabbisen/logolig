#!/usr/bin/env bash
# flathub-check.sh: has Flathub got the release? (RFC 044) It reads, it writes nothing, it uses no token.
#
# Usage: scripts/flathub-check.sh <tag> [--wait]
#   <tag>     the release, X.Y.Z
#   --wait    ask every 5 minutes, for at most 3 hours, then say it gave up
# It reads the Flathub appstream API for this application and says whether the NEWEST release listed is <tag>.
# Exit status 0 only when it is; 1 when it is not (or could not be read); 2 for a usage error.
#
# TEST ONLY: LOGOLIG_FLATHUB_CHECK_TEST_URL (a file:// URL replacing the API address) and
# LOGOLIG_FLATHUB_CHECK_TEST_SECONDS ("INTERVAL:LIMIT" replacing 300:10800) are set by scripts/flathub-update-test.sh
# and by nothing else; unset, the address and the times below are the only ones.
set -euo pipefail

API=https://flathub.org/api/v2/appstream/io.github.nabbisen.Logolig
INTERVAL=300
LIMIT=10800
if [ -n "${LOGOLIG_FLATHUB_CHECK_TEST_URL:-}" ]; then API=$LOGOLIG_FLATHUB_CHECK_TEST_URL; fi
if [ -n "${LOGOLIG_FLATHUB_CHECK_TEST_SECONDS:-}" ]; then
  INTERVAL=${LOGOLIG_FLATHUB_CHECK_TEST_SECONDS%%:*}
  LIMIT=${LOGOLIG_FLATHUB_CHECK_TEST_SECONDS##*:}
fi

usage() { echo "usage: $0 <tag> [--wait]" >&2; exit 2; }
[ $# -ge 1 ] && [ $# -le 2 ] || usage
TAG=$1
WAIT=no
if [ $# -eq 2 ]; then
  [ "$2" = --wait ] || usage
  WAIT=yes
fi
grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' <<<"$TAG" || { echo "flathub-check: the tag '$TAG' must look like X.Y.Z (three numbers, no 'v')" >&2; exit 2; }

# The newest release listed: the highest X.Y.Z of the "releases" list, or an error text on stderr.
newest() {
  local json
  json=$(curl --fail --silent --show-error --max-time 30 "$API") || return 1
  python3 -I -c '
import json, re, sys
try:
    data = json.load(sys.stdin)
    versions = [r["version"] for r in data["releases"] if re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", str(r.get("version", "")))]
except Exception as e:
    sys.exit("the answer is not the expected JSON (%s)" % e)
if not versions:
    sys.exit("the answer lists no release")
print(max(versions, key=lambda v: tuple(int(p) for p in v.split("."))))
' <<<"$json"
}

check_once() {
  local top
  if ! top=$(newest); then
    echo "flathub-check: could not read the newest release from $API" >&2
    return 1
  fi
  if [ "$top" = "$TAG" ]; then
    echo "Flathub lists $TAG as the newest release."
    return 0
  fi
  echo "Flathub lists $top as the newest release; $TAG is not there yet."
  return 1
}

if [ "$WAIT" = no ]; then
  check_once
  exit
fi
waited=0
while :; do
  if check_once; then exit 0; fi
  if [ "$waited" -ge "$LIMIT" ]; then
    echo "flathub-check: gave up after $LIMIT seconds; $TAG is not the newest release on Flathub." >&2
    exit 1
  fi
  sleep "$INTERVAL"
  waited=$((waited + INTERVAL))
done
