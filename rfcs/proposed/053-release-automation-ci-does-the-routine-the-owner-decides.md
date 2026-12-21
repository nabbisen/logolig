# RFC 053: Release automation: CI does every step that needs no judgment; the owner decides and gives one approval

**Status.** Proposed (architect, 2026-12-21; the owner: "Yes. Design-first and RFC-driven." and, of 1.34.0, "Stay. Our revision and update on it will be landed together."). **Nothing here is implemented or started; implementers do not start until the owner accepts.**
**Priority.** P1 (the owner's principle). **Target.** Phases A to C before the 1.34.0 tag (the architect's reading of "landed together"; question Q1); phase D after.
**Author.** Claude (architect)
**Related.** [RFC 050](../accepted/050-flathub-update-prepared-in-ci.md) (the Flathub patch in CI, kept), [RFC 052](../accepted/052-flathub-update-pull-request-from-ci.md) (on hold; superseded by this RFC and by phase D when accepted), [RFC 051](../accepted/051-crate-names-match-what-users-type.md) (four crates, the order rule), [RFC 023](../accepted/023-flatpak-publication.md) (the Flathub AI policy). Evidence: the practice review `.git-exclude/reviewed/flathub-automation-practice-2026-12-21.md` (owner-side, untracked).

## Summary
The owner's principle (2026-12-21): *most or all routines that need no human judgment are absorbed by CI; human effort goes only to the final safety valve and to decisions.* A release today is about twenty steps by hand, by the architect and the owner, each a chance for a slip (the 1.33.0 Flathub update took seven rounds). This RFC moves every mechanical step into one workflow and leaves four human acts: **write the notes, decide and sign the tag, give one approval click before anything irreversible, and merge on Flathub.** It adds no secret to the repository if crates.io's Trusted Publishing works for us (a spike decides), and it keeps today's manual procedure working as the fallback.

## The inventory: what is judgment and what is routine
| Step | Judgment? | Today | After this RFC |
|---|---|---|---|
| Version, store version, MetaInfo entry skeleton and date, screenshot URL at the tag | no | dev/architect by hand | `scripts/release-prepare.sh` (A2); checked by A1 |
| Release notes, MetaInfo `<description>` | **yes** | architect | stays |
| "CI green on the commit", versions agree, notes exist, order of crates | no | architect reads | the **gate** (A1/B) |
| **Decide to release; signed tag** | **yes** | owner's word, architect signs | stays (the gate verifies the signature) |
| Windows build and tests; Flathub patch (build, lint) | no | CI on the tag | same, **required** before publication |
| Screenshot hash at the tag | no | architect | the gate, after the tag |
| **Approve the irreversible step** | **yes** | none (the architect acts on the owner's word) | **one click** in a protected environment |
| GitHub Release; crates.io (four crates, in order) | no (irreversible) | architect, owner's token | CI, after the click (C) |
| Verify crates.io, Release, hashes | no | architect | CI post-checks (C) |
| Flathub update pull request | no | owner's hands | phase D (a separate decision) |
| **Merge on Flathub** | **yes** | owner | stays |
| ROADMAP note, moving RFCs to `done/`, lessons | **yes** | architect | stays |

## Design

### The shape: one workflow, `.github/workflows/release.yml`
Triggers: `push` of a tag `X.Y.Z` and `workflow_dispatch` (inputs: `tag`; `rehearsal`, default true). Jobs, in order, each with the least permission it needs:

1. **gate** (`contents: read`, `actions: read`). Runs `scripts/release-check.sh <tag>` and prints a table. Every check is a plain fact, none is a judgment:
   - the tag matches `X.Y.Z`; it is **annotated and its signature verifies against the owner's public key kept in the repository** (Q3); its commit is **on `main`**;
   - the four crates have version `X.Y.Z`, `Cargo.lock` is current (`--locked`), the Store version follows `appx-version.sh`, the MetaInfo entry follows `metainfo-version.sh` and its screenshot URL names this tag, `crate-names.sh` passes, `docs/release-notes/X.Y.Z.md` exists and names the version;
   - the workflows `CI` and `Flatpak upstream files` concluded `success` on the tag's commit (GitHub API);
   - the publication list `scripts/release-crates.txt` (the order of the four crates; the stub last, RFC 051) agrees with `cargo metadata` (dependencies first; every publishable crate listed), and `cargo package --locked` succeeds for each crate;
   - on a real tag (not a rehearsal): the screenshot URL at the tag has the file's SHA-256.
2. **windows** and **flathub-update**: the existing two workflows, made callable (`workflow_call`) and **removed from the tag trigger** so that one tag starts one run; they keep `workflow_dispatch`. Inside the release they are **required**. (Today the Windows workflow is non-blocking by design; that stays true for its other triggers.)
3. **approve + publish**, one job in the environment **`release`** (required reviewer: the owner; deployments restricted to tags matching `[0-9]*.[0-9]*.[0-9]*`), only on a real tag push and never in a rehearsal. The job starts only after the owner clicks *Approve* on the run page, where the earlier jobs' summaries (what will be published, crate names and versions, the notes' first lines, the test counts, the Flathub report) are the evidence. Inside the one job, in this order:
   1. create the GitHub Release as a **draft** from the notes file;
   2. publish the four crates in the order of `release-crates.txt`, waiting for each to appear on the index before the next;
   3. verify through the crates.io API that all four are at `X.Y.Z`;
   4. publish the draft.
4. **report** (`if: always()`): one summary table of what ran, what was skipped and why; a red run reaches the owner by GitHub's own mail. Nothing fails silently (the ProtonVPN lesson in the practice review: three `startup_failure` runs went unnoticed).

### Rehearsal (before the tag; the answer to "the irreversible steps cannot be tested")
`workflow_dispatch` with `rehearsal: true` (the default) on a candidate commit runs gate, windows and flathub-update and then prints **what the publish job would do** (`cargo publish --dry-run` where the index allows it, the list of crates and versions, the draft release it would create), and stops. It is the "green before tagging" rule made mechanical. A rehearsal can never publish: the publish job exists only on a tag push. Honest limit: the irreversible calls themselves are first exercised by the first real release, under the approval click and with an idempotent resume (below).

### Publishing without a stored secret (the open fact; spike C0)
- **T (preferred): crates.io Trusted Publishing.** The job proves its identity to crates.io through GitHub's OIDC (`id-token: write`, only in the publish job) and receives a token that lives for the job; no long-lived token exists. crates.io is configured, per crate, by the owner with: this repository, workflow file `release.yml`, environment `release`. **What I could not verify:** whether crates.io allows the *first* publication of a crate that does not exist yet (`logolig-core` is new in 1.34.0); the crates.io documentation page is not readable by my tools. Spike C0 has the owner read the crate's *Settings → Trusted Publishing* page and report the fields and the first-publish rule.
- **S (fallback): a scoped API token** limited to the four crate names with the minimum scopes (publish-update; publish-new only for the first release of a new crate), expiry at most 90 days, stored **only** as a secret of the environment `release`, so only the approved job can read it.
- **If neither covers a new crate:** the owner publishes `logolig-core` 1.34.0 by hand as today, and the pipeline **adopts** it (next paragraph).
- **Idempotent resume.** For each crate the step first asks the index: *absent* → publish; *present* → download the `.crate`, compare its files with `cargo package` of this tag, equal → skip with a note, different → **fail loudly**. So a re-run after a failure in the middle, or after a manual first publish, finishes the job and never publishes twice. Nothing is yanked automatically; a yank is a human decision with a documented command.
- `cargo publish --workspace` exists (stabilised in Cargo 1.90 per the changelog; our MSRV is 1.90) but its behaviour on partly published sets is not documented where I could read it, and the stub must come last; so the order stays **explicit**, one `-p` at a time.

### What stays human
The notes and the MetaInfo description; the decision and the signed tag; the approval click; the Flathub merge; the ROADMAP note and the RFC moves. That is four acts per release.

### A2: `scripts/release-prepare.sh X.Y.Z` (small, optional)
Does only the mechanical edits that A1 checks: the workspace version and the inter-crate version requirements if they need it, `Cargo.lock`, the Store version, a MetaInfo `<release>` skeleton with today's date, and the screenshot URL at the tag; prints what is left for a person (notes, description). It never commits.

### Flathub (phase D, not part of A to C)
RFC 050 stays: the release run leaves the finished patch and the report. **Phase D** is a separate RFC after the owner decides the direction in the practice review (pattern P: the hosted checker opens the pull request, a small `pull_request` workflow in the Flathub repository regenerates `cargo-sources.json` with our pinned script and pushes to the PR branch; the owner merges). It needs the owner's own act in the Flathub repository and, for certainty, one question to Flathub about the AI policy. Nothing in A to C depends on it. RFC 052 moves to `archive/` as superseded when this RFC is accepted.

## Security considerations
| Threat | Why it does not become a release |
|---|---|
| A stolen credential pushes a tag | the run starts, the gate checks the **signature** and `main`; the publish job needs the owner's approval; nothing irreversible happens without it |
| A stolen approver account | the same as today (the owner's account is the root of trust); two-factor sign-in stays required |
| A tag on a non-`main` commit, a rewritten tag | gate (`merge-base`), environment tag pattern, signature |
| Script injection through the tag name or inputs | validated against `^[0-9]+\.[0-9]+\.[0-9]+$` and passed through `env`, never into a command line (the RFC 050 pattern, already reviewed) |
| A compromised action | every action pinned by commit SHA (the existing practice); no third-party action beyond `actions/*` and, for T, the crates.io authentication action pinned the same way |
| Leaked token | T: none exists; S: environment-scoped, crate-scoped, expiring, only the approved job |
| Excess permission | `contents: read` by default per job; `contents: write` and `id-token: write` only in the publish job, after approval; no `pull_request_target`; no secret in the gate or the verify jobs |
Privacy: no personal data in logs or in anything sent outward; nothing in this pipeline writes text for Flathub or any third party (the notes are a file in the repository).
Also recommended to the owner as settings, not as code: a ruleset restricting tag creation to the owner; later, *immutable releases* once the pipeline is proven.

## Testing and acceptance
- `scripts/release-check-test.sh` (like `flathub-update-test.sh`): fixture trees; each check fails for the right reason and passes on a good tree; the order file is cross-checked against `cargo metadata` in CI.
- `actionlint` on every workflow in CI (a workflow that cannot start must not reach a tag).
- Acceptance before 1.34.0 is tagged: a **rehearsal run green on the candidate**, the owner's environment and publisher settings in place, and C0's answer recorded. The first real run is the 1.34.0 release itself, supervised, with the manual procedure (still in `docs/src/development.md` "Releasing") as the fallback at every step.

## Phases (small jobs, one at a time, each reviewed)
- **A1** `release-check.sh`, `release-crates.txt` and tests; add to CI. **A2** `release-prepare.sh`.
- **B** `release.yml`: gate, the two reusable workflows, report, rehearsal; `actionlint` in CI.
- **C0** the spike (owner reads the crates.io page; architect records). **C** the publish job, the idempotent publisher, post-checks; the owner's settings (environment `release`, trusted publishers or the token, optional tag ruleset), given as an exact, copy-pasteable list.
- **D** the Flathub direction (own RFC, after the owner's choice).
- The Releasing section of `docs/src/development.md` is rewritten for the new flow when C lands (not for the crate-rename exception; that stays in the notes, as decided).

## Questions for the owner
- **Q1.** Does "landed together" mean the 1.34.0 tag waits for phases A to C (recommended; D follows)?
- **Q2.** Publication by Trusted Publishing (T), with the scoped token (S) as fallback, decided by spike C0?
- **Q3.** The gate verifies the tag's signature against your public key stored in the repository (recommended)?
- **Q4.** Defaults: a rehearsal on the candidate before every tag; Windows and Flathub-patch jobs required before publication; GitHub Release as a draft first, published after the crates are verified?
