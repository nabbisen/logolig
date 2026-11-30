# Handoffs for RFC 039

Governing RFC: [RFC 039](../../accepted/039-test-layout-conformance.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-t1-guards.md`](./implementation-handoff-t1-guards.md) (T1): one shared "is this path test code" rule for both source guards, with tests and controls; no file moves yet.
- [`implementation-handoff-t2-moves.md`](./implementation-handoff-t2-moves.md) (T2): the tests of `app/` and `task_queue/` move to `tests.rs` + `tests/`; `job` is split; no test changes.

- [`implementation-handoff-t3-suites-splits-guard.md`](./implementation-handoff-t3-suites-splits-guard.md) (T3): the crate-wide suites under `src/tests/`, the three large files split, the old name rules removed, a layout guard, the live documents.

Review requests and evidence produced by the implementer are working material and are not stored here.
