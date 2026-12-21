#!/usr/bin/env bash
# shellcheck disable=SC2034  # GH_OUT and GH_ERR are read by the scripts that source this file
# release-net.sh: the network of the release scripts, in two functions, sourced (not run) by release-check-online.sh and
# release-publish-crates.sh (RFC 053). `gh` and `curl` are found on PATH, so a test puts stubs first and never touches the network.
# Read-only: only GET requests; no identity but the User-Agent; the only credential is the one `gh` already has (its login or
# GITHUB_TOKEN). Nothing here prints a token, a signature or a response body. The caller must have `set -u` compatible code and
# defines nothing else that clashes: this file defines USER_AGENT, GH_OUT, GH_ERR, gh_api and http_get.
USER_AGENT='logolig-release-check (https://github.com/nabbisen/logolig)'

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

# find_repo ROOT: sets REPO to $GITHUB_REPOSITORY, or, when that is unset, to owner/name from the origin URL of ROOT (https, git@ and
# ssh forms on github.com). Returns 0 only when REPO is exactly owner/name (letters, digits . _ -, no `..`), so that it can be put in a
# path; the caller prints its own message and exits 2 when it returns 1.
REPO_RE='^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$'
REPO=""
find_repo() {
  local url
  REPO=${GITHUB_REPOSITORY:-}
  if [ -z "$REPO" ]; then
    url=$(git -C "$1" remote get-url origin 2>/dev/null || true)
    REPO=$(sed -nE 's#^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)([^/]+/[^/]+)$#\2#p' <<<"$url")
    REPO=${REPO%.git}
  fi
  if ! grep -Eq "$REPO_RE" <<<"$REPO" || [ "$REPO" = "." ] || grep -q '\.\.' <<<"$REPO"; then return 1; fi
  return 0
}
