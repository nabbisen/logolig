# Handoffs for RFC 046

Governing RFC: [RFC 046](../../accepted/046-svg-work-in-a-stoppable-process.md) (Accepted 2026-12-15; the spike was approved 2026-12-14). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-p0-spike.md`](./implementation-handoff-p0-spike.md) (P0): a throwaway prototype of an SVG worker process in a scratch worktree, measured on the questions of the RFC and on the frozen window found in the 1.32.0 real-window pass. Nothing is committed to `main`.
- [`implementation-handoff-s1-worker-machinery.md`](./implementation-handoff-s1-worker-machinery.md) (S1): the worker, its framing, limits, Cancel and tests, not yet wired into the screens (S2 wires them).
- [`implementation-handoff-s2-wire-the-screens.md`](./implementation-handoff-s2-wire-the-screens.md) (S2): the load path and the preview rebuild through the worker, a Cancel button and Escape, the two sentences, the rustdoc note, a Windows release-build step; the S1 machinery was reviewed and accepted 2026-12-16.
- [`implementation-handoff-s3-stale-rebuild-and-escape.md`](./implementation-handoff-s3-stale-rebuild-and-escape.md) (S3): a rebuild answer made for an older file must not be kept for a newer one; Escape equal to Cancel; two doc lines. S2 was reviewed and accepted 2026-12-19.

Review requests and evidence produced by the implementer are working material and are not stored here.
