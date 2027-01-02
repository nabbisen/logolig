# Developer Handoff — RFC 054, job S2: `zbus` 5.19.3 (security, lockfile only), then land U1 on `main`

Rules as always (chained gates with status tested, never a red push, `git log origin/main..` before each push, relative `cd`, CI green on each commit, **no tag, no release, no publication, no run that can reach `publish`**; stage specific files only). **Authorization:** the architect and the RFC authorize this lock-only commit (it is the same class as S1: a security fix, `Cargo.lock` only). It was right not to work around the denial.

## Why
`cargo audit` on `main` reports **RUSTSEC-2026-0752** (`zbus 5.19.2`, a deadlock can stop a D-Bus service from answering calls; fixed in `zbus >= 5.19.3`; published 2026-12-31, after S1). The architect re-ran it: exit 1. The dry run: `cargo update -p zbus` moves exactly `zbus` and `zbus_macros` 5.19.2 → 5.19.3; `5.19.3` is the newest 5.x on crates.io. The `audit` job is a failing gate, so **every push is red until the lock carries it**, U1 included.

## Step 1 — the lock commit (alone)
On `main`: `cargo update -p zbus`. Read the `Cargo.lock` diff: the two packages (plus only dependency-edge lines, as in S1; say if anything else moved). Gates: fmt, clippy `-D warnings`, `cargo test --workspace`, `cargo audit` (**exit 0**), `scripts/check-rfcs.sh`, `scripts/crate-names.sh check`. Commit message: `Security: update zbus 5.19.2 -> 5.19.3 (RUSTSEC-2026-0752); lockfile only (RFC 054, job S2)`. Push; **wait for CI green (audit included)** before step 2.

## Step 2 — land U1 (your local branch `rfc-054-u1-local`, commit `b2108c6`)
The architect verified it independently (own worktree, own target on `/home`): the whole workspace passes (`exit 0`, no failure); two mutants of the architect's own, each caught: `SIDEBAR_WIDTH` back to 112 → `type_scale::no_navigation_label_wraps` fails; the drop-zone card's side padding back to 48 → `drop_zone_text::the_card_text_is_inside_the_card…` fails. The change is approved as it stands; **do not re-work it.**
1. Rebase the branch onto the new `main` (one commit; its `Cargo.lock` hunk conflicts: take `main`'s lock, then `cargo update -p snora --precise 0.78.0` and the same for the three other snora crates if cargo needs it, and read the diff: the four snora crates 0.72.0 → 0.78.0, nothing of `zbus`/`zvariant` moves back).
2. Gates as above (`cargo test --workspace`: the architect's count to match is 459 in the app's line of the report; say yours). Fast-forward `main` (`git merge --ff-only`), push, **wait for CI green**. Then **delete the local branch** (`git branch -d rfc-054-u1-local`; it lives on `main`).
3. **One rehearsal dispatch** of `release.yml` (`version: 1.34.0`, on `main`'s new head; it only reads the commit, `publish` is skipped). **Windows and the Flathub rehearsal must both be green**: the Windows job is the first build of the re-pointed `windows-sys` edges (the S1 and U1 lockfile shuffles). Never start a run that can reach `publish`.

## Report
`.git-exclude/review-request/rfc-054-s2/README.md` (report only its path): the lock diff of step 1, `cargo audit` before and after, the CI run ids of both pushes, the rebase's lock result, the rehearsal run id with each job's result. Short.

## Not in scope
The three findings of your U1 report (phone bottom bar, `drop_zone_text` partial squeeze, Bold width): the architect decides them after U2. No release.
