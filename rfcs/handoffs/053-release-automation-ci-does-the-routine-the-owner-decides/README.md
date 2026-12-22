# Handoffs for RFC 053

Governing RFC: [RFC 053](../../done/053-release-automation-ci-does-the-routine-the-owner-decides.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-a1-release-check-script.md`](./implementation-handoff-a1-release-check-script.md) (A1): `scripts/release-check.sh` (the facts a release must satisfy, offline), `scripts/release-crates.txt` (the publication order, checked against `cargo metadata`), their test, and the part of it that runs in CI on every push.

- [`implementation-handoff-b1-online-checks.md`](./implementation-handoff-b1-online-checks.md) (B1): `scripts/release-check-online.sh` (GitHub's verified signature, CI green on the commit, the screenshot hash at the tag, the crates' state on crates.io) with its test on stubs, and the MetaInfo date against the tag's date. A1, B1, B2, C1 and C2 are done (reviewed 2026-12-21; the tag path was tested with a throwaway tag).
- [`implementation-handoff-b2-release-workflow.md`](./implementation-handoff-b2-release-workflow.md) (B2): `release.yml` (the gate, the Windows and Flathub-patch jobs as reusable calls, the report, the rehearsal), `actionlint` in CI. It stops before any approval or publication.
- [`implementation-handoff-c1-publisher-script.md`](./implementation-handoff-c1-publisher-script.md) (C1): `scripts/release-publish-crates.sh`, the idempotent publisher (pre-flight, publish in order, resume, adopt, refuse a difference), tested offline on stubs; publishes nothing.

- [`implementation-handoff-c2-publish-job.md`](./implementation-handoff-c2-publish-job.md) (C2): the one job that can publish: guards (the approval record and the tag), the draft Release, the crates.io token, C1's publisher, the Release; the invariants of the workflow as a test. Starts with the `--no-verify` change that C1's review requires.
- [`implementation-handoff-c3-release-target.md`](./implementation-handoff-c3-release-target.md) (C3): `--target "$GITHUB_SHA"` on the draft Release (one line, one test assertion).
- [`implementation-handoff-c4-no-approval-click.md`](./implementation-handoff-c4-no-approval-click.md) (C4): the owner dropped the approval click; the first guard checks that the owner started the run (no network), the approvals code goes, the report text changes.
- [`implementation-handoff-d1-build-line-with-the-retired-stub.md`](./implementation-handoff-d1-build-line-with-the-retired-stub.md) (D1): found in the real 1.34.0 release: the Flathub patch job built the retired stub because step 3b saw a package named `logolig-app`; the rule becomes "the package is the program (it has the binary `logolig`)", tested with the real two layouts, and the patch for 1.34.0 is made by a dispatch on `main`.
- [`implementation-handoff-d2-rehearsal-runs-the-flathub-job.md`](./implementation-handoff-d2-rehearsal-runs-the-flathub-job.md) (D2): after D1; the owner decided (2026-12-22) that the rehearsal also runs the Flathub update job on the candidate commit (a candidate mode of the script; its output is named a rehearsal and is never for taking; the tag mode keeps every check).

Next: C0 (the owner's read-only spike, steps in `.git-exclude/reviewed/rfc-053-owner-steps-2026-12-21.md`), C (written after C0 and the owner's answer on the throwaway tag test), A2 (`release-prepare.sh`, optional, after the 1.34.0 critical path), C0 (the Trusted Publishing spike, the owner's), C (the publish job and the idempotent publisher).

Review requests and evidence produced by the implementer are working material and are not stored here.
