# Handoffs for RFC 054

Governing RFC: [RFC 054](../../accepted/054-snora-0-77-upgrade.md). If a handoff conflicts with its RFC, the RFC wins (RFC 000).

- [`implementation-handoff-u0-spike-tab-in-077.md`](./implementation-handoff-u0-spike-tab-in-077.md) (U0): **first, evidence only** (nothing committed): with snora 0.77, what the keyboard does in our application: how `render` answers Tab, a harness that drives Tab through the interface, whether the focused control stays in view without our `keep_in_view` trigger, the double move shown once, our root wrapper.
- [`implementation-handoff-u1-bump-and-two-layout-fixes.md`](./implementation-handoff-u1-bump-and-two-layout-fixes.md) (U1, **on hold; reissued after U0**): snora 0.76 (now 0.77), the one mechanical change (the writing direction on 20 controls, written once), the probe learns the not-allowed pointer, and the two layout regressions the architect's trial found (the drop-zone card at 360×480, the Japanese navigation label) fixed with measurements; no test loosened.
- [`implementation-handoff-u2-the-real-window.md`](./implementation-handoff-u2-the-real-window.md) (U2): after U1; the real window on niri, both languages, three sizes, every screen and a disabled control of each kind; findings only; whether `screenshot-01.png` still tells the truth.

Review requests and evidence produced by the implementer are working material and are not stored here.
