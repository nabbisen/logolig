# RFC 044 — Updating Flathub from a release tag: prepared and checked by scripts, committed by the owner

**Status.** Accepted (architect, 2026-12-08; the owner asked on 2026-12-08 for the Flathub update after a release to be semi-automated, "a sequential process from the tag"). Not implemented.
**Priority.** P2 (it runs after every release; the first use is the 1.31.0 update that Flathub does not have yet)
**Target version.** None (tooling and one documentation section; ships with whatever release follows)
**Touches.** `scripts/flathub-update.sh`, `scripts/flathub-check.sh` and their test, `docs/src/development.md` (a "Releasing" section), CI (a script test only). **Does not touch** the Flathub repository, the manifest's shape, or any secret.

## Evidence (architect, 2026-12-08)
- `flathub/io.github.nabbisen.Logolig` (default branch `master`) holds two files: the manifest and `cargo-sources.json`. Its source block pins `tag: 1.30.0` and `commit: b4c482a…`. **Flathub serves 1.30.0**: the 1.31.0 update has not been made (the appstream API lists 1.30.0, 1.29.0, 1.28.0).
- An update therefore means, for each release: (1) change the two lines `tag:` and `commit:` of the git source; (2) regenerate `cargo-sources.json` from **that tag's** `Cargo.lock` with `flatpak-cargo-generator` (the release changes the lock almost every time); (3) a local build and `flatpak-builder-lint`; (4) commit and push or open a PR in the Flathub repository, where the Flathub build runs; (5) see the new version appear. Steps 1, 2, 3 and 5 are mechanical; step 4 is the owner's.
- **RFC 023's policy stands:** the manifest is authored by the owner, not by an AI agent; AI tools do not open or automate PRs, and do not write descriptions, commit messages or review replies; "a bot for source updates is acceptable only if the owner confirms it is not covered by the AI restriction". Flathub's own external-data checker can bump `tag:` and `commit:` of a git source by a pull request, but it **cannot regenerate `cargo-sources.json`**, so it would leave every update half done.
- Not in the tree today: `flatpak-builder-lint` (the owner ran it earlier through Flatpak or a container; the form is the dev's to find and to state).

## Decision (architect, for the owner to overrule)
**The tooling prepares and verifies; the owner commits.** No token for the Flathub repository exists anywhere in CI (a token that can push to the repository that builds what users install is a supply-chain risk, and the policy forbids automating the PR in spirit). Two scripts in this repository, small enough to read in one sitting:

1. **`scripts/flathub-update.sh <tag> <path-to-flathub-checkout>`**, in this order, stopping at the first failure with a plain message:
   - the tag looks like `X.Y.Z`, exists locally, is an annotated tag, is **also on `origin`** with the same commit (`git ls-remote`), and the tag's tree carries `<release version="X.Y.Z"` in the MetaInfo (the release procedure puts it there); `git tag -v` is run and its result printed (a key that is not in the keyring is a warning, said plainly);
   - the Flathub checkout is a clean git work tree on `master` whose `origin` is the Flathub repository of this application;
   - the cargo generator: **pinned** (an exact commit of `flatpak/flatpak-builder-tools` and the sha256 of `cargo/flatpak-cargo-generator.py`, both in the script), fetched into a new temporary directory, its hash compared **before** it runs, run with `python3 -I` on **the tag's** `Cargo.lock` (`git show <tag>:Cargo.lock`, not the working tree's), output written to the checkout's `cargo-sources.json`;
   - exactly one `tag:` line and one `commit:` line of the logolig git source are replaced (anchored match; fewer or more than one match is an error); nothing else in the manifest changes;
   - it prints the old and new tag and commit and `git diff --stat` of the checkout. **It never runs `git add`, `commit`, `push`, or any `gh` command.** An option `--build` runs `flatpak-builder` (user install, forced clean) and `flatpak-builder-lint` on the manifest and the build repository, and prints their result.
2. **`scripts/flathub-check.sh <tag>`**: reads `https://flathub.org/api/v2/appstream/io.github.nabbisen.Logolig` and says whether the newest release listed is `<tag>`; with `--wait` it asks every 5 minutes for up to 3 hours and then says it gave up. It writes nothing.

**The runbook** is a section "Releasing" in `docs/src/development.md` (the sequence from the tag: the existing release steps, then `flathub-update.sh`, then the owner's commit and push or PR in the Flathub repository, then `flathub-check.sh --wait`), so that the sequence is one page.

**AI-origin.** The scripts are tooling in this repository, they write no prose, commit message or PR text, and they change two values in the owner's manifest and one generated file. Whether the owner is content that this stays inside the Flathub policy is the owner's to confirm; the architect's reading is that it does, and that the safest practice is for the owner to read the two scripts once and adopt them as their own (the project's rule about the owner's words for any disclosure applies).

## Jobs
**P1 (one handoff, one or two commits):** the two scripts, their test (a shell test in the style of `check-rfcs-test.sh`, with a scratch git repository standing in for the project and for the Flathub checkout, covering: a bad tag, a tag not on the remote, a dirty checkout, a manifest with zero or two `tag:` lines, a generator whose hash does not match, and the success case with a stand-in generator), and the "Releasing" section. **A rehearsal without writing to Flathub:** run `flathub-update.sh 1.31.0` against a scratch clone of the Flathub repository (a read-only `git clone`; nothing pushed) and report the diff of the manifest and the size and package count of the new `cargo-sources.json` against the 1.30.0 one.
**P2 (the owner, once):** the real 1.31.0 update with the script, then 1.32.0 after its release.

## P1 result (architect, 2026-12-14, after the report `rfc-044-p1`)
Done: `b851a54` and `12db26b` (the first was red on CI: a `shellcheck` check that was skipped locally). `scripts/flathub-update.sh`, `scripts/flathub-check.sh`, a 63-case test with stand-ins (and twelve mutations that each turn a case red), a CI step, and the "Releasing" section of the development guide. **Proof:** the pinned generator on the `1.30.0` lock gives a `cargo-sources.json` byte-identical to the one Flathub holds; a read-only rehearsal for 1.31.0 changed exactly the two manifest lines and four `snora*` crates. Decisions: wheels are pinned by version, not by hash; the two screenshot findings of every local `--build` are set aside by name; an unsigned tag is a warning. One line more when the test variable is set (the 1.32.0 handoff). The step "prepare the update" is **the owner's**, not "anyone's" (RFC 023). **P2** is the owner's: 1.31.0 first.

## Not in scope
Opening or updating a PR from CI or by script; any secret or token for Flathub; the external-data checker bot; changing the manifest's permissions, runtime or build commands (an RFC 023 amendment); the Windows and Microsoft Store track (RFC 037).

## Risk
The pinned generator is a third-party script run on our lock: pinned by commit and hash and run from a temporary directory with `-I`, as the project does for downloads. A generator update means editing two constants in the script, by a reviewed commit. A script that edits the wrong line would put a wrong commit into the manifest: the anchored single-match rule and the printed diff, which the owner reads before committing, are the control.
