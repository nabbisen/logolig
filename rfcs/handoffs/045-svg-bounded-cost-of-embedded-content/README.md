# Handoffs for RFC 045

Governing RFC: [RFC 045](../../accepted/045-svg-bounded-cost-of-embedded-content.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-s1-evidence-then-fix.md`](./implementation-handoff-s1-evidence-then-fix.md) (S1): reproduce with small payloads, decide the limits from measurement, then four rules in small commits, red first. **Runs before RFC 044's P1** (security first).
- [`implementation-handoff-s2-prescan-and-damaged-pictures.md`](./implementation-handoff-s2-prescan-and-damaged-pictures.md) (S2): a damaged picture is not announced; a linear pre-scan refuses a file whose longest data URL times its `<use` count is over a measured limit; the worst top-level expansion is measured and reported.
- [`implementation-handoff-s3-withdraw-prescan.md`](./implementation-handoff-s3-withdraw-prescan.md) (S3): revert S2's pre-scan, say honestly what is not bounded, move the SVG analysis to the blocking pool.
- [`implementation-handoff-s4-ingest-parse-on-the-blocking-pool.md`](./implementation-handoff-s4-ingest-parse-on-the-blocking-pool.md) (S4): the first parse of every load (`analyse` in `ingest_noted`) moves into the same blocking job as the read; red first, observed by pool.

Review requests and evidence produced by the implementer are working material and are not stored here.
