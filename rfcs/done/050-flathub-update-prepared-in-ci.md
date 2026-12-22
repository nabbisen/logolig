# RFC 050: The Flathub update is prepared, built and linted in CI on every tag; the owner takes a finished patch

**Status.** Implemented (1.34.0). Earlier: Accepted (architect, 2026-12-20, after the owner's remark on the 1.33.0 update: "Do you understand what automation means? Can you take advantage of CI?"). Not implemented.
**Priority.** P2. **Target.** 1.34.0 (a workflow and a script; no change to the program).
**Author.** Claude (architect)
**Related.** [RFC 044](../accepted/044-flathub-update-from-a-tag.md (the scripts), [RFC 023](../accepted/023-flatpak-publication.md) (the AI policy, D3; "no Flathub token in CI").

## Summary
Today the owner runs, on their own machine, a script that regenerates the manifest and `cargo-sources.json`, builds the Flatpak and lints it (minutes of their time and their disk), then commits, pushes a branch and opens the pull request. Everything before the commit is mechanical and belongs in CI. This RFC adds a workflow that runs on every release tag, does exactly what `flathub-update.sh --build` does, on a GitHub runner, and leaves a **finished patch and a plain report** as the run's artifact. The owner downloads one file, applies it, and writes the commit message and the pull request themselves.

## What the 1.33.0 update cost (evidence)
Seven rounds of commands on the owner's machine (a placeholder error, a lint crash, a dirty clone, a protected `master`, a branch, a wrong `branch -f`, and the waits), after which the owner wrote: "Bad procedure … I'm disappointed that the content is far from automated." Most of the causes were ours (reviewed in `.git-exclude/reviewed/flathub-update-experience-2026-12-20.md`); the structural cause is that CI does none of it.

## Boundaries (they are fixed by earlier decisions and the policy, not by convenience)
- **No Flathub token, no write to any Flathub repository from CI** (RFC 023; owner's decision). The job reads the public Flathub repository anonymously and writes only a workflow artifact in this repository.
- **No pull request, no commit message, no text for Flathub is written by CI or by an AI** (Flathub's AI policy). The artifact is a diff and facts; the commit and the pull request stay the owner's.
- The job needs `contents: read` only.

## Design
**Workflow `.github/workflows/flathub-update.yml`**, triggered by `push` of a tag `X.Y.Z` (the same pattern as the Windows workflow) and by `workflow_dispatch` with the tag as input (to re-run after the tag).
1. Check out this repository at the tag (`persist-credentials: false`; actions pinned by commit like the other workflows).
2. Clone `https://github.com/flathub/io.github.nabbisen.Logolig` anonymously (read only), `master`.
3. Install `flatpak`, `flatpak-builder`, `ostree` and the Flathub Builder's lint (as on the owner's machine; the dev chooses the runner setup: a container image from Flathub's own `flatpak-github-actions` or the plain runner with `flatpak install`), with the runtimes the manifest names.
4. Run the **same script** the owner runs: `scripts/flathub-update.sh <tag> <clone> --build` (no second implementation; the script already verifies the tag, pins and hashes the generator, builds, lints and sets the two known screenshot findings aside). If the script fails, the job fails and says why.
5. Produce the artifact `flathub-update-<tag>`: (a) `flathub-update-<tag>.patch` (`git diff` of the clone: the manifest's two lines and `cargo-sources.json`, applicable with `git apply`/`git am`-free), (b) `report.txt` (tag, commit, old and new, the generator's commit and hash, the lint result, the build log's tail, the SHA-256 of the patch), (c) the job summary shows (b).
**The owner's remaining steps, by hand and in their words:** download the artifact (`gh run download`), apply the patch in the Flathub clone on a branch, commit with their message, push the branch, open the pull request, answer reviewers. A helper `scripts/flathub-apply.sh <tag> <clone>` (an optional small job after this one; it does no `commit`, no `push`, writes no text) may print these exact commands with the tag filled in: **a finished, copy-pasteable list, never a placeholder**.
**Release procedure:** the Releasing section says: push the tag; when the workflow is green, take the artifact. The `flathub-check.sh` step stays.
**Test:** the shell parts keep `flathub-update-test.sh`; the workflow is checked with `actionlint` (if the repository uses it) and by one real run (`workflow_dispatch` with `1.33.0`, whose result must equal what the owner prepared by hand: the same two manifest lines and a `cargo-sources.json` with the same hash: **that equality is the acceptance test**).

## Security considerations
Read-only token (`contents: read`), no secret; the job runs code only from this repository at the tag and the pinned generator (hash checked before it runs); the clone of Flathub is data (the script already refuses a manifest that does not match its expected shape); the artifact contains no credentials; the runner is ephemeral. The build runs untrusted nothing: the source is our own tag.

## Out of scope
Opening the pull request, writing its text, any token, Flathub's external-data checker (it cannot regenerate `cargo-sources.json`), and the owner's optional ask to Flathub about scripted branch pushes (left open in the review file).

## Open questions
None blocking. The runner's disk and time for the Flatpak build are the dev's to measure (a hosted runner is smaller than the owner's machine; if the build does not fit, the job reports it and the script stays the fallback).
