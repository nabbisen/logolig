# RFC 040 — Upgrade snora 0.65 → 0.67 (a focus fix we can use, and a font question we must answer first)

**Status.** Accepted (architect, 2026-11-30; dependency upgrades are the architect's remit as in RFC 028, 032 and 036, and the owner may veto). **Adoption is gated:** job S1 gathers evidence; the architect decides after reading it. S1 done and reviewed 2026-11-30: **decision: adopt** (the checked state is carried by the accent fill, 7.54:1 Light and 5.67:1 Dark against the unchecked fill, with no glyph; the tick is cosmetic where no font has U+2713). S2 and S3 done and reviewed 2026-11-30 (544 tests; Windows 533, run 46423271606). Moves to `done/` with the 1.31.0 candidate.
**Priority.** P2
**Target version.** 1.31.0, after RFC 039 job T3 (one job at a time; T3 moves the test files that S3 edits, so S3 lands on the final layout; S1 is evidence only and could run earlier, but the dev team does one job at a time).
**Touches.** `Cargo.toml` (one version), `Cargo.lock`, `crates/app/src/focus.rs`, `crates/app/src/app/update.rs`, the two disclosure controls, `docs/src/ui-a11y.md`, release notes. A reply to snora (the owner sends it).

## Evidence

**snora's letter** (`.git-exclude/upstream/snora/receive/0.66.0/`, 2026-11-27) and the two migration guides (0.65→0.66, 0.66→0.67, read 2026-11-30):

- **0.66 `keeps_focus(id)` on `snora::control`:** fixes what we reported (after Enter on a control that shows or hides controls after it, nothing stayed focused). A click is unchanged: **it focuses nothing**. So our workaround (`focus.rs::keep_focus`, a task returned by the two `update` arms, with its comment about the ring after a click) can go, **and the known limitation in the 1.29.0 and 1.30.0 notes (a focus ring after a mouse click on a disclosure header) goes with it.** The Interface size group (a `radio_group`) is not a `control`; its own focus task stays.
- **0.66 `radio_group(..).horizontal(true)`:** a row is now possible. We do not use it (no layout change is asked for).
- **0.66 §1, the font:** with the feature `lucide-icons` on and the font loaded (**both are our case**), five marks that snora draws itself change from Lucide shapes to **text glyphs** ("×", "✓", "▾"): toast close, notice dismiss, chip remove, **checkbox tick**, select chevron. Our own icons (`Icon::Lucide(..)`) are unaffected.
- **0.67 §1:** `snora::Icon` is `#[non_exhaustive]` (a `match` on it needs a `_` arm; we only construct icons, we never match on them: to be confirmed by the compiler).
- **0.67 §2:** toasts and notices carry a **shape mark** at the start edge (a second, non-colour cue), a toast is **360 px wide, was 340**; opt-outs `AppLayout::toast_marks(false)` and `Notice::mark(false)`.
- **0.67 §5:** a word too wide for its room now breaks inside the word only when it cannot fit on a line of its own (form-control labels).

**The architect's trial (2026-11-30, a scratch worktree of `main` at `44a4df1`, not the repository):** `snora = "0.67"` and `cargo update -p snora`; no code change.
- `Cargo.lock`: the four `snora*` packages 0.65.0 → 0.67.0, and one dependency edge removed (`snora` no longer lists `lucide-icons` itself). Nothing else moved.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean. `cargo test --workspace --locked --no-fail-fast`: **539 passed, 0 failed**. `cargo audit`: **0 vulnerabilities, 11 allowed warnings** (the baseline).
- **Not measured by the trial:** how anything looks. The headless suite passing is not evidence about the glyphs (it renders with the project's test fonts), so it does not answer the font question below.

## The question that gates the upgrade

RFC 021 decided: **a state cue must not depend on the machine's fonts** (principle 3, "font-independent"; the old `⏳` showed as a boxed "?"). Selection is drawn by `snora::checkbox`. From 0.66 its tick is the text glyph "✓" (U+2713), drawn with whatever font the system offers. If no installed font has it, a checked box could show an empty-looking or boxed mark, and the one thing a checkbox must show, its state, would depend on the system. snora's design is deliberate (their letter and §1), and "✓" exists in DejaVu, Noto Symbols, Segoe UI Symbol and Apple's fonts, but **we have not seen it in our own renderer and we do not know what the box shows without it.** The other four marks matter less: "×" is in every Latin font; we use no select, notice or chip.

## Requirements (job S1: evidence, no decision)

1. In a scratch copy (a worktree under `.git-exclude/tmp/`, as the trial), `snora = "0.67"`. **Render** (the RFC 035 headless harness, with a font set that **has** "✓" and one that **does not**; and one real-sandbox look with the system fonts hidden: `bwrap` can hide `/usr/share/fonts`, see the GUI notes) a **checked and an unchecked checkbox**, in Light and Dark, at the default and the largest Interface size, and a **toast of each kind**. Compare with 0.65 on the same inputs. Pictures are for the architect and the owner; the machine check is: is the checked state distinguishable from unchecked **without** the glyph (fill, border, contrast ≥ 3:1 between the two states), yes or no.
2. Measure the toast: the width (360 against 340) at the narrowest window (360 × 480) and with a long Japanese message; does anything clip or overlap (the layout matrix already runs; say which tests cover the toast).
3. List every other thing that changed visibly or in a test (there may be none), each with its evidence.
4. Nothing is committed to `main` by S1: the report and the evidence are the deliverable.

## Decision rule (architect, after S1)

- **Distinguishable without the glyph, and the glyph draws where fonts exist:** adopt 0.67 (job S2: the bump, a release-notes line, the toast marks kept: they add a non-colour cue, which agrees with the project's accessibility rule; one real-window look at release time).
- **Not distinguishable without the glyph:** do **not** adopt yet. Send snora a letter with the evidence (the owner sends it), ask for the checkbox tick to stay drawn by a bundled icon or for a way to choose; stay on 0.65 meanwhile (nothing is lost: only the `keeps_focus` improvement waits).

## Job S3 (after S2): use `keeps_focus`

On the Advanced header and the Result preview toggle: `.keeps_focus("…")` next to `.on_press(…)`; delete `focus::keep_focus`, the two task returns in `update.rs`, and the `Disclosure` id plumbing if nothing else uses it (the size group's own task stays); the headless tests in `ui_layout_tests/focus_after.rs` follow, **none weakened**; add the assertion that a **click** leaves no ring (what 0.66 promises); `docs/src/ui-a11y.md` (the disclosure lines) and the release notes (remove the limitation) are updated. The real-window look for this is part of the 1.31.0 release-commit pass, not a separate run.

## Not in scope

`horizontal(true)`; `toast_marks(false)`; any new snora feature; `snora-core` removal (we depend on `snora` only); the size-text and `on_focus_change` requests (snora declined them by design; the drafts are not sent, see ROADMAP).

## Risk

Low for the build (the trial). Medium for looks, because the one unmeasured item is a state cue (the tick). Rollback of S2 is one line.

## Decision (architect, 2026-11-30, after S1)

**Adopt 0.67.** Costs recorded, none blocking: (1) on a system with no font for U+2713 the filled box shows the font's missing-glyph mark (state still readable); (2) the toast's close mark is about 7 px against 11 px (the 24 × 24 target is unchanged); (3) three long Japanese toasts at once at 360 × 480 overflow the window, as they already did on 0.65 (a stress case; ROADMAP observation); (4) our documents said the marks are "drawn, not typed": corrected in S2. A letter to snora asking for a font-independent tick and a readable close mark is drafted for the owner to send (`.git-exclude/upstream/snora/send/draft/logolig-to-snora-text-glyph-marks-2026-11-30.md`). S2 and S3 are one handoff, two commits: [handoff](../handoffs/040-snora-0-67-upgrade/implementation-handoff-s2-s3-bump-and-keeps-focus.md).
