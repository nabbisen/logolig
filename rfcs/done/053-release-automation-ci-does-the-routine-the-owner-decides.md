# RFC 053: Release automation: CI does every step that needs no judgment; the owner decides by signing the tag

**Status.** Implemented (1.34.0). Earlier: Accepted (owner, 2026-12-21: "Yes. RFC 053 is accepted.", after the architect's decisions D1 to D4; before that: "Yes. Design-first and RFC-driven." and, of 1.34.0, "Stay. Our revision and update on it will be landed together."). Not implemented. The four questions were decided by the architect under the owner's delegation ("Review each of them carefully with my fundamental philosophy", 2026-12-21): see *Decisions*. Two of the architect's first recommendations were changed by that review (D2, D3).
**Amendment 2026-12-22 (owner: "No click", after the C2 review).** The one approval click is **dropped**. The owner's signed tag is the decision; a second confirmation of the same decision is the duplication the principle removes, and the click protected little (the owner's own login could approve, and the gate already rejects every wrong tag). Everything below that speaks of an approval, a click or a required reviewer is superseded by this paragraph and the section *Amendment: no approval click* at the end. The environment `release` stays (Trusted Publishing is bound to it; its tag rule limits deployments to version tags) **without a required reviewer**.
**Priority.** P1 (the owner's principle). **Target.** Phases A to C before the 1.34.0 tag (decision D1); phase D after.
**Author.** Claude (architect)
**Related.** [RFC 050](../accepted/050-flathub-update-prepared-in-ci.md) (the Flathub patch in CI, kept), [RFC 052](../archive/052-flathub-update-pull-request-from-ci.md) (superseded by this RFC and by phase D), [RFC 051](./051-crate-names-match-what-users-type.md) (four crates, the order rule), [RFC 023](../accepted/023-flatpak-publication.md) (the Flathub AI policy). Evidence: the practice review `.git-exclude/reviewed/flathub-automation-practice-2026-12-21.md` (owner-side, untracked).

## Summary
The owner's principle (2026-12-21): *most or all routines that need no human judgment are absorbed by CI; human effort goes only to the final safety valve and to decisions.* A release today is about twenty steps by hand, by the architect and the owner, each a chance for a slip (the 1.33.0 Flathub update took seven rounds). This RFC moves every mechanical step into one workflow and leaves four human acts: **write the notes, decide and sign the tag, give one approval click before anything irreversible, and merge on Flathub.** It stores **no publishing secret, ever** (D2), and it keeps today's manual procedure working as the fallback.

## The inventory: what is judgment and what is routine
| Step | Judgment? | Today | After this RFC |
|---|---|---|---|
| Version, store version, MetaInfo entry skeleton and date, screenshot URL at the tag | no | dev/architect by hand | `scripts/release-prepare.sh` (A2); checked by A1 |
| Release notes, MetaInfo `<description>` | **yes** | architect | stays |
| "CI green on the commit", versions agree, notes exist, order of crates | no | architect reads | the **gate** (A1/B) |
| **Decide to release; signed tag** | **yes** | owner's word, architect signs | stays (the gate verifies the signature) |
| Windows build and tests; Flathub patch (build, lint) | no | CI on the tag | same, **required** before publication |
| Screenshot hash at the tag | no | architect | the gate, after the tag |
| **Approve the irreversible step** | **yes** | none (the architect acts on the owner's word) | **no click**: the signed tag is the decision; the run can be cancelled while the Windows job runs |
| GitHub Release; crates.io (four crates, in order) | no (irreversible) | architect, owner's token | CI, after the click (C) |
| Verify crates.io, Release, hashes | no | architect | CI post-checks (C) |
| Flathub update pull request | no | owner's hands | phase D (a separate decision) |
| **Merge on Flathub** | **yes** | owner | stays |
| ROADMAP note, moving RFCs to `done/`, lessons | **yes** | architect | stays |

## Design

### The shape: one workflow, `.github/workflows/release.yml`
Triggers: `push` of a tag `X.Y.Z` and `workflow_dispatch` (inputs: `tag`; `rehearsal`, default true). Jobs, in order, each with the least permission it needs:

1. **gate** (`contents: read`, `actions: read`). Runs `scripts/release-check.sh <tag>` and prints a table. Every check is a plain fact, none is a judgment:
   - the tag matches `X.Y.Z`; it is **annotated and GitHub reports its signature as verified** (D3); its commit is **on `main`**;
   - the four crates have version `X.Y.Z`, `Cargo.lock` is current (`--locked`), the Store version follows `appx-version.sh`, the MetaInfo entry follows `metainfo-version.sh` and its screenshot URL names this tag, `crate-names.sh` passes, `docs/release-notes/X.Y.Z.md` exists and names the version;
   - the workflows `CI` and `Flatpak upstream files` concluded `success` on the tag's commit (GitHub API);
   - the publication list `scripts/release-crates.txt` (the order of the four crates; the stub last, RFC 051) agrees with `cargo metadata` (dependencies first; every publishable crate listed), and `cargo package --locked` succeeds for each crate;
   - on a real tag (not a rehearsal): the screenshot URL at the tag has the file's SHA-256.
2. **windows** and **flathub-update**: the existing two workflows, made callable (`workflow_call`) and **removed from the tag trigger** so that one tag starts one run; they keep `workflow_dispatch`. **Windows is required** for publication (it has found real defects; today's "non-blocking" stays true for its other triggers). **The Flathub patch is evidence, not a gate** (D4): the publish job waits for it to finish and the approver sees its result, but a failure there does not stop the crates and the Release, because Flathub is a downstream channel whose tooling must not hold the source release hostage; the run turns red, so it is seen, and the owner decides at the click.
3. **approve + publish**, one job in the environment **`release`** (required reviewer: the owner; deployments restricted to tags matching `[0-9]*.[0-9]*.[0-9]*`), only on a real tag push and never in a rehearsal. The job starts only after the owner clicks *Approve* on the run page, where the earlier jobs' summaries (what will be published, crate names and versions, the notes' first lines, the test counts, the Flathub report) are the evidence. Inside the one job, in this order:
   1. create the GitHub Release as a **draft** from the notes file;
   2. publish the four crates in the order of `release-crates.txt`, waiting for each to appear on the index before the next;
   3. verify through the crates.io API that all four are at `X.Y.Z`;
   4. publish the draft.
4. **report** (`if: always()`): one summary table of what ran, what was skipped and why; a red run reaches the owner by GitHub's own mail. Nothing fails silently (the ProtonVPN lesson in the practice review: three `startup_failure` runs went unnoticed).

### Rehearsal (before the tag) and a failed gate
`workflow_dispatch` with `rehearsal: true` (the default) on a candidate commit runs gate, windows and flathub-update and then prints **what the publish job would do** (`cargo publish --dry-run` where the index allows it, the list of crates and versions, the draft release it would create), and stops. It is the "green before tagging" rule made mechanical. A rehearsal can never publish: the publish job exists only on a tag push. **It is required before the first real run and after any change to `release.yml` or its scripts** (a rule of the Releasing section); otherwise it is optional, because the tag run's own gate stops before anything irreversible. **A tag that fails the gate or the evidence before the click is deleted and set again on the fixed commit; nothing irreversible has happened.** Honest limit: the irreversible calls themselves are first exercised by the first real release, under the approval click and with an idempotent resume (below).

### Publishing without a stored secret (D2; the open fact is spike C0)
- **crates.io Trusted Publishing only.** The job proves its identity to crates.io through GitHub's OIDC (`id-token: write`, only in the publish job) and receives a token that lives for the job; no long-lived token exists anywhere. The owner configures, per crate, on crates.io: this repository, workflow file `release.yml`, environment `release`. **What I could not verify:** whether crates.io allows the *first* publication of a crate that does not exist yet (`logolig-core` is new in 1.34.0); the crates.io documentation page is not readable by my tools. Spike C0: the owner reads the crate's *Settings → Trusted Publishing* page and reports the fields and the first-publish rule.
- **If a brand-new crate cannot be published that way** (the one-time case), the owner publishes its first version by hand, as today, after the evidence is green and before the click; the pipeline **adopts** it (next point). **There is no token fallback**: a standing secret that must be rotated every 90 days is a recurring chore and a standing risk, both against the principle.
- **If Trusted Publishing cannot be used at all,** the pipeline still does the gate, the evidence, the approval and the draft Release, and the crates are published by hand as today; nothing else changes.
- **Fail closed, three guards (added at the handoff of job C).** (1) **The environment must really be protected.** GitHub creates an environment on first mention *without any protection*, so a missing setup would publish without a click. A job before the publish job reads the `release` environment through the API and **fails unless it has required reviewers and a tag-pattern deployment rule**; if the API cannot show it, that is a failure too. (2) **The tag must still name the commit that was checked:** between the gate and the click the tag could be moved or deleted (the click may come days later; a waiting job fails after 30 days), so the publish job re-reads the tag and refuses if it no longer points at the run's commit. (3) **Forks never publish:** the job has `if: ... && !github.event.repository.fork`.
- **An honest limit:** the approval environment cannot be rehearsed from a branch (its tag rule excludes branches, and a second environment bound to the same crates.io publisher would be a bypass). The publisher script is tested offline on stubs (every state of every crate); the first real run is supervised, and the order guarantees that a failure to obtain the crates.io token happens **before** anything is published.
- **Idempotent resume.** For each crate the step first asks the index: *absent* → publish; *present* → download the `.crate`, compare its files with `cargo package` of this tag, equal → skip with a note, different → **fail loudly**. So a re-run after a failure in the middle, or after a manual first publish, finishes the job and never publishes twice. Nothing is yanked automatically; a yank is a human decision with a documented command.
- `cargo publish --workspace` exists (stabilised in Cargo 1.90 per the changelog; our MSRV is 1.90) but its behaviour on partly published sets is not documented where I could read it, and the stub must come last; so the order stays **explicit**, one `-p` at a time.

### What stays human
The notes and the MetaInfo description; the decision and the signed tag; the approval click; the Flathub merge; the ROADMAP note and the RFC moves. That is four acts per release.

### A2: `scripts/release-prepare.sh X.Y.Z` (small, optional)
Does only the mechanical edits that A1 checks: the workspace version and the inter-crate version requirements if they need it, `Cargo.lock`, the Store version, a MetaInfo `<release>` skeleton with today's date, and the screenshot URL at the tag; prints what is left for a person (notes, description). It never commits.

### Flathub (phase D, not part of A to C)
RFC 050 stays: the release run leaves the finished patch and the report. **Phase D** is a separate RFC after the owner decides the direction in the practice review (pattern P: the hosted checker opens the pull request, a small `pull_request` workflow in the Flathub repository regenerates `cargo-sources.json` with our pinned script and pushes to the PR branch; the owner merges). It needs the owner's own act in the Flathub repository and, for certainty, one question to Flathub about the AI policy. Nothing in A to C depends on it. RFC 052 moved to `archive/` as superseded when this RFC was accepted.

## Security considerations
| Threat | Why it does not become a release |
|---|---|
| A stolen credential pushes a tag | the run starts, the gate checks `main` and that GitHub verifies the signature; the publish job needs the owner's approval; nothing irreversible happens without it. **Honest limit:** the signature check shows the tag was made by a key registered to the account; it does not defend against a compromised account (the attacker could register a key); the approval click and two-factor sign-in are the defence there |
| The gate itself is code from the tagged commit | **True and unavoidable**: a tag run executes the workflow and scripts of the commit it names, so a pusher could weaken the gate in that very commit. The gate is therefore *not* an independent barrier against someone who can push; **the approval click is**: it is the out-of-band question "did I start this release?". So the approval page must show **who pushed the tag, the tag and its commit, and the time**, so that a release the owner did not start is recognised and declined at once (job C). Protecting `main` and tag creation with rules (a ruleset limiting who may create tags) is the owner's optional hardening |
| A stolen approver account | the same as today (the owner's account is the root of trust); two-factor sign-in stays required |
| A tag on a non-`main` commit, a rewritten tag | gate (`merge-base`), environment tag pattern, signature |
| Script injection through the tag name or inputs | validated against `^[0-9]+\.[0-9]+\.[0-9]+$` and passed through `env`, never into a command line (the RFC 050 pattern, already reviewed) |
| A compromised action | every action pinned by commit SHA (the existing practice); no third-party action beyond `actions/*` and, for T, the crates.io authentication action pinned the same way |
| Leaked publishing token | none exists (Trusted Publishing; no stored secret) |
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
- **C0** the spike (owner reads the crates.io page; architect records). **C** the publish job, the idempotent publisher, post-checks; the owner's settings (environment `release`, the trusted publishers, optional tag ruleset), given as an exact, copy-pasteable list.
- **D** the Flathub direction (own RFC, after the owner's choice).
- The Releasing section of `docs/src/development.md` is rewritten for the new flow when C lands (not for the crate-rename exception; that stays in the notes, as decided).

## Decisions (architect, under the owner's delegation, 2026-12-21; each tested against the philosophy: clean, safe, secure, robust, no one confused, less is more)
- **D1 (was Q1): yes, the 1.34.0 tag waits for phases A to C; it does not wait for D.** 1.34.0 is the release where the gate and the resumable publisher help most (a rename, an order rule, a stub that must come last, `logolig = "1"` changing meaning once published). The incremental risk is low: the pipeline publishes from the tag with the same commands in the same order, it can only fail *before* publishing, and the manual procedure remains. **The wait has an exit:** the tag waits for a green rehearsal and spike C0's answer, nothing else; if C0 says a new crate cannot use Trusted Publishing, D2's hand-publication of `logolig-core` applies and the release goes on. No one is waiting on 1.34.0 (no known library users; 1.33.0 is one day old).
- **D2 (was Q2, changed): Trusted Publishing only; no token fallback.** Security outranks convenience; a second mechanism doubles the surface and a token adds a rotation chore. The one-time case of a brand-new crate is handled by an owner's hand-publication that the pipeline adopts.
- **D3 (was Q3, changed): no public key in the repository; the gate requires that GitHub reports the tag signature as verified.** A key stored in the repository can be replaced by anyone who can push to `main`, which is exactly the attacker it is meant to stop, so it would claim a protection it does not give, and it adds a rotation chore and a failure mode (an expired key blocks a release). GitHub's own verification reuses what the owner already does (signed tags show *Verified*), adds no file, and the RFC states its honest limit. An out-of-repository anchor would be a stronger design; it is not worth another moving part for one maintainer.
- **D4 (was Q4, partly changed):** (a) the rehearsal exists; it is **required** for the first real run and after any change to the release machinery, otherwise optional (the tag run's gate stops before anything irreversible, and a failed tag is deleted and set again): a mandatory ritual per release would itself be routine by hand; (b) **Windows is required; the Flathub patch is evidence, not a gate** (above); (c) the GitHub Release is a **draft first and published after the crates are verified**, so a public Release never announces crates that are not there.

## Amendment: no approval click (2026-12-22)
- **The decision is the tag.** A signed, annotated version tag on `main` pushed by the owner starts the run; if the gate, Windows and the report are green, the publish job runs by itself: the guard, the draft Release, the crates.io token, the publisher, the Release made public after the crates are verified.
- **Guard 1 changes** from "an approval was recorded" to **"the run was started by the owner"**: the event is a push of the tag `X.Y.Z`, and the actor (`GITHUB_ACTOR`) and the triggering actor (`GITHUB_TRIGGERING_ACTOR`, who differs when someone else re-runs) both equal `GITHUB_REPOSITORY_OWNER`. No network; fails closed on anything missing. Guard 2 (the tag still names the checked commit and GitHub still verifies its signature) stays; forks never publish.
- **What stays as protection:** the gate (version, signature verified by GitHub, on `main`, notes, dates, CI green on the commit, the whole package built), Windows green, the environment's tag rule, `id-token` and `contents: write` only in the publish job, the token only in one step, the draft Release made public last. **What is gone, honestly:** a pause for a person. Anything that holds the owner's push access and signing key can publish; the click would not have stopped that either (the owner's `gh` login could approve).
- **A natural window remains:** the publish job starts after the Windows job (15 to 25 minutes). A tag pushed by mistake is stopped by cancelling the run on its page in that time. After the publish job has begun, nothing is undone: crates.io cannot delete (a bad version is yanked and fixed in the next patch release).
- **Consequences for the first real release:** it is unobserved at its irreversible step, so (1) a **green rehearsal on the release commit is required** before the tag (the gate runs everything but the tag-only checks); (2) for a brand-new crate that cannot use Trusted Publishing (`logolig-core` in 1.34.0), the owner **publishes it by hand before pushing the tag**, from the release commit and after the rehearsal is green; the publisher adopts it if identical, and stops the whole run, publishing nothing, if it differs; (3) the report's text for a tag run says the publish job starts by itself and how to cancel.
- **The report** keeps who pushed the tag, the tag, its commit, the tagger and the signature verdict (for the record and for the owner who watches), and loses its approve-or-decline wording.

## Amendment: the rehearsal runs the Flathub job (2026-12-22, after the 1.34.0 release)

The first real run of the job `flathub-update` (release 1.34.0) failed on a defect that no rehearsal could show, because the rehearsal skipped the job. **The owner decided: the rehearsal also runs it** ("Yes. Proceed."), on the **candidate commit**: `scripts/flathub-update.sh` gets an explicit candidate mode that reads the commit as it reads a tag and skips only the checks about a tag; the tag mode is unchanged and is always used in a tag run; the candidate's output is named a rehearsal and is never for taking. The job stays evidence only (D3). Handoff D2 (after D1, which fixes the defect itself).
