# Developer Handoff — RFC 053, job C3: `gh release create --target` (one line, tested)

Role and rules as always (commits on `main`, chained gates with status tested, `git log origin/main..` before push, relative `cd`, CI green, **no tag, no release, no publication, do not start a run that can reach the `publish` job**; stage specific files only; the architect works in the same tree). Governing RFC: [RFC 053](../../accepted/053-release-automation-ci-does-the-routine-the-owner-decides.md). Reason: `.git-exclude/reviewed/rfc-053-c2-review-2026-12-22.md`, finding 1.

## The job
1. In the step "The draft GitHub Release" of `.github/workflows/release.yml`, add `--target "$GITHUB_SHA"` to `gh release create` (the tag exists, so GitHub does not use the value to create anything; it makes the "may this token write workflows" check look at the release commit, not at whatever is latest on `main`). Add a comment saying so.
2. `scripts/release-workflow-test.sh`: one more assertion, with its broken copy shown red: the `gh release create` line contains `--draft`, `--verify-tag` and `--target "$GITHUB_SHA"` (a quoted environment variable, no `${{ }}`).
3. Gates: `actionlint`, the workflow test, `check-rfcs.sh`, fmt and clippy (no Rust changed; say so), CI green. One rehearsal dispatch (`version: 1.34.0`) to show `publish` is still skipped.
Report: `.git-exclude/review-request/rfc-053-c3/README.md` (report only its path). Keep it short.
