# RFC 052: CI opens the Flathub update pull request (a dedicated account, a protected approval, a fixed text)

**Status.** Proposed (architect, 2026-12-21, on the owner's question: "Wouldn't it be better to update the GitHub API for the Flathub app project when the app project is released? This is a CI workflow, not some AI stuff."). **Needs the owner's decisions** (a secret in CI lifts the rule "no Flathub token in CI" of RFC 023; an account). Not implemented. Target: after 1.34.0 (1.35.0).
**Priority.** P2. **Author.** Claude (architect). **Builds on.** [RFC 050](../accepted/050-flathub-update-prepared-in-ci.md) (the patch is already produced), [RFC 044](../accepted/044-flathub-update-from-a-tag.md), [RFC 023](../accepted/023-flatpak-publication.md) (the AI policy, D3).

## Summary
RFC 050 makes CI produce the finished update; the owner then applies it, commits, pushes and opens the pull request by hand. The owner's point: that last mile is also a deterministic CI job, using the GitHub API. It is, and it is the better design, **if the credential is kept small**. This RFC adds a second job to the tag workflow that, **after the owner approves it with one click in GitHub**, pushes the branch `update-<tag>` with the patch and opens the pull request against Flathub's `master` with a **fixed text** (no generated prose). The owner then only answers reviewers and watches the merge.

## What already exists and what does not
- Exists: the patch, the report, the checks (RFC 050). The job that opens the pull request reads the *artifact of the build job* and nothing else; the build job keeps `contents: read` and no secret.
- Does not exist: any credential that can write to a Flathub repository. Creating one is the owner's act (accounts and secrets are the owner's).

## Design
1. **A dedicated account for this one purpose** (a machine account, for example one named after the project, **not the owner's personal account**), added as a collaborator on `flathub/io.github.nabbisen.Logolig` only (the owner is the maintainer there and can add it) and with a **fine-grained or classic token that can touch nothing else**. Why: a classic token of the owner's own account with `public_repo` can write to every public repository the owner can; a token of a one-repository account cannot. If the account cannot be a collaborator, the account forks Flathub's repository and opens the pull request from the fork (no write access to Flathub at all).
2. **A protected GitHub environment** `flathub` in this repository, with **a required reviewer (the owner)** and restricted to tags: the secret exists only in that environment, so **the job does not start until the owner clicks "Approve"**, and a workflow edited on another branch cannot read it. The click is the owner's submission act.
3. **The second job** `open-pull-request` (needs the build job; `environment: flathub`; permissions of its own): downloads the artifact, checks its sha256 against the report, clones Flathub's repository with the token, creates `update-<tag>` from `master`, `git apply`s the patch, commits as the machine account with the message **`<tag>`** (a fixed one-word message, the form the owner used), pushes, and calls the API to open the pull request with a **fixed template text** held in the repository (the tag, the commit and a link to the run: facts, no sentences written for the occasion). It refuses if `update-<tag>` or an open pull request for the tag already exists, and if the patch does not apply cleanly. It never merges.
4. **What the owner still does:** one click (the approval), then answers reviewers and watches the merge and `flathub-check.sh`.
5. **Fallback unchanged:** without the secret or without the approval, RFC 050's artifact and the owner's steps work exactly as now.

## Security considerations
- The new risk is a credential that can push to Flathub's repository for this app. Containment: one-repository account; the secret only in a protected environment that needs the owner's approval; the job runs only on tags; the build and the pull-request job are separate (the build, which runs a lot of code, never sees the secret); actions pinned by commit; the token is never echoed; the job writes only to the one repository and one new branch; the account has no other permission. A compromise of the account is limited to this app's Flathub repository, which Flathub's reviewers and its build still check before anything is published.
- The patch is data produced by our own script from our own tag; the job verifies its hash and applies only to the two files the script edits (checked).

## The AI policy (RFC 023, D3): a question the owner can settle
Flathub's policy forbids AI tools to open or automate submission pull requests or to write their descriptions, commit messages or review replies. This design writes no prose at run time (a fixed message and template), is started by the owner's approval, and is a deterministic workflow; but **the workflow and the scripts were written with AI assistance**, and the policy's wording ("submission PRs", "automate") does not clearly say whether an update from a workflow counts. The architect cannot settle that. **Recommended before building it: the owner asks Flathub's maintainers, in their own words** ("may a CI workflow, approved by me for each release, open the update pull request with a fixed text?"). Until answered, RFC 050's by-hand route stays the rule.

## Open questions (the owner's)
1. Lift "no token in CI" for this single purpose, under the containment above? (Yes after Flathub's answer / No, stay with RFC 050.)
2. Create the machine account and the token, and add the environment with the required reviewer (the owner's steps: accounts and secrets).
3. Ask Flathub (the owner, in their words).
