# Handoffs for RFC 044

Governing RFC: [RFC 044](../../accepted/044-flathub-update-from-a-tag.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-p1-flathub-update-scripts.md`](./implementation-handoff-p1-flathub-update-scripts.md) (P1): the two scripts, their test, the "Releasing" section, and a rehearsal against a scratch clone of the Flathub repository. **Starts after RFC 042's D3 is reviewed** (one job at a time).
- [`implementation-handoff-p2-lint-sandbox-scratch.md`](./implementation-handoff-p2-lint-sandbox-scratch.md) (P2): the scripted repository lint runs in a sandbox that does not see `/tmp`; the scratch directory moves where it can, and the test learns to see it.

Review requests and evidence produced by the implementer are working material and are not stored here.
