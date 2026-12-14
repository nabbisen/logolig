# Developer Handoff — RFC 047, job S2: adopt snora 0.72

Role and rules as always (commits on `main`, gates chained with `&&` and their exit status tested before commit and push, the last line of each gate log read, `git log origin/main..` before every push, relative `cd`, wait for CI, **a check skipped locally is not a pass**, no tag, no release, no real-window run). Governing RFC: [RFC 047](../../accepted/047-snora-0-72-upgrade.md), "S1 result and S2"; your S1 report `.git-exclude/review-request/rfc-047-s1/`; its review `.git-exclude/reviewed/rfc-047-s1-review-2026-12-15.md`. **Starts after RFC 048 S1 is reviewed.**

## One commit (the bump cannot be green without the rest)
1. `snora = "0.72"` in the workspace `Cargo.toml` (update the comment on that line: what changed, in a few words); the lock moves the four `snora*` packages only.
2. **Remove the toast bookkeeping:** `AppState::holds`, `Message::ToastTick`, `Message::ToastAttention`, `app/update/toast.rs`'s handler, the subscription in `app.rs`, `.on_toast_attention(..)` in `shell.rs`. The stack's `DismissToast` already removes a toast; nothing replaces them. `toast_time::lifetime_for` stays.
3. **The toast tests** (`app/tests/toast_hold.rs`): move every claim to a headless redraw at a chosen time through the real view (your `method/zz_toasts.rs`), as your Q3 table lists: the five that fail **and the three that pass without testing anything**. `attention_for_an_unknown_toast_is_ignored` is removed with the message it sends (accepted). Add one test for the new behaviour that matters to users: **a toast that is waiting for room does not run out**. No clock hack, no sleeping.
4. **The two layout guards**, restated for radio groups and **not weakened**:
   - *Hit area:* for a radio group, **every option's row, the chosen one included, is at least 32 px high and wide**, measured from the layout; every option other than the chosen one shows the hand somewhere in its row. Other controls as before.
   - *Tab stops:* a radio-group stop passes if **each option other than the chosen one** shows the hand inside the group's box; a disabled group must not be a Tab stop (assert it on the Checker screens).
   - **Show by mutation that each restated guard still fails:** a row made 24 px high; a stop on something that shows no hand.
5. **Documents:** `functional-spec.md:261` (the disabled Surface group is no longer "dimmed": each option's ring carries a slash and the labels stay readable), §10 (keyboard focus on a toast holds it; a waiting toast's time does not run; leaving starts the whole time again), `architecture.md:138` (`holds`). `ui-a11y.md` where it says the same. State only what a test or a picture shows.
6. The 144 pictures and the tall-window set: run again, as S1; report the differences (expected: the 8 Checker pictures).

## Gates
fmt, clippy `-D warnings`, tests `--no-fail-fast` (say the count and why it differs from the base), MSRV 1.90, `cargo audit` (0 vulnerabilities, 10 warnings), doc; CI green.

## Prohibited
`snora::list`, `system-appearance`, removing `ui/command_keys.rs` (later, separately); weakening a guard; `#[allow]`; editing `rfcs/`, `ROADMAP.md`, release notes; version, tag, release; a real-window run.

## Delivery
`.git-exclude/review-request/rfc-047-s2/README.md` (report only its path): the commit and CI, the test table (old test → new test), the mutation logs, the pictures, a release-notes sentence for the Surface group and for toast timing (not written into any file), anything not verified.
