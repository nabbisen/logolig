# Handoffs for RFC 051

Governing RFC: [RFC 051](../../accepted/051-crate-names-match-what-users-type.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-n1-rename-in-code.md`](./implementation-handoff-n1-rename-in-code.md) (N1): the package names, the source paths, workflows and scripts, the Flathub-update refusal for the old build line; no version change.
- [`implementation-handoff-n2-documents-guard-and-stub.md`](./implementation-handoff-n2-documents-guard-and-stub.md) (N2): the documents and comments that name a crate, the guard, the `logolig-app` stub crate.
- [`implementation-handoff-n3-script-changes-the-build-line.md`](./implementation-handoff-n3-script-changes-the-build-line.md) (N3): the update script replaces `-p logolig-app` by `-p logolig` itself (it had been written to refuse, which would have blocked the 1.34.0 update).

Review requests and evidence produced by the implementer are working material and are not stored here.
