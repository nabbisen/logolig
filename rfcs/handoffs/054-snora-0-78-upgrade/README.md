# Handoffs for RFC 054

Governing RFC: [RFC 054](../../accepted/054-snora-0-78-upgrade.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-u0-spike-tab-in-077.md`](./implementation-handoff-u0-spike-tab-in-077.md) (U0, **done and approved 2026-12-31**): evidence only: what the keyboard does under snora 0.77; decided option B (delete `traverse`, keep a key arm that only runs `keep_in_view`).
- [`implementation-handoff-s1-zbus-zvariant-security-fix.md`](./implementation-handoff-s1-zbus-zvariant-security-fix.md) (S1, **first**): `cargo update -p zbus -p zvariant` (three RustSec advisories found by `cargo audit` on 2026-12-31; the `audit` job of CI would go red); lockfile only; one look at the two paths that use `zbus` (file chooser, theme).
- [`implementation-handoff-s2-zbus-5-19-3-then-land-u1.md`](./implementation-handoff-s2-zbus-5-19-3-then-land-u1.md) (S2, **next**): RUSTSEC-2026-0752 (`zbus` 5.19.3, lockfile only), then lands U1 (done, approved, on the local branch `rfc-054-u1-local`) on `main` and runs the one rehearsal.
- [`implementation-handoff-u1-bump-tab-and-layout-fixes.md`](./implementation-handoff-u1-bump-tab-and-layout-fixes.md) (U1, **done and approved 2026-01-02**, landing through S2): snora 0.78; the direction written once; our Tab arm (option B); Tab goes round (0.78); the probe learns the not-allowed pointer; the two layout regressions fixed with measurements; no test loosened; one rehearsal.
- [`implementation-handoff-u2-the-real-window.md`](./implementation-handoff-u2-the-real-window.md) (U2, after U1): the real window on niri, both languages, three sizes, every screen, a disabled control of each kind, and the keyboard by hand; findings only; whether `screenshot-01.png` still tells the truth.

Review requests and evidence produced by the implementer are working material and are not stored here.
