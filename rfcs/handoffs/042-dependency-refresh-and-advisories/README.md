# Handoffs for RFC 042

Governing RFC: [RFC 042](../../accepted/042-dependency-refresh-and-advisories.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-d0-d1-advisories-and-compatible-refresh.md`](./implementation-handoff-d0-d1-advisories-and-compatible-refresh.md) (D0 and D1): the two `serde_json` advisories first (one small commit), then the semver-compatible refresh of the whole lock with the `app-json-settings` 2.7.0 fix (one commit).

- [`implementation-handoff-d2-major-versions-evidence.md`](./implementation-handoff-d2-major-versions-evidence.md) (D2, **starts after RFC 043's R1 is reviewed**): the major versions, evidence only in scratch worktrees; the architect then decides which groups are adopted (one commit each, a later handoff).

- [`implementation-handoff-d3-adopt-majors.md`](./implementation-handoff-d3-adopt-majors.md) (D3): adopt `resvg`/`usvg`/`tiny-skia` (with `svgz` off: a security fix with a regression test), `toml`, `fast_image_resize`, `ico` and `snora` 0.69, one commit each. `rfd`/`zbus` (job E) is held.
- [`implementation-handoff-d4-yanked-crates-and-refresh.md`](./implementation-handoff-d4-yanked-crates-and-refresh.md) (D4): the four yanked crates (`serde` family, `owned_ttf_parser`) first, then the rest of the compatible refresh with output comparisons (ICC-tagged pictures, icon codepoints).
- [`implementation-handoff-f-resvg-0-51.md`](./implementation-handoff-f-resvg-0-51.md) (F): `resvg`/`usvg` 0.51: evidence in a scratch worktree (the moved resolver API, the guards, pictures, the SVG corpus, memory shapes), then adoption in one commit if the decision rule holds. Authorized by the owner 2026-12-19; runs before the 1.33.0 candidate.

Review requests and evidence produced by the implementer are working material and are not stored here.
