# Handoffs for RFC 053

Governing RFC: [RFC 053](../../accepted/053-release-automation-ci-does-the-routine-the-owner-decides.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-a1-release-check-script.md`](./implementation-handoff-a1-release-check-script.md) (A1): `scripts/release-check.sh` (the facts a release must satisfy, offline), `scripts/release-crates.txt` (the publication order, checked against `cargo metadata`), their test, and the part of it that runs in CI on every push.

Next jobs, written after A1 is reviewed: A2 (`release-prepare.sh`, optional), B (`release.yml`: the gate with its online checks, the two reusable workflows, the rehearsal, `actionlint`), C0 (the Trusted Publishing spike, the owner's), C (the publish job and the idempotent publisher).

Review requests and evidence produced by the implementer are working material and are not stored here.
