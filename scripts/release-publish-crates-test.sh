#!/usr/bin/env bash
# release-publish-crates-test.sh: shows that scripts/release-publish-crates.sh publishes in order, never twice, and refuses what it
# must, without touching crates.io (RFC 053, job C1). `curl` and `cargo` are stubs in a temporary directory placed FIRST on PATH:
# the curl stub answers from fixture files by URL; the cargo stub answers `package` with fixture .crate archives and records every
# `publish` (and, on a successful publish, makes the crate appear in the API fixtures, as the real registry would). Both note anything
# they were not given an answer for, and the test fails on it. No case can reach the real registry: nothing in this file calls the
# real cargo or the real curl.
# RELEASE_PUBLISH_SCRIPT (a path) replaces the script under test: it is how the cases were shown red against an empty script.
# Exit 0 only when every case behaves.
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
SCRIPT=${RELEASE_PUBLISH_SCRIPT:-$HERE/release-publish-crates.sh}
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
BAD=0
V=1.2.3
TOKEN=SECRET-TOKEN-0123456789abcdef
NAMES=(logolig-core logolig-i18n logolig logolig-app)

# --- the stubs --------------------------------------------------------------------------------------------------------------------
BIN=$WORK/bin; mkdir -p "$BIN"
HTTPLOG=$WORK/http.log; CLOG=$WORK/cargo.log; UNEXPECTED=$WORK/unexpected.log; ALLOUT=$WORK/all-output.log; ALLLOG=$WORK/all-logs.log
: > "$HTTPLOG"; : > "$CLOG"; : > "$UNEXPECTED"; : > "$ALLOUT"; : > "$ALLLOG"
cat > "$BIN/curl" <<'STUB'
#!/usr/bin/env bash
echo "curl $*" >> "$STUB_HTTPLOG"
out=""; url=""; want_code=no
while [ $# -gt 0 ]; do
  case "$1" in -o) out=$2; shift 2 ;; -w) want_code=yes; shift 2 ;; -H|--proto|--proto-redir|--max-time|--max-filesize) shift 2 ;; https://*) url=$1; shift ;; *) shift ;; esac
done
key=${url//[^A-Za-z0-9._-]/_}
if [ -z "$out" ] || [ -z "$url" ] || [ ! -f "$STUB_FIX/http/$key.code" ]; then echo "curl $url" >> "$STUB_UNEXPECTED"; exit 6; fi
if [ -f "$STUB_FIX/http/$key.body" ]; then cp "$STUB_FIX/http/$key.body" "$out"; else : > "$out"; fi
[ "$want_code" = yes ] && cat "$STUB_FIX/http/$key.code"
exit 0
STUB
cat > "$BIN/cargo" <<'STUB'
#!/usr/bin/env bash
tok=unset; [ -z "${CARGO_REGISTRY_TOKEN:-}" ] || tok=set
case "$*" in
  "package --workspace --locked --no-verify")
    echo "package token=$tok target=${CARGO_TARGET_DIR:-none}" >> "$STUB_CARGOLOG"
    [ -n "${CARGO_TARGET_DIR:-}" ] || { echo "cargo $*" >> "$STUB_UNEXPECTED"; exit 1; }
    [ ! -f "$STUB_FIX/package-fails" ] || { echo "error: failed to package (stub)" >&2; exit 101; }
    mkdir -p "$CARGO_TARGET_DIR/package"; cp "$STUB_FIX"/local/*.crate "$CARGO_TARGET_DIR/package/"; exit 0 ;;
  "publish --locked --no-verify -p "*)
    name=$5
    echo "publish $name token=$tok" >> "$STUB_CARGOLOG"
    [ ! -f "$STUB_FIX/publish-fails-$name" ] || { echo "error: the token could not publish $name (stub)" >&2; exit 101; }
    if [ ! -f "$STUB_FIX/never-appears" ]; then
      url="https://crates.io/api/v1/crates/$name/$STUB_VERSION"; key=${url//[^A-Za-z0-9._-]/_}
      printf 200 > "$STUB_FIX/http/$key.code"
      printf '{"version":{"crate":"%s","num":"%s","yanked":false}}' "$name" "$STUB_VERSION" > "$STUB_FIX/http/$key.body"
    fi
    echo "Uploaded $name (stub)"; exit 0 ;;
  *) echo "cargo $*" >> "$STUB_UNEXPECTED"; echo "cargo: the stub does not answer: $*" >&2; exit 1 ;;
esac
STUB
chmod +x "$BIN/curl" "$BIN/cargo"
export STUB_HTTPLOG="$HTTPLOG" STUB_CARGOLOG="$CLOG" STUB_UNEXPECTED="$UNEXPECTED" STUB_VERSION="$V"
export PATH="$BIN:$PATH"

# --- fixture .crate archives ------------------------------------------------------------------------------------------------------
cat > "$WORK/mkcrate.py" <<'PY'
import io, json, sys, tarfile
out, name, ver, spec = sys.argv[1], sys.argv[2], sys.argv[3], json.loads(sys.argv[4])
pre = f"{name}-{ver}/"
files = {
    "Cargo.toml": f'[package]\nname = "{name}"\nversion = "{ver}"\nedition = "2024"\n\n[dependencies.serde]\nversion = "1"\n',
    "Cargo.toml.orig": f'[package]\nname = "{name}"\nversion.workspace = true\n',
    "Cargo.lock": 'version = 4\n\n[[package]]\nname = "serde"\nversion = "1.0.0"\n',
    ".cargo_vcs_info.json": json.dumps({"git": {"sha1": "a" * 40}, "path_in_vcs": "crates/" + name}),
    "src/lib.rs": f"// {name}\n",
    "README.md": f"# {name}\n",
}
files.update(spec.get("set", {}))
for d in spec.get("drop", []):
    files.pop(d, None)
with tarfile.open(out, "w:gz") as t:
    for rel, text in sorted(files.items()):
        b = text.encode()
        i = tarfile.TarInfo(pre + rel); i.size = len(b); t.addfile(i, io.BytesIO(b))
    for raw in spec.get("raw", []):
        i = tarfile.TarInfo(raw); b = b"x"; i.size = 1; t.addfile(i, io.BytesIO(b))
    for link in spec.get("symlink", []):
        i = tarfile.TarInfo(pre + link); i.type = tarfile.SYMTYPE; i.linkname = "/etc/passwd"; t.addfile(i)
PY
mkcrate() { python3 -I "$WORK/mkcrate.py" "$1" "$2" "$V" "${3:-{\}}"; }

# --- the fixture workspace and the answers ----------------------------------------------------------------------------------------
ROOT=$WORK/root; mkdir -p "$ROOT/scripts"
printf '# fixture order\nlogolig-core\nlogolig-i18n\nlogolig\nlogolig-app last   # the retired stub\n' > "$ROOT/scripts/release-crates.txt"
FIX=""
key() { echo "${1//[^A-Za-z0-9._-]/_}"; }
http_put() { printf '%s' "$2" > "$FIX/http/$(key "$1").code"; if [ -n "${3:-}" ]; then cp "$3" "$FIX/http/$(key "$1").body"; else rm -f "$FIX/http/$(key "$1").body"; fi; }
api() { echo "https://crates.io/api/v1/crates/$1/$V"; }
dl() { echo "https://static.crates.io/crates/$1/$1-$V.crate"; }
newfix() {   # a fresh answer set: nothing is on crates.io, the tree packages four crates
  FIX=$(mktemp -d "$WORK/fix.XXXXXX"); mkdir -p "$FIX/http" "$FIX/local"; export STUB_FIX=$FIX
  local n; for n in "${NAMES[@]}"; do mkcrate "$FIX/local/$n-$V.crate" "$n"; http_put "$(api "$n")" 404; done
}
present() {   # present NAME [SPEC]: on crates.io; its .crate is the local one unless SPEC changes it
  local f; f=$(mktemp "$WORK/body.XXXXXX"); printf '{"version":{"crate":"%s","num":"%s","yanked":false}}' "$1" "$V" > "$f"; http_put "$(api "$1")" 200 "$f"
  local c; c=$(mktemp "$WORK/crate.XXXXXX"); mkcrate "$c" "$1" "${2:-{\}}"; http_put "$(dl "$1")" 200 "$c"
}

OUT=$WORK/out.txt
run() {   # run ARGS...: the script from $WORK, a real-run environment unless the case overrides it with env
  local rc=0; : > "$CLOG"; : > "$HTTPLOG"
  ( cd "$WORK" && RELEASE_PUBLISH_POLL_INTERVAL=0 RELEASE_PUBLISH_POLL_ATTEMPTS=3 "${ENVV[@]}" "$SCRIPT" "$@" ) > "$OUT" 2>&1 || rc=$?
  cat "$OUT" >> "$ALLOUT"; cat "$CLOG" "$HTTPLOG" >> "$ALLLOG"
  return $rc
}
ENVV=(env CARGO_REGISTRY_TOKEN="$TOKEN" RELEASE_PUBLISH_CONFIRM="$V")
published() { grep '^publish ' "$CLOG" | awk '{print $2}' | tr '\n' ' ' | sed 's/ $//'; }
say() { echo "ok   $1"; }
no() { echo "FAIL $1"; shift; [ $# -gt 0 ] && echo "       $*"; sed 's/^/       /' "$OUT"; BAD=$((BAD + 1)); }
expect() {   # expect NAME STATUS PUBLISHED-LIST TEXT... -- ARGS...: status, the exact list of crates published, texts in the output
  local name=$1 want=$2 pubs=$3; shift 3; local texts=()
  while [ $# -gt 0 ] && [ "$1" != -- ]; do texts+=("$1"); shift; done; shift
  local rc=0; run "$@" || rc=$?; local got; got=$(published); local t miss=""
  for t in "${texts[@]}"; do grep -qF -- "$t" "$OUT" || miss="$miss '$t'"; done
  if [ "$rc" = "$want" ] && [ "$got" = "$pubs" ] && [ -z "$miss" ]; then say "$name"; else no "$name (status $rc wanted $want; published '$got' wanted '$pubs'; missing texts:$miss)"; fi
}

# --- usage -----------------------------------------------------------------------------------------------------------------------
newfix
expect "no version is a usage error" 2 "" --
expect "a malformed version (1.2) is a usage error" 2 "" -- 1.2
expect "a malformed version (v1.2.3) is a usage error" 2 "" -- v1.2.3
expect "a version with text after it is a usage error" 2 "" -- '1.2.3;ls'
expect "an unknown flag is a usage error" 2 "" -- $V --force "$ROOT"
expect "two roots are a usage error" 2 "" -- $V "$ROOT" "$ROOT"
ENVV=(env -u CARGO_REGISTRY_TOKEN -u RELEASE_PUBLISH_CONFIRM)
expect "a real run without the confirmation is refused" 2 "" "RELEASE_PUBLISH_CONFIRM=$V" -- $V "$ROOT"
ENVV=(env CARGO_REGISTRY_TOKEN="$TOKEN" RELEASE_PUBLISH_CONFIRM=9.9.9)
expect "a real run with the confirmation of another version is refused" 2 "" "RELEASE_PUBLISH_CONFIRM" -- $V "$ROOT"
ENVV=(env -u CARGO_REGISTRY_TOKEN RELEASE_PUBLISH_CONFIRM="$V")
expect "a real run without the token is refused" 2 "" "CARGO_REGISTRY_TOKEN" -- $V "$ROOT"
ENVV=(env CARGO_REGISTRY_TOKEN= RELEASE_PUBLISH_CONFIRM="$V")
expect "a real run with an empty token is refused" 2 "" "CARGO_REGISTRY_TOKEN" -- $V "$ROOT"
ENVV=(env CARGO_REGISTRY_TOKEN="$TOKEN" RELEASE_PUBLISH_CONFIRM="$V" RELEASE_PUBLISH_POLL_ATTEMPTS=lots)
expect "a poll setting that is not a number is refused" 2 "" -- $V "$ROOT"
ENVV=(env CARGO_REGISTRY_TOKEN="$TOKEN" RELEASE_PUBLISH_CONFIRM="$V")
if [ ! -s "$CLOG" ] && ! grep -q '^curl' "$HTTPLOG"; then say "... and none of these made a request or called cargo"; else no "a usage error reached the network or cargo"; fi

# --- nothing published: all four, in order ---------------------------------------------------------------------------------------------
newfix
expect "none published: all four are published, in the order of the file" 0 "logolig-core logolig-i18n logolig logolig-app" "all 4 crates are on crates.io" "logolig-core $V: published now" "logolig-app $V: published now" -- $V "$ROOT"
if grep -q '^publish .* token=set$' "$CLOG" && [ "$(grep -c '^publish ' "$CLOG")" = 4 ]; then say "... cargo publish gets the token (in its environment), four times, with --locked --no-verify -p (the verification build would run build scripts with the token)"; else no "the publish calls: $(cat "$CLOG")"; fi
if [ ! -e "$ROOT/target" ]; then say "... nothing was written into the tree (no target directory)"; else no "a target directory appeared in the tree"; fi

# --- all present and identical ---------------------------------------------------------------------------------------------------------
newfix; for n in "${NAMES[@]}"; do present "$n"; done
expect "all four present and identical: nothing published, exit 0" 0 "" "skip (identical" "all 4 crates are on crates.io" "identical before; skipped" -- $V "$ROOT"
if [ "$(grep -c '^package ' "$CLOG")" = 1 ] && grep -q '^package token=unset' "$CLOG"; then say "... the tree is packaged once, and cargo package does not see the token"; else no "the package calls: $(cat "$CLOG")"; fi

# --- resume and adoption ---------------------------------------------------------------------------------------------------------------
newfix; present logolig-core; present logolig-i18n
expect "resume: the first two are present, the last two are published" 0 "logolig logolig-app" "logolig-core $V: skip" "logolig $V: published now" -- $V "$ROOT"
newfix; present logolig-core
expect "a first crate published by hand and identical is adopted" 0 "logolig-i18n logolig logolig-app" "logolig-core $V: identical before; skipped" -- $V "$ROOT"

# --- a present crate that differs: nothing at all is published -------------------------------------------------------------------------------
newfix; present logolig-i18n '{"set":{"src/lib.rs":"// changed after the tag\n"}}'
expect "a present crate that differs: nothing is published, even though the first crate is absent" 1 "" "src/lib.rs (the bytes differ)" "NOT what this tree would publish" "NOTHING was published" -- $V "$ROOT"
newfix; present logolig-core '{"set":{"extra.txt":"only on crates.io\n"}}'
expect "a file only on crates.io is a difference" 1 "" "extra.txt (only on crates.io)" -- $V "$ROOT"
newfix; present logolig-core '{"drop":["README.md"]}'
expect "a file only in the package of this tree is a difference" 1 "" "README.md (only in the package of this tree)" -- $V "$ROOT"
newfix; present logolig-core '{"set":{"Cargo.toml.orig":"[package]\nname = \"x\"\n"}}'
expect "the author's manifest (Cargo.toml.orig) is compared by bytes" 1 "" "Cargo.toml.orig (the bytes differ)" -- $V "$ROOT"
newfix; present logolig-core '{"set":{"Cargo.toml":"[package]\nname = \"logolig-core\"\nversion = \"1.2.3\"\nedition = \"2024\"\n\n[dependencies.serde]\nversion = \"2\"\n"}}'
expect "a different dependency in the normalised manifest is a difference" 1 "" "Cargo.toml (dependencies differs)" -- $V "$ROOT"
newfix; present logolig-core '{"set":{".cargo_vcs_info.json":"{\"git\":{\"sha1\":\"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\"}}"}}'
expect "a package built from another commit is a difference" 1 "" ".cargo_vcs_info.json (built from another commit)" -- $V "$ROOT"
newfix; present logolig-core '{"set":{"Cargo.lock":"version = 4\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.9\"\n"}}'
expect "other locked dependencies are a difference" 1 "" "Cargo.lock (the locked dependencies differ)" -- $V "$ROOT"

# --- what cargo versions may legitimately do differently -------------------------------------------------------------------------------
newfix; present logolig-core '{"set":{"Cargo.toml":"# written by another cargo\n[dependencies]\nserde = { version = \"1\" }\n\n[package]\nversion = \"1.2.3\"\nedition = \"2021\"\nname = \"logolig-core\"\n"},"drop":["Cargo.lock",".cargo_vcs_info.json"]}'
expect "a manifest in other order and style, no Cargo.lock and no vcs info: identical" 0 "logolig-i18n logolig logolig-app" "logolig-core $V: skip (identical" -- $V "$ROOT"
newfix; present logolig-core '{"set":{"Cargo.lock":"version = 3\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n"}}'
expect "a Cargo.lock in another format version: identical" 0 "logolig-i18n logolig logolig-app" "logolig-core $V: skip (identical" -- $V "$ROOT"

# --- unknown states: nothing is published ----------------------------------------------------------------------------------------------
newfix; http_put "$(api logolig-i18n)" 500
expect "crates.io answers 500: unknown, nothing is published" 1 "" "crates.io answered 500" "NOTHING was published" -- $V "$ROOT"
newfix; http_put "$(api logolig-i18n)" 000
expect "no answer at all: unknown, nothing is published" 1 "" "crates.io answered 000" -- $V "$ROOT"
newfix; f=$WORK/b1; printf '{"version":{"crate":"logolig-other","num":"%s","yanked":false}}' "$V" > "$f"; http_put "$(api logolig-i18n)" 200 "$f"
expect "an answer that names another crate: unknown" 1 "" "names 'logolig-other $V live'" -- $V "$ROOT"
newfix; f=$WORK/b2; printf '{"version":{"crate":"logolig-i18n","num":"9.9.9","yanked":false}}' > "$f"; http_put "$(api logolig-i18n)" 200 "$f"
expect "an answer that names another version: unknown" 1 "" "names 'logolig-i18n 9.9.9 live'" -- $V "$ROOT"
newfix; f=$WORK/b3; printf 'not json' > "$f"; http_put "$(api logolig-i18n)" 200 "$f"
expect "an answer that is not JSON: unknown" 1 "" "nothing readable" -- $V "$ROOT"
newfix; f=$WORK/b4; printf '{"version":{"crate":"logolig-i18n","num":"%s","yanked":true}}' "$V" > "$f"; http_put "$(api logolig-i18n)" 200 "$f"
expect "a yanked version: stop, a person decides" 1 "" "yanked" -- $V "$ROOT"
newfix; present logolig-i18n; http_put "$(dl logolig-i18n)" 404
expect "present, but its .crate cannot be downloaded: stop" 1 "" "could not be downloaded (answer 404)" -- $V "$ROOT"
newfix; present logolig-i18n; : > "$FIX/package-fails"
expect "present, but this tree cannot be packaged to compare: stop" 1 "" "could not be packaged to compare" -- $V "$ROOT"
newfix; present logolig-i18n; printf 'this is not an archive' > "$WORK/junk"; http_put "$(dl logolig-i18n)" 200 "$WORK/junk"
expect "a download that is not an archive: stop" 1 "" "the comparison could not be made" -- $V "$ROOT"
newfix; present logolig-i18n '{"raw":["../evil"]}'
expect "an archive entry that leaves the crate's folder: refused" 1 "" "the comparison could not be made" "outside" -- $V "$ROOT"
newfix; present logolig-i18n '{"symlink":["link"]}'
expect "an archive entry that is a link: refused" 1 "" "the comparison could not be made" "not a regular file" -- $V "$ROOT"

# --- failures during publishing --------------------------------------------------------------------------------------------------------
newfix; : > "$FIX/publish-fails-logolig-i18n"
expect "cargo publish fails on the second crate: the third and fourth are never attempted" 1 "logolig-core logolig-i18n" "cargo publish failed for logolig-i18n" "published by this run: logolig-core" "first version published by hand" -- $V "$ROOT"
newfix; : > "$FIX/publish-fails-logolig-core"
expect "cargo publish fails on the first crate (a brand-new crate and a token that cannot create it): nothing else is attempted" 1 "logolig-core" "published by this run: nothing" "will be adopted" -- $V "$ROOT"
newfix; : > "$FIX/never-appears"
expect "the crate never shows on crates.io after publishing: the timeout message, nothing after it is attempted" 1 "logolig-core" "did not show on crates.io after 3 checks" "the upload may still complete" -- $V "$ROOT"

# --- the dry run ------------------------------------------------------------------------------------------------------------------------
newfix
expect "--dry-run: the plan, exit 0, cargo publish is never called" 0 "" "plan  logolig-core $V: publish" "dry run ends here" "cargo publish was not called" -- $V --dry-run "$ROOT"
if ! grep -q '^publish' "$CLOG"; then say "... the cargo log has no publish line"; else no "a dry run called cargo publish"; fi
newfix; present logolig-core; present logolig-app
expect "--dry-run with some present: skip and publish lines, nothing published" 0 "" "logolig-core $V: skip (identical" "logolig-i18n $V: publish" -- $V --dry-run "$ROOT"
ENVV=(env -u CARGO_REGISTRY_TOKEN -u RELEASE_PUBLISH_CONFIRM)
newfix
expect "--dry-run needs neither the token nor the confirmation" 0 "" "dry run ends here" -- $V --dry-run "$ROOT"
newfix; present logolig-i18n '{"set":{"src/lib.rs":"// changed\n"}}'
expect "--dry-run reports a difference with exit 1" 1 "" "src/lib.rs (the bytes differ)" -- $V --dry-run "$ROOT"
ENVV=(env CARGO_REGISTRY_TOKEN="$TOKEN" RELEASE_PUBLISH_CONFIRM="$V")
newfix
expect "--dry-run with a token and the confirmation set still publishes nothing" 0 "" "dry run ends here" -- $V --dry-run "$ROOT"

# --- hostile values ---------------------------------------------------------------------------------------------------------------------
newfix; ORIG=$(cat "$ROOT/scripts/release-crates.txt")
printf 'logolig-core\nevil;touch /tmp/pwned-c1\n' > "$ROOT/scripts/release-crates.txt"
expect "a crate name with ; in the order file: refused before any request" 1 "" "not a crate name" "nothing was published" -- $V "$ROOT"
printf 'logolig-core\n--allow-dirty\n' > "$ROOT/scripts/release-crates.txt"
expect "a crate name that looks like a cargo flag: refused" 1 "" "not a crate name" -- $V "$ROOT"
printf 'logolig-core\n../x\n' > "$ROOT/scripts/release-crates.txt"
expect "a crate name with .. : refused" 1 "" "not a crate name" -- $V "$ROOT"
printf 'logolig-core\nlogolig-core\n' > "$ROOT/scripts/release-crates.txt"
expect "a crate named twice: refused" 1 "" "twice" -- $V "$ROOT"
printf 'logolig-core extra\n' > "$ROOT/scripts/release-crates.txt"
expect "something after the name that is not 'last': refused" 1 "" "not 'last'" -- $V "$ROOT"
printf '# nothing\n' > "$ROOT/scripts/release-crates.txt"
expect "an order file with no crate: refused" 1 "" "names no crate" -- $V "$ROOT"
rm "$ROOT/scripts/release-crates.txt"
expect "no order file: refused" 1 "" "does not exist" -- $V "$ROOT"
printf '%s\n' "$ORIG" > "$ROOT/scripts/release-crates.txt"
if ! grep -q '^curl' "$HTTPLOG" && [ ! -e /tmp/pwned-c1 ]; then say "... and no request was made and nothing was executed"; else no "a hostile name reached a request or was executed"; fi
newfix; f=$WORK/b5; printf '{"version":{"crate":"x; touch /tmp/pwned-c1","num":"%s","yanked":false}}' "$V" > "$f"; http_put "$(api logolig-i18n)" 200 "$f"
expect "a hostile name in an answer: unknown, printed safely, not executed" 1 "" "names" -- $V "$ROOT"
if [ ! -e /tmp/pwned-c1 ]; then say "... nothing was executed"; else no "/tmp/pwned-c1 exists"; fi

# --- the token, the requests, the stubs -------------------------------------------------------------------------------------------------
if ! grep -qF "$TOKEN" "$ALLOUT" "$ALLLOG"; then say "the token appears in no output and in no recorded command line or request"; else no "the token was printed or recorded"; grep -nF "$TOKEN" "$ALLOUT" "$ALLLOG" | head -3; fi
if [ ! -s "$UNEXPECTED" ]; then say "the stubs were never asked for anything they had no answer for (no case reached the real registry)"; else no "the stubs were asked unexpected things:"; sed 's/^/       /' "$UNEXPECTED"; fi
if grep '^curl ' "$ALLLOG" | grep -vq -- "--proto =https .*-H User-Agent: logolig-release-check (https://github.com/nabbisen/logolig)"; then no "a curl call lacked --proto =https or the User-Agent"; else say "every request was https only and carried the one User-Agent"; fi
if grep '^curl ' "$ALLLOG" | grep -qiE -- 'authorization|--user| -u |-X |--request|--data| -d | -F |--upload|-T '; then no "a request carried a credential, a method or a body"; else say "every request was a plain GET: no credential, method or body (the token goes to cargo's environment only)"; fi
if ! grep '^curl ' "$ALLLOG" | grep -vqE 'https://(crates\.io/api/v1/crates/[a-z0-9_-]+/[0-9.]+|static\.crates\.io/crates/[a-z0-9_-]+/[a-z0-9_-]+-[0-9.]+\.crate) *$'; then say "every URL was one of the two shapes: the API of a crate version, or its .crate on static.crates.io"; else no "an unexpected URL shape"; grep '^curl ' "$ALLLOG" | grep -vE 'https://(crates\.io/api/v1/crates/[a-z0-9_-]+/[0-9.]+|static\.crates\.io/crates/[a-z0-9_-]+/[a-z0-9_-]+-[0-9.]+\.crate) *$' | head -3; fi

if [ "$BAD" = 0 ]; then echo "ALL RELEASE-PUBLISH-CRATES CASES BEHAVE"; else echo "$BAD CASE(S) FAILED"; exit 1; fi
