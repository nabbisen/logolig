#!/usr/bin/env bash
# release-workflow-test.sh: the invariants of .github/workflows/release.yml as a test (RFC 053, jobs C2, C4). The release workflow is the
# one file that can publish; this keeps it that way. Plain text analysis with `python3 -I` (no third-party module); a step of ci.yml.
# Usage: scripts/release-workflow-test.sh            checks the real file, then shows every assertion fail on a deliberately broken copy
# RELEASE_WORKFLOW_FILE (a path) checks that file instead and skips the broken copies: how the checks were shown red.
# The invariants (each a named assertion):
#   (a) `environment:` occurs exactly once, in the job `publish`, and names `release`;
#   (b) no `write` permission (and no `write-all`) anywhere but the job `publish`; `id-token` only there; the publish job has exactly
#       contents: write, id-token: write (no `actions: read`: it was only for the approvals, which are gone);
#   (c) CARGO_REGISTRY_TOKEN occurs exactly once, in the `env:` of the one step that runs scripts/release-publish-crates.sh, in the
#       publish job, and in no `run:` text; the crates.io token output is used in that one step only;
#   (d) every `uses:` that is not a local path is pinned by a 40-hex commit;
#   (e) no `run:` text contains `${{ }}` at all (event and input text goes through `env:`);
#   (f) the publish job's `if:` has the push event, the fork guard and the three `result == 'success'` conditions;
#   (g) in the publish job the steps are, in this order: guard actor, guard tag, draft Release (`--draft`), crates.io token, publish
#       crates, verify, make public (`gh release edit`), and `--draft=false` appears only in that last place;
#   (h) the top-level `permissions:` is `contents: read` and nothing else;
#   (i) the triggers are a push of version tags and workflow_dispatch: no pull_request(_target), schedule, workflow_run or branches;
#   (j) no cache action; (k) every job that runs on a runner has timeout-minutes;
#   (m) nothing that publishes (`cargo publish`, release-publish-crates.sh, `gh release`) appears outside the publish job;
#   (l) the two workflows that release.yml calls have no write permission, no id-token and no environment;
#   (o) no `approv` word (any case) in any `run:` text of the publish job: there is no approval click any more, and nothing may
#       quietly come back to wait for one or to read approvals;
#   (p) the Flathub jobs (RFC 053 D2): `flathub-update` runs on a push only and never has `candidate`; `flathub-rehearsal` runs on
#       workflow_dispatch only, with `candidate: ${{ github.sha }}`; nothing else sets `candidate`; the report needs both;
#   (q) in flathub-update.yml: the artifact `flathub-update-*` and the tag-mode script call are only in steps whose `if` says
#       `env.CANDIDATE == ''`, the artifact `flathub-rehearsal-*` and `--candidate` only in steps whose `if` says `env.CANDIDATE != ''`,
#       both kinds exist, and the candidate is checked as a 40-hex hash: a rehearsal never names a `flathub-update-*` artifact and a
#       tag run never runs the candidate mode;
#   (n) the one `gh release create` line has `--draft`, `--verify-tag` and `--target "$GITHUB_SHA"` (a quoted environment variable, no
#       `${{ }}`): the check "may this token write workflows" then looks at the release commit, not at the latest push to main.
# shellcheck disable=SC2016  # the mutations are Python text in single quotes: nothing is meant to expand
set -u
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REAL=$HERE/../.github/workflows/release.yml
FILE=${RELEASE_WORKFLOW_FILE:-$REAL}
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT

cat > "$WORK/check.py" <<'PY'
import re, sys, os
path = sys.argv[1]
raw = open(path, encoding="utf-8").read().split("\n")
problems = {}
def fail(name, text): problems.setdefault(name, []).append(text)

# ---- parse: jobs, steps, run blocks ------------------------------------------------------------------------------------------------
lines = []          # dicts: n, raw, text (comment stripped), job, step, in_run
job = None; step = -1; in_jobs = False; run_indent = None
for n, r in enumerate(raw, 1):
    stripped = r.strip()
    in_run = False
    if run_indent is not None:
        if stripped == "" or (len(r) - len(r.lstrip())) > run_indent:
            lines.append(dict(n=n, raw=r, text="", job=job, step=step, in_run=True)); continue
        run_indent = None
    text = "" if stripped.startswith("#") else re.sub(r"\s+#.*$", "", r)
    if re.match(r"^jobs:\s*$", r): in_jobs = True; job = None; step = -1
    elif in_jobs and re.match(r"^[A-Za-z0-9_-]", r): in_jobs = False; job = None
    m = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", text) if in_jobs else None
    if m: job = m.group(1); step = -1
    if in_jobs and re.match(r"^      - ", text): step += 1
    mr = re.match(r"^(\s*)(-\s+)?run:\s*(.*)$", text)
    if mr:
        key_indent = len(mr.group(1)) + (len(mr.group(2)) if mr.group(2) else 0)
        rest = mr.group(3).strip()
        if re.fullmatch(r"[|>][-+]?", rest): run_indent = key_indent
        lines.append(dict(n=n, raw=r, text=text, job=job, step=step, in_run=False, run_inline=rest if not re.fullmatch(r"[|>][-+]?", rest) else ""))
        continue
    lines.append(dict(n=n, raw=r, text=text, job=job, step=step, in_run=False))

def keylines(): return [l for l in lines if not l["in_run"] and l["text"].strip()]
def run_text(job_name=None, step_idx=None):
    out = []
    for l in lines:
        if job_name is not None and l["job"] != job_name: continue
        if step_idx is not None and l["step"] != step_idx: continue
        if l["in_run"]: out.append(l["raw"])
        elif l.get("run_inline"): out.append(l["run_inline"])
    return "\n".join(out)
jobs = []
for l in lines:
    if l["job"] and l["job"] not in jobs: jobs.append(l["job"])

# ---- (a) environment ---------------------------------------------------------------------------------------------------------------
env_lines = [l for l in keylines() if re.match(r"^\s+environment:", l["text"])]
if len(env_lines) != 1: fail("a", "`environment:` occurs %d times, wanted exactly 1" % len(env_lines))
for l in env_lines:
    if l["job"] != "publish": fail("a", "line %d: `environment:` is in the job '%s', not in 'publish'" % (l["n"], l["job"]))
    if not re.match(r"^\s+environment:\s*release\s*$", l["text"]): fail("a", "line %d: the environment is not `release`" % l["n"])

# ---- (b) write permissions ---------------------------------------------------------------------------------------------------------
for l in keylines():
    t = l["text"]
    if re.match(r"^\s*permissions:\s*write-all", t) or re.match(r"^\s+[A-Za-z-]+:\s*write\s*$", t) or re.match(r"^\s+id-token:", t):
        if l["job"] != "publish": fail("b", "line %d: `%s` outside the job 'publish' (job: %s)" % (l["n"], t.strip(), l["job"]))
pub_perm = {}
in_perm = False
for l in keylines():
    if l["job"] != "publish": continue
    t = l["text"]
    if re.match(r"^    permissions:\s*$", t): in_perm = True; continue
    if in_perm:
        m = re.match(r"^      ([A-Za-z-]+):\s*(\S+)\s*$", t)
        if m: pub_perm[m.group(1)] = m.group(2); continue
        in_perm = False
if pub_perm != {"contents": "write", "id-token": "write"}:
    fail("b", "the publish job's permissions are %r, wanted exactly contents: write, id-token: write" % pub_perm)

# ---- (c) the token -----------------------------------------------------------------------------------------------------------------
tok = [l for l in keylines() if "CARGO_REGISTRY_TOKEN" in l["text"]]
if len(tok) != 1: fail("c", "CARGO_REGISTRY_TOKEN occurs %d times outside run texts, wanted exactly 1" % len(tok))
if "CARGO_REGISTRY_TOKEN" in run_text(): fail("c", "CARGO_REGISTRY_TOKEN appears inside a `run:` text")
for l in tok:
    if l["job"] != "publish": fail("c", "line %d: CARGO_REGISTRY_TOKEN is in the job '%s'" % (l["n"], l["job"]))
    if "release-publish-crates.sh" not in run_text(l["job"], l["step"]): fail("c", "line %d: the step with the token does not run release-publish-crates.sh" % l["n"])
    # the nearest less-indented line above must be `env:`
    ind = len(l["raw"]) - len(l["raw"].lstrip())
    above = [x for x in lines[:l["n"] - 1] if not x["in_run"] and x["text"].strip() and (len(x["raw"]) - len(x["raw"].lstrip())) < ind]
    if not above or above[-1]["text"].strip() != "env:": fail("c", "line %d: CARGO_REGISTRY_TOKEN is not directly in an `env:`" % l["n"])
outs = [l for l in keylines() if re.search(r"steps\.[A-Za-z0-9_-]+\.outputs\.token", l["text"])]
if len(outs) != 1 or (tok and outs and (outs[0]["job"], outs[0]["step"]) != (tok[0]["job"], tok[0]["step"])):
    fail("c", "the crates.io token output is used %d times; it must be used once, in the step with CARGO_REGISTRY_TOKEN" % len(outs))

# ---- (d) pinned actions ------------------------------------------------------------------------------------------------------------
for l in keylines():
    m = re.match(r"^\s*(-\s+)?uses:\s*(\S+)", l["text"])
    if m and not m.group(2).startswith("./") and not re.search(r"@[0-9a-f]{40}$", m.group(2)):
        fail("d", "line %d: `%s` is not pinned by a 40-hex commit" % (l["n"], m.group(2)))

# ---- (e) no ${{ }} in run texts ----------------------------------------------------------------------------------------------------
for l in lines:
    if (l["in_run"] and "${{" in l["raw"]) or ("${{" in (l.get("run_inline") or "")):
        fail("e", "line %d: `${{` inside a `run:` text (data must go through `env:`)" % l["n"])

# ---- (f) the publish job's condition -----------------------------------------------------------------------------------------------
cond = [l["text"] for l in keylines() if l["job"] == "publish" and re.match(r"^    if:", l["text"])]
if len(cond) != 1: fail("f", "the publish job has %d `if:` lines, wanted 1" % len(cond))
else:
    for want in ("github.event_name == 'push'", "!github.event.repository.fork", "needs.gate.result == 'success'",
                 "needs.windows.result == 'success'", "needs.report.result == 'success'", "!cancelled()"):
        if want not in cond[0]: fail("f", "the publish job's `if:` lacks `%s`" % want)

# ---- (g) the order of the publish job's steps --------------------------------------------------------------------------------------
pub_steps = sorted({l["step"] for l in lines if l["job"] == "publish" and l["step"] >= 0})
def step_blob(i): return "\n".join(l["raw"] for l in lines if l["job"] == "publish" and l["step"] == i)
marks = [("guard actor", "release-guard.sh actor"), ("guard tag", "release-guard.sh tag"), ("draft release", "gh release create"),
         ("crates.io token", "crates-io-auth-action@"), ("publish crates", "release-publish-crates.sh"),
         ("verify", "release-check-online.sh crates-state"), ("make public", "gh release edit")]
pos = []
for label, needle in marks:
    hits = [(i, step_blob(i).find(needle)) for i in pub_steps if needle in step_blob(i) and not (needle.startswith("release-publish-crates.sh") and False)]
    # a comment line in a step must not count: use only non-comment lines
    hits = []
    for i in pub_steps:
        body = "\n".join(l["raw"] for l in lines if l["job"] == "publish" and l["step"] == i and not l["raw"].strip().startswith("#"))
        if needle in body: hits.append((i, body.find(needle)))
    if len(hits) != 1: fail("g", "'%s' (%s) occurs in %d steps of the publish job, wanted exactly 1" % (label, needle, len(hits))); pos.append(None)
    else: pos.append(hits[0])
if None not in pos and pos != sorted(pos): fail("g", "the publish job's steps are not in the order: guard actor, guard tag, draft, token, publish crates, verify, make public")
for l in lines:
    body = l["raw"]
    if "gh release create" in body and l["job"] == "publish" and "--draft" not in body.replace("--draft=false", ""): fail("g", "line %d: the Release is not created as a draft" % l["n"])
    if "--draft=false" in body and not body.strip().startswith("#"):
        if l["job"] != "publish" or "gh release edit" not in body: fail("g", "line %d: `--draft=false` outside the final `gh release edit`" % l["n"])
        elif pos and pos[4] and (l["step"], 0) <= pos[4]: fail("g", "line %d: the Release is made public before the crates are published" % l["n"])

# ---- (h) the top-level permissions -------------------------------------------------------------------------------------------------
top = []; on_top = False
for r in raw:
    if re.match(r"^permissions:\s*$", r): on_top = True; continue
    if on_top:
        if re.match(r"^\s+\S", r) and not r.strip().startswith("#"): top.append(r.strip())
        elif r.strip() == "" or r.strip().startswith("#"): continue
        else: break
if top != ["contents: read"]: fail("h", "the top-level permissions are %r, wanted exactly ['contents: read']" % top)

# ---- (i) the triggers --------------------------------------------------------------------------------------------------------------
on_block = []; on_top = False
for r in raw:
    if re.match(r"^on:\s*$", r): on_top = True; continue
    if on_top:
        if r.strip() == "" or r.strip().startswith("#") or re.match(r"^\s+\S", r): on_block.append(r)
        else: break
ob = "\n".join(re.sub(r"\s+#.*$", "", x) for x in on_block)
for bad in ("pull_request", "pull_request_target", "schedule", "workflow_run", "issue_comment", "branches:", "workflow_call"):
    if re.search(r"^\s+%s" % re.escape(bad), ob, re.M): fail("i", "the trigger `%s` is present" % bad)
for need in ("push:", "tags:", "workflow_dispatch:"):
    if need not in ob: fail("i", "the trigger block lacks `%s`" % need)

# ---- (j) no cache ------------------------------------------------------------------------------------------------------------------
for l in keylines():
    if re.search(r"uses:\s*actions/cache", l["text"]): fail("j", "line %d: a cache action" % l["n"])

# ---- (k) timeouts ------------------------------------------------------------------------------------------------------------------
for j in jobs:
    body = [l for l in keylines() if l["job"] == j and l["step"] == -1]
    if any(re.match(r"^    runs-on:", l["text"]) for l in body) and not any(re.match(r"^    timeout-minutes:", l["text"]) for l in body):
        fail("k", "the job '%s' runs on a runner but has no timeout-minutes" % j)

# ---- (m) nothing publishes outside the publish job ---------------------------------------------------------------------------------
for l in lines:
    if l["job"] == "publish" or l["job"] is None: continue
    body = l["raw"] if (l["in_run"] or l.get("run_inline")) else l["text"]
    if body.strip().startswith("#"): continue
    for needle in ("cargo publish", "release-publish-crates.sh", "gh release create", "gh release edit", "gh release upload", "release-guard.sh"):
        if needle in body: fail("m", "line %d (job %s): `%s` outside the publish job" % (l["n"], l["job"], needle))

# ---- (n) the draft Release is created with its target -----------------------------------------------------------------------------
creates = [l for l in lines if not l["raw"].strip().startswith("#") and "gh release create" in l["raw"] and l["job"] == "publish"]
if len(creates) != 1: fail("n", "`gh release create` occurs %d times in the publish job, wanted exactly 1" % len(creates))
for l in creates:
    for want in ("--draft", "--verify-tag", '--target "$GITHUB_SHA"'):
        if want not in l["raw"].replace("--draft=false", ""): fail("n", "line %d: `gh release create` lacks `%s`" % (l["n"], want))

# ---- (o) no approval wording in the publish job's run texts -----------------------------------------------------------------------
for l in lines:
    if l["job"] != "publish": continue
    body = l["raw"] if l["in_run"] else (l.get("run_inline") or "")
    if re.search(r"approv", body, re.I): fail("o", "line %d: a run text of the publish job says `approv...`: %s" % (l["n"], body.strip()[:80]))

# ---- (p) the Flathub jobs of release.yml -----------------------------------------------------------------------------------------
def job_keylines(j): return [l for l in keylines() if l["job"] == j and l["step"] == -1]
fu = job_keylines("flathub-update"); fr = job_keylines("flathub-rehearsal")
def ifs(ls): return [l["text"] for l in ls if re.match(r"^    if:", l["text"])]
if not fu: fail("p", "the job flathub-update is missing")
else:
    i = ifs(fu)
    if len(i) != 1 or "github.event_name == 'push'" not in i[0] or "workflow_dispatch" in i[0]: fail("p", "the job flathub-update does not run on a push only: %r" % i)
    if any("candidate" in l["text"] for l in fu): fail("p", "the job flathub-update (a tag run) sets `candidate`: a tag run must always use the tag mode")
    if not any(re.match(r"^    uses:\s*\./\.github/workflows/flathub-update\.yml\s*$", l["text"]) for l in fu): fail("p", "the job flathub-update does not call flathub-update.yml")
if not fr: fail("p", "the job flathub-rehearsal is missing")
else:
    i = ifs(fr)
    if len(i) != 1 or "github.event_name == 'workflow_dispatch'" not in i[0] or "'push'" in i[0]: fail("p", "the job flathub-rehearsal does not run on workflow_dispatch only: %r" % i)
    if not any(re.match(r"^      candidate:\s*\$\{\{ github\.sha \}\}\s*$", l["text"]) for l in fr): fail("p", "the job flathub-rehearsal does not pass `candidate: ${{ github.sha }}`")
    if not any(re.match(r"^      contents:\s*read\s*$", l["text"]) for l in fr): fail("p", "the job flathub-rehearsal lacks `contents: read`")
    if not any(re.match(r"^    uses:\s*\./\.github/workflows/flathub-update\.yml\s*$", l["text"]) for l in fr): fail("p", "the job flathub-rehearsal does not call flathub-update.yml")
for l in keylines():
    if re.match(r"^\s+candidate:", l["text"]) and l["job"] != "flathub-rehearsal": fail("p", "line %d: `candidate:` outside the job flathub-rehearsal (job: %s)" % (l["n"], l["job"]))
    if "flathub-update.yml" in l["text"] and l["job"] not in ("flathub-update", "flathub-rehearsal"): fail("p", "line %d: flathub-update.yml is called by the job %s" % (l["n"], l["job"]))
rep_needs = " ".join(l["text"] for l in job_keylines("report") if re.match(r"^    needs:", l["text"]))
for need in ("flathub-update", "flathub-rehearsal"):
    if need not in rep_needs: fail("p", "the report job does not need %s" % need)
rf = [l["text"] for l in keylines() if l["job"] == "report" and "R_FLATHUB" in l["text"]]
if len(rf) != 1 or "needs.flathub-update.result" not in rf[0] or "needs.flathub-rehearsal.result" not in rf[0]: fail("p", "the report's R_FLATHUB does not read both Flathub jobs")

# ---- (q) flathub-update.yml: which mode and which artifact, by the one input -------------------------------------------------------
if os.path.realpath(path) == os.path.realpath(os.environ.get("REAL_FILE", "")):
    try: fl = open(os.path.join(os.path.dirname(path), "flathub-update.yml"), encoding="utf-8").read().split("\n")
    except OSError: fl = None; fail("q", "flathub-update.yml cannot be read")
    if fl is not None:
        blocks = []; cur = None
        for r in fl:
            if re.match(r"^      - ", r): cur = []; blocks.append(cur)
            if cur is not None and not r.strip().startswith("#"): cur.append(r)
        def cond(b):
            m = [re.sub(r"\s+#.*$", "", x) for x in b if re.match(r"^        if:", x)]
            return m[0] if len(m) == 1 else None
        tagcall = r'flathub-update\.sh "\$TAG"'
        n_tag = n_reh = n_art_tag = n_art_reh = 0
        for b in blocks:
            t = "\n".join(b); c = cond(b)
            if "flathub-update-${{" in t:
                n_art_tag += 1
                if c is None or "env.CANDIDATE == ''" not in c or "env.CANDIDATE !=" in c: fail("q", "a step names the artifact flathub-update-* without `if: env.CANDIDATE == ''`: %s" % t.splitlines()[0].strip())
            if "flathub-rehearsal-${{" in t:
                n_art_reh += 1
                if c is None or "env.CANDIDATE != ''" not in c or "env.CANDIDATE ==" in c: fail("q", "a step names flathub-rehearsal-* without `if: env.CANDIDATE != ''`: %s" % t.splitlines()[0].strip())
            if re.search(tagcall, t):
                n_tag += 1
                if c is None or "env.CANDIDATE == ''" not in c or "--candidate" in t: fail("q", "the tag-mode script call is not only under `if: env.CANDIDATE == ''`")
            if "--candidate" in t:
                n_reh += 1
                if c is None or "env.CANDIDATE != ''" not in c or re.search(tagcall, t): fail("q", "the candidate-mode script call is not only under `if: env.CANDIDATE != ''`")
        if min(n_tag, n_reh, n_art_tag, n_art_reh) < 1: fail("q", "a kind of step is missing: tag call %d, candidate call %d, update artifact %d, rehearsal artifact %d" % (n_tag, n_reh, n_art_tag, n_art_reh))
        whole = "\n".join(fl)
        if "[0-9a-f]{40}" not in whole: fail("q", "the candidate is not checked as a 40-hex hash")
        if not re.search(r"^      CANDIDATE:\s*\$\{\{ inputs\.candidate \}\}\s*$", whole, re.M): fail("q", "CANDIDATE is not taken from inputs.candidate through env")

# ---- (l) the called workflows ------------------------------------------------------------------------------------------------------
if os.path.realpath(path) == os.path.realpath(os.environ.get("REAL_FILE", "")):
    d = os.path.dirname(path)
    for other in ("windows-package.yml", "flathub-update.yml"):
        try: t = open(os.path.join(d, other), encoding="utf-8").read().split("\n")
        except OSError: fail("l", "%s cannot be read" % other); continue
        for n, r in enumerate(t, 1):
            if r.strip().startswith("#"): continue
            r = re.sub(r"\s+#.*$", "", r)
            if re.match(r"^\s+[A-Za-z-]+:\s*write\s*$", r) or re.match(r"^\s*(id-token|environment):", r) or "write-all" in r:
                fail("l", "%s line %d: `%s`" % (other, n, r.strip()))

NAMES = {"a": "environment only in publish", "b": "write permissions and id-token only in publish", "c": "the token in one step only",
         "d": "actions pinned by commit", "e": "no ${{ }} in run texts", "f": "the publish job's condition", "g": "the order of the publish steps",
         "h": "top-level permissions", "i": "triggers", "j": "no cache", "k": "timeouts", "l": "the called workflows", "m": "nothing publishes outside publish",
         "p": "the Flathub jobs: tag mode on a push, candidate mode on a dispatch", "q": "flathub-update.yml: mode and artifact follow the one input",
         "n": "the draft Release is created with --target", "o": "no approval wording in the publish job's run texts"}
bad = 0
for k in "abcdefghijklmnopq":
    if k in "lq" and os.path.realpath(path) != os.path.realpath(os.environ.get("REAL_FILE", "")): continue
    if k in problems:
        bad += 1
        print("FAIL (%s) %s" % (k, NAMES[k]))
        for p in problems[k][:4]: print("       " + p)
    else: print("ok   (%s) %s" % (k, NAMES[k]))
sys.exit(1 if bad else 0)
PY

check() { REAL_FILE="$REAL" python3 -I "$WORK/check.py" "$1"; }

if [ -n "${RELEASE_WORKFLOW_FILE:-}" ]; then
  check "$FILE"; rc=$?; [ "$rc" = 0 ] && echo "ALL RELEASE-WORKFLOW INVARIANTS HOLD"; exit "$rc"
fi

BAD=0
echo "== the real file =="
if check "$FILE" > "$WORK/real.txt" 2>&1; then cat "$WORK/real.txt"; else cat "$WORK/real.txt"; BAD=$((BAD + 1)); fi

# --- deliberately broken copies: each must fail exactly its assertion ---------------------------------------------------------------
echo "== broken copies (each must fail the named assertion) =="
mutate() {   # mutate NAME ASSERTION PYTHON-EXPR-on-s : writes a copy, runs the check, wants FAIL (ASSERTION)
  local name=$1 want=$2 expr=$3 copy="$WORK/broken.yml" out="$WORK/broken.txt"
  python3 -I - "$FILE" "$copy" "$expr" <<'PY' || { echo "FAIL $name: the mutation did not apply"; BAD=$((BAD + 1)); return; }
import sys, re
s = open(sys.argv[1]).read()
expr = sys.argv[3]
if expr.startswith("exec:"):
    env = {"s": s, "re": re}
    exec(expr[5:], env)
    t = env["t"]
else:
    t = eval(expr, {"s": s, "re": re})
if t == s: sys.exit(1)
open(sys.argv[2], "w").write(t)
PY
  if REAL_FILE="" python3 -I "$WORK/check.py" "$copy" > "$out" 2>&1; then echo "FAIL $name: the broken copy passed every assertion"; BAD=$((BAD + 1))
  elif grep -q "^FAIL ($want)" "$out"; then echo "ok   $name -> fails ($want)"
  else echo "FAIL $name: expected a failure of ($want):"; sed 's/^/       /' "$out"; BAD=$((BAD + 1)); fi
}
mutate "an environment on the gate job" a 's.replace("  gate:\n    needs: version\n", "  gate:\n    needs: version\n    environment: release\n", 1)'
mutate "no environment on the publish job" a 's.replace("    environment: release\n", "", 1)'
mutate "a second environment name" a 's.replace("    environment: release\n", "    environment: staging\n", 1)'
mutate "contents: write on the report job" b 's.replace("  report:\n    needs: [version, gate, windows, flathub-update, flathub-rehearsal]\n    if: ${{ !cancelled() }}\n    runs-on: ubuntu-latest\n    timeout-minutes: 15\n    permissions:\n      contents: read\n", "  report:\n    needs: [version, gate, windows, flathub-update, flathub-rehearsal]\n    if: ${{ !cancelled() }}\n    runs-on: ubuntu-latest\n    timeout-minutes: 15\n    permissions:\n      contents: write\n", 1)'
mutate "id-token on the gate job" b 's.replace("      actions: read   # the online check", "      id-token: write\n      actions: read   # the online check", 1)'
mutate "write-all on a job" b 's.replace("  windows:\n    needs: version\n    permissions:\n      contents: read\n", "  windows:\n    needs: version\n    permissions: write-all\n", 1)'
mutate "the publish job gains actions: read" b 's.replace("      id-token: write    # the identity", "      actions: read\n      id-token: write    # the identity", 1)'
mutate "the publish job gains pull-requests: write" b 's.replace("      id-token: write    # the identity", "      pull-requests: write\n      id-token: write    # the identity", 1)'
mutate "the token in another step's env" c 's.replace("        env:\n          GH_TOKEN: ${{ github.token }}\n        shell: bash\n        run: |\n          set -o pipefail\n          rc=0\n          bash scripts/release-guard.sh tag", "        env:\n          GH_TOKEN: ${{ github.token }}\n          CARGO_REGISTRY_TOKEN: ${{ steps.crates-io-auth.outputs.token }}\n        shell: bash\n        run: |\n          set -o pipefail\n          rc=0\n          bash scripts/release-guard.sh tag", 1)'
mutate "the token named in a run text" c 's.replace("          bash scripts/release-publish-crates.sh \"$VERSION\" 2>&1", "          echo \"$CARGO_REGISTRY_TOKEN\"\n          bash scripts/release-publish-crates.sh \"$VERSION\" 2>&1", 1)'
mutate "an action pinned by a tag" d 's.replace("actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1", "actions/checkout@v7", 1)'
mutate "the crates.io action pinned by a tag" d 's.replace("rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9", "rust-lang/crates-io-auth-action@v1", 1)'
mutate "event text inside a run" e 's.replace("          bash scripts/release-check.sh tree \"$VERSION\" 2>&1", "          echo \"${{ github.event.head_commit.message }}\"\n          bash scripts/release-check.sh tree \"$VERSION\" 2>&1", 1)'
mutate "the ref name inside a run" e 's.replace("          bash scripts/release-guard.sh tag \"$VERSION\" 2>&1", "          bash scripts/release-guard.sh tag \"${{ github.ref_name }}\" 2>&1", 1)'
mutate "the fork guard removed" f 's.replace(" && !github.event.repository.fork", "", 1)'
mutate "the report result removed" f 's.replace(" && needs.report.result == '"'"'success'"'"'", "", 1)'
mutate "the windows result removed" f 's.replace(" && needs.windows.result == '"'"'success'"'"'", "", 1)'
mutate "the gate result removed" f 's.replace(" && needs.gate.result == '"'"'success'"'"' && needs.windows", " && needs.windows", 1)'
mutate "the push-event condition removed" f 's.replace("!cancelled() && github.event_name == '"'"'push'"'"' && !github.event.repository.fork", "!cancelled() && !github.event.repository.fork", 1)'
mutate "the tag guard removed" g 's.replace("release-guard.sh tag \"$VERSION\" 2>&1", "true 2>&1", 1)'
mutate "the actor guard removed" g 's.replace("release-guard.sh actor \"$VERSION\" 2>&1", "true 2>&1", 1)'
mutate "the actor guard after the tag guard" g 'exec:a = re.search(r"      - name: .Guard 1: .*?\n          exit [^\n]*\n", s, re.S).group(0); t = s.replace(a, "", 1).replace("      - name: The draft GitHub Release", a + "      - name: The draft GitHub Release", 1)'
mutate "an approval wait comes back in a run text" o 's.replace("          rc=0\n          bash scripts/release-guard.sh tag", "          rc=0\n          gh api repos/x/y/actions/runs/1/approvals\n          bash scripts/release-guard.sh tag", 1)'
mutate "an approval word in the summary text" o 's.replace("echo \"### Publish: the tag\"", "echo \"### Publish: Approved by the owner\"", 1)'
mutate "the Release created public" g 's.replace("gh release create \"$VERSION\" --draft --verify-tag", "gh release create \"$VERSION\" --verify-tag", 1)'
mutate "the Release made public in the draft step" g 's.replace("gh release create \"$VERSION\" --draft --verify-tag", "gh release create \"$VERSION\" --draft=false --verify-tag", 1)'
mutate "the token step moved before the guards" g 'exec:blk = re.search(r"      - name: Get a short-lived crates.io token.*?crates-io-auth-action@[0-9a-f]{40} # v1.0.6\n", s, re.S).group(0); t = s.replace(blk, "", 1).replace("      - name: \"Guard 1: the owner pushed this tag", blk + "\n      - name: \"Guard 1: the approval happened", 1)'
mutate "the top-level permissions widened" h 's.replace("permissions:\n  contents: read\n\n# One run per ref", "permissions:\n  contents: write\n\n# One run per ref", 1)'
mutate "a pull_request trigger" i 's.replace("on:\n  push:\n", "on:\n  pull_request:\n  push:\n", 1)'
mutate "a branch trigger" i 's.replace("  push:\n    tags:", "  push:\n    branches: [main]\n    tags:", 1)'
mutate "a cache" j 's.replace("      - name: Install toolchain\n        run: |\n          rustup toolchain install stable --profile minimal\n          rustup default stable\n          cargo --version\n\n      - name: \"Guard 1", "      - uses: actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9\n        with:\n          path: target\n          key: x\n      - name: Install toolchain\n        run: |\n          rustup toolchain install stable --profile minimal\n          rustup default stable\n          cargo --version\n\n      - name: \"Guard 1", 1)'
mutate "a job without a timeout" k 's.replace("    timeout-minutes: 5\n", "", 1)'
mutate "cargo publish in the gate job" m 's.replace("          bash scripts/release-check.sh tree \"$VERSION\" 2>&1", "          cargo publish -p logolig 2>&1\n          bash scripts/release-check.sh tree \"$VERSION\" 2>&1", 1)'
mutate "the Release target removed" n 's.replace(" --target \"$GITHUB_SHA\"", "", 1)'
mutate "the Release target taken from event text" n 's.replace("--target \"$GITHUB_SHA\"", "--target \"${{ github.sha }}\"", 1)'
mutate "the Release target unquoted" n 's.replace("--target \"$GITHUB_SHA\"", "--target $GITHUB_SHA", 1)'
mutate "the tag run's Flathub job sets candidate" p 's.replace("    uses: ./.github/workflows/flathub-update.yml\n    with:\n      tag: ${{ needs.version.outputs.version }}\n\n  # The same job", "    uses: ./.github/workflows/flathub-update.yml\n    with:\n      tag: ${{ needs.version.outputs.version }}\n      candidate: ${{ github.sha }}\n\n  # The same job", 1)'
mutate "the Flathub rehearsal job without its candidate" p 's.replace("      candidate: ${{ github.sha }}\n", "", 1)'
mutate "the Flathub rehearsal job takes the candidate from the ref" p 's.replace("candidate: ${{ github.sha }}", "candidate: ${{ github.ref_name }}", 1)'
mutate "the Flathub rehearsal job runs on a push too" p 's.replace("if: ${{ github.event_name == '"'"'workflow_dispatch'"'"' && needs.version.outputs.version != '"'"''"'"' }}", "if: ${{ needs.version.outputs.version != '"'"''"'"' }}", 1)'
mutate "the tag run's Flathub job runs on a dispatch too" p 's.replace("  flathub-update:\n    needs: version\n    if: ${{ github.event_name == '"'"'push'"'"' }}\n", "  flathub-update:\n    needs: version\n", 1)'
mutate "the report does not need the rehearsal job" p 's.replace("needs: [version, gate, windows, flathub-update, flathub-rehearsal]", "needs: [version, gate, windows, flathub-update]", 1)'
mutate "the report reads only the tag job" p 's.replace("${{ github.event_name == '"'"'push'"'"' && needs.flathub-update.result || needs.flathub-rehearsal.result }}", "${{ needs.flathub-update.result }}", 1)'
mutate "a gh release call in the report job" m 's.replace("          bad=0\n          row()", "          gh release create \"$VERSION\" --draft\n          bad=0\n          row()", 1)'

# (q) needs the neighbours too: a copy of the folder with flathub-update.yml mutated
mutate_flathub() {   # mutate_flathub NAME PYTHON-EXPR-on-s : the check must fail (q)
  local name=$1 expr=$2 d="$WORK/wfq"
  rm -rf "$d"; mkdir "$d"; cp "$(dirname "$FILE")"/release.yml "$(dirname "$FILE")"/windows-package.yml "$(dirname "$FILE")"/flathub-update.yml "$d/"
  python3 -I - "$d/flathub-update.yml" "$expr" <<'PYQ' || { echo "FAIL $name: the mutation did not apply"; BAD=$((BAD + 1)); return; }
import sys
s = open(sys.argv[1]).read(); t = eval(sys.argv[2], {"s": s})
if t == s: sys.exit(1)
open(sys.argv[1], "w").write(t)
PYQ
  if REAL_FILE="$d/release.yml" python3 -I "$WORK/check.py" "$d/release.yml" > "$WORK/q.txt" 2>&1; then echo "FAIL $name: every assertion passed"; BAD=$((BAD + 1))
  elif grep -q '^FAIL (q)' "$WORK/q.txt"; then echo "ok   $name -> fails (q)"
  else echo "FAIL $name: (q) did not fail"; sed 's/^/       /' "$WORK/q.txt"; BAD=$((BAD + 1)); fi
}
mutate_flathub "the tag-mode step has no condition" 's.replace("        if: ${{ env.CANDIDATE == '"'"''"'"' }}\n        shell: bash\n        run: |\n          mkdir", "        shell: bash\n        run: |\n          mkdir", 1)'
mutate_flathub "the candidate-mode step runs for a tag too" 's.replace("        if: ${{ env.CANDIDATE != '"'"''"'"' }}\n        shell: bash\n        run: |\n          mkdir", "        shell: bash\n        run: |\n          mkdir", 1)'
mutate_flathub "the update artifact is uploaded for a rehearsal too" 's.replace("if: ${{ success() && env.CANDIDATE == '"'"''"'"' }}", "if: ${{ success() }}", 1)'
mutate_flathub "the rehearsal artifact is uploaded for a tag too" 's.replace("if: ${{ success() && env.CANDIDATE != '"'"''"'"' }}", "if: ${{ success() }}", 1)'
mutate_flathub "the rehearsal is named like an update" 's.replace("name: flathub-rehearsal-${{ env.TAG }}\n", "name: flathub-update-${{ env.TAG }}\n", 1)'
mutate_flathub "the candidate is not checked as a hash" 's.replace("^([0-9a-f]{40})?$", "^.*$", 1)'
mutate_flathub "the candidate comes from elsewhere than the input" 's.replace("CANDIDATE: ${{ inputs.candidate }}", "CANDIDATE: ${{ github.sha }}", 1)'
mutate_flathub "the tag step calls the candidate mode" 's.replace("bash scripts/flathub-update.sh \"$TAG\" \"$RUNNER_TEMP/flathub\"", "bash scripts/flathub-update.sh --candidate \"$TAG\" \"$CANDIDATE\" \"$RUNNER_TEMP/flathub\"", 1)'

# (l) needs the neighbours of the file: a copy of the folder with one called workflow made to write
mkdir "$WORK/wf"; cp "$(dirname "$FILE")"/release.yml "$(dirname "$FILE")"/windows-package.yml "$(dirname "$FILE")"/flathub-update.yml "$WORK/wf/"
sed -i 's/^  contents: read$/  contents: write/' "$WORK/wf/flathub-update.yml"
if REAL_FILE="$WORK/wf/release.yml" python3 -I "$WORK/check.py" "$WORK/wf/release.yml" > "$WORK/l.txt" 2>&1; then echo "FAIL a called workflow that writes: every assertion passed"; BAD=$((BAD + 1))
elif grep -q '^FAIL (l)' "$WORK/l.txt"; then echo "ok   a called workflow that writes -> fails (l)"
else echo "FAIL a called workflow that writes: (l) did not fail"; sed 's/^/       /' "$WORK/l.txt"; BAD=$((BAD + 1)); fi

if [ "$BAD" = 0 ]; then echo "ALL RELEASE-WORKFLOW INVARIANTS HOLD, AND EACH FAILS ON ITS BROKEN COPY"; else echo "$BAD PROBLEM(S)"; exit 1; fi
